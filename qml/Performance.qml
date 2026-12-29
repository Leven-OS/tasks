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
    property string selected: "cpu"
    property bool showCores: false

    onGpuChanged: if (!gpu && selected === "gpu") selected = "cpu"
    onShowCoresChanged: Jobs.logDisplay(showCores ? "cores shown" : "cores hidden")

    Keys.onPressed: u => {
        const o = u.key === Qt.Key_Down ? 48 : u.key === Qt.Key_Up ? -48 : u.key === Qt.Key_PageDown ? height - 48 : u.key === Qt.Key_PageUp ? 48 - height : 0
        if (o) { scrolling.contentY = Math.max(0, Math.min(scrolling.contentHeight - scrolling.height, scrolling.contentY + o)); u.accepted = true }
    }
    function most(a, b) { return Math.max(100 * 1024, ...(a || []), ...(b || [])) }

    readonly property real memRatio: v.totalMemory ? v.takenMemory / v.totalMemory : 0
    readonly property bool cpuWarn: (v.cpu || 0) >= 0.85
    readonly property bool memWarn: memRatio >= 0.85 || (v.memoryWaiting || 0) >= 10
    readonly property bool diskWarn: (v.diskUtilization || 0) >= 0.85 || (v.diskWaiting || 0) >= 25

    readonly property var items: {
        const list = [
            {
                key: "cpu", icon: "graph", title: qsTr("Processor"),
                value: Jobs.percent(v.cpu || 0),
                status: cpuWarn ? qsTr("High") : (v.cpu || 0) >= 0.4 ? qsTr("Working") : qsTr("Calm"),
                warn: cpuWarn
            },
            {
                key: "mem", icon: "grid", title: qsTr("Memory"),
                value: Jobs.percent(memRatio),
                status: memWarn ? qsTr("Running low") : qsTr("Enough"),
                warn: memWarn
            },
            {
                key: "disk", icon: "disk", title: qsTr("Disk"),
                value: Jobs.speed((v.reading || 0) + (v.write || 0)),
                status: diskWarn ? qsTr("Busy") : ((v.reading || 0) + (v.write || 0)) > 1024 * 1024 ? qsTr("Working") : qsTr("Calm"),
                warn: diskWarn
            },
            {
                key: "net", icon: "internet", title: qsTr("Network"),
                value: Jobs.speed(v.receiving || 0),
                status: v.network ? qsTr("Connected") : qsTr("Offline"),
                warn: false
            }
        ]
        if (gpu) {
            list.push({
                key: "gpu", icon: "screen", title: qsTr("Graphics"),
                value: Jobs.percent(Math.max(0, v.gpu || 0)),
                status: (v.gpu || 0) >= 0.85 ? qsTr("High") : (v.gpu || 0) >= 0.25 ? qsTr("Working") : qsTr("Calm"),
                warn: (v.gpu || 0) >= 0.85
            })
        }
        return list
    }

    readonly property var current: {
        for (let i = 0; i < items.length; i++)
            if (items[i].key === selected) return items[i]
        return items[0]
    }

    Flickable {
        id: scrolling
        anchors.fill: parent
        contentHeight: everything.height + Tokens.space5
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        Column {
            id: everything
            x: Tokens.space4; y: Tokens.space4
            width: parent.width - 2 * Tokens.space4
            spacing: Tokens.space4

            // Compact uniform-width selector tiles with icons
            Grid {
                id: tileGrid
                width: parent.width
                readonly property int count: page.items.length
                columns: width >= count * 144 + (count - 1) * Tokens.space2 ? count : Math.max(2, Math.floor((width + Tokens.space2) / 160))
                columnSpacing: Tokens.space2; rowSpacing: Tokens.space2
                readonly property real tileWidth: (width - (columns - 1) * columnSpacing) / columns
                Repeater {
                    model: page.items
                    delegate: PushButton {
                        required property var modelData
                        width: tileGrid.tileWidth; height: Math.max(48, tileTextCol.height + 2 * Tokens.space2)
                        chosen: page.selected === modelData.key; quiet: true
                        backdrop: Tokens.card
                        hintLabel: modelData.title + ", " + modelData.value + ", " + modelData.status
                        onTapped: page.selected = modelData.key
                        Character {
                            id: tileGlyph
                            x: Tokens.space3; anchors.verticalCenter: parent.verticalCenter
                            name: modelData.icon; extent: Tokens.iconGlyph
                            tint: modelData.warn ? Tokens.warning : parent.chosen ? Tokens.accent : Tokens.text2
                        }
                        Column {
                            id: tileTextCol
                            anchors { left: tileGlyph.right; leftMargin: Tokens.space2; right: parent.right; rightMargin: Tokens.space2; verticalCenter: parent.verticalCenter }
                            spacing: 1
                            TextLabel { width: parent.width; styleName: "male"; color: Tokens.text2; text: modelData.title; elide: Text.ElideRight }
                            TextLabel {
                                width: parent.width; styleName: "emphasis"
                                color: modelData.warn ? Tokens.warning : Tokens.accent
                                text: modelData.value + " · " + modelData.status
                                elide: Text.ElideRight; font.features: ({ "tnum": 1 })
                            }
                        }
                    }
                }
            }

            // Focused graph card for the selected resource
            Rectangle {
                width: parent.width
                height: graphCol.height
                radius: Tokens.radiusM; color: Tokens.card
                border { width: Tokens.frame; color: Tokens.margin }
                clip: true
                Column {
                    id: graphCol
                    width: parent.width
                    Bar {
                        width: parent.width; text: page.current.title
                        PushButton {
                            id: modeButton
                            visible: page.selected === "cpu" && PowerModes.choices.length > 0
                            anchors { right: barValue.left; rightMargin: Tokens.space3; verticalCenter: parent.verticalCenter }
                            width: modeName.x + modeName.width + modeArrow.width + Tokens.space3; height: Tokens.sizeControl
                            backdrop: Tokens.button
                            hintLabel: qsTr("Power mode") + ": " + modeName.text
                            onTapped: {
                                modeMenu.entries = PowerModes.choices.map(c => ({ text: c.title, icon: c.icon, isChecked: c.id === PowerModes.profile, action: () => PowerModes.choose(c.id) }))
                                modeMenu.reveal(modeButton, modeButton.width - modeMenu.breadth, modeButton.height + Tokens.space1, "")
                            }
                            Character { x: Tokens.space2; anchors.verticalCenter: parent.verticalCenter; name: PowerModes.icon; extent: 20; tint: Tokens.accent }
                            TextLabel { id: modeName; x: Tokens.space2 + 20 + Tokens.space2; anchors.verticalCenter: parent.verticalCenter; text: PowerModes.title }
                            Character { id: modeArrow; anchors { right: parent.right; rightMargin: Tokens.space2; verticalCenter: parent.verticalCenter } name: "down"; extent: 16; tint: Tokens.text2 }
                        }
                        TextLabel {
                            id: barValue
                            anchors { right: parent.right; rightMargin: Tokens.space4; verticalCenter: parent.verticalCenter }
                            styleName: "headline"; font.weight: Tokens.weightText
                            color: page.current.warn ? Tokens.warning : Tokens.accent
                            text: page.current.value; font.features: ({ "tnum": 1 })
                        }
                    }
                    Graph {
                        width: parent.width; height: page.width < 600 ? 112 : 150
                        lineColor: page.current.warn ? Tokens.warning : Tokens.accent
                        ceiling: page.selected === "disk" ? page.most(page.h.disk)
                            : page.selected === "net" ? page.most(page.h.receiving, page.h.sending)
                            : 1
                        values: page.selected === "cpu" ? page.h.cpu
                            : page.selected === "mem" ? page.h.memory
                            : page.selected === "disk" ? page.h.disk
                            : page.selected === "net" ? page.h.receiving
                            : page.h.gpu
                        secondField: page.selected === "net" ? page.h.sending : []
                        TextLabel {
                            visible: page.selected === "disk" || page.selected === "net"
                            x: Tokens.space4; y: Tokens.space1; styleName: "male"
                            text: page.selected === "disk"
                                ? qsTr("Graph top: %1").arg(Jobs.speed(page.most(page.h.disk)))
                                : qsTr("Graph top: %1").arg(Jobs.speed(page.most(page.h.receiving, page.h.sending)))
                        }
                    }
                    Item {
                        width: parent.width
                        height: Math.max(Tokens.sizeControl + Tokens.space2, captionLabel.height + Tokens.space3)
                        TextLabel {
                            id: captionLabel
                            anchors { left: parent.left; leftMargin: Tokens.space4; right: coresToggle.visible ? coresToggle.left : parent.right; rightMargin: Tokens.space3; verticalCenter: parent.verticalCenter }
                            styleName: "male"; color: Tokens.text2; wrapMode: Text.Wrap; font.features: ({ "tnum": 1 })
                            text: {
                                if (page.selected === "net")
                                    return page.v.network ? qsTr("Solid line: downloading · dashed: uploading") : qsTr("No network device found.")
                                return qsTr("Last minute")
                            }
                        }
                        PushButton {
                            id: coresToggle
                            visible: page.selected === "cpu" && (page.v.kernels || []).length > 0
                            anchors { right: parent.right; rightMargin: Tokens.space3; verticalCenter: parent.verticalCenter }
                            width: coresToggleLabel.width + 2 * Tokens.space3; height: Tokens.sizeControl
                            hintLabel: page.showCores ? qsTr("Hide individual cores") : qsTr("Show individual cores")
                            onTapped: page.showCores = !page.showCores
                            TextLabel { id: coresToggleLabel; anchors.centerIn: parent; styleName: "male"; color: Tokens.text2; text: coresToggle.hintLabel }
                        }
                    }
                    Item {
                        visible: page.selected === "cpu" && page.showCores && (page.v.kernels || []).length > 0
                        width: parent.width; height: visible ? coresGrid.height + Tokens.space4 : 0
                        Grid {
                            id: coresGrid
                            x: Tokens.space4; width: parent.width - 2 * Tokens.space4
                            readonly property int count: (page.v.kernels || []).length
                            columns: Math.max(4, Math.min(count, Math.floor((width + Tokens.space2) / 56)))
                            columnSpacing: Tokens.space2; rowSpacing: Tokens.space2
                            readonly property real cellWidth: (width - (columns - 1) * columnSpacing) / columns
                            Repeater {
                                model: coresGrid.count
                                delegate: Column {
                                    required property int index
                                    readonly property real load: page.v.kernels[index] || 0
                                    width: coresGrid.cellWidth; spacing: Tokens.space1
                                    Rectangle {
                                        width: parent.width; height: 40; radius: 4; color: Tokens.is_active
                                        Rectangle {
                                            anchors.bottom: parent.bottom; width: parent.width; radius: parent.radius
                                            color: parent.parent.load >= 0.85 ? Tokens.warning : Tokens.accent
                                            height: Math.round(parent.height * parent.parent.load)
                                        }
                                    }
                                    TextLabel {
                                        width: parent.width; horizontalAlignment: Text.AlignHCenter
                                        styleName: "male"; color: Tokens.text2
                                        text: Jobs.percent(parent.load); font.features: ({ "tnum": 1 })
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Plain-language details for the selected resource
            Group {
                first: true
                DetailRow {
                    visible: page.selected === "cpu" && !!page.v.model
                    label: qsTr("Model"); value: page.v.model || ""
                }
                DetailRow {
                    visible: page.selected === "cpu" && page.v.mhz > 0
                    label: qsTr("Current speed"); value: qsTr("%1 GHz").arg((page.v.mhz / 1000).toLocaleString(Qt.locale(), "f", 1))
                }
                DetailRow {
                    visible: page.selected === "cpu"
                    label: qsTr("Cores"); value: qsTr("%n core(s)", "", (page.v.kernels || []).length)
                }
                DetailRow {
                    visible: page.selected === "cpu"
                    label: qsTr("Status"); value: page.cpuWarn ? qsTr("The processor is heavily loaded.") : qsTr("The processor is keeping up smoothly.")
                }

                DetailRow {
                    visible: page.selected === "mem"
                    label: qsTr("Used"); value: qsTr("%1 of %2").arg(Jobs.extent(page.v.takenMemory || 0)).arg(Jobs.extent(page.v.totalMemory || 0))
                }
                DetailRow {
                    visible: page.selected === "mem"
                    label: qsTr("Available"); value: Jobs.extent(Math.max(0, (page.v.totalMemory || 0) - (page.v.takenMemory || 0)))
                }
                DetailRow {
                    visible: page.selected === "mem" && (page.v.totalSwap || 0) > 0
                    label: qsTr("Swapped to disk"); value: qsTr("%1 of %2").arg(Jobs.extent(page.v.takenSwap || 0)).arg(Jobs.extent(page.v.totalSwap || 0))
                }
                DetailRow {
                    visible: page.selected === "mem" && (page.v.compressedData || 0) > 1024 * 1024
                    label: qsTr("Compressed in memory"); value: qsTr("%1 takes only %2").arg(Jobs.extent(page.v.compressedData || 0)).arg(Jobs.extent(page.v.compressedSize || 0))
                }
                SwitcherRow {
                    visible: page.selected === "mem" && CompressedMemory.available
                    width: parent.width; enabled: !CompressedMemory.busy
                    label: qsTr("Compressed memory"); description: qsTr("Fits more open apps into memory. Changing it needs the administrator's password.")
                    is_on: CompressedMemory.isOn; onChange: yes => CompressedMemory.set(yes)
                }
                Notice {
                    text: page.selected !== "mem" || CompressedMemory.error === "" ? "" : CompressedMemory.error === "memory" ? qsTr("Too much is open to turn it off. Close some apps and try again.") : qsTr("The change didn't work. Try it again.")
                    onClosed: CompressedMemory.closeError()
                }
                DetailRow {
                    visible: page.selected === "mem"
                    label: qsTr("Memory pressure"); value: page.memWarn ? qsTr("Elevated — close apps you do not need.") : qsTr("Low — the computer has enough memory.")
                }

                DetailRow {
                    visible: page.selected === "disk" && !!page.v.disk
                    label: qsTr("Device"); value: page.v.disk || ""
                }
                DetailRow {
                    visible: page.selected === "disk"
                    label: qsTr("Reading"); value: Jobs.speed(page.v.reading || 0)
                }
                DetailRow {
                    visible: page.selected === "disk"
                    label: qsTr("Writing"); value: Jobs.speed(page.v.write || 0)
                }
                DetailRow {
                    visible: page.selected === "disk"
                    label: qsTr("Busy time"); value: Jobs.percent(page.v.diskUtilization || 0)
                }

                DetailRow {
                    visible: page.selected === "net"
                    label: qsTr("Interface"); value: page.v.network || qsTr("No network device found.")
                }
                DetailRow {
                    visible: page.selected === "net" && !!page.v.network
                    label: qsTr("Downloading"); value: Jobs.speed(page.v.receiving || 0)
                }
                DetailRow {
                    visible: page.selected === "net" && !!page.v.network
                    label: qsTr("Uploading"); value: Jobs.speed(page.v.sending || 0)
                }

                DetailRow {
                    visible: page.selected === "gpu"
                    label: qsTr("Graphics usage"); value: Jobs.percent(Math.max(0, page.v.gpu || 0))
                }
                DetailRow {
                    visible: page.selected === "gpu" && (page.v.totalGpuMemory || 0) > 0
                    label: qsTr("Graphics memory"); value: qsTr("%1 of %2").arg(Jobs.extent(page.v.gpuMemory || 0)).arg(Jobs.extent(page.v.totalGpuMemory || 0))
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
    PopupMenu { id: modeMenu; z: 10 }
}
