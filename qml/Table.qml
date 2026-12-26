// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import TasksApp.Core

FocusScope {
    id: table
    required property var window
    property bool keepShown: false
    property bool byKeyboard: false
    signal eraseAfter()
    signal menu(Item element, real x, real y)
    signal cancelSearch()

    readonly property bool processes: Jobs.page === 2
    readonly property var model: processes ? Jobs.processes : Jobs.app
    function takeFocus() { keyHandler.forceActiveFocus() }
    function revealChosen() { if (Jobs.chosenRow >= 0) list.positionViewAtIndex(Jobs.chosenRow, ListView.Contain) }

    Binding { target: Jobs; property: "hold"; value: table.visible && (above.hovered || table.keepShown) }

    QtObject {
        id: layoutPlan
        readonly property int margin: Tokens.space5
        readonly property int between: Tokens.space3
        readonly property int breadth: table.width - margin
        // Apps: name takes the rest; processes: the command does, hidden if too narrow
        readonly property int pidWidth: table.processes ? 64 : 0
        readonly property int userWidth: table.processes ? 80 : 0
        readonly property int cpuWidth: 80
        readonly property int memoryWidth: 88
        readonly property int diskWidth: table.processes ? 0 : 96
        readonly property int numbersShown: table.processes ? pidWidth + userWidth + cpuWidth + memoryWidth + 3 * between : cpuWidth + memoryWidth + diskWidth + 2 * between
        readonly property int vacant: breadth - Tokens.space4 - numbersShown - between
        // The tree needs more width for names
        readonly property bool isWide: table.processes && vacant >= 320
        readonly property int commandWidth: isWide && vacant - titleWidth - between >= 120 ? vacant - titleWidth - between : 0
        readonly property int titleWidth: !isWide ? vacant : Jobs.tree && !Jobs.searched_text ? (vacant >= 420 ? Math.round(vacant * 0.66) : vacant) : Math.max(200, Math.round(vacant * 0.45))
        readonly property int titleX: Tokens.space4
        readonly property int pidX: titleX + titleWidth + between
        readonly property int userX: pidX + pidWidth + between
        readonly property int cpuX: table.processes ? userX + userWidth + between : titleX + titleWidth + between
        readonly property int memoryX: cpuX + cpuWidth + between
        readonly property int diskX: memoryX + memoryWidth + between
        readonly property int commandX: memoryX + memoryWidth + between
    }

    component Header: PushButton {
        id: header
        property int based_on
        property bool toRight: false
        readonly property bool isValid: Jobs.based_on === based_on
        height: 28; corner: Tokens.radiusXs
        Accessible.role: Accessible.ColumnHeader
        Accessible.name: isValid ? (Jobs.descending ? qsTr("%1, sorted from the largest").arg(hintLabel) : qsTr("%1, sorted from the smallest").arg(hintLabel)) : hintLabel
        onTapped: { Jobs.sort(based_on); table.takeFocus() }
        TextLabel { id: headerLabel; x: header.toRight ? parent.width - width - Tokens.space1 : Tokens.space1; anchors.verticalCenter: parent.verticalCenter; styleName: "male"; color: header.isValid ? Tokens.text : Tokens.text2; text: header.hintLabel }
        Character { visible: header.isValid; x: header.toRight ? headerLabel.x - width - 2 : headerLabel.x + headerLabel.width + 4; anchors.verticalCenter: parent.verticalCenter; name: Jobs.descending ? "down" : "up"; extent: 12; stroke: 2.4; tint: Tokens.text2 }
    }

    Item {
        id: series
        visible: !table.processes
        width: parent.width; height: visible ? Math.max(48, sentence.height + 2 * Tokens.space3) : 0
        readonly property var r: Jobs.series
        readonly property bool problem: Jobs.measured && !!r.problem
        readonly property string text: {
            if (!Jobs.measured) return qsTr("Measuring…")
            const v = r.system ? "" : r.culprit
            switch (r.problem) {
            case "processor": return v ? qsTr("“%1” is keeping the processor busy. Closing it will help.").arg(v) : r.system ? qsTr("The processor is fully busy, mostly because of the system itself.") : qsTr("The processor is fully busy.")
            case "core": return qsTr("“%1” is working very hard. If it seems stuck, close it.").arg(v)
            case "memory": return v ? qsTr("Memory is almost full. “%1” takes the most.").arg(v) : qsTr("Memory is almost full. Close what you do not need.")
            case "disk": return v ? qsTr("“%1” is reading or writing a lot and the disk cannot keep up.").arg(v) : qsTr("The disk is very busy. Wait a moment.")
            }
            return qsTr("Nothing is slowing the computer down right now.")
        }
        Accessible.role: Accessible.StaticText
        Accessible.name: text
        Character { id: marker; x: Tokens.space4; anchors.verticalCenter: parent.verticalCenter; name: series.problem ? "warnings" : "info"; tint: series.problem ? Tokens.warning : Tokens.text2 }
        TextLabel { id: sentence; x: marker.x + marker.width + Tokens.space3; width: (shouldReveal.visible ? shouldReveal.x : parent.width) - x - Tokens.space3; anchors.verticalCenter: parent.verticalCenter; text: series.text; wrapMode: Text.Wrap; color: series.problem ? Tokens.text : Tokens.text2 }
        PushButton {
            id: shouldReveal
            visible: series.problem && !!series.r.culprit && !series.r.system
            anchors { right: parent.right; rightMargin: Tokens.space3; verticalCenter: parent.verticalCenter }
            width: showLabel.width + 2 * Tokens.space3; height: Tokens.sizeControl
            backdrop: Tokens.is_active
            hintLabel: qsTr("Show it")
            onTapped: {
                for (let i = 0; i < Jobs.app.count; i++)
                    if (Jobs.app.line(i).label === series.r.culprit) { Jobs.chosenOne = Jobs.app.key(i); break }
                table.takeFocus(); table.revealChosen()
            }
            TextLabel { id: showLabel; anchors.centerIn: parent; text: shouldReveal.hintLabel }
        }
    }

    Rectangle {
        id: head
        color: Tokens.bar
        anchors.top: series.bottom
        width: parent.width; height: 36
        Header { x: layoutPlan.titleX + (table.processes ? 0 : Tokens.iconRow + Tokens.space3) - Tokens.space1; anchors.verticalCenter: parent.verticalCenter; width: 140; based_on: 0; hintLabel: qsTr("Name") }
        Header { visible: table.processes; x: layoutPlan.pidX; anchors.verticalCenter: parent.verticalCenter; width: layoutPlan.pidWidth; toRight: true; based_on: 4; hintLabel: qsTr("PID") }
        Header { visible: table.processes; x: layoutPlan.userX; anchors.verticalCenter: parent.verticalCenter; width: layoutPlan.userWidth; based_on: 5; hintLabel: qsTr("User") }
        Header { x: layoutPlan.cpuX; anchors.verticalCenter: parent.verticalCenter; width: layoutPlan.cpuWidth; toRight: true; based_on: 1; hintLabel: qsTr("Processor") }
        Header { x: layoutPlan.memoryX; anchors.verticalCenter: parent.verticalCenter; width: layoutPlan.memoryWidth; toRight: true; based_on: 2; hintLabel: qsTr("Memory") }
        Header { visible: !table.processes; x: layoutPlan.diskX; anchors.verticalCenter: parent.verticalCenter; width: layoutPlan.diskWidth; toRight: true; based_on: 3; hintLabel: qsTr("Disk") }
        Header { visible: layoutPlan.commandWidth > 0; x: layoutPlan.commandX - Tokens.space1; anchors.verticalCenter: parent.verticalCenter; width: 100; based_on: 6; hintLabel: qsTr("Command") }
    }

    Item {
        id: keyHandler
        focus: true
        anchors { left: parent.left; right: parent.right; top: head.bottom; bottom: parent.bottom }
        clip: true
        activeFocusOnTab: true
        Accessible.role: Accessible.List
        Accessible.name: table.processes ? qsTr("Processes") : qsTr("Applications")
        HoverHandler { id: above }
        ListView {
            id: list
            anchors.fill: parent
            bottomMargin: Tokens.space2
            model: table.model
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 400
            delegate: Line {
                width: list.width; layoutPlan: layoutWrapper.r; processes: table.processes
                chosenCount: Jobs.chosenOne === key
                cursor: table.byKeyboard && keyHandler.activeFocus && chosenCount
                onTapped: (rightClick, x, y) => {
                    table.byKeyboard = false
                    Jobs.selection(key); table.takeFocus()
                    if (rightClick) table.menu(this, x, y)
                }
                onToggleButton: Jobs.toggle(key)
            }
        }
        QtObject { id: layoutWrapper; readonly property var r: layoutPlan }
        // A refresh must not move what the user is reading
        Connections {
            target: Jobs
            property real place: 0
            function onBeforeRefresh() { place = list.contentY - list.originY }
            function onAfterRefresh() {
                list.forceLayout()
                const least = -list.topMargin, most = Math.max(least, list.contentHeight + list.bottomMargin - list.height)
                list.contentY = list.originY + Math.max(least, Math.min(most, place))
            }
            function onPageChanged() { Qt.callLater(list.positionViewAtBeginning) }
            function onSearchChanged() { Qt.callLater(list.positionViewAtBeginning) }
            function onSortingChanged() { Qt.callLater(list.positionViewAtBeginning) }
        }
        Rectangle {
            readonly property real everything: list.contentHeight + list.topMargin + list.bottomMargin
            visible: everything > list.height + 1
            anchors { right: parent.right; rightMargin: 3 }
            width: 3; radius: 1.5; color: Tokens.fieldMargin
            height: Math.max(32, keyHandler.height * list.height / everything)
            y: (keyHandler.height - height) * Math.max(0, Math.min(1, (list.contentY - list.originY + list.topMargin) / (everything - list.height)))
        }
        Column {
            visible: table.model.count === 0 && Jobs.searched_text !== ""
            x: Tokens.space4; y: Tokens.space4; spacing: Tokens.space3
            TextLabel { text: qsTr("Nothing matches “%1”.").arg(Jobs.searched_text) }
            PushButton {
                width: cancelLabel.width + 2 * Tokens.space4; height: Tokens.sizeControl
                backdrop: Tokens.is_active
                hintLabel: qsTr("Clear search")
                onTapped: table.cancelSearch()
                TextLabel { id: cancelLabel; anchors.centerIn: parent; text: qsTr("Clear search") }
            }
        }
        Keys.onPressed: u => {
            const side = Math.max(1, Math.floor(list.height / Tokens.sizeFileRow) - 1)
            const go = o => { table.byKeyboard = true; Jobs.offset(o); table.revealChosen() }
            const d = Jobs.chosen
            u.accepted = true
            switch (u.key) {
            case Qt.Key_Down: go(1); break
            case Qt.Key_Up: go(-1); break
            case Qt.Key_PageDown: go(side); break
            case Qt.Key_PageUp: go(-side); break
            case Qt.Key_Home: go(-table.model.count); break
            case Qt.Key_End: go(table.model.count); break
            case Qt.Key_Left: if (table.processes && d.kids && !d.collapsed) Jobs.toggle(Jobs.chosenOne); break
            case Qt.Key_Right: if (table.processes && d.kids && d.collapsed) Jobs.toggle(Jobs.chosenOne); break
            case Qt.Key_Delete: if (!u.isAutoRepeat) table.eraseAfter(); break
            case Qt.Key_Escape: if (Jobs.searched_text) table.cancelSearch(); else Jobs.chosenOne = ""; break
            case Qt.Key_Menu: case Qt.Key_F10:
                if (u.key === Qt.Key_F10 && !(u.modifiers & Qt.ShiftModifier)) { u.accepted = false; break }
                const p = Jobs.chosenRow >= 0 ? list.itemAtIndex(Jobs.chosenRow) : null
                if (p) table.menu(p, layoutPlan.titleX + 40, p.height - 4)
                break
            default: u.accepted = false
            }
        }
    }
}
