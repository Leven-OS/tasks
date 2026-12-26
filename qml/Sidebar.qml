// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import TasksApp.Core

Item {
    id: sidebar
    property bool narrow: false
    readonly property var titles: [qsTr("Applications"), qsTr("Performance"), qsTr("Processes")]
    readonly property var chars: ["grid", "graph", "list"]
    signal go(int page)
    width: narrow ? Tokens.sizeControl + 16 : Tokens.sizeSidebarWidth
    Column {
        y: Tokens.space1; width: parent.width
        Repeater {
            model: 3
            delegate: SidebarEntry {
                required property int index
                chosen: Jobs.page === index
                character: sidebar.chars[index]; text: sidebar.titles[index]; glyphOnly: sidebar.narrow
                onTapped: sidebar.go(index)
            }
        }
    }
}
