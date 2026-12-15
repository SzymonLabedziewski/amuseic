import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot NewPlaylistModal
Item {
    id: modal
    property bool isOpen: false
    property Item backdropSource: null
    property var itemData: ({})

    signal closed()
    signal createRequested(string name, string description, string itemId, string itemKind)

    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen
    anchors.fill: parent
    z: Theme.zModal + 3

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onClicked: modal.closed()
    }

    Rectangle {
        anchors.fill: parent
        color: "#66000000"
    }

    Item {
        id: dialogCard
        anchors.centerIn: parent
        width: Math.min(380, parent.width - 48)
        height: newPlCol.implicitHeight + 40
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
                ? Theme.glassMaterialBackground
                : (Theme.isDark ? "#c4242428" : "#d8f8f8fa")
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke
        }

        MouseArea { anchors.fill: parent }

        ColumnLayout {
            id: newPlCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 20
            spacing: 12

            Text {
                Layout.fillWidth: true
                text: Strings.t("ASE.Web.Music.ContextualMenu.NewPlaylist")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title2Size
                font.weight: Font.Bold
                color: Theme.systemPrimary
            }

            Rectangle {
                Layout.fillWidth: true
                height: 36
                radius: 8
                color: Theme.systemQuinary
                border.width: 1
                border.color: newPlNameInput.activeFocus ? Theme.systemRed : Theme.navigationBorderColor

                TextInput {
                    id: newPlNameInput
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                    clip: true
                    onAccepted: {
                        if (text.trim().length > 0) {
                            const it = modal.itemData || ({})
                            modal.createRequested(text.trim(), newPlDescInput.text.trim(), it.id || "", it.kind || "songs")
                            text = ""
                            newPlDescInput.text = ""
                            modal.closed()
                        }
                    }
                }

                Text {
                    visible: newPlNameInput.text.length === 0
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.leftMargin: 10
                    text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.TitlePlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemTertiary
                }
            }

            Rectangle {
                Layout.fillWidth: true
                height: 36
                radius: 8
                color: Theme.systemQuinary
                border.width: 1
                border.color: newPlDescInput.activeFocus ? Theme.systemRed : Theme.navigationBorderColor

                TextInput {
                    id: newPlDescInput
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                    clip: true
                }

                Text {
                    visible: newPlDescInput.text.length === 0
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.leftMargin: 10
                    text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.DescriptionPlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemTertiary
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Item { Layout.fillWidth: true }

                Rectangle {
                    width: 84
                    height: 32
                    radius: 8
                    color: Theme.systemQuinary
                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.Cancel")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.closed()
                    }
                }

                Rectangle {
                    width: 84
                    height: 32
                    radius: 8
                    color: newPlNameInput.text.trim().length > 0 ? Theme.systemRed : Theme.systemQuaternary
                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.Create")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        font.weight: Font.DemiBold
                        color: "#ffffff"
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        enabled: newPlNameInput.text.trim().length > 0
                        onClicked: {
                            const it = modal.itemData || ({})
                            modal.createRequested(newPlNameInput.text.trim(), newPlDescInput.text.trim(), it.id || "", it.kind || "songs")
                            newPlNameInput.text = ""
                            newPlDescInput.text = ""
                            modal.closed()
                        }
                    }
                }
            }
        }
    }
}
