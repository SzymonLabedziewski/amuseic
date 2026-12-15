import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot CastPickerModal playerBridge=root.playerBridge
Item {
    id: root
    anchors.fill: parent
    z: Theme.zModal
    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    property bool isOpen: false
    property var playerBridge: null
    property Item backdropSource: null
    property bool localCastActive: false
    signal toggleLocalCastRequested()

    readonly property bool isConnected: playerBridge ? playerBridge.cast_connected : false
    readonly property bool isConnecting: playerBridge ? playerBridge.cast_connecting : false
    readonly property bool isScanning: playerBridge ? playerBridge.cast_scanning : false
    readonly property string connectedId: playerBridge ? (playerBridge.cast_device_id || "") : ""
    readonly property string connectedName: playerBridge ? (playerBridge.cast_device_name || "") : ""
    readonly property string castError: playerBridge ? (playerBridge.cast_error || "") : ""
    readonly property real currentVolume: playerBridge ? Math.max(0.0, Math.min(1.0, playerBridge.volume)) : 0.8
    readonly property bool isMuted: playerBridge ? playerBridge.is_muted : false

    readonly property var discoveredDevices: {
        if (!playerBridge || !playerBridge.cast_devices_json) return []
        try {
            const parsed = JSON.parse(playerBridge.cast_devices_json)
            return Array.isArray(parsed) ? parsed : []
        } catch (e) {
            return []
        }
    }

    function open() {
        isOpen = true
        if (playerBridge) {
            playerBridge.scan_cast_devices()
        }
    }

    function close() {
        isOpen = false
    }

    function friendlyType(proto) {
        if (proto === "chromecast") return "Chromecast"
        if (proto === "airplay") return "AirPlay"
        return "Speaker"
    }

    // @style SettingsModal::backdrop
    Rectangle {
        anchors.fill: parent
        color: Theme.isDark ? "#88000000" : "#52000000"
        MouseArea {
            anchors.fill: parent
            onClicked: root.close()
        }
    }

    Item {
        id: dialogCard
        anchors.centerIn: parent
        width: Math.min(350, parent.width - 32)
        height: Math.min(contentCol.implicitHeight + 36, parent.height - 80)
        scale: root.isOpen ? 1.0 : 0.96

        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        // @style SettingsModal kind=shadow
        RectShadow {
            radius: Theme.radiusLg
            offsetY: 16
            blur: 44
            color: "#66000000"
            hollow: true
        }

        // @style SettingsModal kind=backdrop
        GlassBackdrop {
            anchors.fill: parent
            visible: root.visible && !Theme.increasedContrast && root.backdropSource !== null
            sourceItem: root.backdropSource
            live: root.visible && !Theme.increasedContrast && root.backdropSource !== null
            blurStrength: Theme.glassBlurStrength
            saturation: Theme.glassSaturation
            cornerRadius: Theme.radiusLg
            sourceRect: {
                if (!root.backdropSource || root.backdropSource.width <= 0 || root.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                const pt = dialogCard.mapToItem(root.backdropSource, 0, 0)
                return Qt.rect(pt.x, pt.y, Math.max(1, dialogCard.width), Math.max(1, dialogCard.height))
            }
        }

        // @style SettingsModal
        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusLg
            color: Theme.increasedContrast
                ? Theme.glassMaterialBackground
                : (Theme.isDark ? "#c41e1e23" : "#d8f8f8fa")
            border.width: 1
            border.color: Theme.isDark ? "#26ffffff" : "#1a000000"
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
        }

        Flickable {
            anchors.fill: parent
            anchors.margins: 18
            contentWidth: width
            contentHeight: contentCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            ColumnLayout {
                id: contentCol
                width: parent.width
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: Strings.t("Amuseic.Cast.SpeakersAndTvs")
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                        color: Theme.systemPrimary
                        Layout.fillWidth: true
                    }

                    // @style Button hover=refreshMouse.containsMouse pressed=refreshMouse.pressed morph
                    Rectangle {
                        Layout.preferredWidth: refreshTxt.implicitWidth + 16
                        Layout.preferredHeight: 26
                        radius: 13
                        color: refreshMouse.containsMouse
                            ? (Theme.isDark ? "#22ffffff" : "#14000000")
                            : (Theme.isDark ? "#12ffffff" : "#0a000000")

                        // @style Button kind=text
                        Text {
                            id: refreshTxt
                            anchors.centerIn: parent
                            text: root.isScanning ? "Searching..." : "Refresh"
                            font.pixelSize: 11
                            font.weight: Font.Medium
                            color: Theme.systemSecondary
                        }

                        MouseArea {
                            id: refreshMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: !root.isScanning
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (root.playerBridge) root.playerBridge.scan_cast_devices()
                        }
                    }

                    Item {
                        Layout.preferredWidth: 26
                        Layout.preferredHeight: 26
                        // @style Button.icon hover=closeMouse.containsMouse pressed=closeMouse.pressed morph
                        Rectangle {
                            anchors.fill: parent
                            radius: 13
                            color: closeMouse.containsMouse ? (Theme.isDark ? "#22ffffff" : "#14000000") : "transparent"
                        }
                        // @style Button.icon kind=icon
                        SvgIcon {
                            anchors.centerIn: parent
                            width: 13
                            height: 13
                            iconWidth: 13
                            iconHeight: 13
                            source: "qrc:/icons/close.svg"
                            iconColor: Theme.systemSecondary
                        }
                        MouseArea {
                            id: closeMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.close()
                        }
                    }
                }

                Rectangle {
                    visible: root.castError.length > 0
                    Layout.fillWidth: true
                    implicitHeight: errText.implicitHeight + 14
                    radius: Theme.radiusMd
                    color: Theme.isDark ? "#2eff453a" : "#18ff3b30"

                    Text {
                        id: errText
                        anchors.fill: parent
                        anchors.margins: 7
                        text: root.castError
                        font.pixelSize: 12
                        color: Theme.isDark ? "#ff6961" : "#c71f16"
                        wrapMode: Text.WordWrap
                    }
                }

                // @style TrackRow hover=localMouse.containsMouse selected="!root.isConnected && !root.isConnecting" morph
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 50
                    radius: Theme.radiusMd
                    color: (!root.isConnected && !root.isConnecting)
                        ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, Theme.isDark ? 0.16 : 0.10)
                        : (localMouse.containsMouse ? (Theme.isDark ? "#18ffffff" : "#0f000000") : (Theme.isDark ? "#0cffffff" : "#07000000"))

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 12

                        SvgIcon {
                            width: 19
                            height: 19
                            iconWidth: 19
                            iconHeight: 19
                            source: "qrc:/icons/volume.svg"
                            iconColor: (!root.isConnected && !root.isConnecting) ? Theme.accentColor : Theme.systemSecondary
                        }

                        Text {
                            text: Strings.t("Amuseic.Cast.ThisComputer")
                            font.pixelSize: 14
                            font.weight: Font.Medium
                            color: Theme.systemPrimary
                            Layout.fillWidth: true
                        }

                        SvgIcon {
                            visible: !root.isConnected && !root.isConnecting
                            width: 15
                            height: 15
                            iconWidth: 15
                            iconHeight: 15
                            source: "qrc:/icons/checkmark.svg"
                            iconColor: Theme.accentColor
                        }
                    }

                    MouseArea {
                        id: localMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (root.playerBridge && (root.isConnected || root.isConnecting)) {
                                root.playerBridge.disconnect_cast()
                            }
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    // @style TrackRow hover=localDevMouse.containsMouse selected=root.localCastActive morph
                    Rectangle {
                        visible: root.playerBridge ? root.playerBridge.cast_local_screen_enabled : false
                        Layout.fillWidth: true
                        Layout.preferredHeight: 54
                        radius: Theme.radiusMd
                        color: root.localCastActive
                            ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, Theme.isDark ? 0.18 : 0.11)
                            : (localDevMouse.containsMouse ? (Theme.isDark ? "#18ffffff" : "#0f000000") : (Theme.isDark ? "#0cffffff" : "#07000000"))

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 12

                            SvgIcon {
                                width: 19
                                height: 19
                                iconWidth: 19
                                iconHeight: 19
                                source: root.localCastActive ? "qrc:/icons/cast-connected.svg" : "qrc:/icons/cast.svg"
                                iconColor: root.localCastActive ? Theme.accentColor : Theme.systemSecondary
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1

                                Text {
                                    text: Strings.t("Amuseic.Cast.SecondScreen")
                                    font.pixelSize: 14
                                    font.weight: Font.Medium
                                    color: Theme.systemPrimary
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }

                                Text {
                                    text: root.localCastActive ? "Showing on 2nd window" : "Local TV Display"
                                    font.pixelSize: 11
                                    color: root.localCastActive ? Theme.accentColor : Theme.systemSecondary
                                }
                            }

                            SvgIcon {
                                visible: root.localCastActive
                                width: 15
                                height: 15
                                iconWidth: 15
                                iconHeight: 15
                                source: "qrc:/icons/checkmark.svg"
                                iconColor: Theme.accentColor
                            }
                        }

                        MouseArea {
                            id: localDevMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.toggleLocalCastRequested()
                        }
                    }

                    Repeater {
                        model: root.discoveredDevices
                        // @style TrackRow hover=devMouse.containsMouse selected=isSelected morph
                        delegate: Rectangle {
                            required property var modelData
                            readonly property bool isSelected: root.connectedId === (modelData.id || "") && (root.isConnected || root.isConnecting)

                            Layout.fillWidth: true
                            Layout.preferredHeight: 54
                            radius: Theme.radiusMd
                            color: isSelected
                                ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, Theme.isDark ? 0.18 : 0.11)
                                : (devMouse.containsMouse ? (Theme.isDark ? "#18ffffff" : "#0f000000") : (Theme.isDark ? "#0cffffff" : "#07000000"))

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 12

                                SvgIcon {
                                    width: 19
                                    height: 19
                                    iconWidth: 19
                                    iconHeight: 19
                                    source: isSelected ? "qrc:/icons/cast-connected.svg" : "qrc:/icons/cast.svg"
                                    iconColor: isSelected ? Theme.accentColor : Theme.systemSecondary
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1

                                    Text {
                                        text: modelData.name || "Speaker"
                                        font.pixelSize: 14
                                        font.weight: Font.Medium
                                        color: Theme.systemPrimary
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }

                                    Text {
                                        text: isSelected
                                            ? (root.isConnecting ? "Connecting..." : "Connected")
                                            : root.friendlyType(modelData.protocol)
                                        font.pixelSize: 11
                                        color: isSelected ? Theme.accentColor : Theme.systemSecondary
                                    }
                                }

                                SvgIcon {
                                    visible: isSelected && root.isConnected
                                    width: 15
                                    height: 15
                                    iconWidth: 15
                                    iconHeight: 15
                                    source: "qrc:/icons/checkmark.svg"
                                    iconColor: Theme.accentColor
                                }
                            }

                            MouseArea {
                                id: devMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (!root.playerBridge) return
                                    if (isSelected) {
                                        root.playerBridge.disconnect_cast()
                                    } else {
                                        root.playerBridge.connect_cast_device(modelData.id || "")
                                    }
                                }
                            }
                        }
                    }

                    Item {
                        visible: root.discoveredDevices.length === 0 && !(root.playerBridge && root.playerBridge.cast_local_screen_enabled)
                        Layout.fillWidth: true
                        Layout.preferredHeight: 54

                        Text {
                            anchors.centerIn: parent
                            width: parent.width - 16
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            font.pixelSize: 12
                            color: Theme.systemSecondary
                            text: root.isScanning
                                ? "Looking for speakers & TVs..."
                                : "No speakers or TVs found nearby."
                        }
                    }
                }

                ColumnLayout {
                    visible: root.isConnected
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        SvgIcon {
                            width: 16
                            height: 16
                            iconWidth: 16
                            iconHeight: 16
                            source: root.isMuted ? "qrc:/icons/volume-mute.svg" : "qrc:/icons/volume-low.svg"
                            iconColor: Theme.systemSecondary
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                cursorShape: Qt.PointingHandCursor
                                onClicked: if (root.playerBridge) root.playerBridge.toggle_mute()
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 24

                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                height: 4
                                radius: 2
                                color: Theme.isDark ? "#28ffffff" : "#1f000000"

                                Rectangle {
                                    width: parent.width * (root.isMuted ? 0.0 : root.currentVolume)
                                    height: parent.height
                                    radius: 2
                                    color: Theme.accentColor
                                }
                            }

                            Rectangle {
                                width: 14
                                height: 14
                                radius: 7
                                anchors.verticalCenter: parent.verticalCenter
                                x: Math.max(0, Math.min(parent.width - width, parent.width * (root.isMuted ? 0.0 : root.currentVolume) - width / 2))
                                color: "#ffffff"
                                border.width: 1
                                border.color: "#22000000"
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onPressed: (mouse) => {
                                    if (root.playerBridge) {
                                        root.playerBridge.set_volume_level(Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width))))
                                    }
                                }
                                onPositionChanged: (mouse) => {
                                    if (pressed && root.playerBridge) {
                                        root.playerBridge.set_volume_level(Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width))))
                                    }
                                }
                            }
                        }

                        SvgIcon {
                            width: 16
                            height: 16
                            iconWidth: 16
                            iconHeight: 16
                            source: "qrc:/icons/volume.svg"
                            iconColor: Theme.systemSecondary
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 36
                        radius: Theme.radiusMd
                        color: stopMouse.pressed
                            ? (Theme.isDark ? "#2eff453a" : "#22ff3b30")
                            : (stopMouse.containsMouse ? (Theme.isDark ? "#24ff453a" : "#18ff3b30") : (Theme.isDark ? "#18ffffff" : "#0e000000"))

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("Amuseic.Cast.StopCasting")
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            color: Theme.isDark ? "#ff6961" : "#d70015"
                        }

                        MouseArea {
                            id: stopMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (root.playerBridge) root.playerBridge.disconnect_cast()
                        }
                    }
                }
            }
        }
    }
}
