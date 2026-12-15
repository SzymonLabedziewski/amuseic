import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot SocialProfileEditorModal
Item {
    id: modal
    property bool isOpen: false
    property Item backdropSource: null
    property var authBridge: null
    property string editName: ""
    property string editHandle: ""
    property bool editPrivate: false
    property bool editHideListening: false
    property var editPlaylists: []
    property string avatarUrl: ""
    property var suggestedHandles: []
    property bool appleStoreSignedIn: false
    property var prepareCropOutputPath: null

    signal closed()
    signal nameEdited(string value)
    signal handleEdited(string value)
    signal privateChanged(bool value)
    signal hideListeningChanged(bool value)
    signal playlistToggled(int index)

    property string avatarMode: "keep"
    property string croppedAvatarPath: ""
    property bool cropperOpen: false
    property string cropSourceUrl: ""
    property real cropScale: 1.0
    property real cropOffsetX: 0
    property real cropOffsetY: 0

    readonly property string effectiveAvatarPreview: {
        if (avatarMode === "remove") return ""
        if (avatarMode === "upload" && croppedAvatarPath.length > 0) return "file://" + croppedAvatarPath
        return avatarUrl || ""
    }

    function resetCropState() {
        avatarMode = "keep"
        croppedAvatarPath = ""
        cropperOpen = false
        cropSourceUrl = ""
        cropScale = 1.0
        cropOffsetX = 0
        cropOffsetY = 0
    }

    function openAvatarPicker() {
        if (avatarFileDialogLoader.active && avatarFileDialogLoader.item) {
            avatarFileDialogLoader.item.open()
        } else {
            avatarFileDialogLoader.active = true
        }
    }

    function clampCropOffsets() {
        const vp = cropViewport.width
        const baseW = cropImage.paintedWidth > 0 ? cropImage.paintedWidth : vp
        const baseH = cropImage.paintedHeight > 0 ? cropImage.paintedHeight : vp
        const maxX = Math.max(0, (baseW * cropScale - vp) / 2)
        const maxY = Math.max(0, (baseH * cropScale - vp) / 2)
        cropOffsetX = Math.max(-maxX, Math.min(maxX, cropOffsetX))
        cropOffsetY = Math.max(-maxY, Math.min(maxY, cropOffsetY))
    }

    function commitAvatarCrop() {
        if (typeof modal.prepareCropOutputPath !== "function") return
        const outPath = String(modal.prepareCropOutputPath() || "")
        if (outPath.length === 0) return
        cropGrabTarget.grabToImage(function(res) {
            if (res && res.saveToFile(outPath)) {
                modal.croppedAvatarPath = outPath
                modal.avatarMode = "upload"
                modal.cropperOpen = false
            }
        }, Qt.size(640, 640))
    }

    onIsOpenChanged: {
        resetCropState()
        if (!isOpen) {
            socialNameField.focus = false
            socialHandleField.focus = false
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

    Loader {
        id: avatarFileDialogLoader
        active: false
        sourceComponent: FileDialog {
            title: Strings.t("Amuseic.Social.ChangePhoto")
            nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.heic)"]
            Component.onCompleted: open()
            onAccepted: {
                const urlStr = String(selectedFile || "")
                if (urlStr.length > 0) {
                    modal.cropSourceUrl = urlStr
                    modal.cropScale = 1.0
                    modal.cropOffsetX = 0
                    modal.cropOffsetY = 0
                    modal.cropperOpen = true
                }
                avatarFileDialogLoader.active = false
            }
            onRejected: {
                avatarFileDialogLoader.active = false
            }
        }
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
        onClicked: {
            if (modal.cropperOpen) {
                modal.cropperOpen = false
            } else if (!modal.authBridge || !modal.authBridge.social_busy) {
                modal.closed()
            }
        }
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    Item {
        id: dialogCard
        anchors.centerIn: parent
        width: Math.min(480, parent.width - 40)
        height: Math.min(parent.height - 80, socialEditCol.implicitHeight + 40)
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
            id: socialEditCol
            anchors.fill: parent
            anchors.margins: 20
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
                    Layout.preferredWidth: 28
                    Layout.preferredHeight: 28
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
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if (!modal.authBridge || !modal.authBridge.social_busy) modal.closed()
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 14

                ArtworkImage {
                    Layout.preferredWidth: 68
                    Layout.preferredHeight: 68
                    circular: true
                    sourceUrl: modal.effectiveAvatarPreview
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        Layout.fillWidth: true
                        text: Strings.t("FUSE.Social.Profile.Intro.Description")
                        wrapMode: Text.WordWrap
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.subheadSize
                        color: Theme.systemSecondary
                    }

                    RowLayout {
                        visible: modal.appleStoreSignedIn || modal.effectiveAvatarPreview.length > 0
                        spacing: 8

                        Rectangle {
                            visible: modal.appleStoreSignedIn
                            Layout.preferredWidth: changePhotoTxt.implicitWidth + 20
                            Layout.preferredHeight: 28
                            radius: 14
                            color: changePhotoMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                            Text {
                                id: changePhotoTxt
                                anchors.centerIn: parent
                                text: Strings.t("Amuseic.Social.ChangePhoto")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.subheadSize
                                font.weight: Font.DemiBold
                                color: Theme.systemPrimary
                            }

                            MouseArea {
                                id: changePhotoMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: modal.openAvatarPicker()
                            }
                        }

                        Rectangle {
                            visible: modal.effectiveAvatarPreview.length > 0
                            Layout.preferredWidth: removePhotoTxt.implicitWidth + 20
                            Layout.preferredHeight: 28
                            radius: 14
                            color: removePhotoMouse.containsMouse ? Theme.systemQuaternary : "transparent"
                            border.width: 1
                            border.color: Theme.navigationBorderColor

                            Text {
                                id: removePhotoTxt
                                anchors.centerIn: parent
                                text: Strings.t("Amuseic.Social.RemovePhoto")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.subheadSize
                                font.weight: Font.Medium
                                color: Theme.destructiveColor
                            }

                            MouseArea {
                                id: removePhotoMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    modal.croppedAvatarPath = ""
                                    modal.avatarMode = "remove"
                                }
                            }
                        }
                    }
                }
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

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 36
                    radius: 8
                    color: Theme.systemQuinary
                    border.width: 1
                    border.color: socialNameField.activeFocus ? Theme.accentColor : Theme.navigationBorderColor

                    TextInput {
                        id: socialNameField
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        verticalAlignment: TextInput.AlignVCenter
                        text: modal.editName
                        onTextEdited: modal.nameEdited(text)
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary
                        selectionColor: Theme.accentColor
                        selectByMouse: true
                        clip: true

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            text: Strings.t("Amuseic.Social.DisplayNamePlaceholder")
                            font: socialNameField.font
                            color: Theme.systemTertiary
                            visible: socialNameField.text.length === 0
                        }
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

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 36
                    radius: 8
                    color: Theme.systemQuinary
                    border.width: 1
                    border.color: socialHandleField.activeFocus ? Theme.accentColor : Theme.navigationBorderColor

                    TextInput {
                        id: socialHandleField
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        verticalAlignment: TextInput.AlignVCenter
                        text: modal.editHandle
                        onTextEdited: modal.handleEdited(text)
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary
                        selectionColor: Theme.accentColor
                        selectByMouse: true
                        clip: true

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            text: Strings.t("Amuseic.Social.UsernamePlaceholder")
                            font: socialHandleField.font
                            color: Theme.systemTertiary
                            visible: socialHandleField.text.length === 0
                        }
                    }
                }

                ColumnLayout {
                    visible: modal.suggestedHandles.length > 0
                    Layout.fillWidth: true
                    spacing: 4

                    Text {
                        text: Strings.t("Amuseic.Social.SuggestedUsernames")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.caption1Size
                        color: Theme.systemTertiary
                    }

                    Flow {
                        Layout.fillWidth: true
                        spacing: 6

                        Repeater {
                            model: modal.suggestedHandles
                            delegate: Rectangle {
                                required property var modelData
                                readonly property string cleanHandle: String(modelData || "").replace(/^@/, "")
                                width: handleChipTxt.implicitWidth + 16
                                height: 24
                                radius: 12
                                color: handleChipMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                                Text {
                                    id: handleChipTxt
                                    anchors.centerIn: parent
                                    text: "@" + parent.cleanHandle
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.caption1Size
                                    font.weight: Font.Medium
                                    color: Theme.systemPrimary
                                }

                                MouseArea {
                                    id: handleChipMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: modal.handleEdited(parent.cleanHandle)
                                }
                            }
                        }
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
                        Layout.preferredHeight: 34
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
                        Layout.preferredHeight: 34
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
                spacing: 12

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Social.ShowListeningTo")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                }

                // @slot Switch id=customSwitchLoader selector="SettingsModal Switch" checked=!modal.editHideListening pressed=listeningSwMouse.pressed hovered=listeningSwMouse.containsMouse slotWidth=customSwitchLoader.implicitWidth slotHeight=customSwitchLoader.implicitHeight
                Item {
                    Layout.preferredWidth: 34
                    Layout.preferredHeight: 20

                    // @style "SettingsModal Switch" selected=!modal.editHideListening radius-cap selected-border
                    Rectangle {
                        anchors.fill: parent
                        radius: 10
                        color: !modal.editHideListening ? Theme.accentColor : (Theme.isDark ? "#2dffffff" : "#24000000")
                        Behavior on color { ColorAnimation { duration: 130 } }

                        // @style "SettingsModal Switch::thumb" selected=!modal.editHideListening keep-radius
                        Rectangle {
                            width: parent.height - 4
                            height: parent.height - 4
                            radius: width / 2
                            y: 2
                            x: !modal.editHideListening ? (parent.width - width - 2) : 2
                            color: "#ffffff"
                            Behavior on x {
                                enabled: !Theme.reducedMotion
                                NumberAnimation { duration: 130; easing.type: Easing.OutCubic }
                            }
                        }
                    }

                    MouseArea {
                        id: listeningSwMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.hideListeningChanged(!modal.editHideListening)
                    }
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
                                Layout.preferredHeight: 42
                                radius: 8
                                color: plRowMouse.containsMouse ? Theme.systemQuinary : "transparent"

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    spacing: 10

                                    Rectangle {
                                        Layout.preferredWidth: 18
                                        Layout.preferredHeight: 18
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

                                    ArtworkImage {
                                        Layout.preferredWidth: 28
                                        Layout.preferredHeight: 28
                                        cornerRadius: 4
                                        sourceUrl: modelData.artwork_url || ""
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
                    Layout.preferredWidth: 88
                    Layout.preferredHeight: 32
                    radius: 8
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
                    readonly property bool busy: !!(modal.authBridge && modal.authBridge.social_busy)
                    Layout.preferredWidth: busy ? 110 : 88
                    Layout.preferredHeight: 32
                    radius: 8
                    opacity: busy ? 0.85 : 1.0
                    color: Theme.accentColor

                    Row {
                        anchors.centerIn: parent
                        spacing: 6

                        Spinner {
                            visible: parent.parent.busy
                            running: parent.parent.busy
                            width: 14
                            height: 14
                            color: "#ffffff"
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        Text {
                            text: parent.parent.busy
                                ? Strings.t("Amuseic.Social.Saving")
                                : Strings.t("Amuseic.Social.Save")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: "#ffffff"
                            anchors.verticalCenter: parent.verticalCenter
                        }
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
                                JSON.stringify(ids),
                                modal.avatarMode,
                                modal.croppedAvatarPath
                            )
                        }
                    }
                }
            }
        }

        Rectangle {
            visible: modal.cropperOpen
            anchors.fill: parent
            radius: Theme.radiusLg
            color: Theme.playerBackground
            z: 10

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

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Social.ChangePhoto")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title2Size
                    font.weight: Font.Bold
                    color: Theme.systemPrimary
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    Item {
                        id: cropViewport
                        anchors.centerIn: parent
                        width: Math.min(280, parent.width, parent.height)
                        height: width
                        clip: true

                        Item {
                            id: cropGrabTarget
                            anchors.fill: parent
                            clip: true

                            Image {
                                id: cropImage
                                anchors.centerIn: parent
                                anchors.horizontalCenterOffset: modal.cropOffsetX
                                anchors.verticalCenterOffset: modal.cropOffsetY
                                width: sourceSize.width >= sourceSize.height && sourceSize.height > 0
                                    ? cropViewport.width * (sourceSize.width / sourceSize.height)
                                    : cropViewport.width
                                height: sourceSize.height > sourceSize.width && sourceSize.width > 0
                                    ? cropViewport.height * (sourceSize.height / sourceSize.width)
                                    : cropViewport.height
                                scale: modal.cropScale
                                source: modal.cropSourceUrl
                                fillMode: Image.PreserveAspectCrop
                                smooth: true
                                mipmap: true
                                onStatusChanged: {
                                    if (status === Image.Ready) modal.clampCropOffsets()
                                }
                            }
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: width / 2
                            color: "transparent"
                            border.width: 2
                            border.color: "#ccffffff"
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                            preventStealing: true
                            property real startX: 0
                            property real startY: 0
                            property real origOffX: 0
                            property real origOffY: 0
                            onPressed: (mouse) => {
                                startX = mouse.x
                                startY = mouse.y
                                origOffX = modal.cropOffsetX
                                origOffY = modal.cropOffsetY
                            }
                            onPositionChanged: (mouse) => {
                                if (!pressed) return
                                modal.cropOffsetX = origOffX + (mouse.x - startX)
                                modal.cropOffsetY = origOffY + (mouse.y - startY)
                                modal.clampCropOffsets()
                            }
                            onWheel: (wheel) => {
                                const delta = wheel.angleDelta.y > 0 ? 0.1 : -0.1
                                modal.cropScale = Math.max(1.0, Math.min(3.0, modal.cropScale + delta))
                                modal.clampCropOffsets()
                                wheel.accepted = true
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Text {
                        text: Strings.t("Amuseic.Social.Zoom")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.caption1Size
                        font.weight: Font.DemiBold
                        color: Theme.systemSecondary
                    }

                    // @slot Slider id=customCropSlider selector="SettingsModal Slider" fraction=cropZoomCtrl.frac pressed=cropSliderMouse.pressed hovered=cropSliderMouse.containsMouse trackHeight=16 handleHeight=24 slotHeight=24
                    Item {
                        id: cropZoomCtrl
                        Layout.fillWidth: true
                        Layout.preferredHeight: 20
                        readonly property real frac: Math.max(0.0, Math.min(1.0, (modal.cropScale - 1.0) / 2.0))

                        // @style "SettingsModal Slider::track" keep-radius
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            height: 3
                            radius: 2
                            color: Theme.isDark ? "#28ffffff" : "#20000000"

                            // @style "SettingsModal Slider::track:active" keep-radius
                            Rectangle {
                                width: cropZoomCtrl.frac * parent.width
                                height: parent.height
                                radius: 2
                                color: Theme.accentColor
                            }
                        }

                        // @style "SettingsModal Slider::thumb" keep-radius
                        Rectangle {
                            x: cropZoomCtrl.frac * (parent.width - width)
                            anchors.verticalCenter: parent.verticalCenter
                            width: 14
                            height: 14
                            radius: 7
                            color: "#ffffff"
                            border.width: 1
                            border.color: "#33000000"
                        }

                        MouseArea {
                            id: cropSliderMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            function updateFromX(mx) {
                                const f = Math.max(0.0, Math.min(1.0, mx / Math.max(1, width)))
                                modal.cropScale = 1.0 + f * 2.0
                                modal.clampCropOffsets()
                            }
                            onPressed: (mouse) => updateFromX(mouse.x)
                            onPositionChanged: (mouse) => { if (pressed) updateFromX(mouse.x) }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Item { Layout.fillWidth: true }

                    Rectangle {
                        Layout.preferredWidth: 88
                        Layout.preferredHeight: 32
                        radius: 8
                        color: cropCancelMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("ASE.Web.Music.Cancel")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.Medium
                            color: Theme.systemPrimary
                        }

                        MouseArea {
                            id: cropCancelMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.cropperOpen = false
                        }
                    }

                    Rectangle {
                        Layout.preferredWidth: 88
                        Layout.preferredHeight: 32
                        radius: 8
                        color: Theme.accentColor

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("ASE.Web.Music.Done")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: "#ffffff"
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.commitAvatarCrop()
                        }
                    }
                }
            }
        }
    }
}
