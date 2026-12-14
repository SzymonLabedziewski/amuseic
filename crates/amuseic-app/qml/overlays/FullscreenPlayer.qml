import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Effects
import QtQuick.Window
import "../singletons"
import "../components"
import "../js/MediaFormat.js" as MediaFormat
import com.amuseic.lyrics 1.0

// @slot FullscreenPlayer
Item {
    id: root
    anchors.fill: parent
    z: Theme.zContextualMenus - 1
    opacity: isOpen ? 1.0 : 0.0
    property real slideOffsetY: isOpen ? 0 : 44
    transform: Translate { y: root.slideOffsetY }
    visible: opacity > 0.001
    enabled: isOpen

    Behavior on opacity {
        NumberAnimation {
            duration: Theme.reducedMotion ? 0 : Theme.animFadeMs
            easing.type: Easing.BezierSpline
            easing.bezierCurve: Theme.bezierStandardDecelerate
        }
    }
    Behavior on slideOffsetY {
        enabled: !Theme.reducedMotion
        NumberAnimation {
            duration: Theme.animSlideMs
            easing.type: Easing.BezierSpline
            easing.bezierCurve: Theme.bezierEmphasizedDecelerate
        }
    }

    property bool isOpen: false
    property bool hasLeftTrafficLights: Qt.platform.os === "osx" && (!Window.window || Window.window.visibility !== Window.FullScreen)
    property bool backdropCaptureActive: false
    layer.enabled: backdropCaptureActive && !Theme.increasedContrast && visible && width > 0 && height > 0
    layer.smooth: false
    property string rightPaneMode: Theme.fullscreenRightPaneMode
    property var playerBridge: null
    property var lyricsBridge: null

    readonly property bool isFavorited: playerBridge ? playerBridge.track_is_favorited : false
    readonly property bool isAutoplayEnabled: playerBridge ? playerBridge.autoplay_enabled : true
    property bool isScrubbing: false
    property real scrubFraction: 0.0
    property bool isVolDragging: false
    property bool langMenuOpen: false

    signal favoriteRequested()
    signal contextMenuRequested(var payload, real gx, real gy)
    signal artistClicked(string artistId, string artistName)
    signal albumClicked(string albumId, string albumName)
    signal miniPlayerRequested()
    signal openAudioSettingsRequested()
    signal castRequested()

    property bool showAudioPopover: false

    function open(mode) {
        if (mode !== undefined && mode.length > 0) {
            rightPaneMode = mode
        } else if (Theme.fullscreenRightPaneMode && Theme.fullscreenRightPaneMode.length > 0) {
            rightPaneMode = Theme.fullscreenRightPaneMode
        } else if (lyricsBridge && lyricsBridge.has_lyrics) {
            rightPaneMode = "lyrics"
        } else {
            rightPaneMode = "clean"
        }
        langMenuOpen = false
        showAudioPopover = false
        isOpen = true
        if (rightPaneMode === "lyrics" && fsYouLyView) {
            fsYouLyView.userScrolling = false
            Qt.callLater(() => { if (fsYouLyView) fsYouLyView.forceScrollToActive() })
        }
    }

    function close() {
        langMenuOpen = false
        showAudioPopover = false
        isOpen = false
    }

    function highResArt(url) { return MediaFormat.highResArt(url) }

    function formatTime(ms) { return MediaFormat.formatTime(ms) }

    readonly property string trackTitle: playerBridge ? (playerBridge.track_title || "") : ""
    readonly property bool trackIsExplicit: playerBridge ? playerBridge.track_is_explicit : false
    readonly property string trackArtist: playerBridge ? (playerBridge.track_artist || "") : ""
    readonly property string trackAlbum: playerBridge ? (playerBridge.track_album || "") : ""
    readonly property string trackArtistId: playerBridge ? (playerBridge.track_artist_id || "") : ""
    readonly property string trackArtistsJson: playerBridge ? (playerBridge.track_artists_json || "[]") : "[]"

    readonly property var artistSegments: {
        const raw = (root.trackArtist || "").trim()
        const fallbackId = (root.trackArtistId || "").trim()
        let credits = []
        try {
            const parsed = JSON.parse(root.trackArtistsJson || "[]")
            if (Array.isArray(parsed)) credits = parsed
        } catch (e) {}
        const namedCredits = credits
            .filter(c => c && typeof c.name === "string" && c.name.trim().length > 0)
            .map(c => ({ id: (c.id || "").trim(), name: c.name.trim() }))

        if (namedCredits.length >= 1) {
            if (raw.length > 0) {
                const rawLower = raw.toLowerCase()
                const order = []
                for (let i = 0; i < namedCredits.length; i++) {
                    order.push(i)
                }
                order.sort((a, b) => namedCredits[b].name.length - namedCredits[a].name.length)
                const matched = []
                let allMatched = true
                for (let k = 0; k < order.length; k++) {
                    const cr = namedCredits[order[k]]
                    const needle = cr.name.toLowerCase()
                    let searchFrom = 0
                    let foundIdx = -1
                    while (searchFrom <= rawLower.length - needle.length) {
                        const idx = rawLower.indexOf(needle, searchFrom)
                        if (idx < 0) break
                        const end = idx + cr.name.length
                        let overlaps = false
                        for (let m = 0; m < matched.length; m++) {
                            if (idx < matched[m].end && end > matched[m].start) {
                                overlaps = true
                                break
                            }
                        }
                        if (!overlaps) {
                            foundIdx = idx
                            break
                        }
                        searchFrom = idx + 1
                    }
                    if (foundIdx < 0) {
                        allMatched = false
                        break
                    }
                    matched.push({ start: foundIdx, end: foundIdx + cr.name.length, cr: cr })
                }
                if (allMatched && matched.length === namedCredits.length) {
                    matched.sort((a, b) => a.start - b.start)
                    const segs = []
                    if (matched[0].start > 0) {
                        segs.push({ text: raw.slice(0, matched[0].start), isArtist: false, artistId: "", artistName: "" })
                    }
                    for (let i = 0; i < matched.length; i++) {
                        const m = matched[i]
                        segs.push({
                            text: raw.slice(m.start, m.end),
                            isArtist: true,
                            artistId: m.cr.id || (namedCredits.length === 1 ? fallbackId : ""),
                            artistName: m.cr.name
                        })
                        if (i + 1 < matched.length) {
                            const sep = raw.slice(m.end, matched[i + 1].start)
                            segs.push({ text: sep.length > 0 ? sep : ", ", isArtist: false, artistId: "", artistName: "" })
                        }
                    }
                    const tail = raw.slice(matched[matched.length - 1].end)
                    if (tail.length > 0) {
                        segs.push({ text: tail, isArtist: false, artistId: "", artistName: "" })
                    }
                    return segs
                }
            }
            const out = []
            for (let i = 0; i < namedCredits.length; i++) {
                if (i > 0) {
                    out.push({ text: i === namedCredits.length - 1 ? " & " : ", ", isArtist: false, artistId: "", artistName: "" })
                }
                const cr = namedCredits[i]
                out.push({ text: cr.name, isArtist: true, artistId: cr.id || (namedCredits.length === 1 ? fallbackId : ""), artistName: cr.name })
            }
            return out
        }

        if (raw.length > 0) {
            return [{ text: raw, isArtist: true, artistId: fallbackId, artistName: raw }]
        }
        return []
    }
    readonly property string trackAlbumId: playerBridge ? (playerBridge.track_album_id || "") : ""
    readonly property string artworkUrl: highResArt(playerBridge ? (playerBridge.track_artwork_url || "") : "")
    readonly property string artworkVideoUrl: playerBridge ? (playerBridge.track_artwork_video_url || "") : ""
    readonly property int posMs: playerBridge ? playerBridge.position_ms : 0
    readonly property int durMs: playerBridge ? playerBridge.duration_ms : 0
    readonly property bool isLiveStream: playerBridge ? (playerBridge.track_kind === "stations" && durMs <= 0) : false
    readonly property bool isRadioEpisode: playerBridge ? ((playerBridge.track_kind === "stations" && durMs > 0) || playerBridge.track_kind === "uploaded-audios" || playerBridge.track_kind === "station-events") : false
    readonly property real progressFrac: isScrubbing ? scrubFraction : Math.max(0.0, Math.min(1.0, playerBridge ? playerBridge.progress : 0.0))
    readonly property int displayedPosMs: isScrubbing ? Math.round(durMs * scrubFraction) : posMs
    readonly property real volLevel: playerBridge ? Math.max(0.0, Math.min(1.0, playerBridge.is_muted ? 0.0 : playerBridge.volume)) : 0.7

    readonly property bool hasLyrics: lyricsBridge ? lyricsBridge.has_lyrics : false
    readonly property bool hasTranslations: lyricsBridge ? lyricsBridge.has_translations : false
    readonly property bool hasTransliterations: lyricsBridge ? lyricsBridge.has_transliterations : false
    readonly property bool showTranslation: lyricsBridge ? lyricsBridge.show_translation : false
    readonly property bool showTransliteration: lyricsBridge ? lyricsBridge.show_transliteration : false

    readonly property var allQueueItems: {
        if (!root.visible) return []
        const raw = playerBridge ? (playerBridge.queue_json || "[]") : "[]"
        try {
            const arr = JSON.parse(raw)
            return Array.isArray(arr) ? arr : []
        } catch (e) {
            return []
        }
    }
    readonly property int curQueueIdx: playerBridge ? playerBridge.current_index : -1
    readonly property var upcomingQueue: {
        const out = []
        const start = curQueueIdx >= 0 ? curQueueIdx + 1 : 0
        for (let i = start; i < allQueueItems.length; i++) {
            out.push({ queueIndex: i, item: allQueueItems[i] })
        }
        return out
    }

    Shortcut {
        sequence: "Space"
        enabled: root.isOpen && root.playerBridge && root.playerBridge.has_track
        onActivated: root.playerBridge.toggle_play()
    }
    Shortcut {
        sequence: "Left"
        enabled: root.isOpen && root.playerBridge && root.playerBridge.has_track && !root.isLiveStream
        onActivated: root.playerBridge.seek_ms(Math.max(0, root.posMs - (root.isRadioEpisode ? 30000 : 10000)))
    }
    Shortcut {
        sequence: "Right"
        enabled: root.isOpen && root.playerBridge && root.playerBridge.has_track && !root.isLiveStream
        onActivated: {
            const step = root.isRadioEpisode ? 30000 : 10000
            root.playerBridge.seek_ms(root.durMs > 0 ? Math.min(root.durMs, root.posMs + step) : (root.posMs + step))
        }
    }
    Shortcut {
        sequence: "Up"
        enabled: root.isOpen && root.playerBridge
        onActivated: root.playerBridge.set_volume_level(Math.min(1.0, root.playerBridge.volume + 0.05))
    }
    Shortcut {
        sequence: "Down"
        enabled: root.isOpen && root.playerBridge
        onActivated: root.playerBridge.set_volume_level(Math.max(0.0, root.playerBridge.volume - 0.05))
    }
    Shortcut {
        sequence: "M"
        enabled: root.isOpen && root.playerBridge
        onActivated: root.playerBridge.toggle_mute()
    }
    Shortcut {
        sequence: "L"
        enabled: root.isOpen
        onActivated: {
            root.rightPaneMode = (root.rightPaneMode === "lyrics") ? "clean" : "lyrics"
            if (root.rightPaneMode === "lyrics" && fsYouLyView) {
                Qt.callLater(() => fsYouLyView.forceScrollToActive())
            }
        }
    }
    Shortcut {
        sequence: "Q"
        enabled: root.isOpen
        onActivated: root.rightPaneMode = (root.rightPaneMode === "queue") ? "clean" : "queue"
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onClicked: {
            if (root.langMenuOpen) root.langMenuOpen = false
            if (root.showAudioPopover) root.showAudioPopover = false
        }
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    readonly property bool castStaticBg: root.playerBridge ? (root.playerBridge.cast_connected || root.playerBridge.cast_tv_visuals_active) : false

    Item {
        id: fsBackdropLayer
        anchors.fill: parent

        readonly property bool winActive: Window.window !== null && Window.window.visible && Window.window.visibility !== Window.Minimized

        Item {
            id: fsStaticBgItem
            anchors.fill: parent
            visible: root.castStaticBg || fsDynamicBkg.opacity < 0.995
            layer.enabled: visible
            layer.smooth: true

            Rectangle {
                anchors.fill: parent
                color: "#0c0c12"
            }

            Image {
                id: fsStaticArt
                anchors.fill: parent
                source: root.artworkUrl
                sourceSize: Qt.size(256, 256)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                smooth: true
                visible: false
            }

            MultiEffect {
                id: fsStaticBlur1
                anchors.fill: parent
                source: fsStaticArt
                visible: false
                blurEnabled: true
                blur: 1.0
                blurMax: 64
                saturation: 0.25
                brightness: -0.10
                autoPaddingEnabled: false
            }

            MultiEffect {
                anchors.fill: parent
                source: fsStaticBlur1
                visible: fsStaticArt.status === Image.Ready
                blurEnabled: true
                blur: 1.0
                blurMax: 64
                brightness: -0.12
                autoPaddingEnabled: false
            }

            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#4d14141c" }
                    GradientStop { position: 0.5; color: "#5c101018" }
                    GradientStop { position: 1.0; color: "#800c0c12" }
                }
            }
        }

        YouLyDynamicBkg {
            id: fsDynamicBkg
            anchors.fill: parent
            artworkUrl: root.artworkUrl
            opacity: root.castStaticBg ? 0.0 : 1.0
            visible: opacity > 0.005
            active: root.visible && fsBackdropLayer.winActive && opacity > 0.005
            playing: active
            pinchEnabled: root.rightPaneMode === "lyrics"
            reducedMotion: !root.visible || !fsBackdropLayer.winActive || root.castStaticBg || Theme.effectiveReducePlayerMotion

            Behavior on opacity {
                NumberAnimation {
                    duration: Theme.reducedMotion ? 0 : 450
                    easing.type: Easing.InOutCubic
                }
            }
        }
    }

    // for `plus_lighter.frag.qsb` (`hideSource: true` prevents double-rendering `YouLyDynamicBkg`
    // at mismatched 1x/2x sizes which otherwise thrashes `ensureTargetsAndPipelines` every frame).
    Item {
        id: fsBackdropAndLyrics
        anchors.fill: parent
        layer.enabled: (fsLangPopover.visible || fsAudioPopover.visible) && !Theme.increasedContrast && width > 0 && height > 0
        layer.smooth: false

    ShaderEffectSource {
        id: fsBgSource
        anchors.fill: parent
        z: 0
        readonly property real bgDpr: (Window.window && Window.window.devicePixelRatio > 0) ? Window.window.devicePixelRatio : Screen.devicePixelRatio
        sourceItem: fsBackdropLayer
        textureSize: Qt.size(Math.max(1, Math.round(width * bgDpr)), Math.max(1, Math.round(height * bgDpr)))
        live: root.isOpen && root.visible && fsBackdropLayer.winActive
        hideSource: true
        visible: root.visible
        smooth: true
    }

    Item {
        id: fsLyricsPane
        readonly property bool shown: root.rightPaneMode === "lyrics"
        visible: opacity > 0.01
        opacity: shown ? 1.0 : 0.0
        property real slideX: shown ? 0 : 42
        property real paneScale: shown ? 1.0 : 0.965
        Behavior on opacity { NumberAnimation { duration: Theme.reducedMotion ? 0 : 220; easing.type: Easing.OutCubic } }
        Behavior on slideX {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: 3.4; damping: 0.28; epsilon: 0.25 }
        }
        Behavior on paneScale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: 3.8; damping: 0.30; epsilon: 0.002 }
        }
        transform: [
            Translate { x: fsLyricsPane.slideX },
            Scale {
                xScale: fsLyricsPane.paneScale
                yScale: fsLyricsPane.paneScale
                origin.x: fsLyricsPane.width * 0.5
                origin.y: fsLyricsPane.height * 0.5
            }
        ]
        readonly property real fsLeftFrac: root.width >= 2000 ? 0.48 : (root.width >= 1680 ? 0.48 : 0.46)
        readonly property real fsRightPadFrac: root.width >= 2000 ? 0.13 : (root.width >= 1680 ? 0.12 : 0.10)
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        readonly property bool wideLayout: mainArea.width >= 740
        anchors.left: parent.left
        anchors.leftMargin: wideLayout ? Math.round(root.width * fsLeftFrac) : 20
        anchors.right: parent.right
        z: 2
        readonly property real fsDpr: (Window.window && Window.window.devicePixelRatio > 0) ? Window.window.devicePixelRatio : Screen.devicePixelRatio
        layer.enabled: visible && root.visible && Theme.lyricsRenderer !== "yourLyrics"
        layer.smooth: true
        layer.textureSize: Qt.size(Math.max(1, Math.round(width * fsDpr)), Math.max(1, Math.round(height * fsDpr)))
        layer.effect: ShaderEffect {
            property variant bgSource: fsBgSource
            property real uEdgeFade: 1.0
            property vector4d uRect: Qt.vector4d(
                fsLyricsPane.x / Math.max(1, root.width),
                0.0,
                fsLyricsPane.width / Math.max(1, root.width),
                1.0
            )
            fragmentShader: "qrc:/shaders/plus_lighter.frag.qsb"
        }

        LyricsView {
            id: fsYouLyView
            rendererId: Theme.lyricsRenderer
            anchors.fill: parent
            anchors.rightMargin: fsLyricsPane.wideLayout ? Math.max(24, Math.round(root.width * fsLyricsPane.fsRightPadFrac * 0.55)) : 20
            playerBridge: root.playerBridge
            lyricsBridge: root.lyricsBridge
            fullscreenMode: true
            active: root.visible && root.rightPaneMode === "lyrics"
            baseFontSize: Math.max(20, Math.min(72, Math.round(Theme.fullscreenLyricsFontSize * Math.max(0.8, Math.min(1.4, root.width / 1280.0)))))
            blurInactiveEnabled: Theme.lyricsBlurInactive
            relaxScroll: Theme.lyricsRelaxScroll
            compactPronunciation: Theme.lyricsCompactPronunciation
            pronounceLatinWords: Theme.lyricsPronounceLatinWords
            replaceWithRomanization: Theme.lyricsLargerTextMode === "romanization"
            writtenByLabel: Strings.t("Amuseic.Lyrics.WrittenBy")
            providedByLabel: Strings.t("Amuseic.Lyrics.ProvidedBy")
            syncedByLabel: Strings.t("Amuseic.Lyrics.SyncedBy")
            lyricsNotAvailableLabel: Strings.t("Amuseic.Lyrics.NotAvailable")
            timingResetToastText: Strings.t("Amuseic.Lyrics.TimingReset")
            timingOffsetToastTemplate: Strings.t("Amuseic.Lyrics.TimingOffset")
            onSeekToMs: (ms) => {
                if (root.playerBridge) root.playerBridge.seek_ms(ms)
            }
        }
    }

    Item {
        id: mainArea
        anchors.fill: parent
        z: 3
        anchors.topMargin: topBar.height
        anchors.bottomMargin: 28
        anchors.leftMargin: Math.max(28, Math.round(parent.width * 0.055))
        anchors.rightMargin: Math.max(28, Math.round(parent.width * 0.055))

        readonly property bool twoCol: root.rightPaneMode !== "clean" && width >= 740
        readonly property real controlsColWidth: Math.min(420, twoCol ? Math.round(width * 0.37) : Math.min(440, width - 32))

        Item {
            id: leftPlayerCol
            width: mainArea.controlsColWidth
            height: playerStack.implicitHeight
            x: mainArea.twoCol
                ? Math.max(0, Math.round((mainArea.width * 0.43 - width) * 0.5))
                : Math.round((mainArea.width - width) * 0.5)
            anchors.verticalCenter: parent.verticalCenter

            Behavior on x {
                enabled: !Theme.reducedMotion
                SpringAnimation { spring: 3.4; damping: 0.28; epsilon: 0.25 }
            }

            ColumnLayout {
                id: playerStack
                width: parent.width
                spacing: 12

                Item {
                    Layout.alignment: Qt.AlignHCenter
                    readonly property real side: Math.min(parent.width, Math.max(200, mainArea.height - 236))
                    Layout.preferredWidth: side
                    Layout.preferredHeight: side
                    scale: (root.playerBridge && root.playerBridge.is_playing) ? 1.0 : 0.93
                    Behavior on scale {
                        enabled: !Theme.reducedMotion
                        SpringAnimation { spring: Theme.springGentle; damping: Theme.dampingGentle }
                    }

                    // @style "FullscreenPlayer > .artwork" kind=shadow keep-spread
                    RectShadow {
                        radius: 12
                        offsetY: 18
                        blur: 32
                        spread: -8
                        color: "#80000000"
                    }

                    // @style "FullscreenPlayer > .artwork"
                    ArtworkImage {
                        anchors.fill: parent
                        cornerRadius: 12
                        sourceUrl: root.artworkUrl
                        videoUrl: root.artworkVideoUrl
                        pauseForFullScreenModal: false
                        forceAnimation: root.isOpen && !root.castStaticBg && !Theme.effectiveReducePlayerMotion
                        paused: !root.isOpen || root.castStaticBg || Theme.effectiveReducePlayerMotion
                    }
                }

                RowLayout {
                    id: fsMetaRow
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    spacing: 8
                    readonly property real fsDpr: (Window.window && Window.window.devicePixelRatio > 0) ? Window.window.devicePixelRatio : Screen.devicePixelRatio
                    layer.enabled: root.isOpen
                    layer.smooth: true
                    layer.textureSize: Qt.size(Math.max(1, Math.round(width * fsDpr)), Math.max(1, Math.round(height * fsDpr)))
                    layer.effect: ShaderEffect {
                        property variant bgSource: fsBgSource
                        property real uEdgeFade: 0.0
                        property vector4d uRect: Qt.vector4d(
                            (mainArea.x + leftPlayerCol.x + fsMetaRow.x) / Math.max(1, root.width),
                            (mainArea.y + leftPlayerCol.y + fsMetaRow.y) / Math.max(1, root.height),
                            fsMetaRow.width / Math.max(1, root.width),
                            fsMetaRow.height / Math.max(1, root.height)
                        )
                        fragmentShader: "qrc:/shaders/plus_lighter.frag.qsb"
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3

                        Item {
                            id: fsTitleClip
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.max(fsTitleText.implicitHeight, 22)
                            clip: true
                            readonly property real gapPx: 48
                            readonly property real fadePx: 32
                            readonly property bool overflows: fsTitleCopy1.implicitWidth > width + 2
                            readonly property real loopSpan: fsTitleCopy1.implicitWidth + gapPx
                            readonly property real fadeStop: Math.min(0.22, fadePx / Math.max(1, width))
                            readonly property real leftFadeStrength: !overflows ? 0.0 : Math.min(
                                Math.min(1.0, Math.max(0.0, -fsTitleTrack.x / fadePx)),
                                Math.min(1.0, Math.max(0.0, (loopSpan + fsTitleTrack.x) / fadePx))
                            )
                            layer.enabled: overflows && root.visible
                            layer.smooth: true
                            layer.textureSize: Qt.size(Math.max(1, Math.round(width * fsMetaRow.fsDpr)), Math.max(1, Math.round(height * fsMetaRow.fsDpr)))
                            layer.effect: ShaderEffect {
                                property real uFadeStop: fsTitleClip.fadeStop
                                property real uLeftStrength: fsTitleClip.leftFadeStrength
                                property real uRightStrength: 1.0
                                fragmentShader: "qrc:/shaders/marquee_fade.frag.qsb"
                            }

                            Row {
                                id: fsTitleTrack
                                x: 0
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: fsTitleClip.gapPx

                                Row {
                                    id: fsTitleCopy1
                                    spacing: 7

                                    Text {
                                        id: fsTitleText
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.trackTitle
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 19
                                        font.weight: Font.Bold
                                        color: "#ebffffff"
                                    }

                                    Rectangle {
                                        visible: root.trackIsExplicit && root.trackTitle.length > 0
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 16
                                        height: 16
                                        radius: 3.5
                                        color: "#73ffffff"

                                        Text {
                                            anchors.centerIn: parent
                                            text: "E"
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 10
                                            font.weight: Font.Bold
                                            color: "#d9000000"
                                        }
                                    }
                                }

                                Row {
                                    visible: fsTitleClip.overflows
                                    spacing: 7

                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.trackTitle
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 19
                                        font.weight: Font.Bold
                                        color: "#ebffffff"
                                    }

                                    Rectangle {
                                        visible: root.trackIsExplicit && root.trackTitle.length > 0
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 16
                                        height: 16
                                        radius: 3.5
                                        color: "#73ffffff"

                                        Text {
                                            anchors.centerIn: parent
                                            text: "E"
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 10
                                            font.weight: Font.Bold
                                            color: "#d9000000"
                                        }
                                    }
                                }

                                SequentialAnimation on x {
                                    running: root.isOpen && root.visible && fsBackdropLayer.winActive && fsTitleClip.overflows && !Theme.effectiveReducePlayerMotion
                                    loops: Animation.Infinite
                                    PauseAnimation { duration: 1500 }
                                    NumberAnimation {
                                        from: 0
                                        to: -(fsTitleCopy1.implicitWidth + fsTitleClip.gapPx)
                                        duration: Math.max(2500, Math.round((fsTitleCopy1.implicitWidth + fsTitleClip.gapPx) * 28))
                                        easing.type: Easing.Linear
                                    }
                                    PropertyAction { value: 0 }
                                }
                            }

                            onOverflowsChanged: if (!overflows) fsTitleTrack.x = 0
                            Connections {
                                target: root
                                function onTrackTitleChanged() { fsTitleTrack.x = 0 }
                                function onTrackIsExplicitChanged() { fsTitleTrack.x = 0 }
                            }
                        }

                        Item {
                            id: fsSubClip
                            Layout.fillWidth: true
                            Layout.preferredHeight: fsSubCopy1.implicitHeight
                            clip: true
                            readonly property real gapPx: 48
                            readonly property real fadePx: 32
                            readonly property bool overflows: fsSubCopy1.implicitWidth > width + 2
                            readonly property real loopSpan: fsSubCopy1.implicitWidth + gapPx
                            readonly property real fadeStop: Math.min(0.22, fadePx / Math.max(1, width))
                            readonly property real leftFadeStrength: !overflows ? 0.0 : Math.min(
                                Math.min(1.0, Math.max(0.0, -fsSubTrack.x / fadePx)),
                                Math.min(1.0, Math.max(0.0, (loopSpan + fsSubTrack.x) / fadePx))
                            )
                            property int artistHoverCount: 0
                            readonly property bool subHovered: artistHoverCount > 0 || fsAlbumM1.containsMouse || fsAlbumM2.containsMouse
                            layer.enabled: overflows && root.visible
                            layer.smooth: true
                            layer.textureSize: Qt.size(Math.max(1, Math.round(width * fsMetaRow.fsDpr)), Math.max(1, Math.round(height * fsMetaRow.fsDpr)))
                            layer.effect: ShaderEffect {
                                property real uFadeStop: fsSubClip.fadeStop
                                property real uLeftStrength: fsSubClip.leftFadeStrength
                                property real uRightStrength: 1.0
                                fragmentShader: "qrc:/shaders/marquee_fade.frag.qsb"
                            }

                            Row {
                                id: fsSubTrack
                                x: 0
                                spacing: fsSubClip.gapPx

                                Row {
                                    id: fsSubCopy1
                                    spacing: 0

                                    Row {
                                        visible: root.artistSegments.length > 0
                                        spacing: 0

                                        Repeater {
                                            model: root.artistSegments
                                            delegate: Text {
                                                required property var modelData
                                                text: modelData.text
                                                font.family: Typography.fontFamily
                                                font.pixelSize: 15
                                                font.weight: Font.Medium
                                                font.underline: modelData.isArtist && fsSegMouse1.containsMouse
                                                color: (modelData.isArtist && fsSegMouse1.containsMouse) ? "#ffffff" : "#99ffffff"

                                                MouseArea {
                                                    id: fsSegMouse1
                                                    anchors.fill: parent
                                                    enabled: modelData.isArtist
                                                    hoverEnabled: enabled
                                                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                                    onContainsMouseChanged: fsSubClip.artistHoverCount = Math.max(0, fsSubClip.artistHoverCount + (containsMouse ? 1 : -1))
                                                    onClicked: {
                                                        root.close()
                                                        root.artistClicked(modelData.artistId || "", modelData.artistName || "")
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Text {
                                        visible: root.artistSegments.length > 0 && root.trackAlbum.length > 0
                                        text: " — "
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 15
                                        color: "#70ffffff"
                                    }

                                    Text {
                                        visible: root.trackAlbum.length > 0
                                        text: root.trackAlbum
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 15
                                        font.underline: fsAlbumM1.containsMouse
                                        color: fsAlbumM1.containsMouse ? "#ffffff" : "#88ffffff"

                                        MouseArea {
                                            id: fsAlbumM1
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                root.close()
                                                root.albumClicked(root.trackAlbumId, root.trackAlbum)
                                            }
                                        }
                                    }
                                }

                                Row {
                                    visible: fsSubClip.overflows
                                    spacing: 0

                                    Row {
                                        visible: root.artistSegments.length > 0
                                        spacing: 0

                                        Repeater {
                                            model: root.artistSegments
                                            delegate: Text {
                                                required property var modelData
                                                text: modelData.text
                                                font.family: Typography.fontFamily
                                                font.pixelSize: 15
                                                font.weight: Font.Medium
                                                font.underline: modelData.isArtist && fsSegMouse2.containsMouse
                                                color: (modelData.isArtist && fsSegMouse2.containsMouse) ? "#ffffff" : "#99ffffff"

                                                MouseArea {
                                                    id: fsSegMouse2
                                                    anchors.fill: parent
                                                    enabled: modelData.isArtist
                                                    hoverEnabled: enabled
                                                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                                    onContainsMouseChanged: fsSubClip.artistHoverCount = Math.max(0, fsSubClip.artistHoverCount + (containsMouse ? 1 : -1))
                                                    onClicked: {
                                                        root.close()
                                                        root.artistClicked(modelData.artistId || "", modelData.artistName || "")
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Text {
                                        visible: root.artistSegments.length > 0 && root.trackAlbum.length > 0
                                        text: " — "
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 15
                                        color: "#70ffffff"
                                    }

                                    Text {
                                        visible: root.trackAlbum.length > 0
                                        text: root.trackAlbum
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 15
                                        font.underline: fsAlbumM2.containsMouse
                                        color: fsAlbumM2.containsMouse ? "#ffffff" : "#88ffffff"

                                        MouseArea {
                                            id: fsAlbumM2
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                root.close()
                                                root.albumClicked(root.trackAlbumId, root.trackAlbum)
                                            }
                                        }
                                    }
                                }

                                SequentialAnimation on x {
                                    running: root.isOpen && root.visible && fsBackdropLayer.winActive && fsSubClip.overflows && !Theme.effectiveReducePlayerMotion && !fsSubClip.subHovered
                                    loops: Animation.Infinite
                                    PauseAnimation { duration: 1500 }
                                    NumberAnimation {
                                        from: 0
                                        to: -(fsSubCopy1.implicitWidth + fsSubClip.gapPx)
                                        duration: Math.max(2500, Math.round((fsSubCopy1.implicitWidth + fsSubClip.gapPx) * 28))
                                        easing.type: Easing.Linear
                                    }
                                    PropertyAction { value: 0 }
                                }
                            }

                            onOverflowsChanged: if (!overflows) fsSubTrack.x = 0
                            Connections {
                                target: root
                                function onTrackArtistChanged() { fsSubTrack.x = 0 }
                                function onTrackArtistsJsonChanged() { fsSubTrack.x = 0 }
                                function onTrackAlbumChanged() { fsSubTrack.x = 0 }
                            }
                        }
                    }

                    Rectangle {
                        width: 28
                        height: 28
                        radius: 14
                        color: fsFavM.containsMouse ? "#38ffffff" : "#24ffffff"
                        Behavior on color { ColorAnimation { duration: 110 } }

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 14
                            height: 14
                            iconWidth: 14
                            iconHeight: 14
                            source: root.isFavorited ? "qrc:/icons/favorite-filled.svg" : "qrc:/icons/favorite.svg"
                            iconColor: root.isFavorited ? "#ffffff" : "#e6ffffff"
                        }

                        MouseArea {
                            id: fsFavM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.favoriteRequested()
                        }
                    }

                    Rectangle {
                        id: fsMoreBtn
                        width: 28
                        height: 28
                        radius: 14
                        color: fsMoreM.containsMouse ? "#38ffffff" : "#24ffffff"
                        Behavior on color { ColorAnimation { duration: 110 } }

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 14
                            height: 14
                            iconWidth: 14
                            iconHeight: 14
                            source: "qrc:/icons/more.svg"
                            iconColor: "#e6ffffff"
                        }

                        MouseArea {
                            id: fsMoreM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (!root.playerBridge || !root.playerBridge.has_track) return
                                const pt = fsMoreBtn.mapToGlobal(fsMoreBtn.width / 2, 0)
                                root.contextMenuRequested({
                                    id: root.playerBridge.track_id,
                                    kind: root.playerBridge.track_kind || "songs",
                                    title: root.playerBridge.track_title,
                                    artist_name: root.playerBridge.track_artist,
                                    album_name: root.playerBridge.track_album,
                                    artwork_url: root.playerBridge.track_artwork_url,
                                    artist_id: root.playerBridge.track_artist_id,
                                    album_id: root.playerBridge.track_album_id
                                }, pt.x, pt.y)
                            }
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    // @slot ProgressSlider id=fsCustomProgress selector="FullscreenPlayer Slider" fraction="root.isLiveStream ? 1.0 : root.progressFrac" isPlaying="root.playerBridge ? root.playerBridge.is_playing : false" isLoading="root.playerBridge ? root.playerBridge.is_loading : false" isScrubbing=root.isScrubbing pressed=fsScrubM.pressed durationMs="root.isLiveStream ? 0 : root.durMs" trackHeight=6 handleHeight=24 inactiveFallback="#38ffffff" windowActive=fsBackdropLayer.winActive slotHeight=26
                    Item {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 16

                        // @style "FullscreenPlayer Slider::track" keep-radius
                        Rectangle {
                            id: fsTrackBg
                            readonly property bool isLoading: root.playerBridge ? root.playerBridge.is_loading : false
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            height: (!root.isLiveStream && (fsScrubM.containsMouse || root.isScrubbing)) ? 7 : 5
                            radius: height / 2
                            color: "#38ffffff"
                            clip: true
                            Behavior on height { NumberAnimation { duration: 100 } }

                            // @style "FullscreenPlayer Slider::track:active" keep-radius
                            Rectangle {
                                width: root.isLiveStream ? (fsTrackBg.isLoading ? 0 : parent.width) : (parent.width * root.progressFrac)
                                height: parent.height
                                radius: height / 2
                                color: "#ebffffff"
                            }

                            // Apple Music-style loading shimmer sweeping across the progress track
                            Rectangle {
                                id: fsShimmerSweep
                                visible: fsTrackBg.isLoading && parent.width > 0
                                width: Math.max(72, parent.width * 0.72)
                                height: parent.height
                                radius: height / 2
                                y: 0
                                x: Theme.effectiveReducePlayerMotion ? ((parent.width - width) * 0.5) : -width
                                gradient: Gradient {
                                    orientation: Gradient.Horizontal
                                    GradientStop { position: 0.0; color: "#00ffffff" }
                                    GradientStop { position: 0.35; color: "#e6ffffff" }
                                    GradientStop { position: 0.65; color: "#e6ffffff" }
                                    GradientStop { position: 1.0; color: "#00ffffff" }
                                }

                                NumberAnimation on x {
                                    running: fsTrackBg.isLoading && root.isOpen && root.visible && fsTrackBg.visible && fsBackdropLayer.winActive && !Theme.effectiveReducePlayerMotion
                                    from: -fsShimmerSweep.width
                                    to: fsTrackBg.width
                                    duration: 1500
                                    easing.type: Easing.InOutSine
                                    loops: Animation.Infinite
                                }
                            }
                        }

                        MouseArea {
                            id: fsScrubM
                            anchors.fill: parent
                            enabled: !root.isLiveStream && root.durMs > 0
                            hoverEnabled: true
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onPressed: (mouse) => {
                                root.isScrubbing = true
                                root.scrubFraction = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                            }
                            onPositionChanged: (mouse) => {
                                if (root.isScrubbing) {
                                    root.scrubFraction = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                                }
                            }
                            onReleased: (mouse) => {
                                const f = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                                root.scrubFraction = f
                                root.isScrubbing = false
                                if (root.playerBridge) root.playerBridge.seek_fraction(f)
                            }
                            onCanceled: root.isScrubbing = false
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 18

                        RowLayout {
                            anchors.fill: parent

                            Text {
                                text: root.isLiveStream ? Strings.t("ASE.Web.Music.MediaComponents.Common.Badge.Live") : root.formatTime(root.displayedPosMs)
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.weight: Font.Medium
                                font.features: ({ "tnum": 1 })
                                color: "#99ffffff"
                            }

                            Item { Layout.fillWidth: true }

                            Text {
                                text: root.isLiveStream
                                    ? "Apple Music Radio"
                                    : (root.durMs > 0 ? ("-" + root.formatTime(Math.max(0, root.durMs - root.displayedPosMs))) : "0:00")
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.weight: Font.Medium
                                font.features: ({ "tnum": 1 })
                                color: "#99ffffff"
                            }
                        }

                        Item {
                            id: fsQualityBadgeAnchor
                            readonly property string badgeText: root.playerBridge ? root.playerBridge.audio_badge : ""
                            readonly property string detailText: root.playerBridge ? root.playerBridge.audio_detail : ""
                            readonly property bool isLossless: badgeText === "Lossless" || badgeText === "Hi-Res Lossless"
                            readonly property bool isDolby: badgeText.toLowerCase().indexOf("dolby") !== -1
                            readonly property bool isSingBadge: badgeText === "Sing"
                            visible: badgeText.length > 0 && !root.isLiveStream
                            anchors.centerIn: parent
                            width: badgeInnerRow.implicitWidth + 10
                            height: 18

                            Rectangle {
                                anchors.fill: parent
                                radius: 4
                                color: fsBadgeMouse.containsMouse || root.showAudioPopover ? "#26ffffff" : "transparent"

                                RowLayout {
                                    id: badgeInnerRow
                                    anchors.centerIn: parent
                                    spacing: 4

                                    SvgIcon {
                                        visible: fsQualityBadgeAnchor.isLossless || fsQualityBadgeAnchor.isDolby
                                        Layout.preferredWidth: 14
                                        Layout.preferredHeight: fsQualityBadgeAnchor.isDolby ? 10 : 9
                                        iconWidth: 14
                                        iconHeight: fsQualityBadgeAnchor.isDolby ? 10 : 9
                                        source: fsQualityBadgeAnchor.isDolby ? "qrc:/icons/dolby.svg" : "qrc:/icons/lossless.svg"
                                        iconColor: "#ccffffff"
                                    }

                                    Item {
                                        Layout.preferredWidth: badgeTextItem.implicitWidth
                                        Layout.preferredHeight: badgeTextItem.implicitHeight

                                        Text {
                                            id: badgeTextItem
                                            text: fsQualityBadgeAnchor.badgeText
                                            font.family: Typography.fontFamily
                                            font.pixelSize: fsQualityBadgeAnchor.isSingBadge ? 11 : 10
                                            font.weight: Font.DemiBold
                                            color: fsQualityBadgeAnchor.isSingBadge ? "#88ffffff" : "#ccffffff"
                                            layer.enabled: root.isOpen && root.visible && fsQualityBadgeAnchor.isSingBadge && !Theme.effectiveReducePlayerMotion
                                        }

                                        Item {
                                            id: singShimmerWrapper
                                            readonly property int glowPad: 10
                                            visible: root.isOpen && root.visible && fsQualityBadgeAnchor.isSingBadge && !Theme.effectiveReducePlayerMotion
                                            x: -glowPad
                                            y: -glowPad
                                            width: badgeTextItem.implicitWidth + glowPad * 2
                                            height: badgeTextItem.implicitHeight + glowPad * 2
                                            z: 1
                                            // Explicit transparent padding around the masked letters lets the
                                            // MultiEffect blur radiate outward at 1:1 scale (autoPaddingEnabled: false).
                                            layer.enabled: visible
                                            layer.smooth: true

                                            Item {
                                                id: singShimmerMask
                                                x: singShimmerWrapper.glowPad
                                                y: singShimmerWrapper.glowPad
                                                width: badgeTextItem.implicitWidth
                                                height: badgeTextItem.implicitHeight
                                                clip: true
                                                layer.enabled: singShimmerWrapper.visible
                                                layer.effect: MultiEffect {
                                                    maskEnabled: true
                                                    maskSource: badgeTextItem
                                                }

                                                Rectangle {
                                                    id: singShimmerSweep
                                                    width: Math.max(18, parent.width * 0.85)
                                                    height: parent.height
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    x: -width
                                                    gradient: Gradient {
                                                        orientation: Gradient.Horizontal
                                                        GradientStop { position: 0.0; color: "#00ffffff" }
                                                        GradientStop { position: 0.5; color: "#ffffffff" }
                                                        GradientStop { position: 1.0; color: "#00ffffff" }
                                                    }

                                                    SequentialAnimation on x {
                                                        running: root.isOpen && root.visible && fsBackdropLayer.winActive && fsQualityBadgeAnchor.visible && fsQualityBadgeAnchor.isSingBadge && !Theme.effectiveReducePlayerMotion
                                                        loops: Animation.Infinite
                                                        NumberAnimation {
                                                            from: -singShimmerSweep.width
                                                            to: badgeTextItem.implicitWidth + 6
                                                            duration: 2400
                                                            easing.type: Easing.InOutSine
                                                        }
                                                        PauseAnimation { duration: 700 }
                                                    }
                                                }
                                            }
                                        }

                                        MultiEffect {
                                            visible: root.isOpen && root.visible && fsQualityBadgeAnchor.isSingBadge && !Theme.effectiveReducePlayerMotion
                                            anchors.fill: singShimmerWrapper
                                            z: 0
                                            source: singShimmerWrapper
                                            autoPaddingEnabled: false
                                            blurEnabled: true
                                            blur: 0.65
                                            blurMax: 12
                                            brightness: 0.25
                                            opacity: 0.85
                                        }
                                    }
                                }

                                MouseArea {
                                    id: fsBadgeMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        root.langMenuOpen = false
                                        root.showAudioPopover = !root.showAudioPopover
                                    }
                                }
                            }
                        }
                        }
                    }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 2

                    FsTransportButton {
                        iconSource: "qrc:/icons/shuffle.svg"
                        iconSize: 19
                        buttonSize: 38
                        enabled: !root.isRadioEpisode && !root.isLiveStream
                        opacity: enabled ? 1.0 : 0.28
                        active: enabled && (root.playerBridge ? root.playerBridge.is_shuffled : false)
                        onClicked: if (root.playerBridge) root.playerBridge.toggle_shuffle()
                    }

                    Item { Layout.fillWidth: true }

                    FsTransportButton {
                        iconSource: root.isRadioEpisode ? "qrc:/icons/seek-back-30.svg" : "qrc:/icons/previous.svg"
                        iconSize: root.isRadioEpisode ? 30 : 28
                        buttonSize: 44
                        isTonal: true
                        enabled: !root.isLiveStream
                        opacity: enabled ? 1.0 : 0.28
                        iconColorOverride: "#f2ffffff"
                        onClicked: {
                            if (!root.playerBridge) return
                            if (root.isRadioEpisode) {
                                root.playerBridge.seek_ms(Math.max(0, root.posMs - 30000))
                            } else {
                                root.playerBridge.previous_track()
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    FsTransportButton {
                        iconSource: (root.playerBridge && root.playerBridge.is_playing) ? "qrc:/icons/pause.svg" : "qrc:/icons/play.svg"
                        iconSize: 34
                        buttonSize: 52
                        triggerOnPress: true
                        isHero: true
                        iconColorOverride: "#ffffff"
                        onClicked: if (root.playerBridge) root.playerBridge.toggle_play()
                    }

                    Item { Layout.fillWidth: true }

                    FsTransportButton {
                        iconSource: root.isRadioEpisode ? "qrc:/icons/seek-forward-30.svg" : "qrc:/icons/next.svg"
                        iconSize: root.isRadioEpisode ? 30 : 28
                        buttonSize: 44
                        isTonal: true
                        enabled: !root.isLiveStream
                        opacity: enabled ? 1.0 : 0.28
                        iconColorOverride: "#f2ffffff"
                        onClicked: {
                            if (!root.playerBridge) return
                            if (root.isRadioEpisode) {
                                root.playerBridge.seek_ms(root.durMs > 0 ? Math.min(root.durMs, root.posMs + 30000) : (root.posMs + 30000))
                            } else {
                                root.playerBridge.next_track()
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    FsTransportButton {
                        iconSource: (root.playerBridge && root.playerBridge.repeat_mode === 1) ? "qrc:/icons/repeat-one.svg" : "qrc:/icons/repeat.svg"
                        iconSize: 19
                        buttonSize: 38
                        enabled: !root.isRadioEpisode && !root.isLiveStream
                        opacity: enabled ? 1.0 : 0.28
                        active: enabled && (root.playerBridge ? root.playerBridge.repeat_mode > 0 : false)
                        onClicked: if (root.playerBridge) root.playerBridge.cycle_repeat()
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    spacing: 12

                    SvgIcon {
                        Layout.alignment: Qt.AlignVCenter
                        width: 18
                        height: 18
                        iconWidth: 18
                        iconHeight: 18
                        source: (root.playerBridge && root.playerBridge.is_muted) ? "qrc:/icons/volume-mute.svg" : "qrc:/icons/volume-low.svg"
                        iconColor: "#b3ffffff"

                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -4
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (root.playerBridge) root.playerBridge.toggle_mute()
                        }
                    }

                    // @slot Slider id=fsCustomVol selector="FullscreenPlayer Slider" fraction=root.volLevel pressed=root.isVolDragging hovered=fsVolMouse.containsMouse trackHeight=12 handleHeight=22 inactiveFallback="#38ffffff" slotHeight=24
                    Item {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 20

                        // @style "FullscreenPlayer Slider::track" keep-radius
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            height: (fsVolMouse.containsMouse || root.isVolDragging) ? 8 : 6
                            radius: height / 2
                            color: "#38ffffff"
                            Behavior on height { NumberAnimation { duration: 100 } }

                            // @style "FullscreenPlayer Slider::track:active" keep-radius
                            Rectangle {
                                width: parent.width * root.volLevel
                                height: parent.height
                                radius: height / 2
                                color: "#ebffffff"
                            }
                        }

                        Rectangle {
                            width: 13
                            height: 13
                            radius: 6.5
                            anchors.verticalCenter: parent.verticalCenter
                            x: Math.max(0, Math.min(parent.width - width, parent.width * root.volLevel - width / 2))
                            color: "#ffffff"
                            opacity: (fsVolMouse.containsMouse || root.isVolDragging) ? 1.0 : 0.85
                        }

                        MouseArea {
                            id: fsVolMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onPressed: (mouse) => {
                                root.isVolDragging = true
                                if (root.playerBridge) root.playerBridge.set_volume_level(Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width))))
                            }
                            onPositionChanged: (mouse) => {
                                if (root.isVolDragging && root.playerBridge) {
                                    root.playerBridge.set_volume_level(Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width))))
                                }
                            }
                            onReleased: root.isVolDragging = false
                            onCanceled: root.isVolDragging = false
                        }
                    }

                    SvgIcon {
                        Layout.alignment: Qt.AlignVCenter
                        width: 20
                        height: 20
                        iconWidth: 20
                        iconHeight: 20
                        source: "qrc:/icons/volume.svg"
                        iconColor: "#b3ffffff"

                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -4
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (root.playerBridge) root.playerBridge.set_volume_level(1.0)
                        }
                    }
                }

                Item {
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    Layout.preferredHeight: 40

                    RowLayout {
                        id: fsModeRow
                        anchors.centerIn: parent
                        spacing: 28

                        FsTransportButton {
                            iconSource: "qrc:/icons/lyrics.svg"
                            iconSize: 21
                            buttonSize: 38
                            active: root.rightPaneMode === "lyrics"
                            opacity: (root.hasLyrics || root.rightPaneMode === "lyrics") ? 1.0 : 0.45
                            onClicked: {
                                root.langMenuOpen = false
                                root.rightPaneMode = (root.rightPaneMode === "lyrics") ? "clean" : "lyrics"
                                if (root.rightPaneMode === "lyrics" && fsYouLyView) {
                                    Qt.callLater(() => fsYouLyView.forceScrollToActive())
                                }
                            }
                        }

                        FsTransportButton {
                            iconSource: (root.playerBridge && root.playerBridge.cast_connected) ? "qrc:/icons/cast-connected.svg" : "qrc:/icons/cast.svg"
                            iconSize: 20
                            buttonSize: 38
                            active: root.playerBridge ? (root.playerBridge.cast_connected || root.playerBridge.cast_connecting) : false
                            onClicked: root.castRequested()
                        }

                        FsTransportButton {
                            iconSource: "qrc:/icons/queue.svg"
                            iconSize: 21
                            buttonSize: 38
                            active: root.rightPaneMode === "queue"
                            onClicked: {
                                root.langMenuOpen = false
                                root.rightPaneMode = (root.rightPaneMode === "queue") ? "clean" : "queue"
                            }
                        }
                    }
                }
            }
        }

        Item {
            id: fsQueuePane
            readonly property bool shown: mainArea.twoCol && root.rightPaneMode === "queue"
            visible: opacity > 0.01
            opacity: shown ? 1.0 : 0.0
            property real slideX: shown ? 0 : 42
            property real paneScale: shown ? 1.0 : 0.965
            Behavior on opacity {
                NumberAnimation {
                    duration: Theme.reducedMotion ? 0 : Theme.animFadeMs
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Theme.bezierStandardDecelerate
                }
            }
            Behavior on slideX {
                enabled: !Theme.reducedMotion
                NumberAnimation {
                    duration: Theme.animSideSheetMs
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Theme.bezierEmphasized
                }
            }
            Behavior on paneScale {
                enabled: !Theme.reducedMotion
                NumberAnimation {
                    duration: Theme.animSideSheetMs
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Theme.bezierEmphasized
                }
            }
            transform: [
                Translate { x: fsQueuePane.slideX },
                Scale {
                    xScale: fsQueuePane.paneScale
                    yScale: fsQueuePane.paneScale
                    origin.x: fsQueuePane.width * 0.5
                    origin.y: fsQueuePane.height * 0.5
                }
            ]
            x: Math.round(mainArea.width * 0.46)
            width: mainArea.width - x
            height: parent.height

            AppleQueueView {
                anchors.fill: parent
                playerBridge: root.playerBridge
                compact: false
                panelOpen: root.visible && fsQueuePane.shown
                fgPrimary: "#ffffff"
                fgSecondary: "#99ffffff"
                subtleBg: "#1affffff"
                hoverBg: "#1affffff"
                dividerColor: "#18ffffff"
                // @style-prop "FullscreenPlayer > .controls:selected" background
                activePillBg: "#e6ffffff"
                // @style-prop "FullscreenPlayer > .controls:selected" color
                activePillFg: "#1c1c1e"
                clearColor: Theme.destructiveColor
                dragGhostBg: "#48222228"
                dragGhostBorder: "#55ffffff"
            selectedBg: "#30ffffff"
                onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
            }
        }
    }

    }

    Item {
        id: topBar
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: root.hasLeftTrafficLights ? 52 : 66
        z: 10

        DragHandler {
            target: null
            onActiveChanged: if (active && root.Window.window) root.Window.window.startSystemMove()
        }

        // @style "FullscreenPlayer > .controls"
        Rectangle {
            id: fsTopPill
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.leftMargin: root.hasLeftTrafficLights ? 94 : 16
            width: 90
            height: 34
            radius: 17
            color: "#28ffffff"
            border.width: 1
            border.color: "#38ffffff"

            Row {
                anchors.centerIn: parent
                spacing: 4

                Rectangle {
                    width: 38
                    height: 28
                    radius: 14
                    color: closeBtnM.pressed ? "#38ffffff" : (closeBtnM.containsMouse ? "#22ffffff" : "transparent")
                    Behavior on color { ColorAnimation { duration: 110 } }

                    // @style "FullscreenPlayer > .controls" kind=icon
                    SvgIcon {
                        anchors.centerIn: parent
                        width: 15
                        height: 15
                        iconWidth: 15
                        iconHeight: 15
                        source: "qrc:/icons/close.svg"
                        iconColor: "#f2ffffff"
                    }

                    MouseArea {
                        id: closeBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.close()
                    }
                }

                Rectangle {
                    width: 38
                    height: 28
                    radius: 14
                    color: miniBtnM.pressed ? "#38ffffff" : (miniBtnM.containsMouse ? "#22ffffff" : "transparent")
                    Behavior on color { ColorAnimation { duration: 110 } }

                    // @style "FullscreenPlayer > .controls" kind=icon
                    SvgIcon {
                        anchors.centerIn: parent
                        width: 18
                        height: 18
                        iconWidth: 18
                        iconHeight: 18
                        source: "qrc:/icons/miniplayer.svg"
                        iconColor: "#f2ffffff"
                    }

                    MouseArea {
                        id: miniBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.close()
                            root.miniPlayerRequested()
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        id: fsBottomRightControls
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 28
        anchors.bottomMargin: 26
        spacing: 12
        z: 20
        visible: root.rightPaneMode === "lyrics"

        Item {
            id: fsLangWrap
            visible: root.rightPaneMode === "lyrics"
            Layout.preferredWidth: 40
            Layout.preferredHeight: 40
            Layout.alignment: Qt.AlignBottom

            // @style "FullscreenPlayer > .controls" hover=fsLangBtnM.containsMouse pressed=fsLangBtnM.pressed selected="root.langMenuOpen || root.showTranslation || root.showTransliteration" morph
            Rectangle {
                id: fsLangBtn
                readonly property bool langAvailable: root.hasTranslations || root.hasTransliterations || (Theme.lyricsOfflineRomanization && !!(root.lyricsBridge && root.lyricsBridge.has_lyrics))
                visible: root.rightPaneMode === "lyrics"
                anchors.fill: parent
                radius: 12
                opacity: langAvailable ? 1.0 : 0.38
                color: (root.langMenuOpen || root.showTranslation || root.showTransliteration)
                    ? "#e6ffffff"
                    : (fsLangBtnM.containsMouse && langAvailable ? "#38ffffff" : "#2bffffff")
                border.width: 1
                border.color: "#24ffffff"
                Behavior on color { ColorAnimation { duration: 110 } }

                // @style "FullscreenPlayer > .controls" kind=icon selected="root.langMenuOpen || root.showTranslation || root.showTransliteration"
                SvgIcon {
                    anchors.centerIn: parent
                    width: 24
                    height: 24
                    iconWidth: 24
                    iconHeight: 24
                    source: "qrc:/icons/translate.svg"
                    iconColor: (root.langMenuOpen || root.showTranslation || root.showTransliteration) ? "#1c1c1e" : "#ffffff"
                }

                MouseArea {
                    id: fsLangBtnM
                    anchors.fill: parent
                    enabled: fsLangBtn.langAvailable
                    hoverEnabled: fsLangBtn.langAvailable
                    cursorShape: fsLangBtn.langAvailable ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: {
                        root.showAudioPopover = false
                        root.langMenuOpen = !root.langMenuOpen
                    }
                }
            }
        }

        Item {
            id: fsSingPlatter
            readonly property bool singAvailable: !!(root.playerBridge && root.playerBridge.sing_available)
            readonly property bool singEnabled: !!(singAvailable && root.playerBridge.sing_enabled)
            readonly property bool singLoading: !!(root.playerBridge && root.playerBridge.sing_status === "Loading model...")
            readonly property bool draggingOrHovered: singEnabled && (singPlatterMouse.pressed || singPlatterMouse.containsMouse)
            readonly property real vocLevel: root.playerBridge ? Math.max(0.0, Math.min(1.0, root.playerBridge.vocal_level)) : 0.15
            readonly property real currentRadius: !singEnabled ? 12 : (draggingOrHovered ? 20 : 12)
            property real overscrollPx: 0.0
            property bool rubberDragging: false

            function rubberBand(rawOverflow, maxStretch) {
                var sign = rawOverflow < 0 ? -1 : 1;
                var absVal = Math.abs(rawOverflow);
                return sign * (maxStretch * absVal) / (absVal + maxStretch * 2.2);
            }

            onSingEnabledChanged: {
                if (!singEnabled) {
                    rubberDragging = false;
                    overscrollPx = 0.0;
                }
            }

            Behavior on overscrollPx {
                enabled: !Theme.reducedMotion && !fsSingPlatter.rubberDragging
                SpringAnimation { spring: 4.5; damping: 0.28; epsilon: 0.05 }
            }

            Timer {
                id: singWheelBounceTimer
                interval: 140
                repeat: false
                onTriggered: {
                    if (!fsSingPlatter.rubberDragging) {
                        fsSingPlatter.overscrollPx = 0.0;
                    }
                }
            }

            visible: root.rightPaneMode === "lyrics"
            opacity: singAvailable ? 1.0 : 0.38
            Layout.alignment: Qt.AlignBottom
            Layout.preferredWidth: draggingOrHovered ? 56 : 40
            Layout.preferredHeight: !singEnabled ? 40 : (draggingOrHovered ? 156 : 82)

            Behavior on Layout.preferredWidth {
                enabled: !Theme.reducedMotion
                SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
            }
            Behavior on Layout.preferredHeight {
                enabled: !Theme.reducedMotion
                SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
            }

            Item {
                id: singPlatterVisual
                anchors.fill: parent
                readonly property real stretchRatio: Math.abs(fsSingPlatter.overscrollPx) / Math.max(1, height)
                readonly property real scaleYVal: 1.0 + stretchRatio
                readonly property real scaleXVal: 1.0 / Math.sqrt(scaleYVal)

                transform: [
                    Scale {
                        origin.x: singPlatterVisual.width / 2
                        origin.y: singPlatterVisual.height / 2
                        xScale: singPlatterVisual.scaleXVal
                        yScale: singPlatterVisual.scaleYVal
                    },
                    Translate {
                        y: -fsSingPlatter.overscrollPx * 0.65
                    }
                ]

                Rectangle {
                    id: singPlatterMask
                    anchors.fill: parent
                    radius: fsSingPlatter.currentRadius
                    opacity: fsSingPlatter.singLoading ? 0.55 : 1.0
                    Behavior on opacity { NumberAnimation { duration: 180 } }
                    color: "#ffffff"
                    visible: false
                    layer.enabled: root.visible && fsSingPlatter.visible

                    Behavior on radius {
                        enabled: !Theme.reducedMotion
                        SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
                    }
                }

                Item {
                    id: singPlatterContent
                    anchors.fill: parent
                    layer.enabled: root.visible && fsSingPlatter.visible
                    layer.effect: MultiEffect {
                        maskEnabled: true
                        maskSource: singPlatterMask
                        maskThresholdMin: 0.5
                        maskSpreadAtMin: 1.0
                    }

                    readonly property real iconSizePx: fsSingPlatter.draggingOrHovered ? 32 : 24
                    readonly property real iconBottomMargin: fsSingPlatter.draggingOrHovered ? 10 : 6

                    // @style "FullscreenPlayer > .controls" keep-radius hover=singPlatterMouse.containsMouse
                    Rectangle {
                        anchors.fill: parent
                        color: (!fsSingPlatter.singEnabled && singPlatterMouse.containsMouse) ? "#38ffffff" : "#2bffffff"
                        Behavior on color { ColorAnimation { duration: 110 } }
                    }

                    // @style "FullscreenPlayer > .controls" kind=icon
                    SvgIcon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: fsSingPlatter.singEnabled
                            ? (parent.height - height - singPlatterContent.iconBottomMargin)
                            : Math.round((parent.height - height) / 2)
                        width: singPlatterContent.iconSizePx
                        height: singPlatterContent.iconSizePx
                        iconWidth: singPlatterContent.iconSizePx
                        iconHeight: singPlatterContent.iconSizePx
                        source: "qrc:/icons/sing.svg"
                        iconColor: "#ffffff"
                    }

                    // @style "FullscreenPlayer > .controls:selected" keep-radius
                    Rectangle {
                        id: singLevelFill
                        visible: fsSingPlatter.singEnabled
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: Math.max(0, Math.min(parent.height, parent.height * fsSingPlatter.vocLevel))
                        color: "#ebffffff"
                        clip: true

                        // @style "FullscreenPlayer > .controls:selected" kind=icon
                        SvgIcon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: fsSingPlatter.singEnabled
                                ? (parent.height - height - singPlatterContent.iconBottomMargin)
                                : Math.round((parent.height - height) / 2)
                            width: singPlatterContent.iconSizePx
                            height: singPlatterContent.iconSizePx
                            iconWidth: singPlatterContent.iconSizePx
                            iconHeight: singPlatterContent.iconSizePx
                            source: "qrc:/icons/sing.svg"
                            iconColor: "#1c1c1e"
                        }
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    radius: singPlatterMask.radius
                    color: "transparent"
                    border.width: 1
                    border.color: "#24ffffff"
                }
            }

            MouseArea {
                id: singPlatterMouse
                anchors.fill: parent
                enabled: !!(root.playerBridge && !root.playerBridge.sing_downloading)
                hoverEnabled: true
                cursorShape: (root.playerBridge && root.playerBridge.sing_downloading) ? Qt.BusyCursor : Qt.PointingHandCursor
                property real pressY: 0
                property bool didDrag: false
                property bool pendingDisable: false
                onPressed: (mouse) => {
                    singWheelBounceTimer.stop();
                    pressY = mouse.y;
                    didDrag = false;
                    pendingDisable = false;
                }
                onPositionChanged: (mouse) => {
                    if (pressed && fsSingPlatter.singEnabled && root.playerBridge) {
                        if (Math.abs(mouse.y - pressY) > 4) {
                            didDrag = true;
                            fsSingPlatter.rubberDragging = true;
                        }
                        if (didDrag) {
                            var h = Math.max(1, height);
                            var rawLevel = 1.0 - (mouse.y / h);
                            var lvl = Math.max(0.10, Math.min(1.0, rawLevel));
                            pendingDisable = (lvl >= 0.98);
                            root.playerBridge.adjust_vocal_level(lvl);

                            if (mouse.y < 0) {
                                fsSingPlatter.overscrollPx = fsSingPlatter.rubberBand(-mouse.y, 22);
                            } else if (mouse.y > h) {
                                fsSingPlatter.overscrollPx = fsSingPlatter.rubberBand(h - mouse.y, 22);
                            } else {
                                fsSingPlatter.overscrollPx = 0.0;
                            }
                        }
                    }
                }
                onReleased: {
                    var shouldDisable = didDrag && pendingDisable;
                    var wasDrag = didDrag;
                    didDrag = false;
                    pendingDisable = false;
                    fsSingPlatter.rubberDragging = false;
                    fsSingPlatter.overscrollPx = 0.0;
                    if (!root.playerBridge) return;
                    if (wasDrag) {
                        if (shouldDisable && fsSingPlatter.singEnabled) {
                            root.playerBridge.toggle_sing_mode();
                        }
                    } else {
                        root.langMenuOpen = false;
                        if (!fsSingPlatter.singAvailable) {
                            root.playerBridge.enable_sing_on_the_fly();
                        } else {
                            root.playerBridge.toggle_sing_mode();
                        }
                    }
                }
                onCanceled: {
                    didDrag = false;
                    pendingDisable = false;
                    fsSingPlatter.rubberDragging = false;
                    fsSingPlatter.overscrollPx = 0.0;
                }
                onWheel: (wheel) => {
                    if (fsSingPlatter.singEnabled && root.playerBridge) {
                        var step = wheel.angleDelta.y > 0 ? 0.05 : -0.05;
                        var rawNext = fsSingPlatter.vocLevel + step;
                        var next = Math.max(0.10, Math.min(1.0, rawNext));
                        root.playerBridge.adjust_vocal_level(next);
                        if (rawNext > 1.0) {
                            fsSingPlatter.overscrollPx = Math.min(16.0, fsSingPlatter.overscrollPx + 8.0);
                            singWheelBounceTimer.restart();
                        } else if (rawNext < 0.10) {
                            fsSingPlatter.overscrollPx = Math.max(-16.0, fsSingPlatter.overscrollPx - 8.0);
                            singWheelBounceTimer.restart();
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        id: fsLangPopover
        visible: opacity > 0.01 && root.rightPaneMode === "lyrics" && (root.hasTranslations || root.hasTransliterations || (Theme.lyricsOfflineRomanization && root.lyricsBridge && root.lyricsBridge.has_lyrics))
        opacity: root.langMenuOpen ? 1.0 : 0.0
        scale: root.langMenuOpen ? 1.0 : 0.94
        transformOrigin: Item.BottomRight
        anchors.right: fsBottomRightControls.right
        anchors.rightMargin: (fsSingPlatter.visible ? (fsSingPlatter.width + fsBottomRightControls.spacing) : 0)
        anchors.bottom: fsBottomRightControls.top
        anchors.bottomMargin: 10
        width: 204
        height: fsLangCol.implicitHeight + 12
        radius: 12
        color: "transparent"
        z: 50

        RectShadow {
            radius: 12
            offsetY: 8
            blur: 24
            color: "#66000000"
            hollow: true
        }

        GlassBackdrop {
            anchors.fill: parent
            visible: fsLangPopover.visible && !Theme.increasedContrast
            sourceItem: fsBackdropAndLyrics
            live: fsLangPopover.visible && !Theme.increasedContrast
            blurStrength: Theme.glassBlurStrength
            saturation: Theme.glassSaturation
            cornerRadius: 12
            sourceRect: {
                const _deps = fsLangPopover.x + fsLangPopover.y + fsLangPopover.width + fsLangPopover.height + root.width + root.height
                if (fsBackdropAndLyrics.width <= 0 || fsBackdropAndLyrics.height <= 0) return Qt.rect(0, 0, 1, 1)
                const rx = Math.max(0, Math.min(fsBackdropAndLyrics.width - 1, fsLangPopover.x))
                const ry = Math.max(0, Math.min(fsBackdropAndLyrics.height - 1, fsLangPopover.y))
                const rw = Math.max(1, Math.min(fsBackdropAndLyrics.width - rx, fsLangPopover.width))
                const rh = Math.max(1, Math.min(fsBackdropAndLyrics.height - ry, fsLangPopover.height))
                return Qt.rect(rx, ry, rw, rh)
            }
        }

        // @style "FullscreenPlayer ContextMenu"
        Rectangle {
            anchors.fill: parent
            radius: 12
            color: Theme.increasedContrast ? "#eb1e1e22" : "#a81e1e22"
            border.width: 1
            border.color: "#28ffffff"
        }

        Behavior on opacity {
            NumberAnimation {
                duration: Theme.reducedMotion ? 0 : Theme.animBottomSheetMs
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.bezierStandardDecelerate
            }
        }
        Behavior on scale {
            enabled: !Theme.reducedMotion
            NumberAnimation {
                duration: Theme.animBottomSheetMs
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.bezierEmphasizedDecelerate
            }
        }

        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.AllButtons
        }

        ColumnLayout {
            id: fsLangCol
            anchors.fill: parent
            anchors.margins: 6
            spacing: 2

            Rectangle {
                visible: root.hasTranslations || (Theme.lyricsOfflineRomanization && root.lyricsBridge && root.lyricsBridge.has_lyrics)
                Layout.fillWidth: true
                height: 34
                radius: 8
                color: fsTrMenuM.containsMouse ? "#24ffffff" : "transparent"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 8

                    SvgIcon {
                        width: 16
                        height: 16
                        iconWidth: 16
                        iconHeight: 16
                        source: root.showTranslation ? "qrc:/icons/translate-on.svg" : "qrc:/icons/translate.svg"
                        iconColor: root.showTranslation ? Theme.keyAccentColor : "#ebffffff"
                    }

                    Text {
                        Layout.fillWidth: true
                        text: (root.lyricsBridge && root.lyricsBridge.translation_loading)
                            ? Strings.t("Amuseic.Lyrics.Translating")
                            : (root.showTranslation ? Strings.t("Amuseic.Lyrics.HideTranslation") : Strings.t("Amuseic.Lyrics.ShowTranslation"))
                        font.family: Typography.fontFamily
                        font.pixelSize: 13
                        color: "#ffffff"
                    }
                }

                MouseArea {
                    id: fsTrMenuM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (root.lyricsBridge) root.lyricsBridge.set_translation_enabled(!root.showTranslation)
                        root.langMenuOpen = false
                    }
                }
            }

            Rectangle {
                visible: root.hasTransliterations || (Theme.lyricsOfflineRomanization && root.lyricsBridge && root.lyricsBridge.has_lyrics)
                Layout.fillWidth: true
                height: 34
                radius: 8
                color: fsTlMenuM.containsMouse ? "#24ffffff" : "transparent"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 8

                    Text {
                        text: "Aa"
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: root.showTransliteration ? Theme.keyAccentColor : "#ebffffff"
                    }

                    Text {
                        Layout.fillWidth: true
                        text: (root.lyricsBridge && root.lyricsBridge.transliteration_loading)
                            ? Strings.t("Amuseic.Lyrics.Transliterating")
                            : (root.showTransliteration ? Strings.t("Amuseic.Lyrics.HidePronunciation") : Strings.t("Amuseic.Lyrics.ShowPronunciation"))
                        font.family: Typography.fontFamily
                        font.pixelSize: 13
                        color: "#ffffff"
                    }
                }

                MouseArea {
                    id: fsTlMenuM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (root.lyricsBridge) root.lyricsBridge.set_transliteration_enabled(!root.showTransliteration)
                        root.langMenuOpen = false
                    }
                }
            }
        }
    }

    Rectangle {
        id: fsAudioPopover
        visible: opacity > 0.01 && fsQualityBadgeAnchor.visible
        opacity: root.showAudioPopover ? 1.0 : 0.0
        scale: root.showAudioPopover ? 1.0 : 0.94
        transformOrigin: Item.Bottom
        readonly property point anchorTopCenter: {
            const _deps = root.width + root.height + mainArea.x + mainArea.y + mainArea.width + mainArea.height
                + leftPlayerCol.x + leftPlayerCol.y + leftPlayerCol.width + leftPlayerCol.height
                + playerStack.height + fsQualityBadgeAnchor.x + fsQualityBadgeAnchor.y
                + fsQualityBadgeAnchor.width + fsQualityBadgeAnchor.height
            return fsQualityBadgeAnchor.mapToItem(root, fsQualityBadgeAnchor.width * 0.5, 0)
        }
        x: Math.max(12, Math.min(root.width - width - 12, Math.round(anchorTopCenter.x - width * 0.5)))
        y: Math.max(12, Math.round(anchorTopCenter.y - height - 10))
        width: Math.max(186, popCol.implicitWidth + 32)
        height: popCol.implicitHeight + 28
        radius: 14
        color: "transparent"
        z: 50

        RectShadow {
            radius: 14
            offsetY: 8
            blur: 24
            color: "#66000000"
            hollow: true
        }

        GlassBackdrop {
            anchors.fill: parent
            visible: fsAudioPopover.visible && !Theme.increasedContrast
            sourceItem: fsBackdropAndLyrics
            live: fsAudioPopover.visible && !Theme.increasedContrast
            blurStrength: Theme.glassBlurStrength
            saturation: Theme.glassSaturation
            cornerRadius: 14
            sourceRect: {
                const _deps = fsAudioPopover.x + fsAudioPopover.y + fsAudioPopover.width + fsAudioPopover.height + root.width + root.height
                if (fsBackdropAndLyrics.width <= 0 || fsBackdropAndLyrics.height <= 0) return Qt.rect(0, 0, 1, 1)
                const rx = Math.max(0, Math.min(fsBackdropAndLyrics.width - 1, fsAudioPopover.x))
                const ry = Math.max(0, Math.min(fsBackdropAndLyrics.height - 1, fsAudioPopover.y))
                const rw = Math.max(1, Math.min(fsBackdropAndLyrics.width - rx, fsAudioPopover.width))
                const rh = Math.max(1, Math.min(fsBackdropAndLyrics.height - ry, fsAudioPopover.height))
                return Qt.rect(rx, ry, rw, rh)
            }
        }

        // @style "FullscreenPlayer ContextMenu"
        Rectangle {
            anchors.fill: parent
            radius: 14
            color: Theme.increasedContrast ? "#eb1e1e22" : "#a81e1e22"
            border.width: 1
            border.color: "#28ffffff"
        }

        Behavior on opacity {
            NumberAnimation {
                duration: Theme.reducedMotion ? 0 : Theme.animBottomSheetMs
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.bezierStandardDecelerate
            }
        }
        Behavior on scale {
            enabled: !Theme.reducedMotion
            NumberAnimation {
                duration: Theme.animBottomSheetMs
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.bezierEmphasizedDecelerate
            }
        }

        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.AllButtons
        }

        ColumnLayout {
            id: popCol
            anchors.centerIn: parent
            spacing: 6

            SvgIcon {
                visible: fsQualityBadgeAnchor.isLossless || fsQualityBadgeAnchor.isDolby
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: fsQualityBadgeAnchor.isDolby ? 30 : 32
                Layout.preferredHeight: fsQualityBadgeAnchor.isDolby ? 21 : 20
                iconWidth: Layout.preferredWidth
                iconHeight: Layout.preferredHeight
                source: fsQualityBadgeAnchor.isDolby ? "qrc:/icons/dolby.svg" : "qrc:/icons/lossless.svg"
                iconColor: "#ffffff"
            }

            Text {
                Layout.alignment: Qt.AlignHCenter
                text: fsQualityBadgeAnchor.badgeText
                font.family: Typography.fontFamily
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: "#ffffff"
            }

            Text {
                visible: fsQualityBadgeAnchor.detailText.length > 0
                Layout.alignment: Qt.AlignHCenter
                text: fsQualityBadgeAnchor.detailText
                font.family: Typography.fontFamily
                font.pixelSize: 11
                color: "#b3ffffff"
            }

            // @style "FullscreenPlayer > .controls > .hero" hover=popBtnMouse.containsMouse pressed=popBtnMouse.pressed morph
            Rectangle {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 4
                Layout.preferredWidth: popBtnTxt.implicitWidth + 24
                Layout.preferredHeight: 26
                radius: 13
                color: popBtnMouse.containsMouse ? Qt.lighter(Theme.accentColor, 1.1) : Theme.accentColor

                // @style "FullscreenPlayer > .controls > .hero" kind=text
                Text {
                    id: popBtnTxt
                    anchors.centerIn: parent
                    text: Strings.t("Amuseic.Player.AudioQualitySettings")
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    color: "#ffffff"
                }

                MouseArea {
                    id: popBtnMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.showAudioPopover = false
                        root.openAudioSettingsRequested()
                    }
                }
            }
        }
    }

    component FsTransportButton: Item {
        id: fsBtnRoot
        property url iconSource: ""
        property int iconSize: 20
        property int buttonSize: 36
        property bool active: false
        property bool isHero: false
        property bool isTonal: false
        property color iconColorOverride: active ? "#1c1c1e" : "#ebffffff"
        property bool triggerOnPress: false
        signal clicked()

        width: buttonSize
        height: buttonSize
        scale: (fsBtnRoot.enabled && fsBtnMouse.pressed) ? 0.90 : 1.0
        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        // @style "FullscreenPlayer > .controls" kind=transport hero=fsBtnRoot.isHero tonal=fsBtnRoot.isTonal active=fsBtnRoot.active pressed=fsBtnMouse.pressed hovered=fsBtnMouse.containsMouse enabled=fsBtnRoot.enabled morph
        Rectangle {
            anchors.fill: parent
            radius: width / 2
            color: !fsBtnRoot.enabled
                ? "transparent"
                : (fsBtnRoot.active
                    ? (fsBtnMouse.pressed ? "#ffffff" : "#e6ffffff")
                    : (fsBtnMouse.pressed ? "#33ffffff" : (fsBtnMouse.containsMouse ? "#1fffffff" : "transparent")))
            Behavior on color { ColorAnimation { duration: 110 } }
        }

        // @style "FullscreenPlayer > .controls" kind=transport-icon hero=fsBtnRoot.isHero tonal=fsBtnRoot.isTonal active=fsBtnRoot.active
        SvgIcon {
            anchors.centerIn: parent
            width: iconSize
            height: iconSize
            iconWidth: iconSize
            iconHeight: iconSize
            source: iconSource
            iconColor: iconColorOverride
        }

        MouseArea {
            id: fsBtnMouse
            anchors.fill: parent
            enabled: fsBtnRoot.enabled
            hoverEnabled: fsBtnRoot.enabled
            cursorShape: fsBtnRoot.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onPressed: (mouse) => {
                if (fsBtnRoot.enabled && fsBtnRoot.triggerOnPress && mouse.button === Qt.LeftButton) fsBtnRoot.clicked()
            }
            onClicked: if (fsBtnRoot.enabled && !fsBtnRoot.triggerOnPress) parent.clicked()
        }
    }
}
