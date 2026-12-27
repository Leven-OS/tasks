// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#include "tasks.h"
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QLocale>
#include <QLoggingCategory>
#include <QStandardPaths>

using namespace Qt::StringLiterals;
Q_LOGGING_CATEGORY(record, "leven.tasks", QtInfoMsg)

namespace {
constexpr int SampleCount = 41; // A minute at 1.5 s steps
struct Utf8 {
    explicit Utf8(const QString &s) : b(s.toUtf8()) {}
    operator rust::Str() const { return rust::Str(b.constData(), size_t(b.size())); }
    QByteArray b;
};
QString text(const rust::String &s) { return QString::fromUtf8(s.data(), qsizetype(s.size())); }
void add(QList<double> &destination, double v)
{
    destination.append(v);
    while (destination.size() > SampleCount)
        destination.removeFirst();
}
QString folder() { return QStandardPaths::writableLocation(QStandardPaths::StateLocation); }
// Sortable columns in the core's order
core::BasedOn sorting(int p) { return core::BasedOn(std::clamp(p, 0, 6)); }
const QString ProfilesService = u"net.hadess.PowerProfiles"_s, ProfilesPath = u"/net/hadess/PowerProfiles"_s;
QDBusPendingCall properties(const QString &method, const QVariantList &arguments)
{
    auto m = QDBusMessage::createMethodCall(ProfilesService, ProfilesPath, u"org.freedesktop.DBus.Properties"_s, method);
    m.setArguments(arguments);
    return QDBusConnection::systemBus().asyncCall(m);
}
}

Jobs::Jobs(QObject *parent)
    : QObject(parent)
    , m_options(folder() + u"/options.ini"_s, QSettings::IniFormat)
    , m_machine(core::new_machine(Utf8(QLocale().name())))
{
    m_page = std::clamp(m_options.value(u"page"_s, 0).toInt(), 0, 2);
    m_tree = m_options.value(u"tree"_s, false).toBool();
    for (int i = 0; i < 2; ++i) {
        const QString k = i ? u"processes-"_s : u"app-"_s;
        m_basedOn[i] = m_options.value(k + u"based_on"_s, int(core::BasedOn::Processor)).toInt();
        if (i == 0 && m_basedOn[i] == int(core::BasedOn::Disk))
            m_basedOn[i] = int(core::BasedOn::Processor);
        m_descending[i] = m_options.value(k + u"descending"_s, true).toBool();
    }
    m_thread.setMaxThreadCount(1);
    m_clock.setInterval(1500);
    connect(&m_clock, &QTimer::timeout, this, &Jobs::tick);
    m_watcher.setInterval(200);
    connect(&m_watcher, &QTimer::timeout, this, &Jobs::watchEnds);
    QDBusConnection::systemBus().connect(ProfilesService, ProfilesPath, u"org.freedesktop.DBus.Properties"_s, u"PropertiesChanged"_s, this, SLOT(loadProfile()));
    loadProfile();
}

void Jobs::loadProfile()
{
    auto *w = new QDBusPendingCallWatcher(properties(u"GetAll"_s, {ProfilesService}), this);
    connect(w, &QDBusPendingCallWatcher::finished, this, [this, w] {
        const QDBusPendingReply<QVariantMap> r = *w;
        w->deleteLater();
        const QVariantMap v = r.isError() ? QVariantMap() : r.value();
        m_profile = v.value(u"ActiveProfile"_s).toString();
        m_profiles.clear();
        for (const auto &p : qdbus_cast<QList<QVariantMap>>(v.value(u"Profiles"_s)))
            m_profiles << p.value(u"Profile"_s).toString();
        Q_EMIT profileChanged();
    });
}

void Jobs::setProfile(const QString &profile)
{
    // A refused change is shown by reading the real value again
    auto *w = new QDBusPendingCallWatcher(properties(u"Set"_s, {ProfilesService, u"ActiveProfile"_s, QVariant::fromValue(QDBusVariant(profile))}), this);
    connect(w, &QDBusPendingCallWatcher::finished, this, [this, w] { w->deleteLater(); loadProfile(); });
}
Jobs::~Jobs() { m_thread.waitForDone(); }

