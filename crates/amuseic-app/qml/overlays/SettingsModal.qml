import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Basic as Basic
import QtQuick.Layouts
import QtQuick.Effects
import "../singletons"
import "../components"
import "./settings"

// @slot SettingsModal appBridge=root.appBridge
Item {
    id: root
    anchors.fill: parent
    z: Theme.zModal
    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0

    property bool isOpen: false
    property var appBridge: null
    property Item backdropSource: null
    property string currentStorefront: "us"
    property string currentLanguage: "en-GB"
    property bool isAuthenticated: false
    property string userDisplayName: ""
    property bool drmLoaded: false
    property string audioQuality: "aac"
    property bool castFfmpegAvailable: false
    property bool singAvailable: false
    property bool singDownloading: false
    property real singDownloadProgress: 0.0
    property string singStatus: Strings.t("Amuseic.Settings.Audio.SingDefaultStatus")
    property string singBackend: "onnx_gpu"
    property string singModel: "htdemucs"
    property string discordRpcStatus: "Disabled"
    property string lastfmStatus: "Disabled"
    property string listenbrainzStatus: "Disabled"
    property string wrapperStatus: "Not configured"
    property bool appleStoreSignedIn: false
    property string appleStoreStatus: "Not signed in"
    property bool appleStoreNeeds2fa: false
    property string appleStoreDeviceInfo: "No local virtual device provisioned"
    property bool appleStoreHasDevice: false
    property bool appleStoreDeviceLimit: false
    property string lastfmPendingToken: ""
    property string currentTrackTitle: ""
    property string currentTrackArtist: ""
    property string currentTrackAlbum: ""
    property string currentTrackArtwork: ""
    property string activeSection: "general"
    property string cacheFeedback: ""
    property var offlineStats: ({})
    property string offlineStatusMessage: ""
    property bool singTechnicalExpanded: false
    property bool discordAdvancedExpanded: false
    property bool lyricsPromptsExpanded: false
    property bool showGeminiKey: false
    property bool showOpenRouterKey: false
    property bool showDeepLKey: false
    property string lyricsCacheFeedback: ""

    property bool scaleRestartRequired: false
    property bool restartDialogOpen: false
    signal closeRequested()
    signal restartRequested()
    signal revertScaleRequested()
    signal openLocaleRequested()
    signal notificationSettingsChanged(bool artistsAndShows, bool friends)
    signal openAccountRequested()
    signal integrationsChanged()
    signal appleStoreSignInRequested(string email, string password)
    signal appleStoreSubmit2faRequested(string code)
    signal appleStoreSignOutRequested()
    signal appleStoreDeauthorizeRequested()
    signal appleStoreManageDevicesRequested()
    signal startLastfmAuthRequested(string apiKey, string apiSecret)
    signal completeLastfmAuthRequested(string apiKey, string apiSecret, string token)
    signal disconnectLastfmRequested()
    signal validateListenbrainzTokenRequested(string token)
    signal disconnectListenbrainzRequested()
    signal audioQualitySelected(string quality)
    signal enableSingRequested()
    signal disableSingRequested(bool deleteCache)
    signal singBackendSelected(string backend)
    signal singModelSelected(string model)
    signal clearLyricsCacheRequested()
    signal clearCacheRequested()
    signal songCacheSettingsChanged(bool enabled, int maxMb)
    signal clearSongCacheRequested()
    signal clearAllOfflineDownloadsRequested()
    signal verifyOfflineLeaseRequested()

    function formatBytes(bytes) {
        const n = Number(bytes) || 0
        if (n < 1024) return n + " B"
        if (n < 1024 * 1024) return (n / 1024).toFixed(1) + " KB"
        if (n < 1024 * 1024 * 1024) return (n / (1024 * 1024)).toFixed(1) + " MB"
        return (n / (1024 * 1024 * 1024)).toFixed(2) + " GB"
    }

    // @style-prop SettingsModal background
    readonly property color sheetBg: Theme.increasedContrast
        ? (Theme.isDark ? "#242428" : "#f5f5f7")
        : (Theme.isDark ? "#e6242428" : "#f2f5f5f7")
    // @style-prop "SettingsModal > .sidebar" background
    readonly property color railBg: Theme.increasedContrast
        ? (Theme.isDark ? "#1d1d21" : "#ececf0")
        : (Theme.isDark ? "#eb1d1d21" : "#f2ececf0")
    // @style-prop "SettingsModal > .group" background
    readonly property color groupBg: Theme.isDark ? "#0dffffff" : "#ffffff"
    // @style-prop "SettingsModal > .group" borderColor
    readonly property color groupBorder: Theme.isDark ? "#16ffffff" : "#12000000"
    // @style-prop "SettingsModal > .divider" background
    readonly property color rowDivider: Theme.isDark ? "#12ffffff" : "#0e000000"

    function open(section) {
        if (section && section.length > 0) activeSection = section
        isOpen = true
    }

    function close() {
        if (scaleRestartRequired && !restartDialogOpen) {
            restartDialogOpen = true
            return
        }
        restartDialogOpen = false
        isOpen = false
        closeRequested()
    }

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    // @style SettingsModal::backdrop
    Rectangle {
        anchors.fill: parent
        color: Theme.isDark ? "#88000000" : "#44000000"

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
            onClicked: root.close()
        }
        WheelHandler {
            acceptedDevices: PointerDevice.AllDevices
            onWheel: (wheel) => { wheel.accepted = true }
        }
    }

    Item {
        id: sheet
        anchors.centerIn: parent
        width: Math.min(680, parent.width - 40)
        height: Math.min(520, parent.height - 64)
        scale: root.isOpen ? 1.0 : 0.97

        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        // @style-prop SettingsModal borderRadius
        readonly property int modalRadius: 12

        Rectangle {
            id: sheetMask
            anchors.fill: parent
            radius: sheet.modalRadius
            visible: false
            layer.enabled: root.visible
        }

        // @style SettingsModal kind=shadow keep-radius
        RectShadow {
            visible: true
            radius: sheet.modalRadius
            offsetX: 0
            offsetY: 10
            blur: 40
            spread: 0
            color: "#66000000"
            hollow: true
        }

        // @style SettingsModal kind=backdrop blur-default=0.95 keep-radius
        GlassBackdrop {
            anchors.fill: parent
            visible: !Theme.increasedContrast && root.backdropSource !== null
            sourceItem: root.backdropSource
            live: root.visible && !Theme.increasedContrast && root.backdropSource !== null
            blurStrength: 0.95
            saturation: 1.15
            downscale: 2.0
            cornerRadius: sheet.modalRadius
            sourceRect: {
                if (!root.backdropSource) return Qt.rect(0, 0, 1, 1)
                const bw = root.backdropSource.width
                const bh = root.backdropSource.height
                if (bw <= 0 || bh <= 0) return Qt.rect(0, 0, 1, 1)
                const srcOffsetY = root.backdropSource.parent ? root.backdropSource.parent.y : 0
                return Qt.rect(
                    Math.max(0, Math.min(bw - 1, sheet.x)),
                    Math.max(0, Math.min(bh - 1, sheet.y - srcOffsetY)),
                    Math.max(1, sheet.width),
                    Math.max(1, sheet.height)
                )
            }
        }

        Item {
            anchors.fill: parent
            layer.enabled: root.visible
            layer.effect: MultiEffect {
                maskEnabled: true
                maskSource: sheetMask
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                hoverEnabled: true
            }

            RowLayout {
                anchors.fill: parent
                spacing: 0

                Rectangle {
                    Layout.preferredWidth: sheet.width < 520 ? 144 : 180
                    Layout.fillHeight: true
                    color: root.railBg

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        anchors.topMargin: 14
                        anchors.bottomMargin: 12
                        spacing: 2

                        Text {
                            text: Strings.t("ASE.Web.Platform.Shared.AccountMenu.Settings")
                            font.family: Typography.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            color: Theme.systemTertiary
                            Layout.leftMargin: 8
                            Layout.bottomMargin: 6
                        }

                        NavTab { label: Strings.t("Amuseic.Settings.Nav.General"); sectionId: "general"; iconSource: "qrc:/icons/settings.svg" }
                        NavTab { label: Strings.t("Amuseic.Settings.Nav.Playback"); sectionId: "audio"; iconSource: "qrc:/icons/play.svg" }
                        NavTab { label: Strings.t("Amuseic.Settings.Nav.Equalizer"); sectionId: "eq"; iconSource: "qrc:/icons/volume.svg" }
                        NavTab { label: Strings.t("ASE.Web.Music.MediaComponents.Lyrics.Header"); sectionId: "lyrics"; iconSource: "qrc:/icons/lyrics.svg" }
                        NavTab { label: Strings.t("Amuseic.Settings.Nav.Appearance"); sectionId: "appearance"; iconSource: "qrc:/icons/app-icon.svg" }
                        NavTab { label: Strings.t("Amuseic.Settings.Nav.Integrations"); sectionId: "integrations"; iconSource: "qrc:/icons/link.svg" }
                        NavTab { label: Strings.t("Amuseic.Settings.Nav.Advanced"); sectionId: "advanced"; iconSource: "qrc:/icons/folder.svg" }

                        Item { Layout.fillHeight: true }

                        Item {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 26

                            Text {
                                anchors.left: parent.left
                                anchors.leftMargin: 8
                                anchors.verticalCenter: parent.verticalCenter
                                text: Strings.t("Amuseic.Settings.ResetToDefaults")
                                font.family: Typography.fontFamily
                                font.pixelSize: 12
                                color: resetMouse.containsMouse ? Theme.systemPrimary : Theme.systemTertiary
                            }

                            MouseArea {
                                id: resetMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Theme.resetDefaults()
                            }
                        }
                    }

                    Rectangle {
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.right: parent.right
                        width: 1
                        color: root.rowDivider
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    color: root.sheetBg

                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 0

                        Item {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 46

                            Text {
                                anchors.left: parent.left
                                anchors.leftMargin: 20
                                anchors.verticalCenter: parent.verticalCenter
                                text: {
                                    if (root.activeSection === "audio") return Strings.t("Amuseic.Settings.Nav.Playback")
                                    if (root.activeSection === "eq") return Strings.t("Amuseic.Settings.Nav.Equalizer")
                                    if (root.activeSection === "lyrics") return Strings.t("ASE.Web.Music.MediaComponents.Lyrics.Header")
                                    if (root.activeSection === "appearance") return Strings.t("Amuseic.Settings.Nav.Appearance")
                                    if (root.activeSection === "integrations") return Strings.t("Amuseic.Settings.Nav.Integrations")
                                    if (root.activeSection === "advanced") return Strings.t("Amuseic.Settings.Nav.Advanced")
                                    return Strings.t("Amuseic.Settings.Nav.General")
                                }
                                font.family: Typography.fontFamily
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                                color: Theme.systemPrimary
                            }

                            Rectangle {
                                anchors.right: parent.right
                                anchors.rightMargin: 14
                                anchors.verticalCenter: parent.verticalCenter
                                width: 24
                                height: 24
                                radius: 12
                                color: closeMouse.containsMouse ? Theme.systemQuaternary : "transparent"

                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 10
                                    height: 10
                                    iconWidth: 10
                                    iconHeight: 10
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

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 1
                                color: root.rowDivider
                            }
                        }

                        Flickable {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            contentWidth: width
                            contentHeight: bodyCol.implicitHeight + 36
                            clip: true

                            ScrollBar.vertical: Basic.ScrollBar {
                                id: settingsVScrollBar
                                policy: Basic.ScrollBar.AsNeeded
                                hoverEnabled: true
                                topPadding: 8
                                bottomPadding: 12
                                rightPadding: 4
                                leftPadding: 2
                                background: Item {}
                                contentItem: Rectangle {
                                    implicitWidth: (settingsVScrollBar.hovered || settingsVScrollBar.pressed) ? 7 : 5
                                    implicitHeight: 36
                                    radius: width * 0.5
                                    color: Theme.isDark
                                        ? (settingsVScrollBar.pressed ? "#a6ffffff" : (settingsVScrollBar.hovered ? "#7affffff" : "#4dffffff"))
                                        : (settingsVScrollBar.pressed ? "#8c000000" : (settingsVScrollBar.hovered ? "#66000000" : "#38000000"))
                                    opacity: (settingsVScrollBar.active || settingsVScrollBar.hovered || settingsVScrollBar.pressed) ? 1.0 : 0.0
                                    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                                    Behavior on implicitWidth { NumberAnimation { duration: 120 } }
                                }
                            }

                            ColumnLayout {
                                id: bodyCol
                                x: 20
                                y: 16
                                width: parent.width - 40
                                spacing: 12

                                SettingsGeneralSection { modal: root }
                                SettingsAudioSection { modal: root }
                                SettingsEqSection { modal: root }
                                SettingsLyricsSection { modal: root }
                                SettingsAppearanceSection { modal: root }
                                SettingsIntegrationsSection { modal: root }
                                SettingsAdvancedSection { modal: root }
                            }
                        }
                    }
                }
            }
        }

        // @style SettingsModal keep-radius skip-transparent
        Rectangle {
            anchors.fill: parent
            radius: sheet.modalRadius
            color: "transparent"
            border.width: 1
            border.color: Theme.isDark ? "#26ffffff" : "#1f000000"
        }
    }


    // @style "SettingsModal > .sidebar > .item" selected=selected hover=tabM.containsMouse radius-cap
    component NavTab: Rectangle {
        property string label: ""
        property string sectionId: ""
        property string iconSource: ""
        readonly property bool selected: root.activeSection === sectionId
        Layout.fillWidth: true
        Layout.preferredHeight: 30
        radius: 6
        color: selected
            ? (Theme.isDark ? "#24ffffff" : "#14000000")
            : (tabM.containsMouse ? (Theme.isDark ? "#10ffffff" : "#08000000") : "transparent")

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 10
            anchors.rightMargin: 8
            spacing: 8

            // @style "SettingsModal > .sidebar > .item" kind=icon selected=selected
            SvgIcon {
                visible: iconSource.length > 0
                width: 15
                height: 15
                iconWidth: 15
                iconHeight: 15
                source: iconSource
                iconColor: selected ? Theme.accentColor : Theme.systemSecondary
            }

            // @style "SettingsModal > .sidebar > .item" kind=text selected=selected
            Text {
                Layout.fillWidth: true
                text: label
                font.family: Typography.fontFamily
                font.pixelSize: 13
                font.weight: selected ? Font.DemiBold : Font.Normal
                color: selected ? Theme.systemPrimary : Theme.systemSecondary
                elide: Text.ElideRight
            }
        }

        MouseArea {
            id: tabM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.activeSection = sectionId
        }
    }

    Rectangle {
        visible: root.restartDialogOpen
        anchors.fill: parent
        z: 100
        color: "#aa000000"

        MouseArea {
            anchors.fill: parent
            onClicked: {}
        }

        Rectangle {
            width: Math.min(380, parent.width - 32)
            height: dialogCol.implicitHeight + 36
            anchors.centerIn: parent
            radius: 14
            color: "#1e1e22"
            border.width: 1
            border.color: "#3a3a42"

            ColumnLayout {
                id: dialogCol
                anchors.fill: parent
                anchors.margins: 18
                spacing: 12

                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: Strings.t("Amuseic.Settings.Appearance.UiScaleRestartTitle")
                    font.family: Typography.fontFamily
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    color: "#ffffff"
                }

                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: Strings.t("Amuseic.Settings.Appearance.UiScaleRestartBody").replace("{scale}", Math.round(Theme.uiScale * 100))
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    color: "#c8c8d0"
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Item { Layout.fillWidth: true }

                    Rectangle {
                        height: 30
                        width: revertText.implicitWidth + 20
                        radius: 8
                        color: revertMouse.containsMouse ? "#383840" : "#2c2c34"
                        Text {
                            id: revertText
                            anchors.centerIn: parent
                            text: Strings.t("Amuseic.Settings.Appearance.UiScaleRevert")
                            font.family: Typography.fontFamily
                            font.pixelSize: 12
                            color: "#ffffff"
                        }
                        MouseArea {
                            id: revertMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.revertScaleRequested()
                                root.restartDialogOpen = false
                                root.isOpen = false
                                root.closeRequested()
                            }
                        }
                    }

                    Rectangle {
                        height: 30
                        width: restartText.implicitWidth + 20
                        radius: 8
                        color: restartMouse.containsMouse ? "#fa586a" : "#fa2d48"
                        Text {
                            id: restartText
                            anchors.centerIn: parent
                            text: Strings.t("Amuseic.Settings.Appearance.UiScaleRestartNow")
                            font.family: Typography.fontFamily
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                            color: "#ffffff"
                        }
                        MouseArea {
                            id: restartMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Theme.saveSettings()
                                root.restartRequested()
                            }
                        }
                    }
                }
            }
        }
    }
}
