// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Shapes
import Design

Rectangle {
    id: graph
    property var values: []
    property var secondField: []
    property real ceiling: 1
    property color lineColor: Tokens.accent
    readonly property int sampleCount: 41
    color: "transparent"
    clip: true
    function pathLine(data, closeAction) {
        const n = data.length
        if (n < 2) return []
        const step = (width - 2) / (sampleCount - 1), h = height - 3
        const body = []
        for (let i = 0; i < n; i++) body.push(Qt.point(width - 1 - (n - 1 - i) * step, height - 1.5 - h * Math.max(0, Math.min(1, data[i] / ceiling))))
        if (closeAction) { body.push(Qt.point(width - 1, height)); body.push(Qt.point(body[0].x, height)) }
        return body
    }
    Repeater {
        model: 5
        delegate: Rectangle { required property int index; x: Math.round(graph.width * (index + 1) / 6); width: 1; height: graph.height; color: Tokens.line }
    }
    Repeater {
        model: 3
        delegate: Rectangle { required property int index; y: Math.round(graph.height * (index + 1) / 4); width: graph.width; height: 1; color: Tokens.line }
    }
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            fillGradient: LinearGradient { x1: 0; y1: 0; x2: 0; y2: graph.height; GradientStop { position: 0; color: Qt.alpha(graph.lineColor, 0.34) } GradientStop { position: 1; color: Qt.alpha(graph.lineColor, 0) } }
            PathPolyline { path: graph.pathLine(graph.values, true) }
        }
        ShapePath { strokeColor: graph.lineColor; strokeWidth: 1.5; fillColor: "transparent"; joinStyle: ShapePath.RoundJoin; PathPolyline { path: graph.pathLine(graph.values, false) } }
        ShapePath { strokeColor: Tokens.text2; strokeWidth: 1.5; fillColor: "transparent"; joinStyle: ShapePath.RoundJoin; strokeStyle: ShapePath.DashLine; dashPattern: [3, 3]; PathPolyline { path: graph.pathLine(graph.secondField, false) } }
    }
}
