import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot MaxPinsModal
Rectangle {
    id: modal
    property bool isOpen: false
    property Item backdropSource: null

    signal closed()

    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen
    anchors.fill: parent
    // @style-prop MaxPinsModal::backdrop background
    color: Theme.modalScrimColor
    z: Theme.zModal

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onClicked: modal.closed()
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    Item {
        id: dialogCard
        anchors.centerIn: parent
        width: 340
        height: maxPinsCol.implicitHeight + 40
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
            id: maxPinsCol
            anchors.fill: parent
            anchors.margins: 20
            spacing: 10

            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: Strings.t("ASE.Web.Music.Pins.MaxPinsWarning.Header")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title3Size
                font.weight: Font.Bold
                color: Theme.systemPrimary
            }

            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: Strings.t("ASE.Web.Music.Pins.MaxPinsWarning.Body")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.bodySize
                color: Theme.systemSecondary
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 6
                Layout.preferredHeight: 34
                radius: 8
                color: Theme.systemRed

                Text {
                    anchors.centerIn: parent
                    text: Strings.t("ASE.Web.Music.OK")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    font.weight: Font.DemiBold
                    color: "#ffffff"
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: modal.closed()
                }
            }
        }
    }
}