void Jobs::track(QWindow *window)
{
    m_window = window;
    // On return to foreground do not wait for the next tick
    connect(window, &QWindow::windowStateChanged, this, [this] { QTimer::singleShot(100, this, &Jobs::tick); });
    connect(window, &QWindow::activeChanged, this, [this] { if (m_concealed) QTimer::singleShot(100, this, &Jobs::tick); });
    m_clock.start();
    measure();
    // Load needs the difference of two measurements
    QTimer::singleShot(500, this, &Jobs::measure);
}

void Jobs::tick()
{
    const bool shown = m_window && m_window->isExposed() && !(m_window->windowStates() & Qt::WindowMinimized);
    if (!shown) {
        if (!m_concealed)
            qCDebug(record) << "spi";
        m_concealed = true;
        return;
    }
    if (m_concealed) {
        m_concealed = false;
        for (auto *h : {&m_hCpu, &m_hMemory, &m_hDisk, &m_hReceiving, &m_hSending, &m_hGpu})
            h->clear();
        QTimer::singleShot(500, this, &Jobs::measure);
    }
    measure();
}

void Jobs::measure()
{
    if (m_measuring)
        return;
    m_measuring = true;
    const bool processes = m_page != 1, hold = m_hold;
    const core::Machine *s = &*m_machine;
    m_thread.start([this, s, processes, hold] {
        s->measure(processes, hold);
        QMetaObject::invokeMethod(this, &Jobs::take_over, Qt::QueuedConnection);
    });
}

void Jobs::take_over()
{
    m_measuring = false;
    ++m_measured;
    const auto v = m_machine->performance();
    QVariantList kernels;
    for (double j : v.kernels)
        kernels << j;
    m_performance = {{u"cpu"_s, v.cpu}, {u"kernels"_s, kernels}, {u"model"_s, text(v.model)}, {u"mhz"_s, int(v.mhz)},
        {u"totalMemory"_s, double(v.total_memory)}, {u"takenMemory"_s, double(v.total_memory - v.free_memory)},
        {u"totalSwap"_s, double(v.total_swap)}, {u"takenSwap"_s, double(v.total_swap - v.free_swap)},
        {u"compressedData"_s, double(v.compressed_data)}, {u"compressedSize"_s, double(v.compressed_size)},
        {u"reading"_s, v.reading}, {u"write"_s, v.write}, {u"disk"_s, text(v.disk)}, {u"diskUtilization"_s, v.disk_utilization},
        {u"receiving"_s, v.receiving}, {u"sending"_s, v.sending}, {u"network"_s, text(v.network)},
        {u"gpu"_s, v.gpu}, {u"gpuMemory"_s, double(v.gpu_memory)}, {u"totalGpuMemory"_s, double(v.total_gpu_memory)},
        {u"memoryWaiting"_s, v.memory_waiting}, {u"diskWaiting"_s, v.disk_waiting}};
    // The first measurement has no difference, not for the graph
    if (m_measured > 1) {
        add(m_hCpu, v.cpu);
        add(m_hMemory, v.total_memory ? double(v.total_memory - v.free_memory) / double(v.total_memory) : 0);
        add(m_hDisk, v.reading + v.write);
        add(m_hReceiving, v.receiving);
        add(m_hSending, v.sending);
        add(m_hGpu, std::max(0.0, v.gpu));
    }
    const auto r = m_machine->series();
    static const char *problems[] = {"", "processor", "core", "memory", "disk"};
    m_series = {{u"problem"_s, QString::fromLatin1(problems[std::clamp(int(r.problem), 0, 4)])}, {u"culprit"_s, text(r.culprit)}, {u"system"_s, r.system}};
    Q_EMIT measuredChanged();
    fillList();
    qCDebug(record).noquote() << "measurement" << m_measured << "line_count" << (m_page == 2 ? m_processes.count() : m_app.count());
}

QString Jobs::processKey(const core::Process &p) const { return u"p:%1:%2"_s.arg(p.pid).arg(p.start); }

