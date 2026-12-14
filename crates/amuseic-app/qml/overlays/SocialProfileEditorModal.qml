import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Basic as Basic
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot SocialProfileEditorModal
Rectangle {
    id: modal
    property bool isOpen: false
    property var authBridge: null
    property string editName: ""
    property string editHandle: ""
    property bool editPrivate: false
    property bool editHideListening: false
    property var editPlaylists: []

    signal closed()
    signal nameEdited(string value)
    signal handleEdited(string value)
    signal privateChanged(bool value)
    signal hideListeningChanged(bool value)
    signal playlistToggled(int index)

    visible: isOpen
    anchors.fill: parent
    color: Theme.modalScrimColor
    z: Theme.zModal

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onClicked: if (!modal.authBridge || !modal.authBridge.social_busy) modal.closed()
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    Rectangle {
        anchors.centerIn: parent
        width: Math.min(500, parent.width - 48)
        height: Math.min(parent.height - 96, socialEditCol.implicitHeight + 48)
        radius: 16
        color: Theme.isDark ? "#f21e1e20" : "#f7ffffff"
        border.width: 1
        border.color: Theme.glassMaterialInnerStroke

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
        }

        ColumnLayout {
            id: socialEditCol
            anchors.fill: parent
            anchors.margins: 24
            spacing: 14

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("ASE.Web.Platform.Shared.AccountMenu.ProfileSettings")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title2Size
                    font.weight: Font.Bold
                    color: Theme.systemPrimary
                }

                Rectangle {
                    width: 28
                    height: 28
                    radius: 14
                    color: socialEditCloseMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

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
                        id: socialEditCloseMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: if (!modal.authBridge || !modal.authBridge.social_busy) modal.closed()
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                text: Strings.t("FUSE.Social.Profile.Intro.Description")
                wrapMode: Text.WordWrap
                font.family: Typography.fontFamily
                font.pixelSize: Typography.subheadSize
                color: Theme.systemSecondary
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: Strings.t("Amuseic.Social.DisplayName")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.DemiBold
                    color: Theme.systemSecondary
                }

                Basic.TextField {
                    id: socialNameField
                    Layout.fillWidth: true
                    text: modal.editName
                    onTextEdited: modal.nameEdited(text)
                    placeholderText: Strings.t("Amuseic.Social.DisplayNamePlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                    background: Rectangle {
                        radius: 8
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: socialNameField.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: Strings.t("Amuseic.Social.Username")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.DemiBold
                    color: Theme.systemSecondary
                }

                Basic.TextField {
                    id: socialHandleField
                    Layout.fillWidth: true
                    text: modal.editHandle
                    onTextEdited: modal.handleEdited(text)
                    placeholderText: Strings.t("Amuseic.Social.UsernamePlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                    background: Rectangle {
                        radius: 8
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: socialHandleField.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: Strings.t("FUSE.Social.DT.Profile.ShareWith.Header")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.DemiBold
                    color: Theme.systemSecondary
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Rectangle {
                        Layout.fillWidth: true
                        height: 34
                        radius: 8
                        color: !modal.editPrivate ? Theme.accentColor : Theme.systemQuinary

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("FUSE.Social.Profile.ShareWith.Everyone.Header")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: !modal.editPrivate ? "#ffffff" : Theme.systemPrimary
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.privateChanged(false)
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        height: 34
                        radius: 8
                        color: modal.editPrivate ? Theme.accentColor : Theme.systemQuinary

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("Amuseic.Social.PeopleYouApprove")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: modal.editPrivate ? "#ffffff" : Theme.systemPrimary
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.privateChanged(true)
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Text {
                    Layout.fillWidth: true
                    text: "Show Listening To on Profile"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                }

                Switch {
                    checked: !modal.editHideListening
                    onToggled: modal.hideListeningChanged(!checked)
                }
            }

            ColumnLayout {
                visible: modal.editPlaylists.length > 0
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: Strings.t("FUSE.Social.DT.Profile.SharePlaylist.Header")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.DemiBold
                    color: Theme.systemSecondary
                }

                Flickable {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.min(160, socialPlaylistsCol.implicitHeight)
                    contentHeight: socialPlaylistsCol.implicitHeight
                    clip: true

                    ColumnLayout {
                        id: socialPlaylistsCol
                        width: parent.width
                        spacing: 4

                        Repeater {
                            model: modal.editPlaylists
                            delegate: Rectangle {
                                required property var modelData
                                required property int index
                                Layout.fillWidth: true
                                height: 36
                                radius: 8
                                color: plRowMouse.containsMouse ? Theme.systemQuinary : "transparent"

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    spacing: 8

                                    Rectangle {
                                        width: 18
                                        height: 18
                                        radius: 4
                                        color: modelData.is_public ? Theme.accentColor : "transparent"
                                        border.width: 1.5
                                        border.color: modelData.is_public ? Theme.accentColor : Theme.systemSecondary

                                        SvgIcon {
                                            visible: !!modelData.is_public
                                            anchors.centerIn: parent
                                            width: 12
                                            height: 12
                                            iconWidth: 12
                                            iconHeight: 12
                                            source: "qrc:/icons/checkmark.svg"
                                            iconColor: "#ffffff"
                                        }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: modelData.name || ""
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.bodySize
                                        color: Theme.systemPrimary
                                    }
                                }

                                MouseArea {
                                    id: plRowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: modal.playlistToggled(index)
                                }
                            }
                        }
                    }
                }
            }

            Text {
                visible: modal.authBridge && modal.authBridge.social_status_message.length > 0
                Layout.fillWidth: true
                text: modal.authBridge ? modal.authBridge.social_status_message : ""
                wrapMode: Text.WordWrap
                font.family: Typography.fontFamily
                font.pixelSize: Typography.subheadSize
                color: (modal.authBridge && modal.authBridge.social_status_message === "Profile updated") ? Theme.accentColor : Theme.destructiveColor
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Item { Layout.fillWidth: true }

                Rectangle {
                    width: 92
                    height: 34
                    radius: 17
                    color: socialCancelMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.Cancel")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        font.weight: Font.Medium
                        color: Theme.systemPrimary
                    }

                    MouseArea {
                        id: socialCancelMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if (!modal.authBridge || !modal.authBridge.social_busy) modal.closed()
                    }
                }

                Rectangle {
                    width: 104
                    height: 34
                    radius: 17
                    opacity: (modal.authBridge && modal.authBridge.social_busy) ? 0.6 : 1.0
                    color: Theme.accentColor

                    Text {
                        anchors.centerIn: parent
                        text: (modal.authBridge && modal.authBridge.social_busy) ? "Saving..." : "Save"
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        font.weight: Font.DemiBold
                        color: "#ffffff"
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: !modal.authBridge || !modal.authBridge.social_busy
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (!modal.authBridge) return
                            const ids = []
                            for (let i = 0; i < modal.editPlaylists.length; ++i) {
                                if (modal.editPlaylists[i].is_public && modal.editPlaylists[i].id) {
                                    ids.push(modal.editPlaylists[i].id)
                                }
                            }
                            modal.authBridge.save_social_profile(
                                modal.editName,
                                modal.editHandle,
                                modal.editPrivate,
                                modal.editHideListening,
                                JSON.stringify(ids)
                            )
                        }
                    }
                }
            }
        }
    }
}
