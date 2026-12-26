// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import TasksApp.Core

Rectangle {
    id: page
    color: "transparent"
    activeFocusOnTab: true
    readonly property var v: Jobs.performance
    readonly property var h: Jobs.history
    readonly property bool gpu: v.gpu >= 0
    Keys.onPressed: u => {
        const o = u.key === Qt.Key_Down ? 48 : u.key === Qt.Key_Up ? -48 : u.key === Qt.Key_PageDown ? height - 48 : u.key === Qt.Key_PageUp ? 48 - height : 0
        if (o) { scrolling.contentY = Math.max(0, Math.min(scrolling.contentHeight - scrolling.height, scrolling.contentY + o)); u.accepted = true }
    }
    function most(a, b) { return Math.max(100 * 1024, ...(a || []), ...(b || [])) }

    component Partition: Column {
        id: partition
        property string headline
        property string value
        property string description
        property string peak
        property alias graph: drawing
        default property alias below: more.data
        Accessible.role: Accessible.Grouping
        Accessible.name: headline + " " + value + ". " + description
        Bar {
            width: parent.width; text: partition.headline
            TextLabel { anchors { right: parent.right; rightMargin: Tokens.space4; verticalCenter: parent.verticalCenter } styleName: "headline"; font.weight: Tokens.weightText; color: Tokens.accent; text: partition.value; font.features: ({ "tnum": 1 }) }
        }
        Graph {
            id: drawing
            width: parent.width; height: 110
            TextLabel { visible: partition.peak !== ""; x: Tokens.space4; y: Tokens.space1; styleName: "male"; text: partition.peak }
        }
        TextLabel { x: Tokens.space4; width: parent.width - 2 * x; topPadding: 6; bottomPadding: Tokens.space2; styleName: "male"; text: partition.description; wrapMode: Text.Wrap; font.features: ({ "tnum": 1 }) }
        Column { id: more; x: Tokens.space4; width: parent.width - 2 * x; bottomPadding: children.length > 0 ? Tokens.space3 : 0 }
    }

    Flickable {
        id: scrolling
        anchors.fill: parent
        contentHeight: everything.height
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        Column {
            id: everything
            width: parent.width
            Partition {
                width: parent.width; graph.height: 150
                headline: qsTr("Processor")
                value: Jobs.percent(page.v.cpu || 0)
                description: [page.v.model, page.v.mhz ? qsTr("%1 GHz").arg((page.v.mhz / 1000).toLocaleString(Qt.locale(), "f", 1)) : "", qsTr("%n core(s)", "", (page.v.kernels || []).length)].filter(t => t).join(" · ")
                graph.values: page.h.cpu
                Row {
                    id: kernels
                    width: parent.width; height: 24; spacing: 2
                    readonly property int count: (page.v.kernels || []).length
                    Repeater {
                        model: kernels.count
                        delegate: Rectangle {
                            required property int index
                            width: (kernels.width - (kernels.count - 1) * kernels.spacing) / kernels.count; height: kernels.height
                            radius: 2; color: Tokens.is_active
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; radius: parent.radius; color: Tokens.accent; height: Math.round(parent.height * (page.v.kernels[parent.index] || 0)) }
                        }
                    }
                }
            }
            Grid {
                id: grid
                readonly property real column: (width - (columns - 1) * columnSpacing) / columns
                width: parent.width
                columns: width >= 720 && !page.gpu ? 3 : width >= 560 ? 2 : 1
                columnSpacing: 2
                Partition {
                    width: grid.column
                    headline: qsTr("Memory")
                    value: Jobs.percent(page.v.totalMemory ? page.v.takenMemory / page.v.totalMemory : 0)
                    description: qsTr("%1 of %2 used").arg(Jobs.extent(page.v.takenMemory || 0)).arg(Jobs.extent(page.v.totalMemory || 0))
                        + (page.v.totalSwap > 0 ? " · " + qsTr("swapped to disk %1 of %2").arg(Jobs.extent(page.v.takenSwap)).arg(Jobs.extent(page.v.totalSwap)) : "")
                    graph.values: page.h.memory
                }
                Partition {
                    width: grid.column
                    headline: qsTr("Disk")
                    value: Jobs.speed((page.v.reading || 0) + (page.v.write || 0))
                    description: qsTr("Reading %1 · writing %2 · busy %3 of the time").arg(Jobs.speed(page.v.reading || 0)).arg(Jobs.speed(page.v.write || 0)).arg(Jobs.percent(page.v.diskUtilization || 0))
                    graph.ceiling: page.most(page.h.disk)
                    graph.values: page.h.disk
                    peak: qsTr("Graph top: %1").arg(Jobs.speed(page.most(page.h.disk)))
                }
                Partition {
                    width: grid.column
                    headline: qsTr("Network")
                    value: Jobs.speed(page.v.receiving || 0)
                    description: page.v.network ? qsTr("Downloading %1 (solid line) · uploading %2 (dashed)").arg(Jobs.speed(page.v.receiving)).arg(Jobs.speed(page.v.sending)) : qsTr("No network device found.")
                    graph.ceiling: page.most(page.h.receiving, page.h.sending)
                    graph.values: page.h.receiving
                    graph.secondField: page.h.sending
                    peak: qsTr("Graph top: %1").arg(Jobs.speed(page.most(page.h.receiving, page.h.sending)))
                }
                Partition {
                    width: grid.column
                    visible: page.gpu
                    headline: qsTr("Graphics")
                    value: Jobs.percent(Math.max(0, page.v.gpu || 0))
                    description: page.v.totalGpuMemory > 0 ? qsTr("Graphics memory %1 of %2").arg(Jobs.extent(page.v.gpuMemory)).arg(Jobs.extent(page.v.totalGpuMemory)) : ""
                    graph.values: page.h.gpu
                }
            }
        }
    }
    Rectangle {
        visible: scrolling.contentHeight > scrolling.height + 1
        anchors { right: parent.right; rightMargin: 3 }
        width: 3; radius: 1.5; color: Tokens.fieldMargin
        height: Math.max(32, page.height * scrolling.height / scrolling.contentHeight)
        y: (page.height - height) * scrolling.contentY / Math.max(1, scrolling.contentHeight - scrolling.height)
    }
}