void Jobs::fillList()
{
    if (m_page == 1)
        return;
    QList<List::Entry> newer;
    if (m_page == 0) {
        for (const auto &a : m_machine->app(sorting(m_basedOn[0]), m_descending[0], Utf8(m_searchedText)))
            newer.append({u"a:"_s + text(a.id), {{u"id"_s, text(a.id)}, {u"label"_s, text(a.label)}, {u"icon"_s, text(a.icon)}, {u"system"_s, a.id.empty()},
                {u"cpu"_s, percent(a.cpu)}, {u"memory"_s, extent(double(a.memory))}, {u"disk"_s, a.disk < 0 ? u"—"_s : speed(a.disk)},
                {u"process_count"_s, int(a.process_count)}, {u"ja"_s, a.ja}}});
    } else {
        for (const auto &p : m_machine->processes(sorting(m_basedOn[1]), m_descending[1], Utf8(m_searchedText), m_tree, Utf8(m_filterApp)))
            newer.append({processKey(p), {{u"label"_s, text(p.name)}, {u"icon"_s, text(p.icon)}, {u"pid"_s, int(p.pid)}, {u"user_time"_s, text(p.user_time)},
                {u"command"_s, text(p.command)}, {u"cpu"_s, percent(p.cpu)}, {u"memory"_s, extent(double(p.memory))},
                {u"level"_s, int(p.level)}, {u"kids"_s, p.kids}, {u"collapsed"_s, p.collapsed}, {u"system"_s, p.is_protected}, {u"mine"_s, p.mine}, {u"ja"_s, p.ja}}});
    }
    Q_EMIT beforeRefresh();
    (m_page == 0 ? m_app : m_processes).apply(newer);
    Q_EMIT afterRefresh();
    restoreSelection();
}

void Jobs::restoreSelection()
{
    const List &s = m_page == 2 ? m_processes : m_app;
    const int i = m_page == 1 ? -1 : s.find(m_chosenOne);
    const auto data = s.line(i);
    if (i == m_chosenRow && data == m_chosenData)
        return;
    m_chosenRow = i;
    m_chosenData = data;
    Q_EMIT selectionChanged();
}

void Jobs::selection(const QString &key)
{
    m_chosenOne = key;
    m_chosenRow = -2;
    restoreSelection();
    if (m_chosenRow >= 0)
        qCDebug(record).noquote() << "selection" << m_chosenData.value(u"label"_s).toString() << key;
    Q_EMIT selectionChanged();
}

void Jobs::offset(int o)
{
    const List &s = m_page == 2 ? m_processes : m_app;
    if (!s.count())
        return;
    const int i = m_chosenRow < 0 ? (o > 0 ? 0 : s.count() - 1) : std::clamp(m_chosenRow + o, 0, s.count() - 1);
    selection(s.entries()[i].key);
}

void Jobs::setPage(int s)
{
    if (s == m_page || s < 0 || s > 2)
        return;
    m_page = s;
    m_options.setValue(u"page"_s, s);
    m_chosenOne.clear();
    m_searchedText.clear();
    if (s != 2 && !m_filterApp.isEmpty()) {
        m_filterApp.clear();
        m_filterAppLabel.clear();
        Q_EMIT filterAppChanged();
    }
    Q_EMIT searchChanged();
    Q_EMIT pageChanged();
    Q_EMIT sortingChanged();
    fillList();
    restoreSelection();
    Q_EMIT selectionChanged();
    measure();
}

void Jobs::showAppProcesses(const QString &appId, const QString &label)
{
    if (appId.isEmpty())
        return;
    m_filterApp = appId;
    m_filterAppLabel = label;
    qCDebug(record).noquote() << "filterApp" << appId;
    Q_EMIT filterAppChanged();
    if (m_page != 2) {
        setPage(2);
    } else {
        fillList();
        restoreSelection();
    }
}

void Jobs::clearAppFilter()
{
    if (m_filterApp.isEmpty())
        return;
    m_filterApp.clear();
    m_filterAppLabel.clear();
    qCDebug(record).noquote() << "filterApp clear";
    Q_EMIT filterAppChanged();
    fillList();
    restoreSelection();
}

void Jobs::search(const QString &t)
{
    if (t == m_searchedText)
        return;
    m_searchedText = t;
    Q_EMIT searchChanged();
    fillList();
}

void Jobs::setTree(bool yes)
{
    if (yes == m_tree)
        return;
    m_tree = yes;
    m_options.setValue(u"tree"_s, yes);
    Q_EMIT sortingChanged();
    fillList();
}

void Jobs::setHold(bool yes)
{
    if (yes == m_hold)
        return;
    m_hold = yes;
    Q_EMIT holdChanged();
    if (!yes) {
        m_machine->release();
        fillList();
    }
}

