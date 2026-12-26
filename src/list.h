// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <QAbstractListModel>
#include <QSet>
#include <QVariantMap>

// List updated in place by row key, so it does not jump or lose position
class List : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY countEdited)
public:
    struct Entry { QString key; QVariantMap data; };
    using QAbstractListModel::QAbstractListModel;
    int rowCount(const QModelIndex &r = {}) const override { return r.isValid() ? 0 : int(m_entries.size()); }
    QVariant data(const QModelIndex &i, int role) const override
    {
        if (i.row() < 0 || i.row() >= m_entries.size())
            return {};
        return role == Qt::UserRole ? QVariant(m_entries[i.row()].key) : role == Qt::UserRole + 1 ? QVariant(m_entries[i.row()].data) : QVariant();
    }
    QHash<int, QByteArray> roleNames() const override { return {{Qt::UserRole, "key"}, {Qt::UserRole + 1, "d"}}; }
    int count() const { return int(m_entries.size()); }
    int find(const QString &key) const
    {
        for (int i = 0; i < m_entries.size(); ++i)
            if (m_entries[i].key == key)
                return i;
        return -1;
    }
    const QList<Entry> &entries() const { return m_entries; }
    Q_INVOKABLE QString key(int i) const { return i >= 0 && i < m_entries.size() ? m_entries[i].key : QString(); }
    Q_INVOKABLE QVariantMap line(int i) const { return i >= 0 && i < m_entries.size() ? m_entries[i].data : QVariantMap(); }

    void apply(const QList<Entry> &newer)
    {
        const int pred = count();
        QSet<QString> upcomingOnes;
        for (const auto &p : newer)
            upcomingOnes.insert(p.key);
        for (int i = count() - 1; i >= 0; --i)
            if (!upcomingOnes.contains(m_entries[i].key)) {
                beginRemoveRows({}, i, i);
                m_entries.removeAt(i);
                endRemoveRows();
            }
        for (int i = 0; i < newer.size(); ++i) {
            int j = i;
            while (j < m_entries.size() && m_entries[j].key != newer[i].key)
                ++j;
            if (j >= m_entries.size()) {
                beginInsertRows({}, i, i);
                m_entries.insert(i, newer[i]);
                endInsertRows();
                continue;
            }
            if (j != i) {
                beginMoveRows({}, j, j, {}, i);
                m_entries.move(j, i);
                endMoveRows();
            }
            if (m_entries[i].data != newer[i].data) {
                m_entries[i].data = newer[i].data;
                Q_EMIT dataChanged(index(i), index(i), {Qt::UserRole + 1});
            }
        }
        if (pred != count())
            Q_EMIT countEdited();
    }
Q_SIGNALS:
    void countEdited();
private:
    QList<Entry> m_entries;
};
