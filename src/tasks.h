// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include "list.h"
#include "leven-tasks-core/src/lib.rs.h"
#include <QObject>
#include <QPointer>
#include <QSettings>
#include <QThreadPool>
#include <QTimer>
#include <QWindow>
#include <memory>
#include <vector>

class Jobs : public QObject
{
    Q_OBJECT
    Q_PROPERTY(List *app READ app CONSTANT)
    Q_PROPERTY(List *processes READ processes CONSTANT)
    Q_PROPERTY(int page READ page WRITE setPage NOTIFY pageChanged)
    Q_PROPERTY(QString searched_text READ searched_text WRITE search NOTIFY searchChanged)
    Q_PROPERTY(QString filterApp READ filterApp NOTIFY filterAppChanged)
    Q_PROPERTY(QString filterAppLabel READ filterAppLabel NOTIFY filterAppChanged)
    Q_PROPERTY(bool tree READ tree WRITE setTree NOTIFY sortingChanged)
    Q_PROPERTY(int based_on READ based_on NOTIFY sortingChanged)
    Q_PROPERTY(bool descending READ descending NOTIFY sortingChanged)
    // Rows are not reordered while the mouse is over the list or a menu is open
    Q_PROPERTY(bool hold READ hold WRITE setHold NOTIFY holdChanged)
    Q_PROPERTY(QString chosenOne READ chosenOne WRITE selection NOTIFY selectionChanged)
    Q_PROPERTY(int chosenRow READ chosenRow NOTIFY selectionChanged)
    Q_PROPERTY(QVariantMap chosen READ chosen NOTIFY selectionChanged)
    Q_PROPERTY(bool measured READ measured NOTIFY measuredChanged)
    Q_PROPERTY(QVariantMap performance READ performance NOTIFY measuredChanged)
    Q_PROPERTY(QVariantMap history READ history NOTIFY measuredChanged)
    Q_PROPERTY(QVariantMap series READ series NOTIFY measuredChanged)
    Q_PROPERTY(QString profile READ profile NOTIFY profileChanged)
    Q_PROPERTY(QStringList profiles READ profiles NOTIFY profileChanged)
public:
    explicit Jobs(QObject *parent = nullptr);
    ~Jobs() override;

    List *app() { return &m_app; }
    List *processes() { return &m_processes; }
    int page() const { return m_page; }
    QString searched_text() const { return m_searchedText; }
    QString filterApp() const { return m_filterApp; }
    QString filterAppLabel() const { return m_filterAppLabel; }
    bool tree() const { return m_tree; }
    int based_on() const { return m_basedOn[m_page == 2]; }
    bool descending() const { return m_descending[m_page == 2]; }
    bool hold() const { return m_hold; }
    QString chosenOne() const { return m_chosenOne; }
    int chosenRow() const { return m_chosenRow; }
    QVariantMap chosen() const { return m_chosenData; }
    bool measured() const { return m_measured > 1; }
    QVariantMap performance() const { return m_performance; }
    QVariantMap history() const;
    QVariantMap series() const { return m_series; }
    QString profile() const { return m_profile; }
    QStringList profiles() const { return m_profiles; }
    Q_INVOKABLE void setProfile(const QString &profile);
    void setPage(int s);
    void search(const QString &text);
    void setTree(bool yes);
    void setHold(bool yes);
    Q_INVOKABLE void selection(const QString &key);
    Q_INVOKABLE void showAppProcesses(const QString &appId, const QString &label);
    Q_INVOKABLE void clearAppFilter();

    Q_INVOKABLE void track(QWindow *window);
    Q_INVOKABLE void sort(int column);
    Q_INVOKABLE void offset(int o);
    Q_INVOKABLE void toggle(const QString &key);
    Q_INVOKABLE void terminate(const QString &key, const QString &label);
    Q_INVOKABLE void wait_for(int number);
    Q_INVOKABLE void by_force(int number);
    Q_INVOKABLE QVariant option(const QString &key, const QVariant &defaults) const { return m_options.value(key, defaults); }
    Q_INVOKABLE void save(const QString &key, const QVariant &value) { m_options.setValue(key, value); }
    Q_INVOKABLE QString percent(double ratio) const;
    Q_INVOKABLE QString extent(double bytes) const;
    Q_INVOKABLE QString speed(double bytes) const;
    // Only for the test log (leven.tasks.debug)
    Q_INVOKABLE void logDisplay(const QString &co) const;
Q_SIGNALS:
    void pageChanged();
    void searchChanged();
    void filterAppChanged();
    void sortingChanged();
    void holdChanged();
    void selectionChanged();
    void measuredChanged();
    void profileChanged();
    void beforeRefresh();
    void afterRefresh();
    void notResponding(int number, const QString &label);
    void terminated(int number, const QString &label);
    void unavailable(const QString &label);
private Q_SLOTS:
    void loadProfile();
private:
    struct End { int number; rust::Box<core::Termination> u; QString label; bool reported; };
    void tick();
    void measure();
    void take_over();
    void fillList();
    void restoreSelection();
    void watchEnds();
    QString processKey(const core::Process &p) const;

    List m_app, m_processes;
    QSettings m_options;
    rust::Box<core::Machine> m_machine;
    QThreadPool m_thread;
    QTimer m_clock, m_watcher;
    QPointer<QWindow> m_window;
    std::vector<End> m_lineEndings;
    QVariantMap m_performance, m_series, m_chosenData;
    QList<double> m_hCpu, m_hMemory, m_hDisk, m_hReceiving, m_hSending, m_hGpu;
    QString m_profile;
    QStringList m_profiles;
    QString m_searchedText, m_chosenOne, m_filterApp, m_filterAppLabel;
    int m_page = 0, m_chosenRow = -1, m_measured = 0, m_latestNumber = 0;
    int m_basedOn[2];
    bool m_descending[2];
    bool m_tree = false, m_hold = false, m_measuring = false, m_concealed = false;
};
