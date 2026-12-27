// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import TasksApp.Core

AppWindow {
    id: window
    title: qsTr("Task Manager")
    defaults: Qt.size(1040, 640)
    minimumWidth: 640; minimumHeight: 420
    visible: true
    sidebar: narrow ? 0 : Tokens.sizeSidebarWidth

    readonly property bool narrow: width < 760
    readonly property var v: Jobs.chosen
    readonly property bool chosenCount: Jobs.chosenRow >= 0
    // Only non-system, not this manager and not foreign ones can be ended
    readonly property bool canTerminate: chosenCount && Jobs.page !== 1 && !v.system && !v.ja && v.mine !== false
    readonly property bool canInspect: chosenCount && Jobs.page === 0 && !v.system
    property bool detailOpen: false
    property string messageText
    property string error
    property var stuck: []

    Component.onCompleted: { Jobs.track(window); table.takeFocus() }
    Timer { id: willVanish; interval: 4000; onTriggered: window.messageText = "" }
    onCanInspectChanged: if (!canInspect) detailOpen = false
    onDetailOpenChanged: Jobs.logDisplay(detailOpen ? "details open" : "details closed")

    function takeFocus() { if (Jobs.page === 1) performance.forceActiveFocus(); else table.takeFocus() }
    function go(page) { menu.closeUp(); error = ""; detailOpen = false; Jobs.page = page; searching.text = ""; Qt.callLater(takeFocus) }
    function ask() {
        if (!canTerminate || dialog.visible) return
        const key = Jobs.chosenOne, label = v.label
        dialog.number = -1
        dialog.headline = qsTr("End “%1”?").arg(label)
        dialog.text = qsTr("It will be asked to close. Save your unfinished work in it first.")
        dialog.cancelAction = () => {}
        dialog.buttonList = [
            { text: qsTr("Cancel"), action: () => {} },
            { text: qsTr("End task"), main: true, action: () => Jobs.terminate(key, label) }]
        dialog.reveal()
    }
    function followingStuck() {
        if (dialog.visible || !stuck.length) return
        const z = stuck.shift()
        dialog.number = z.number
        dialog.headline = qsTr("“%1” is not responding").arg(z.label)
        dialog.text = qsTr("You can wait a little longer, or force it to close. Anything you have not saved in it will be lost.")
        dialog.cancelAction = () => Jobs.wait_for(z.number)
        dialog.buttonList = [
            { text: qsTr("Wait"), action: () => Jobs.wait_for(z.number) },
            { text: qsTr("Force quit"), destructive: true, action: () => Jobs.by_force(z.number) }]
        dialog.reveal()
    }
    function rowOffer(element, x, y) {
        const key = Jobs.chosenOne
        const entries = []
        if (Jobs.page === 0 && canInspect) {
            entries.push({ text: detailOpen ? qsTr("Hide details") : qsTr("Show details"), action: () => { detailOpen = !detailOpen } })
            if (v.id)
                entries.push({ text: qsTr("Show processes of this app"), action: () => { detailOpen = false; Jobs.showAppProcesses(v.id, v.label); Qt.callLater(takeFocus) } })
        }
        if (Jobs.page === 2 && v.kids)
            entries.push({ text: v.collapsed ? qsTr("Show child processes") : qsTr("Hide child processes"), action: () => Jobs.toggle(key) })
        entries.push({ text: qsTr("End task…"), hotkey: "Del", is_off: !canTerminate, separated: entries.length > 0, action: () => ask() })
        menu.entries = entries
        menu.reveal(element, x, y, "")
    }
    Connections {
        target: Jobs
        function onNotResponding(number, label) { window.stuck.push({ number: number, label: label }); window.followingStuck() }
        function onTerminated(number, label) {
            window.stuck = window.stuck.filter(z => z.number !== number)
            if (dialog.visible && dialog.number === number) dialog.closeUp()
            window.detailOpen = false
            window.messageText = qsTr("“%1” was closed.").arg(label); willVanish.restart()
        }
        function onUnavailable(label) { window.error = qsTr("“%1” could not be ended. It belongs to the system or to another user.").arg(label) }
    }

    Shortcut { sequences: ["Ctrl+Q", "Ctrl+W"]; onActivated: window.close() }
    Shortcut { sequences: [StandardKey.Find]; enabled: !dialog.visible; onActivated: { if (Jobs.page === 1) window.go(0); searching.takeFocus(); searching.input.selectAll() } }
    Shortcut { sequence: "Ctrl+1"; enabled: !dialog.visible; onActivated: window.go(0) }
    Shortcut { sequence: "Ctrl+2"; enabled: !dialog.visible; onActivated: window.go(1) }
    Shortcut { sequence: "Ctrl+3"; enabled: !dialog.visible; onActivated: window.go(2) }

    Item {
        anchors.fill: parent
        enabled: !dialog.visible

        ToolbarRow {
            id: toolRow
            x: sidebar.width; width: parent.width - x
            TextLabel {
                x: Tokens.space4 - Tokens.space2; anchors.verticalCenter: parent.verticalCenter
                styleName: "headline"; text: sidebar.titles[Jobs.page]
                Accessible.role: Accessible.Heading; Accessible.name: text
            }
            Row {
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                spacing: Tokens.space2
                Field {
                    id: searching
                    visible: Jobs.page !== 1
                    width: window.narrow ? 152 : 216
                    character: "searchField"; hint: qsTr("Search")
                    onTextChanged: Jobs.searched_text = text
                    onConfirmed: { if (!window.chosenCount) Jobs.offset(1); table.takeFocus() }
                    onCancelled: { text = ""; table.takeFocus() }
                    input.Keys.onDownPressed: { Jobs.offset(1); table.takeFocus() }
                }
                Switching {
                    visible: Jobs.page === 2
                    options: [["list", qsTr("List")], ["tree", qsTr("Tree")]]
                    value: Jobs.tree ? "tree" : "list"
                    onChosenCount: v => { Jobs.tree = (v === "tree"); table.takeFocus() }
                }
                PushButton {
                    visible: Jobs.page === 0
                    width: detailLabel.width + 2 * Tokens.space3; height: Tokens.sizeControl
                    enabled: window.canInspect; opacity: enabled ? 1 : 0.4
                    chosen: window.detailOpen; quiet: true
                    backdrop: Tokens.is_active
                    hintLabel: qsTr("Details")
                    onTapped: { window.detailOpen = !window.detailOpen; table.takeFocus() }
                    TextLabel { id: detailLabel; anchors.centerIn: parent; text: qsTr("Details") }
                }
                PushButton {
                    visible: Jobs.page !== 1
                    width: endLabel.width + 2 * Tokens.space4; height: Tokens.sizeControl
                    enabled: window.canTerminate; opacity: enabled ? 1 : 0.4
                    backdrop: Tokens.is_active
                    hintLabel: qsTr("End task")
                    onTapped: window.ask()
                    TextLabel { id: endLabel; anchors.centerIn: parent; text: qsTr("End task") }
                }
            }
        }
        Sidebar {
            id: sidebar
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            narrow: window.narrow
            onGo: page => window.go(page)
        }
        Table {
            id: table
            visible: Jobs.page !== 1
            anchors { left: sidebar.right; right: parent.right; top: toolRow.bottom; bottom: status.top }
            window: window
            detailOpen: window.detailOpen
            keepShown: menu.visible || dialog.visible
            onEraseAfter: window.ask()
            onMenu: (element, x, y) => window.rowOffer(element, x, y)
            onCancelSearch: { searching.text = ""; table.takeFocus() }
            onToggleDetails: if (window.canInspect) window.detailOpen = !window.detailOpen
            onCloseDetails: { window.detailOpen = false; table.takeFocus() }
            onShowAppProcesses: (appId, label) => { window.detailOpen = false; Jobs.showAppProcesses(appId, label); Qt.callLater(window.takeFocus) }
        }
        Performance {
            id: performance
            visible: Jobs.page === 1
            anchors { left: sidebar.right; right: parent.right; top: toolRow.bottom; bottom: status.top }
        }
        Rectangle {
            visible: window.error !== ""
            anchors { left: sidebar.right; right: parent.right; bottom: status.top; margins: Tokens.space2 }
            height: Math.max(44, faultLabel.height + 2 * Tokens.space3)
            radius: Tokens.radiusM; color: Tokens.raised
            Accessible.role: Accessible.AlertMessage
            Accessible.name: window.error
            MouseArea { anchors.fill: parent; hoverEnabled: true }
            Rectangle { x: 4; y: 4; width: 3; height: parent.height - 8; radius: 1.5; color: Tokens.error }
            TextLabel { id: faultLabel; anchors { left: parent.left; right: closeUp.left; leftMargin: Tokens.space4; rightMargin: Tokens.space2; verticalCenter: parent.verticalCenter } text: window.error; wrapMode: Text.Wrap }
            IconButton { id: closeUp; anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter } character: "closeAction"; extent: 16; hintLabel: qsTr("Close"); onTapped: { window.error = ""; window.takeFocus() } }
        }
        StatusLine {
            x: sidebar.width; width: parent.width - x
            id: status
            anchors.bottom: parent.bottom
            text: {
                if (window.messageText) return window.messageText
                if (Jobs.page !== 1 && window.chosenCount) {
                    if (window.v.system) return qsTr("Part of the system. The desktop would stop working without it, so it cannot be ended.")
                    if (window.v.ja) return qsTr("This is Task Manager itself.")
                    if (window.v.mine === false) return qsTr("Belongs to another user, so it cannot be ended.")
                    if (Jobs.page === 2 && window.v.command) return window.v.command
                }
                if (Jobs.page === 0) return qsTr("%n item(s)", "", Jobs.app.count)
                if (Jobs.page === 2) return qsTr("%n process(es)", "", Jobs.processes.count)
                return qsTr("Last minute")
            }
            toRight: !Jobs.measured || window.narrow || (Jobs.page !== 1 && window.chosenCount && (window.v.system || window.v.ja || window.v.mine === false)) ? ""
                : qsTr("Processor %1 · Memory %2 of %3").arg(Jobs.percent(Jobs.performance.cpu)).arg(Jobs.extent(Jobs.performance.takenMemory)).arg(Jobs.extent(Jobs.performance.totalMemory))
        }
        PopupMenu { id: menu; onVisibleChanged: if (!visible) Qt.callLater(window.takeFocus) }
    }
    Dialog {
        id: dialog
        property var cancelAction: () => {}
        property int number: -1
        onClosed: Qt.callLater(() => { window.takeFocus(); window.followingStuck() })
        onCancelled: cancelAction()
        onVisibleChanged: if (visible) Jobs.logDisplay("dialog " + headline)
    }
}
