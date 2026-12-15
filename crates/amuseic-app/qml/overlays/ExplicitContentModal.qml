import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot ExplicitContentModal
Rectangle {
    id: modal
    property bool isOpen: false
    property Item backdropSource: null
    // "play" | "add" | "download"
    property string mode: "play"

    signal dismissed()
    signal allowed()

    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen
    anchors.fill: parent
    // @style-prop ExplicitContentModal::backdrop background
    color: Theme.modalScrimColor
    z: Theme.zModal

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    readonly property string titleText: {
        if (mode === "add") return Strings.t("Amuseic.Settings.General.ExplicitAddBlockedTitle")
        if (mode === "download") return Strings.t("Amuseic.Settings.General.ExplicitDownloadBlockedTitle")
        return Strings.t("Amuseic.Settings.General.ExplicitPlayBlockedTitle")
    }

    readonly property string bodyText: {
        if (mode === "add") return Strings.t("Amuseic.Settings.General.ExplicitAddBlockedMessage")
        if (mode === "download") return Strings.t("Amuseic.Settings.General.ExplicitDownloadBlockedMessage")
        return Strings.t("Amuseic.Settings.General.ExplicitPlayBlockedMessage")
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onClicked: modal.dismissed()
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    Item {
        id: dialogCard
        anchors.centerIn: parent
        width: 360
        height: explicitCol.implicitHeight + 40
        scale: modal.isOpen ? 1.0 : 0.96

        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        RectShadow {
            radius: 14
            offsetY: 16
            blur: 44
            color: "#66000000"
            hollow: true
        }

        GlassBackdrop {
            anchors.fill: parent
            visible: modal.visible && !Theme.increasedContrast && modal.backdropSource !== null
            sourceItem: modal.backdropSource
            live: modal.visible && !Theme.increasedContrast && modal.backdropSource !== null
            blurStrength: Theme.glassBlurStrength
            saturation: Theme.glassSaturation
            cornerRadius: 14
            sourceRect: {
                const _deps = dialogCard.x + dialogCard.y + dialogCard.width + dialogCard.height + modal.width + modal.height
                if (!modal.backdropSource || modal.backdropSource.width <= 0 || modal.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                const pt = dialogCard.mapToItem(modal.backdropSource, 0, 0)
                return Qt.rect(pt.x, pt.y, Math.max(1, dialogCard.width), Math.max(1, dialogCard.height))
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: 14
            color: Theme.increasedContrast
                ? Theme.pageBg
                : (Theme.isDark ? "#c41e1e23" : "#d8f8f8fa")
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
        }

        ColumnLayout {
            id: explicitCol
            anchors.fill: parent
            anchors.margins: 20
            spacing: 10

            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: modal.titleText
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title3Size
                font.weight: Font.Bold
                color: Theme.systemPrimary
            }

            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: modal.bodyText
                font.family: Typography.fontFamily
                font.pixelSize: Typography.bodySize
                color: Theme.systemSecondary
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 8
                spacing: 10

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: 8
                    color: notNowMouse.pressed
                        ? (Theme.isDark ? "#2affffff" : "#1f000000")
                        : (notNowMouse.containsMouse ? (Theme.isDark ? "#1effffff" : "#14000000") : (Theme.isDark ? "#14ffffff" : "#0c000000"))

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Settings.General.ExplicitDialogNotNow")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        font.weight: Font.DemiBold
                        color: Theme.systemPrimary
                    }

                    MouseArea {
                        id: notNowMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.dismissed()
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: 8
                    color: allowMouse.pressed ? Qt.darker(Theme.systemRed, 1.15) : Theme.systemRed

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Settings.General.ExplicitDialogAllow")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        font.weight: Font.DemiBold
                        color: "#ffffff"
                    }

                    MouseArea {
                        id: allowMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.allowed()
                    }
                }
            }
        }
    }
}
