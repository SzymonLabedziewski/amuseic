import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot VolumeControl
RowLayout {
    id: root
    property bool darkSurface: Theme.isDark
    property real volume: 0.8
    property bool muted: false
    property bool compact: false
    signal toggleMute()
    signal volumeChangedByUser(real newVolume)

    readonly property color fgSecondary: darkSurface ? "#b3ffffff" : "#8f141417"
    readonly property color fgTertiary: darkSurface ? "#78ffffff" : "#66141417"
    readonly property color fgQuaternary: darkSurface ? "#26ffffff" : "#1a000000"
    readonly property color fgQuinary: darkSurface ? "#14ffffff" : "#0e000000"
    readonly property real effectiveVolume: muted ? 0.0 : Math.max(0.0, Math.min(1.0, volume))

    spacing: 4

    Item {
        id: speakerBtn
        Layout.preferredWidth: 32
        Layout.preferredHeight: 32
        scale: volBtnMouse.pressed ? 0.88 : 1.0
        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        // @style "VolumeControl > .button" hover=volBtnMouse.containsMouse pressed=volBtnMouse.pressed
        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusSm + 2
            color: volBtnMouse.pressed ? root.fgQuaternary : (volBtnMouse.containsMouse ? root.fgQuinary : "transparent")
            Behavior on color { ColorAnimation { duration: 100 } }
        }

        SvgIcon {
            anchors.centerIn: parent
            width: 19
            height: 19
            iconWidth: 19
            iconHeight: 19
            source: (root.muted || root.volume <= 0.001)
                ? "qrc:/icons/volume-mute.svg"
                : (root.volume < 0.5 ? "qrc:/icons/volume-low.svg" : "qrc:/icons/volume.svg")
            iconColor: (root.muted || root.volume <= 0.001) ? root.fgTertiary : root.fgSecondary
        }

        MouseArea {
            id: volBtnMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.toggleMute()
        }

        WheelHandler {
            onWheel: (ev) => {
                const delta = ev.angleDelta.y > 0 ? 0.05 : -0.05
                root.volumeChangedByUser(Math.max(0.0, Math.min(1.0, root.volume + delta)))
            }
        }
    }

    // @slot Slider id=customVolSlider selector="PlayerBar Slider" fraction=root.effectiveVolume pressed=volSliderMouse.pressed hovered=volSliderMouse.containsMouse trackHeight=12 handleHeight=20 inactiveFallback=root.fgQuaternary slotHeight=24
    Item {
        visible: !root.compact
        Layout.preferredWidth: 76
        Layout.preferredHeight: 22

        // @style "PlayerBar Slider::track" keep-radius
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.right: parent.right
            height: (volSliderMouse.containsMouse || volSliderMouse.pressed) ? 5 : 3
            radius: height / 2
            color: root.fgQuaternary
            Behavior on height {
                enabled: !Theme.reducedMotion
                NumberAnimation { duration: 120; easing.type: Easing.OutQuad }
            }

            // @style "PlayerBar Slider::track:active" keep-radius
            Rectangle {
                width: parent.width * root.effectiveVolume
                height: parent.height
                radius: height / 2
                color: (volSliderMouse.containsMouse || volSliderMouse.pressed) ? Theme.accentColor : root.fgSecondary
                Behavior on color { ColorAnimation { duration: 120 } }
            }
        }

        Rectangle {
            width: 11
            height: 11
            radius: 5.5
            anchors.verticalCenter: parent.verticalCenter
            x: Math.max(0, Math.min(parent.width - width, parent.width * root.effectiveVolume - width / 2))
            color: "#ffffff"
            border.width: 1
            border.color: root.darkSurface ? "#33ffffff" : "#22000000"
            scale: (volSliderMouse.containsMouse || volSliderMouse.pressed) ? 1.0 : 0.0
            opacity: scale
            visible: scale > 0.05
            Behavior on scale {
                enabled: !Theme.reducedMotion
                NumberAnimation { duration: 120; easing.type: Easing.OutQuad }
            }
        }

        MouseArea {
            id: volSliderMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onPressed: (mouse) => root.volumeChangedByUser(Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width))))
            onPositionChanged: (mouse) => {
                if (pressed) {
                    root.volumeChangedByUser(Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width))))
                }
            }
        }

        WheelHandler {
            onWheel: (ev) => {
                const delta = ev.angleDelta.y > 0 ? 0.05 : -0.05
                root.volumeChangedByUser(Math.max(0.0, Math.min(1.0, root.volume + delta)))
            }
        }
    }
}
