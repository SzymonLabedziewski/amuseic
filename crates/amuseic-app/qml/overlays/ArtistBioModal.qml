import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot ArtistBioModal
Rectangle {
    id: modal
    property bool isOpen: false
    property Item backdropSource: null
    property string bioTitle: ""
    property string bioNotes: ""
    property string bioArtwork: ""

    signal closed()

    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen
    anchors.fill: parent
    // @style-prop ArtistBioModal::backdrop background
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
        width: Math.min(540, parent.width - 48)
        height: Math.min(parent.height - 96, bioModalCol.implicitHeight + 48)
        scale: modal.isOpen ? 1.0 : 0.96

        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        RectShadow {
            radius: 16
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
            cornerRadius: 16
            sourceRect: {
                const _deps = dialogCard.x + dialogCard.y + dialogCard.width + dialogCard.height + modal.width + modal.height
                if (!modal.backdropSource || modal.backdropSource.width <= 0 || modal.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                const pt = dialogCard.mapToItem(modal.backdropSource, 0, 0)
                return Qt.rect(pt.x, pt.y, Math.max(1, dialogCard.width), Math.max(1, dialogCard.height))
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: 16
            color: Theme.increasedContrast
                ? Theme.glassMaterialBackground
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
            id: bioModalCol
            anchors.fill: parent
            anchors.margins: 24
            spacing: 14

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                ArtworkImage {
                    visible: modal.bioArtwork.length > 0
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 44
                    circular: true
                    artistPictures: true
                    sourceUrl: modal.bioArtwork
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        text: Strings.t("FUSE.Bio.About")
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: Theme.systemSecondary
                    }

                    Text {
                        Layout.fillWidth: true
                        text: modal.bioTitle
                        elide: Text.ElideRight
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title2Size
                        font.weight: Font.Bold
                        color: Theme.systemPrimary
                    }
                }

                Rectangle {
                    width: 28
                    height: 28
                    radius: 14
                    color: bioCloseMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                    SvgIcon {
                        anchors.centerIn: parent
                        width: 11
                        height: 11
                        iconWidth: 11
                        iconHeight: 11
                        source: "qrc:/icons/close.svg"
                        iconColor: Theme.systemPrimary
                    }

                    MouseArea {
                        id: bioCloseMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: modal.closed()
                    }
                }
            }

            Flickable {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredHeight: Math.min(360, bioText.implicitHeight + 8)
                contentHeight: bioText.implicitHeight
                clip: true

                Text {
                    id: bioText
                    width: parent.width
                    text: modal.bioNotes
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: 14
                    lineHeight: 1.45
                    color: Theme.systemPrimary
                }
            }
        }
    }
}
