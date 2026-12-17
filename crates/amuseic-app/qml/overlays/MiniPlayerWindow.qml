import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import QtQuick.Window
import "../singletons"
import "../components"
import com.amuseic.lyrics 1.0

Window {
    id: miniWin
    objectName: "amuseicMiniPlayerWindow"
    readonly property bool amuseicDarkAppearance: Theme.isDark
    readonly property bool expanded: paneMode !== "compact"
    width: 344
    height: expanded ? 520 : 178
    minimumWidth: 344
    maximumWidth: 344
    minimumHeight: expanded ? 520 : 178
    maximumHeight: expanded ? 520 : 178
    flags: Qt.Window | Qt.FramelessWindowHint | (Theme.miniPlayerOnTop ? Qt.WindowStaysOnTopHint : 0)
    color: "transparent"
    title: Strings.t("Amuseic.MiniPlayer.Title")

    property var appBridge: null
    property var playerBridge: null
    property var lyricsBridge: null
    property bool isAuthenticated: false
    property var userPlaylists: []
    property var pinsList: []
    property var downloadedIds: []
    property var downloadingIds: []

    function syncNativeBackdrop() {
        if (!visible || !appBridge || typeof appBridge.configure_window !== "function") return
        appBridge.configure_window()
        Qt.callLater(function() {
            if (miniWin.visible && miniWin.appBridge && typeof miniWin.appBridge.configure_window === "function") {
                miniWin.appBridge.configure_window()
            }
        })
    }

    onVisibleChanged: {
        if (visible) {
            syncNativeBackdrop()
        } else {
            miniContextMenu.close()
            miniContextWindow.visible = false
        }
    }
    onHeightChanged: syncNativeBackdrop()
    onFlagsChanged: syncNativeBackdrop()
    onAmuseicDarkAppearanceChanged: syncNativeBackdrop()
    property string paneMode: "compact"
    property bool showVolumeBar: false
    property bool isScrubbing: false
    property real scrubFraction: 0.0

    signal restoreMainRequested()
    signal contextActionTriggered(string actionId, var item, var extra)

    function openMiniContextMenu(payload, gx, gy) {
        const scrX = miniWin.screen ? miniWin.screen.virtualX : 0
        const scrY = miniWin.screen ? miniWin.screen.virtualY : 0
        const scrW = miniWin.screen ? miniWin.screen.width : 1920
        const scrH = miniWin.screen ? miniWin.screen.height : 1080
        const pad = miniContextMenu.edgeMargin
        miniContextMenu.targetItem = payload || ({})
        miniContextMenu.playerBarActions = true
        const desiredH = Math.ceil(miniContextMenu.contentHeightEstimate) + pad * 2
        const winH = Math.max(320, Math.min(scrH - 24, desiredH))
        const winW = 530
        miniContextWindow.width = winW
        miniContextWindow.height = winH
        // Prefer placing the main menu on the left side of the popup window if there is room
        // on screen for the submenu to open to the right; otherwise place it on the right.
        const preferRightSub = (gx + winW - pad) <= (scrX + scrW - 8)
        const targetX = preferRightSub ? Math.round(gx - pad) : Math.round(gx - (winW - 248 - pad))
        miniContextWindow.x = Math.max(scrX + 4, Math.min(targetX, scrX + scrW - winW - 4))
        miniContextWindow.y = Math.max(scrY + 4, Math.min(Math.round(gy - pad), scrY + scrH - winH - 4))
        miniContextWindow.visible = true
        miniWin.syncNativeBackdrop()
        miniContextWindow.raise()
        miniContextWindow.requestActivate()
        miniContextMenu.openAt(payload, gx, gy, true)
    }

    readonly property bool hasTrack: playerBridge ? playerBridge.has_track : false
    readonly property string trackTitle: playerBridge ? (playerBridge.track_title || "Not Playing") : "Not Playing"
    readonly property bool trackIsExplicit: playerBridge ? playerBridge.track_is_explicit : false
    readonly property string trackArtist: playerBridge ? (playerBridge.track_artist || "") : ""
    readonly property string trackAlbum: playerBridge ? (playerBridge.track_album || "") : ""
    readonly property string subtitleText: {
        if (trackArtist.length > 0 && trackAlbum.length > 0) return trackArtist + " — " + trackAlbum
        return trackArtist.length > 0 ? trackArtist : trackAlbum
    }
    readonly property string artworkUrl: playerBridge ? (playerBridge.track_artwork_url || "") : ""
    readonly property int posMs: playerBridge ? playerBridge.position_ms : 0
    readonly property int durMs: playerBridge ? playerBridge.duration_ms : 0
    readonly property bool isLiveStream: playerBridge ? (playerBridge.track_kind === "stations" && durMs <= 0) : false
    readonly property bool isRadioEpisode: playerBridge ? ((playerBridge.track_kind === "stations" && durMs > 0) || playerBridge.track_kind === "uploaded-audios" || playerBridge.track_kind === "station-events") : false
    readonly property bool isPlaying: playerBridge ? playerBridge.is_playing : false
    readonly property bool isLoading: playerBridge ? playerBridge.is_loading : false
    readonly property bool isShuffled: playerBridge ? playerBridge.is_shuffled : false
    readonly property int repeatMode: playerBridge ? playerBridge.repeat_mode : 0
    readonly property real progressFrac: isScrubbing
        ? scrubFraction
        : Math.max(0.0, Math.min(1.0, playerBridge ? playerBridge.progress : 0.0))
    readonly property int displayedPosMs: isScrubbing ? Math.round(durMs * scrubFraction) : posMs
    readonly property real volLevel: playerBridge ? Math.max(0.0, Math.min(1.0, playerBridge.is_muted ? 0.0 : playerBridge.volume)) : 0.7

    readonly property var _parsedQueue: {
        if (!miniWin.visible) return []
        const raw = playerBridge ? (playerBridge.queue_json || "[]") : "[]"
        try {
            const arr = JSON.parse(raw)
            return Array.isArray(arr) ? arr : []
        } catch (e) {
            return []
        }
    }

    readonly property var upcomingQueue: {
        if (!miniWin.visible) return []
        const arr = miniWin._parsedQueue
        const start = playerBridge && playerBridge.current_index >= 0 ? playerBridge.current_index + 1 : 0
        const out = []
        for (let i = start; i < arr.length; i++) out.push({ queueIndex: i, item: arr[i] })
        return out
    }

    function formatMiniTime(ms) {
        const total = Math.max(0, Math.floor(ms / 1000))
        const m = Math.floor(total / 60)
        const s = total % 60
        return m + "." + (s < 10 ? "0" : "") + s
    }

    // @slot MiniPlayerWindow
    Rectangle {
        id: card
        anchors.fill: parent
        anchors.margins: 0
        // @style-prop MiniPlayerWindow borderRadius
        radius: 18
        clip: true
        // @style-prop MiniPlayerWindow background
        color: Theme.increasedContrast
            ? (Theme.isDark ? "#18181c" : "#f5f5f7")
            : (Qt.platform.os === "osx"
                ? (Theme.isDark ? "#6618181c" : "#78f7f7fa")
                : (Theme.isDark ? "#7818181c" : "#85f7f7fa"))
        // @style-prop MiniPlayerWindow borderWidth
        border.width: 1
        // @style-prop MiniPlayerWindow borderColor
        border.color: Theme.isDark ? "#29ffffff" : "#22000000"

        Item {
            anchors.fill: parent
            visible: !Theme.increasedContrast && miniWin.artworkUrl.length > 0
            opacity: Theme.isDark ? 0.24 : 0.14
            clip: true

            Image {
                id: miniBgArt
                anchors.fill: parent
                source: miniWin.artworkUrl
                sourceSize: Qt.size(160, 160)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                visible: false
            }

            MultiEffect {
                id: miniBgBlurPass
                width: Math.max(1, Math.round(parent.width / 2))
                height: Math.max(1, Math.round(parent.height / 2))
                smooth: true
                source: miniBgArt
                autoPaddingEnabled: false
                blurEnabled: true
                blur: 1.0
                blurMax: 40
                saturation: Theme.glassSaturation
                transform: Scale {
                    xScale: miniBgBlurPass.width > 0 ? miniBgBlurPass.parent.width / miniBgBlurPass.width : 1
                    yScale: miniBgBlurPass.height > 0 ? miniBgBlurPass.parent.height / miniBgBlurPass.height : 1
                }
            }
        }

        readonly property bool showHoverToolbar: cardHover.hovered
        readonly property color fgPrimary: Theme.isDark ? "#f5ffffff" : "#eb141417"
        readonly property color fgSecondary: Theme.isDark ? "#adffffff" : "#85141417"
        readonly property color pillBg: Theme.isDark ? "#24ffffff" : "#26000000"
        readonly property color pillBorder: Theme.isDark ? "#22ffffff" : "#1a000000"

        HoverHandler {
            id: cardHover
        }

        DragHandler {
            target: null
            onActiveChanged: if (active) miniWin.startSystemMove()
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 16
            anchors.topMargin: 14
            anchors.bottomMargin: 14
            spacing: 10

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 48

                RowLayout {
                    anchors.fill: parent
                    spacing: 12
                    opacity: card.showHoverToolbar ? 0.0 : 1.0
                    visible: opacity > 0.01
                    Behavior on opacity { NumberAnimation { duration: 140 } }

                    ArtworkImage {
                        Layout.preferredWidth: 48
                        Layout.preferredHeight: 48
                        cornerRadius: 8
                        sourceUrl: miniWin.artworkUrl
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignVCenter
                        spacing: 2

                        Item {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.max(miniTitleTxt.implicitHeight, 16)
                            clip: true

                            Text {
                                id: miniTitleTxt
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.min(implicitWidth, Math.max(0, parent.width - (miniExplicitBadge.visible ? 20 : 0)))
                                text: miniWin.trackTitle
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: 16
                                font.weight: Font.DemiBold
                                color: card.fgPrimary
                            }

                            Rectangle {
                                id: miniExplicitBadge
                                visible: miniWin.trackIsExplicit && miniWin.hasTrack
                                anchors.left: miniTitleTxt.right
                                anchors.leftMargin: 6
                                anchors.verticalCenter: parent.verticalCenter
                                width: 14
                                height: 14
                                radius: 3
                                color: card.fgSecondary

                                Text {
                                    anchors.centerIn: parent
                                    text: "E"
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 9
                                    font.weight: Font.Bold
                                    color: Theme.isDark ? "#d9000000" : "#f2ffffff"
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            visible: miniWin.subtitleText.length > 0
                            text: miniWin.subtitleText
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: 13
                            color: card.fgSecondary
                        }
                    }
                }

                RowLayout {
                    anchors.fill: parent
                    spacing: 8
                    opacity: card.showHoverToolbar ? 1.0 : 0.0
                    visible: opacity > 0.01
                    Behavior on opacity { NumberAnimation { duration: 140 } }

                    Rectangle {
                        Layout.alignment: Qt.AlignVCenter
                        height: 30
                        width: winCtrlRow.implicitWidth + 10
                        radius: 15
                        color: card.pillBg
                        border.width: 1; border.color: card.pillBorder

                        Row {
                            id: winCtrlRow
                            anchors.centerIn: parent
                            spacing: 4

                            Rectangle {
                                width: 26; height: 24; radius: 12
                                color: miniCloseM.containsMouse ? "#ccdc2626" : "transparent"
                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 12; height: 12; iconWidth: 12; iconHeight: 12
                                    source: "qrc:/icons/close.svg"
                                    iconColor: miniCloseM.containsMouse ? "#ffffff" : card.fgPrimary
                                }
                                MouseArea {
                                    id: miniCloseM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        miniWin.paneMode = "compact"
                                        miniWin.visible = false
                                    }
                                }
                            }

                            Rectangle {
                                width: 26; height: 24; radius: 12
                                color: miniExpandM.containsMouse ? "#20000000" : "transparent"
                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 12; height: 12; iconWidth: 12; iconHeight: 12
                                    source: "qrc:/icons/expand.svg"
                                    iconColor: card.fgPrimary
                                }
                                MouseArea {
                                    id: miniExpandM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        miniWin.visible = false
                                        miniWin.restoreMainRequested()
                                    }
                                }
                            }

                            Rectangle {
                                width: 26; height: 24; radius: 12
                                color: Theme.miniPlayerOnTop ? Theme.accentColor : (miniPinM.containsMouse ? "#20000000" : "transparent")
                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 12; height: 12; iconWidth: 12; iconHeight: 12
                                    source: "qrc:/icons/pin.svg"
                                    iconColor: Theme.miniPlayerOnTop ? "#ffffff" : card.fgPrimary
                                }
                                MouseArea {
                                    id: miniPinM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Theme.miniPlayerOnTop = !Theme.miniPlayerOnTop
                                }
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    Rectangle {
                        id: miniMoreBtn
                        Layout.alignment: Qt.AlignVCenter
                        width: 30; height: 30; radius: 15
                        color: miniMoreM.containsMouse ? (Theme.isDark ? "#38ffffff" : "#ccf5f2ef") : card.pillBg
                        border.width: 1; border.color: card.pillBorder

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 14; height: 14; iconWidth: 14; iconHeight: 14
                            source: "qrc:/icons/more.svg"
                            iconColor: card.fgPrimary
                        }

                        MouseArea {
                            id: miniMoreM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (!miniWin.playerBridge || !miniWin.hasTrack) return
                                const pt = miniMoreBtn.mapToGlobal(miniMoreBtn.width / 2, miniMoreBtn.height)
                                miniWin.openMiniContextMenu({
                                    id: miniWin.playerBridge.track_id,
                                    kind: miniWin.playerBridge.track_kind || "songs",
                                    title: miniWin.trackTitle,
                                    artist_name: miniWin.trackArtist,
                                    album_name: miniWin.trackAlbum,
                                    artwork_url: miniWin.artworkUrl,
                                    artist_id: miniWin.playerBridge.track_artist_id,
                                    album_id: miniWin.playerBridge.track_album_id,
                                    is_favorited: !!miniWin.playerBridge.track_is_favorited
                                }, pt.x, pt.y)
                            }
                        }
                    }

                    Rectangle {
                        Layout.alignment: Qt.AlignVCenter
                        height: 30
                        width: pillRow.implicitWidth + 10
                        radius: 15
                        color: card.pillBg
                        border.width: 1; border.color: card.pillBorder

                        Row {
                            id: pillRow
                            anchors.centerIn: parent
                            spacing: 4

                            Rectangle {
                                width: 30; height: 24; radius: 12
                                color: miniWin.paneMode === "lyrics" ? Theme.accentColor : (miniLyM.containsMouse ? "#20000000" : "transparent")
                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 14; height: 14; iconWidth: 14; iconHeight: 14
                                    source: miniWin.paneMode === "lyrics" ? "qrc:/icons/lyrics-filled.svg" : "qrc:/icons/lyrics.svg"
                                    iconColor: miniWin.paneMode === "lyrics" ? "#ffffff" : card.fgPrimary
                                }
                                MouseArea {
                                    id: miniLyM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: miniWin.paneMode = (miniWin.paneMode === "lyrics") ? "compact" : "lyrics"
                                }
                            }

                            Rectangle {
                                width: 30; height: 24; radius: 12
                                color: miniWin.paneMode === "queue" ? Theme.accentColor : (miniQM.containsMouse ? "#20000000" : "transparent")
                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 14; height: 14; iconWidth: 14; iconHeight: 14
                                    source: "qrc:/icons/queue.svg"
                                    iconColor: miniWin.paneMode === "queue" ? "#ffffff" : card.fgPrimary
                                }
                                MouseArea {
                                    id: miniQM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: miniWin.paneMode = (miniWin.paneMode === "queue") ? "compact" : "queue"
                                }
                            }

                            Rectangle {
                                width: 30; height: 24; radius: 12
                                color: miniWin.showVolumeBar ? Theme.accentColor : (miniVolM.containsMouse ? "#20000000" : "transparent")
                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 14; height: 14; iconWidth: 14; iconHeight: 14
                                    source: (miniWin.playerBridge && miniWin.playerBridge.is_muted) ? "qrc:/icons/volume-mute.svg" : "qrc:/icons/volume.svg"
                                    iconColor: miniWin.showVolumeBar ? "#ffffff" : card.fgPrimary
                                }
                                MouseArea {
                                    id: miniVolM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: miniWin.showVolumeBar = !miniWin.showVolumeBar
                                }
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Item {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 12

                    Rectangle {
                        id: miniTrackBg
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 5
                        radius: 2.5
                        color: Theme.isDark ? "#28ffffff" : "#22000000"
                        clip: true

                        Rectangle {
                            width: Math.max(miniWin.progressFrac > 0 ? 5 : 0, parent.width * miniWin.progressFrac)
                            height: parent.height
                            radius: 2.5
                            color: Theme.isDark ? "#b3ffffff" : "#8c141417"
                        }

                        Rectangle {
                            id: miniShimmerSweep
                            visible: miniWin.isLoading && parent.width > 0
                            width: Math.max(56, parent.width * 0.72)
                            height: parent.height
                            radius: 2.5
                            y: 0
                            x: Theme.reducedMotion ? ((parent.width - width) * 0.5) : -width
                            readonly property color shimmerPeak: Theme.isDark ? "#d9ffffff" : "#80141417"
                            readonly property color shimmerEdge: Theme.isDark ? "#00ffffff" : "#00141417"
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0.0; color: miniShimmerSweep.shimmerEdge }
                                GradientStop { position: 0.35; color: miniShimmerSweep.shimmerPeak }
                                GradientStop { position: 0.65; color: miniShimmerSweep.shimmerPeak }
                                GradientStop { position: 1.0; color: miniShimmerSweep.shimmerEdge }
                            }

                            NumberAnimation on x {
                                running: miniWin.isLoading && miniWin.visible && !Theme.reducedMotion
                                from: -miniShimmerSweep.width
                                to: miniTrackBg.width
                                duration: 1500
                                easing.type: Easing.InOutSine
                                loops: Animation.Infinite
                            }
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: miniWin.hasTrack && miniWin.durMs > 0
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onPressed: (mouse) => {
                            miniWin.isScrubbing = true
                            miniWin.scrubFraction = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                        }
                        onPositionChanged: (mouse) => {
                            if (miniWin.isScrubbing) {
                                miniWin.scrubFraction = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                            }
                        }
                        onReleased: {
                            if (miniWin.isScrubbing && miniWin.playerBridge) {
                                miniWin.playerBridge.seek_fraction(miniWin.scrubFraction)
                            }
                            miniWin.isScrubbing = false
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true

                    Text {
                        text: miniWin.formatMiniTime(miniWin.displayedPosMs)
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: card.fgSecondary
                    }

                    Item { Layout.fillWidth: true }

                    Text {
                        text: miniWin.durMs > 0
                            ? ("−" + miniWin.formatMiniTime(Math.max(0, miniWin.durMs - miniWin.displayedPosMs)))
                            : "−0.00"
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: card.fgSecondary
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 2

                MiniTransportBtn {
                    iconSource: "qrc:/icons/shuffle.svg"
                    iconSize: 17
                    enabled: !miniWin.isRadioEpisode && !miniWin.isLiveStream
                    opacity: enabled ? 1.0 : 0.3
                    iconColor: (enabled && miniWin.isShuffled) ? Theme.accentColor : card.fgSecondary
                    onClicked: if (miniWin.playerBridge) miniWin.playerBridge.toggle_shuffle()
                }

                Item { Layout.fillWidth: true }

                MiniTransportBtn {
                    iconSource: miniWin.isRadioEpisode ? "qrc:/icons/seek-back-30.svg" : "qrc:/icons/previous.svg"
                    iconSize: miniWin.isRadioEpisode ? 24 : 22
                    enabled: !miniWin.isLiveStream
                    opacity: enabled ? 1.0 : 0.3
                    iconColor: card.fgPrimary
                    onClicked: {
                        if (!miniWin.playerBridge) return
                        if (miniWin.isRadioEpisode) {
                            miniWin.playerBridge.seek_ms(Math.max(0, miniWin.posMs - 30000))
                        } else {
                            miniWin.playerBridge.previous_track()
                        }
                    }
                }

                Item { Layout.fillWidth: true }

                MiniTransportBtn {
                    iconSource: miniWin.isPlaying ? "qrc:/icons/pause.svg" : "qrc:/icons/play.svg"
                    iconSize: 28
                    btnSize: 38
                    triggerOnPress: true
                    iconColor: card.fgPrimary
                    onClicked: if (miniWin.playerBridge) miniWin.playerBridge.toggle_play()
                }

                Item { Layout.fillWidth: true }

                MiniTransportBtn {
                    iconSource: miniWin.isRadioEpisode ? "qrc:/icons/seek-forward-30.svg" : "qrc:/icons/next.svg"
                    iconSize: miniWin.isRadioEpisode ? 24 : 22
                    enabled: !miniWin.isLiveStream
                    opacity: enabled ? 1.0 : 0.3
                    iconColor: card.fgPrimary
                    onClicked: {
                        if (!miniWin.playerBridge) return
                        if (miniWin.isRadioEpisode) {
                            miniWin.playerBridge.seek_ms(miniWin.durMs > 0 ? Math.min(miniWin.durMs, miniWin.posMs + 30000) : (miniWin.posMs + 30000))
                        } else {
                            miniWin.playerBridge.next_track()
                        }
                    }
                }

                Item { Layout.fillWidth: true }

                MiniTransportBtn {
                    iconSource: miniWin.repeatMode === 1 ? "qrc:/icons/repeat-one.svg" : "qrc:/icons/repeat.svg"
                    iconSize: 17
                    enabled: !miniWin.isRadioEpisode && !miniWin.isLiveStream
                    opacity: enabled ? 1.0 : 0.3
                    iconColor: (enabled && miniWin.repeatMode > 0) ? Theme.accentColor : card.fgSecondary
                    onClicked: if (miniWin.playerBridge) miniWin.playerBridge.cycle_repeat()
                }
            }

            Item {
                visible: miniWin.showVolumeBar
                Layout.fillWidth: true
                Layout.preferredHeight: 18

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: 4
                    radius: 2
                    color: Theme.isDark ? "#28ffffff" : "#22000000"

                    Rectangle {
                        width: parent.width * miniWin.volLevel
                        height: parent.height
                        radius: 2
                        color: card.fgPrimary
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    function setVol(mx) {
                        if (miniWin.playerBridge) {
                            miniWin.playerBridge.set_volume_level(Math.max(0.0, Math.min(1.0, mx / Math.max(1, width))))
                        }
                    }
                    onPressed: (mouse) => setVol(mouse.x)
                    onPositionChanged: (mouse) => { if (pressed) setVol(mouse.x) }
                }
            }

            Item {
                visible: miniWin.paneMode === "lyrics"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true

                LyricsView {
                    rendererId: Theme.lyricsRenderer
                    anchors.fill: parent
                    playerBridge: miniWin.playerBridge
                    lyricsBridge: miniWin.lyricsBridge
                    fullscreenMode: false
                    defaultLyricColor: card.fgPrimary
                    active: miniWin.visible && miniWin.paneMode === "lyrics"
                    baseFontSize: 22
                    blurInactiveEnabled: Theme.lyricsBlurInactive
                    relaxScroll: true
                    compactPronunciation: Theme.lyricsCompactPronunciation
                    pronounceLatinWords: Theme.lyricsPronounceLatinWords
                    writtenByLabel: Strings.t("Amuseic.Lyrics.WrittenBy")
                    providedByLabel: Strings.t("Amuseic.Lyrics.ProvidedBy")
                    syncedByLabel: Strings.t("Amuseic.Lyrics.SyncedBy")
                    lyricsNotAvailableLabel: Strings.t("Amuseic.Lyrics.NotAvailable")
                    timingResetToastText: Strings.t("Amuseic.Lyrics.TimingReset")
                    timingOffsetToastTemplate: Strings.t("Amuseic.Lyrics.TimingOffset")
                    onSeekToMs: (ms) => { if (miniWin.playerBridge) miniWin.playerBridge.seek_ms(ms) }
                }
            }

            ListView {
                visible: miniWin.paneMode === "queue"
                reuseItems: false
                cacheBuffer: Math.max(600, Math.round(height * 0.75))
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 4
                model: miniWin.upcomingQueue

                delegate: Rectangle {
                    visible: !ListView.view || ((y + height) >= (ListView.view.contentY - 120) && y <= (ListView.view.contentY + ListView.view.height + 120))
                    required property var modelData
                    width: ListView.view.width
                    height: 44
                    radius: 8
                    color: qRowM.containsMouse ? (Theme.isDark ? "#1affffff" : "#12000000") : "transparent"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 6
                        anchors.rightMargin: 6
                        spacing: 10

                        ArtworkImage {
                            Layout.preferredWidth: 32
                            Layout.preferredHeight: 32
                            cornerRadius: 5
                            sourceUrl: modelData.item.artwork_url || ""
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text {
                                Layout.fillWidth: true
                                text: modelData.item.title || ""
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: 13
                                font.weight: Font.Medium
                                color: card.fgPrimary
                            }
                            Text {
                                Layout.fillWidth: true
                                text: modelData.item.artist_name || ""
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                color: card.fgSecondary
                            }
                        }
                    }

                    MouseArea {
                        id: qRowM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onPressed: (mouse) => {
                            if (mouse.button === Qt.LeftButton && miniWin.playerBridge) miniWin.playerBridge.play_queue_index(modelData.queueIndex)
                        }
                    }
                }
            }
        }
    }

    Window {
        id: miniContextWindow
        objectName: "amuseicMiniContextWindow"
        visible: false
        transientParent: miniWin
        flags: Qt.Popup | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"
        width: 530
        height: 640

        onActiveChanged: {
            if (!active && visible) {
                miniContextMenu.close()
                visible = false
            }
        }

        ContextMenu {
            id: miniContextMenu
            edgeMargin: 28
            isAuthenticated: miniWin.isAuthenticated
            userPlaylists: miniWin.userPlaylists
            pinsList: miniWin.pinsList
            downloadedIds: miniWin.downloadedIds
            downloadingIds: miniWin.downloadingIds
            onActionTriggered: (actionId, item, extra) => {
                miniContextWindow.visible = false
                miniWin.contextActionTriggered(actionId, item, extra)
            }
            onClosed: miniContextWindow.visible = false
        }
    }

    component MiniTransportBtn: Item {
        id: mBtn
        property url iconSource: ""
        property int iconSize: 18
        property int btnSize: 32
        property color iconColor: "#141417"
        property bool triggerOnPress: false
        signal clicked()

        Layout.preferredWidth: btnSize
        Layout.preferredHeight: btnSize
        scale: (mBtn.enabled && mBtnMouse.pressed) ? 0.88 : 1.0
        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        SvgIcon {
            anchors.centerIn: parent
            width: mBtn.iconSize
            height: mBtn.iconSize
            iconWidth: mBtn.iconSize
            iconHeight: mBtn.iconSize
            source: mBtn.iconSource
            iconColor: mBtn.iconColor
        }

        MouseArea {
            id: mBtnMouse
            anchors.fill: parent
            enabled: mBtn.enabled
            hoverEnabled: mBtn.enabled
            cursorShape: mBtn.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onPressed: (mouse) => {
                if (mBtn.enabled && mBtn.triggerOnPress && mouse.button === Qt.LeftButton) mBtn.clicked()
            }
            onClicked: if (mBtn.enabled && !mBtn.triggerOnPress) mBtn.clicked()
        }
    }
}
