// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import TasksApp.Core

Item {
    id: line
    required property string key
    required property var d
    property var layoutPlan
    property bool processes: false
    property bool chosenCount: false
    property bool cursor: false
    signal tapped(bool rightClick, real x, real y)
    signal toggleButton()
    readonly property string label: processes ? d.label : d.system ? qsTr("System and background") : d.label
    readonly property int indent: processes && Jobs.tree && !Jobs.searched_text ? Math.min(d.level, 8) * 12 + 16 : 0
    height: Tokens.sizeFileRow
    Accessible.role: Accessible.ListItem
    Accessible.name: label
    Accessible.description: qsTr("Processor %1, memory %2").arg(d.cpu).arg(d.memory)
    Accessible.selected: chosenCount
    Accessible.onPressAction: tapped(false, 0, 0)

    Rectangle {
        anchors.fill: parent
        color: line.chosenCount ? Tokens.chosenCount : mouse.containsMouse ? Tokens.hover : "transparent"
        border { width: line.cursor ? 1 : 0; color: Tokens.fieldMargin }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent; hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onPressed: u => line.tapped(u.button === Qt.RightButton, u.x, u.y)
        onDoubleClicked: if (line.processes && line.d.kids) line.toggleButton()
    }
    component Number: TextLabel {
        anchors.verticalCenter: parent.verticalCenter
        horizontalAlignment: Text.AlignRight; rightPadding: Tokens.space1; elide: Text.ElideRight
        font.features: ({ "tnum": 1 })
    }
    Icon {
        visible: !line.processes && !line.d.system
        x: line.layoutPlan.titleX; anchors.verticalCenter: parent.verticalCenter
        sourceRef: line.d.icon; extent: Tokens.iconRow
    }
    Character { visible: !line.processes && line.d.system === true; x: line.layoutPlan.titleX + 3; anchors.verticalCenter: parent.verticalCenter; name: "settings"; tint: Tokens.text2 }
    Character {
        visible: line.indent > 0 && line.d.kids === true
        x: line.layoutPlan.titleX + line.indent - 16; anchors.verticalCenter: parent.verticalCenter
        name: line.d.collapsed ? "toRight" : "down"; extent: 12; stroke: 2.4; tint: Tokens.text2
        MouseArea { anchors { fill: parent; margins: -8 } onClicked: line.toggleButton() }
    }
    Item {
        x: line.layoutPlan.titleX + (line.processes ? line.indent : Tokens.iconRow + Tokens.space3)
        width: line.layoutPlan.titleX + line.layoutPlan.titleWidth - x; height: parent.height
        clip: true
        // The name has priority, the note shows only if it fits
        readonly property bool fits: name.implicitWidth + Tokens.space2 + secondary.implicitWidth <= width
        TextLabel { id: name; anchors.verticalCenter: parent.verticalCenter; text: line.label; width: Math.min(implicitWidth, parent.width); elide: Text.ElideRight }
        TextLabel {
            id: secondary
            x: name.width + Tokens.space2; anchors.verticalCenter: parent.verticalCenter; styleName: "male"; visible: parent.fits
            text: line.processes ? (line.d.system ? qsTr("system") : "") : line.d.ja ? qsTr("this window") : !line.d.system && line.d.process_count > 1 ? qsTr("%n process(es)", "", line.d.process_count) : ""
        }
    }
    Number { visible: line.processes; x: line.layoutPlan.pidX; width: line.layoutPlan.pidWidth; styleName: "male"; text: line.processes ? line.d.pid : "" }
    TextLabel { visible: line.processes; x: line.layoutPlan.userX + Tokens.space1; width: line.layoutPlan.userWidth - Tokens.space1; anchors.verticalCenter: parent.verticalCenter; styleName: "male"; elide: Text.ElideRight; text: line.processes ? line.d.user_time : "" }
    Number { x: line.layoutPlan.cpuX; width: line.layoutPlan.cpuWidth; text: line.d.cpu }
    Number { x: line.layoutPlan.memoryX; width: line.layoutPlan.memoryWidth; text: line.d.memory }
    Number { visible: !line.processes; x: line.layoutPlan.diskX; width: line.layoutPlan.diskWidth; text: line.processes ? "" : line.d.disk }
    TextLabel { visible: line.layoutPlan.commandWidth > 0; x: line.layoutPlan.commandX; width: line.layoutPlan.commandWidth; anchors.verticalCenter: parent.verticalCenter; styleName: "male"; elide: Text.ElideRight; text: line.processes ? line.d.command : "" }
}
