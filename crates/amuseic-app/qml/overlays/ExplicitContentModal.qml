import QtQuick
import QtQuick.Layouts
import "../singletons"

// @slot ExplicitContentModal
Rectangle {
    id: modal
    property bool isOpen: false
    // "play" | "add" | "download"
    property string mode: "play"

    signal dismissed()
    signal allowed()

    visible: isOpen
    anchors.fill: parent
    // @style-prop ExplicitContentModal::backdrop background
    color: Theme.modalScrimColor
    z: Theme.zModal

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

    Rectangle {
        anchors.centerIn: parent
        width: 360
        height: explicitCol.implicitHeight + 40
        radius: 14
        color: Theme.pageBg
        border.width: 1
        border.color: Theme.glassMaterialInnerStroke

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
