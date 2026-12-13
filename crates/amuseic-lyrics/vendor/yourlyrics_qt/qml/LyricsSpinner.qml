pragma ComponentBehavior: Bound

import QtQuick

// Lyrics loading spinner:
// 20x20 radial 8-spoke capsule spinner with a 1s clockwise fade wave (0.1 -> 0.8 -> 0.1),
// 150ms reveal delay so cache hits never flash, and 200ms fade in/out.
Item {
    id: root

    property bool active: false
    property color color: "#d9ffffff" // rgba(255, 255, 255, 0.85)
    property real phaseSeconds: 0.0
    property bool shown: false

    implicitWidth: 20
    implicitHeight: 20
    width: implicitWidth
    height: implicitHeight
    opacity: shown ? 0.8 : 0.0
    visible: opacity > 0.001

    Behavior on opacity {
        NumberAnimation {
            duration: 200
            easing.type: Easing.InOutQuad
        }
    }

    onActiveChanged: {
        if (active) {
            revealDelay.restart()
        } else {
            revealDelay.stop()
            shown = false
        }
    }

    Timer {
        id: revealDelay
        interval: 150
        onTriggered: {
            if (root.active) {
                root.phaseSeconds = 0.0
                root.shown = true
            }
        }
    }

    // Only tick while visible so playing lyrics pay zero per-frame cost.
    FrameAnimation {
        running: root.visible
        onTriggered: {
            root.phaseSeconds = (root.phaseSeconds + Math.min(frameTime, 0.05)) % 1.0
        }
    }

    // Exact CSS @keyframes aero-fade: 0% -> 0.1, 12.5% -> 0.8, 100% -> 0.1 (ease-in-out).
    function spokeOpacity(index) {
        let p = (phaseSeconds - index * 0.125) % 1.0
        if (p < 0.0) p += 1.0
        let t
        if (p < 0.125) {
            const u = p / 0.125
            t = u * u * (3.0 - 2.0 * u)
        } else {
            const u = (p - 0.125) / 0.875
            t = 1.0 - (u * u * (3.0 - 2.0 * u))
        }
        return 0.1 + 0.7 * t
    }

    Repeater {
        model: 8
        delegate: Item {
            required property int index
            anchors.fill: parent
            rotation: index * 45

            // Exact 1080x1080 viewBox proportions: x=487.5, y=176, w=105, h=230, rx=52.5
            Rectangle {
                x: parent.width * (487.5 / 1080.0)
                y: parent.height * (176.0 / 1080.0)
                width: parent.width * (105.0 / 1080.0)
                height: parent.height * (230.0 / 1080.0)
                radius: width * 0.5
                color: root.color
                opacity: root.spokeOpacity(index)
                antialiasing: true
            }
        }
    }
}