void Jobs::sort(int column)
{
    const int i = m_page == 2;
    if (m_basedOn[i] == column) {
        m_descending[i] = !m_descending[i];
    } else {
        m_basedOn[i] = column;
        // Numbers sort descending, names ascending
        m_descending[i] = column >= int(core::BasedOn::Processor) && column <= int(core::BasedOn::Disk);
    }
    const QString k = i ? u"processes-"_s : u"app-"_s;
    m_options.setValue(k + u"based_on"_s, m_basedOn[i]);
    m_options.setValue(k + u"descending"_s, m_descending[i]);
    Q_EMIT sortingChanged();
    // Sorting on demand applies at once, even with the mouse over the list
    m_machine->release();
    fillList();
}

void Jobs::toggle(const QString &key)
{
    const auto c = key.split(u':');
    if (c.size() != 3 || c[0] != u"p"_s)
        return;
    m_machine->toggle(c[1].toInt(), c[2].toULongLong());
    fillList();
}

void Jobs::terminate(const QString &key, const QString &label)
{
    const auto c = key.split(u':');
    // The "System" row has no id and cannot be ended
    if (key.startsWith(u"a:"_s) && key.size() > 2) {
        m_lineEndings.push_back({++m_latestNumber, m_machine->terminate_app(Utf8(key.mid(2))), label, false});
    } else if (c.size() == 3 && c[0] == u"p"_s) {
        m_lineEndings.push_back({++m_latestNumber, m_machine->terminate_process(c[1].toInt(), c[2].toULongLong()), label, false});
    } else {
        return;
    }
    qCDebug(record).noquote() << "terminate" << label;
    m_watcher.start();
}

void Jobs::watchEnds()
{
    for (size_t i = 0; i < m_lineEndings.size();) {
        auto &k = m_lineEndings[i];
        const auto status = k.u->step();
        if (status == core::TerminationStatus::Done || status == core::TerminationStatus::Unavailable) {
            const QString label = k.label;
            const int number = k.number;
            const bool done = status == core::TerminationStatus::Done;
            m_lineEndings.erase(m_lineEndings.begin() + qsizetype(i));
            qCDebug(record).noquote() << (done ? "terminated" : "unavailable") << label;
            if (done)
                Q_EMIT terminated(number, label);
            else
                Q_EMIT unavailable(label);
            QTimer::singleShot(100, this, &Jobs::measure);
            continue;
        }
        if (status == core::TerminationStatus::NotResponding && !k.reported) {
            k.reported = true;
            qCDebug(record).noquote() << "notResponding" << k.label;
            Q_EMIT notResponding(k.number, k.label);
        }
        ++i;
    }
    if (m_lineEndings.empty())
        m_watcher.stop();
}

void Jobs::wait_for(int number)
{
    for (auto &k : m_lineEndings)
        if (k.number == number) {
            k.u->wait_for();
            k.reported = false;
        }
}
void Jobs::by_force(int number)
{
    for (auto &k : m_lineEndings)
        if (k.number == number) {
            k.u->by_force();
            qCDebug(record).noquote() << "by_force" << k.label;
        }
}

QVariantMap Jobs::history() const
{
    const auto v = [](const QList<double> &l) { return QVariant::fromValue(l); };
    return {{u"cpu"_s, v(m_hCpu)}, {u"memory"_s, v(m_hMemory)}, {u"disk"_s, v(m_hDisk)}, {u"receiving"_s, v(m_hReceiving)},
        {u"sending"_s, v(m_hSending)}, {u"gpu"_s, v(m_hGpu)}};
}

QString Jobs::percent(double ratio) const
{
    const double p = ratio * 100;
    // One decimal under ten percent, none for zero
    return QLocale().toString(p, 'f', p < 0.05 || p >= 9.95 ? 0 : 1) + u" %"_s;
}
QString Jobs::extent(double bytes) const
{
    const qint64 b = qint64(std::max(0.0, bytes));
    // Qt would write "0 bytes", which disturbs a number table
    if (b < 1024)
        return u"0 kB"_s;
    return QLocale().formattedDataSize(b, b < (1 << 30) ? 0 : 1, QLocale::DataSizeTraditionalFormat);
}
QString Jobs::speed(double bytes) const
{
    if (bytes < 1024)
        return u"0 kB/s"_s;
    const qint64 b = qint64(bytes);
    return QLocale().formattedDataSize(b, b < (1 << 20) ? 0 : 1, QLocale::DataSizeTraditionalFormat) + u"/s"_s;
}
void Jobs::logDisplay(const QString &co) const { qCDebug(record).noquote() << co; }
