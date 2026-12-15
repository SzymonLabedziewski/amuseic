import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot FindFriendsModal
Item {
    id: modal
    property bool isOpen: false
    property Item backdropSource: null
    property var authBridge: null

    signal closed()
    signal profileActivated(string routePath)

    property var parsedResults: []

    function refreshResults() {
        try {
            const raw = modal.authBridge ? (modal.authBridge.social_search_results_json || "[]") : "[]"
            const arr = JSON.parse(raw)
            modal.parsedResults = Array.isArray(arr) ? arr : []
        } catch (e) {
            modal.parsedResults = []
        }
    }

    Connections {
        target: modal.authBridge
        function onSocial_search_results_jsonChanged() {
            modal.refreshResults()
        }
    }

    onIsOpenChanged: {
        if (isOpen) {
            modal.refreshResults()
            Qt.callLater(function() {
                if (modal.isOpen) searchInput.forceActiveFocus()
            })
        } else {
            searchDebounce.stop()
            searchInput.focus = false
            searchInput.text = ""
            modal.parsedResults = []
            if (modal.authBridge) modal.authBridge.clear_social_search()
        }
    }

    Timer {
        id: searchDebounce
        interval: 320
        repeat: false
        onTriggered: {
            if (!modal.authBridge) return
            const q = searchInput.text.trim()
            if (q.length === 0) {
                modal.authBridge.clear_social_search()
            } else {
                modal.authBridge.search_social_profiles(q)
            }
        }
    }

    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen
    anchors.fill: parent
    z: Theme.zModal + 3

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.modalScrimColor
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        preventStealing: true
        onClicked: modal.closed()
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    Item {
        id: dialogCard
        anchors.centerIn: parent
        width: Math.min(480, parent.width - 40)
        height: Math.min(parent.height - 80, 520)
        scale: modal.isOpen ? 1.0 : 0.96

        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        RectShadow {
            radius: Theme.radiusLg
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
            cornerRadius: Theme.radiusLg
            sourceRect: {
                const _deps = dialogCard.x + dialogCard.y + dialogCard.width + dialogCard.height + modal.width + modal.height
                if (!modal.backdropSource || modal.backdropSource.width <= 0 || modal.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                const pt = dialogCard.mapToItem(modal.backdropSource, 0, 0)
                return Qt.rect(pt.x, pt.y, Math.max(1, dialogCard.width), Math.max(1, dialogCard.height))
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusLg
            color: Theme.increasedContrast
                ? Theme.playerBackground
                : (Theme.isDark ? "#c41e1e23" : "#d8f8f8fa")
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
            preventStealing: true
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 20
            spacing: 14

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Social.FindFriends")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title2Size
                    font.weight: Font.Bold
                    color: Theme.systemPrimary
                }

                Rectangle {
                    Layout.preferredWidth: 28
                    Layout.preferredHeight: 28
                    radius: 14
                    color: findFriendsCloseMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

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
                        id: findFriendsCloseMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.closed()
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 36
                radius: 8
                color: Theme.systemQuinary
                border.width: 1
                border.color: searchInput.activeFocus ? Theme.accentColor : Theme.navigationBorderColor

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 10
                    spacing: 8

                    SvgIcon {
                        Layout.preferredWidth: 14
                        Layout.preferredHeight: 14
                        iconWidth: 14
                        iconHeight: 14
                        source: "qrc:/icons/search.svg"
                        iconColor: Theme.systemSecondary
                    }

                    TextInput {
                        id: searchInput
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        verticalAlignment: TextInput.AlignVCenter
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary
                        selectionColor: Theme.accentColor
                        selectByMouse: true
                        clip: true
                        onTextEdited: searchDebounce.restart()
                        onAccepted: {
                            searchDebounce.stop()
                            if (modal.authBridge && text.trim().length > 0) {
                                modal.authBridge.search_social_profiles(text.trim())
                            }
                        }

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            text: Strings.t("Amuseic.Social.FindFriendsPlaceholder")
                            font: searchInput.font
                            color: Theme.systemTertiary
                            visible: searchInput.text.length === 0
                        }
                    }

                    Rectangle {
                        visible: searchInput.text.length > 0
                        Layout.preferredWidth: 18
                        Layout.preferredHeight: 18
                        radius: 9
                        color: clearSearchMouse.containsMouse ? Theme.systemTertiary : Theme.systemQuaternary

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 8
                            height: 8
                            iconWidth: 8
                            iconHeight: 8
                            source: "qrc:/icons/close.svg"
                            iconColor: Theme.systemPrimary
                        }

                        MouseArea {
                            id: clearSearchMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                searchDebounce.stop()
                                searchInput.text = ""
                                if (modal.authBridge) modal.authBridge.clear_social_search()
                            }
                        }
                    }
                }
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                ListView {
                    id: resultsList
                    anchors.fill: parent
                    clip: true
                    spacing: 6
                    model: modal.parsedResults
                    visible: modal.parsedResults.length > 0

                    delegate: Rectangle {
                        id: rowItem
                        required property var modelData
                        width: resultsList.width
                        height: 60
                        radius: 10
                        color: rowMouse.containsMouse ? Theme.systemQuinary : "transparent"

                        property string localFollowState: modelData.follow_state || ""

                        MouseArea {
                            id: rowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                const rp = modelData.route_path || (modelData.id ? ("/profile/" + modelData.id) : "")
                                if (rp.length > 0) {
                                    modal.closed()
                                    modal.profileActivated(rp)
                                }
                            }
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            spacing: 12

                            ArtworkImage {
                                Layout.preferredWidth: 42
                                Layout.preferredHeight: 42
                                circular: true
                                sourceUrl: modelData.artwork_url || ""
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 5

                                    Text {
                                        Layout.maximumWidth: parent.width - (modelData.is_verified ? 18 : 0)
                                        text: modelData.name || ""
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.bodySize
                                        font.weight: Font.DemiBold
                                        color: Theme.systemPrimary
                                    }

                                    SvgIcon {
                                        visible: !!modelData.is_verified
                                        Layout.preferredWidth: 13
                                        Layout.preferredHeight: 13
                                        iconWidth: 13
                                        iconHeight: 13
                                        source: "qrc:/icons/checkmark.svg"
                                        iconColor: Theme.accentColor
                                    }
                                }

                                Text {
                                    visible: (modelData.handle || "").length > 0
                                    Layout.fillWidth: true
                                    text: "@" + (modelData.handle || "").replace(/^@/, "")
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.subheadSize
                                    color: Theme.systemSecondary
                                }
                            }

                            Rectangle {
                                visible: rowItem.localFollowState !== "self" && rowItem.localFollowState !== "blockedBy"
                                readonly property bool isFollowing: rowItem.localFollowState === "following"
                                readonly property bool isRequested: rowItem.localFollowState === "requested"
                                readonly property bool isBlocked: rowItem.localFollowState === "blocked"
                                Layout.preferredWidth: Math.max(84, followBtnLabel.implicitWidth + 24)
                                Layout.preferredHeight: 30
                                radius: 15
                                color: (isFollowing || isRequested || isBlocked)
                                    ? (followBtnMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)
                                    : (followBtnMouse.containsMouse ? Theme.systemRed : Theme.accentColor)

                                Text {
                                    id: followBtnLabel
                                    anchors.centerIn: parent
                                    text: parent.isBlocked
                                        ? Strings.t("Amuseic.Social.UnblockProfile")
                                        : (parent.isRequested
                                            ? Strings.t("Amuseic.Social.CancelRequest")
                                            : (parent.isFollowing
                                                ? Strings.t("ASE.Web.Music.Following")
                                                : Strings.t("ASE.Web.Music.Library.PlaylistCollaborators.Follow")))
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.subheadSize
                                    font.weight: Font.DemiBold
                                    color: (parent.isFollowing || parent.isRequested || parent.isBlocked) ? Theme.systemPrimary : "#ffffff"
                                }

                                MouseArea {
                                    id: followBtnMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (!modal.authBridge || !modelData.id) return
                                        if (rowItem.localFollowState === "blocked") {
                                            modal.authBridge.block_social_profile(modelData.id, false)
                                            rowItem.localFollowState = ""
                                        } else if (rowItem.localFollowState === "requested") {
                                            modal.authBridge.cancel_follow_request(modelData.id)
                                            rowItem.localFollowState = ""
                                        } else if (rowItem.localFollowState === "following") {
                                            modal.authBridge.follow_social_profile(modelData.id, false)
                                            rowItem.localFollowState = ""
                                        } else {
                                            modal.authBridge.follow_social_profile(modelData.id, true)
                                            rowItem.localFollowState = modelData.is_private ? "requested" : "following"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                Spinner {
                    anchors.centerIn: parent
                    visible: !!(modal.authBridge && modal.authBridge.social_search_busy)
                    running: visible
                    width: 24
                    height: 24
                    color: Theme.systemSecondary
                }

                Text {
                    anchors.centerIn: parent
                    width: parent.width - 32
                    visible: !(modal.authBridge && modal.authBridge.social_search_busy) && modal.parsedResults.length === 0
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: searchInput.text.trim().length > 0
                        ? Strings.t("Amuseic.Social.FindFriendsEmpty")
                        : Strings.t("Amuseic.Social.FollowMoreFriendsDesc")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemSecondary
                }
            }
        }
    }
}
