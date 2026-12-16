import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import QtMultimedia
import "../singletons"
import "../components"

Window {
    id: root
    property var playerBridge: null
    property var appBridge: null
    readonly property alias mediaPosMs: videoMedia.position
    readonly property alias mediaHasVideo: videoMedia.hasVideo
    readonly property alias mediaErrorStr: videoMedia.errorString

    readonly property bool activeVideo: playerBridge ? (playerBridge.is_video && playerBridge.video_url.length > 0 && !playerBridge.cast_connected) : false
    readonly property string windowChromeMode: appBridge ? appBridge.window_chrome_mode() : (Qt.platform.os === "osx" ? "macos" : "native")
    readonly property bool isMac: Qt.platform.os === "osx"
    readonly property bool isMacChrome: windowChromeMode === "macos"
    readonly property bool isWindowsExpandedChrome: windowChromeMode === "windows-expanded"
    readonly property bool isLinuxCsdChrome: windowChromeMode === "linux-csd"
    readonly property bool isNativeChrome: windowChromeMode === "native"
    readonly property bool hasNativeTrafficLights: isMacChrome && !miniMode && !isWindowFullscreen
    readonly property bool hasRightWindowControls: (isWindowsExpandedChrome || isLinuxCsdChrome) && !miniMode && !isWindowFullscreen
    readonly property bool hasSystemCloseControl: (isMacChrome || isWindowsExpandedChrome || isLinuxCsdChrome || isNativeChrome) && !miniMode && !isWindowFullscreen
    readonly property int topRightWindowInset: isWindowsExpandedChrome ? 142 : (isLinuxCsdChrome ? 116 : 0)
    readonly property bool amuseicForceDarkChrome: true

    property bool hudVisible: true
    property bool ccMenuOpen: false
    property int selectedSubtitleIndex: 0
    property bool isWindowFullscreen: false
    property bool miniMode: false
    property int pendingSeekMs: -1
    property bool isScrubbing: false
    property real scrubFraction: 0.0
    property real _lastSeekEpochMs: 0
    property real _lastProgressSyncMs: 0
    property real _lastPointerX: -1
    property real _lastPointerY: -1

    property bool _hasNormalGeom: false
    property bool _savedNormalMaximized: true
    property int _savedNormalW: 960
    property int _savedNormalH: 540
    property int _savedNormalX: -1
    property int _savedNormalY: -1

    property bool _hasMiniGeom: false
    property int _savedMiniW: 400
    property int _savedMiniH: 225
    property int _savedMiniX: -1
    property int _savedMiniY: -1

    readonly property real displayFraction: {
        if (root.isScrubbing) return Math.max(0, Math.min(1, root.scrubFraction))
        if (videoMedia.duration > 0) return Math.max(0, Math.min(1, videoMedia.position / videoMedia.duration))
        return 0
    }
    readonly property real displayPosMs: {
        if (root.isScrubbing && videoMedia.duration > 0) {
            return Math.round(root.displayFraction * videoMedia.duration)
        }
        return videoMedia.position
    }

    visible: root.activeVideo
    color: root.miniMode ? "transparent" : "#000000"
    width: 960
    height: 540
    minimumWidth: miniMode ? 300 : 480
    minimumHeight: miniMode ? 169 : 270
    flags: miniMode
        ? (Qt.Window | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint)
        : (isWindowsExpandedChrome
            ? (Qt.Window | Qt.ExpandedClientAreaHint | Qt.NoTitleBarBackgroundHint
               | Qt.CustomizeWindowHint | Qt.WindowMinimizeButtonHint
               | Qt.WindowMaximizeButtonHint | Qt.WindowCloseButtonHint)
            : (isLinuxCsdChrome ? (Qt.Window | Qt.FramelessWindowHint) : Qt.Window))
    title: {
        if (!playerBridge) return "AMuseic Video"
        const t = playerBridge.track_title || ""
        const a = playerBridge.track_artist || ""
        if (t.length > 0 && a.length > 0) return t + " \u2014 " + a
        return t.length > 0 ? t : "AMuseic Video"
    }

    function syncWindowChrome() {
        if (!root.appBridge) return
        Qt.callLater(function() {
            if (root.appBridge && root.activeVideo) {
                root.appBridge.configure_window()
            }
        })
        macosChromeTimer.restart()
    }

    function saveCurrentGeometry() {
        if (!root.activeVideo) return
        if (root.miniMode) {
            if (root.width >= 300 && root.height >= 169) {
                root._savedMiniW = root.width
                root._savedMiniH = root.height
                root._savedMiniX = root.x
                root._savedMiniY = root.y
                root._hasMiniGeom = true
            }
        } else if (!root.isWindowFullscreen && root.visibility !== Window.FullScreen) {
            const isMax = (root.visibility === Window.Maximized)
            root._savedNormalMaximized = isMax
            if (!isMax && root.width >= 480 && root.height >= 270) {
                root._savedNormalW = root.width
                root._savedNormalH = root.height
                root._savedNormalX = root.x
                root._savedNormalY = root.y
            }
            root._hasNormalGeom = true
        }
    }

    function applyMiniGeometry() {
        let targetW = 400
        let targetH = 225
        let targetX = -1
        let targetY = -1
        if (root._hasMiniGeom) {
            targetW = Math.max(300, root._savedMiniW)
            targetH = Math.max(169, root._savedMiniH)
            targetX = root._savedMiniX
            targetY = root._savedMiniY
        } else if (Screen.desktopAvailableWidth > 0 && Screen.desktopAvailableHeight > 0) {
            targetX = Math.max(20, Screen.desktopAvailableWidth - targetW - 24)
            targetY = Math.max(40, Screen.desktopAvailableHeight - targetH - 24)
        }
        root.width = targetW
        root.height = targetH
        if (targetX >= 0 && targetY >= 0) {
            root.x = targetX
            root.y = targetY
        }
        Qt.callLater(function() {
            if (root.activeVideo && root.miniMode) {
                root.width = targetW
                root.height = targetH
                if (targetX >= 0 && targetY >= 0) {
                    root.x = targetX
                    root.y = targetY
                }
            }
        })
    }

    function applyNormalGeometry() {
        if (!root._hasNormalGeom || root._savedNormalMaximized) {
            Qt.callLater(function() {
                if (root.activeVideo && !root.miniMode && !root.isWindowFullscreen) {
                    root.showMaximized()
                    root.syncWindowChrome()
                }
            })
        } else {
            const targetW = Math.max(480, root._savedNormalW)
            const targetH = Math.max(270, root._savedNormalH)
            const targetX = root._savedNormalX
            const targetY = root._savedNormalY
            root.showNormal()
            root.width = targetW
            root.height = targetH
            if (targetX >= 0 && targetY >= 0) {
                root.x = targetX
                root.y = targetY
            }
            Qt.callLater(function() {
                if (root.activeVideo && !root.miniMode && !root.isWindowFullscreen) {
                    root.width = targetW
                    root.height = targetH
                    if (targetX >= 0 && targetY >= 0) {
                        root.x = targetX
                        root.y = targetY
                    }
                    root.syncWindowChrome()
                }
            })
        }
    }

    function toggleFullscreen() {
        if (root.miniMode) {
            root.setMiniMode(false)
        }
        if (root.isWindowFullscreen || root.visibility === Window.FullScreen) {
            root.isWindowFullscreen = false
            root.applyNormalGeometry()
        } else {
            root.saveCurrentGeometry()
            root.showFullScreen()
            root.isWindowFullscreen = true
        }
        root.syncWindowChrome()
        root.revealHud()
    }

    function setMiniMode(enable) {
        if (root.miniMode === enable) return
        root.saveCurrentGeometry()
        if (enable) {
            if (root.isWindowFullscreen || root.visibility === Window.FullScreen || root.visibility === Window.Maximized) {
                root.showNormal()
                root.isWindowFullscreen = false
            }
            root.ccMenuOpen = false
            root.miniMode = true
            root.applyMiniGeometry()
        } else {
            root.miniMode = false
            root.applyNormalGeometry()
        }
        root.syncWindowChrome()
        root.raise()
        root.requestActivate()
        root.revealHud()
    }

    function applySeek(frac, forceNow) {
        if (!videoMedia.seekable || videoMedia.duration <= 0) return
        const clamped = Math.max(0, Math.min(1, frac))
        const now = Date.now()
        if (forceNow || (now - root._lastSeekEpochMs) >= 70) {
            root._lastSeekEpochMs = now
            const targetMs = Math.round(clamped * videoMedia.duration)
            videoMedia.position = targetMs
            if (playerBridge) {
                playerBridge.sync_video_progress(targetMs, videoMedia.duration)
            }
        }
    }

    Connections {
        target: root.playerBridge
        function onIs_playingChanged() {
            if (!root.activeVideo || !root.playerBridge) return
            if (root.playerBridge.is_playing) {
                if (videoMedia.playbackState !== MediaPlayer.PlayingState) {
                    videoMedia.play()
                }
            } else {
                if (videoMedia.playbackState === MediaPlayer.PlayingState) {
                    videoMedia.pause()
                }
            }
            root.revealHud()
        }
        function onVideo_seek_requested(positionMs) {
            if (!root.activeVideo) {
                root.pendingSeekMs = Math.max(0, positionMs)
                return
            }
            if (videoMedia.mediaStatus !== MediaPlayer.LoadedMedia && videoMedia.mediaStatus !== MediaPlayer.BufferedMedia) {
                root.pendingSeekMs = Math.max(0, positionMs)
                return
            }
            const clamped = Math.max(0, videoMedia.duration > 0 ? Math.min(videoMedia.duration, positionMs) : positionMs)
            root.pendingSeekMs = -1
            videoMedia.position = clamped
            root.revealHud()
        }
    }

    onVisibleChanged: {
        if (visible && root.activeVideo) {
            root.syncWindowChrome()
        }
    }

    onVisibilityChanged: {
        const fs = (root.visibility === Window.FullScreen)
        if (root.isWindowFullscreen !== fs) {
            root.isWindowFullscreen = fs
        }
        if (root.activeVideo) {
            root.syncWindowChrome()
        }
    }

    onClosing: (close) => {
        root.saveCurrentGeometry()
        videoMedia.stop()
        if (root.isWindowFullscreen || root.visibility === Window.FullScreen) {
            root.showNormal()
            root.isWindowFullscreen = false
        }
        if (playerBridge) playerBridge.close_video()
    }

    readonly property var subtitleTracks: {
        if (!playerBridge || !playerBridge.video_subtitles_json) return []
        try {
            const parsed = JSON.parse(playerBridge.video_subtitles_json)
            return Array.isArray(parsed) ? parsed : []
        } catch (e) {
            return []
        }
    }

    readonly property string activeCueText: {
        if (selectedSubtitleIndex < 0 || selectedSubtitleIndex >= subtitleTracks.length) return ""
        const cues = subtitleTracks[selectedSubtitleIndex].cues || []
        const pos = videoMedia.position
        for (let i = 0; i < cues.length; i++) {
            if (pos >= cues[i].start_ms && pos <= cues[i].end_ms) {
                return cues[i].text || ""
            }
        }
        return ""
    }

    function formatClock(ms) {
        const s = Math.max(0, Math.floor((ms || 0) / 1000))
        const m = Math.floor(s / 60)
        const sec = s % 60
        return m + ":" + (sec < 10 ? "0" : "") + sec
    }

    function revealHud() {
        hudVisible = true
        if (videoMedia.playbackState === MediaPlayer.PlayingState
            && !ccMenuOpen
            && !root.isScrubbing
            && !scrubMouse.containsMouse
            && !volSliderMouse.pressed) {
            hudHideTimer.restart()
        } else {
            hudHideTimer.stop()
        }
    }

    property bool _lastActiveVideo: false

    Component.onCompleted: {
        if (root.activeVideo) root.handleActiveVideoChanged()
    }

    onActiveVideoChanged: root.handleActiveVideoChanged()

    function handleActiveVideoChanged() {
        if (root._lastActiveVideo === root.activeVideo) return
        root._lastActiveVideo = root.activeVideo
        if (root.activeVideo) {
            if (playerBridge && root.pendingSeekMs < 0 && playerBridge.position_ms > 500) {
                root.pendingSeekMs = playerBridge.position_ms
            }
            selectedSubtitleIndex = subtitleTracks.length > 0 ? 0 : -1
            ccMenuOpen = false
            isScrubbing = false
            _lastPointerX = -1
            _lastPointerY = -1
            hudVisible = true
            hudHideTimer.restart()
            if (root.miniMode) {
                root.applyMiniGeometry()
            } else {
                root.applyNormalGeometry()
            }
            syncWindowChrome()
            Qt.callLater(function() {
                if (root.activeVideo) {
                    root.raise()
                    root.requestActivate()
                }
            })
        } else {
            hudHideTimer.stop()
            macosChromeTimer.stop()
            isScrubbing = false
            videoMedia.stop()
            if (isWindowFullscreen || root.visibility === Window.FullScreen) {
                root.showNormal()
                isWindowFullscreen = false
            }
        }
    }

    Timer {
        id: macosChromeTimer
        interval: 80
        repeat: false
        onTriggered: {
            if (root.appBridge && root.activeVideo) {
                root.appBridge.configure_window()
            }
        }
    }

    Shortcut {
        sequence: "Space"
        enabled: root.activeVideo
        onActivated: {
            if (videoMedia.playbackState === MediaPlayer.PlayingState) videoMedia.pause()
            else videoMedia.play()
            root.revealHud()
        }
    }
    Shortcut {
        sequence: "Left"
        enabled: root.activeVideo
        onActivated: {
            videoMedia.position = Math.max(0, videoMedia.position - 10000)
            root.revealHud()
        }
    }
    Shortcut {
        sequence: "Right"
        enabled: root.activeVideo
        onActivated: {
            const dur = videoMedia.duration > 0 ? videoMedia.duration : (videoMedia.position + 10000)
            videoMedia.position = Math.min(dur, videoMedia.position + 10000)
            root.revealHud()
        }
    }
    Shortcut {
        sequence: "F"
        enabled: root.activeVideo
        onActivated: root.toggleFullscreen()
    }
    Shortcut {
        sequence: "P"
        enabled: root.activeVideo
        onActivated: root.setMiniMode(!root.miniMode)
    }
    Shortcut {
        sequence: "M"
        enabled: root.activeVideo
        onActivated: {
            if (playerBridge) playerBridge.toggle_mute()
            root.revealHud()
        }
    }
    Shortcut {
        sequence: "Escape"
        enabled: root.activeVideo
        onActivated: {
            if (root.ccMenuOpen) {
                root.ccMenuOpen = false
                root.revealHud()
            } else if (root.isWindowFullscreen || root.visibility === Window.FullScreen) {
                root.isWindowFullscreen = false
                root.applyNormalGeometry()
                root.syncWindowChrome()
                root.revealHud()
            } else if (root.miniMode) {
                root.setMiniMode(false)
            } else {
                root.saveCurrentGeometry()
                videoMedia.stop()
                if (playerBridge) playerBridge.close_video()
            }
        }
    }

    Timer {
        id: hudHideTimer
        interval: 2600
        repeat: false
        onTriggered: {
            if (root.activeVideo
                && videoMedia.playbackState === MediaPlayer.PlayingState
                && !root.ccMenuOpen
                && !root.isScrubbing
                && !scrubMouse.containsMouse
                && !volSliderMouse.pressed) {
                root.hudVisible = false
            }
        }
    }

    // @slot VideoPlayer playerBridge=root.playerBridge
    Rectangle {
        id: viewport
        anchors.fill: parent
        // @style-prop VideoPlayer borderRadius
        radius: root.miniMode ? 16 : 0
        color: "#000000"
        clip: true

        MediaDevices {
            id: mediaDevices
        }

        MediaPlayer {
            id: videoMedia
            source: root.activeVideo ? (playerBridge.video_url || "") : ""
            autoPlay: true
            audioOutput: AudioOutput {
                device: mediaDevices.defaultAudioOutput
                volume: playerBridge ? ((playerBridge.is_muted || playerBridge.cast_connected) ? 0.0 : playerBridge.volume) : 0.8
            }
            videoOutput: videoOutput
            onErrorOccurred: (err, errStr) => console.warn("[amuseic-video] MediaPlayer error:", err, errStr, "src=", source)
            onMediaStatusChanged: {
                if (mediaStatus === MediaPlayer.EndOfMedia && playerBridge) {
                    playerBridge.report_video_ended()
                } else if (mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia) {
                    if (root.pendingSeekMs >= 0) {
                        const target = videoMedia.duration > 0
                            ? Math.min(videoMedia.duration, root.pendingSeekMs)
                            : root.pendingSeekMs
                        root.pendingSeekMs = -1
                        videoMedia.position = Math.max(0, target)
                    }
                    if (playbackState === MediaPlayer.PlayingState) {
                        hudHideTimer.restart()
                    }
                }
            }
            onPositionChanged: {
                if (!root.activeVideo || !playerBridge || root.isScrubbing) return
                const now = Date.now()
                if ((now - root._lastProgressSyncMs) >= 200) {
                    root._lastProgressSyncMs = now
                    playerBridge.sync_video_progress(position, duration)
                }
            }
            onDurationChanged: {
                if (root.activeVideo && playerBridge && duration > 0) {
                    playerBridge.sync_video_progress(position, duration)
                }
            }
            onPlaybackStateChanged: {
                if (root.activeVideo && playerBridge && playbackState !== MediaPlayer.StoppedState) {
                    playerBridge.sync_video_playing(playbackState === MediaPlayer.PlayingState)
                }
                if (playbackState !== MediaPlayer.PlayingState) {
                    root.hudVisible = true
                    hudHideTimer.stop()
                } else if (!root.ccMenuOpen && !root.isScrubbing && !volSliderMouse.pressed) {
                    hudHideTimer.restart()
                }
            }
            Component.onDestruction: {
                stop()
                source = ""
            }
        }

        Item {
            id: videoBackdropSource
            anchors.fill: parent

            Rectangle {
                anchors.fill: parent
                color: "#000000"
            }

            VideoOutput {
                id: videoOutput
                anchors.fill: parent
                fillMode: VideoOutput.PreserveAspectFit
            }
        }

        HoverHandler {
            id: pointerTracker
            enabled: root.activeVideo
            cursorShape: root.hudVisible ? Qt.ArrowCursor : Qt.BlankCursor
            onPointChanged: {
                const p = pointerTracker.point.position
                if (root._lastPointerX < 0 || Math.abs(p.x - root._lastPointerX) > 2 || Math.abs(p.y - root._lastPointerY) > 2) {
                    root._lastPointerX = p.x
                    root._lastPointerY = p.y
                    root.revealHud()
                }
            }
        }

        Item {
            id: surfaceArea
            anchors.fill: parent

            DragHandler {
                enabled: root.miniMode && !root.isScrubbing && !scrubMouse.containsMouse && !volSliderMouse.containsMouse
                target: null
                onActiveChanged: if (active) root.startSystemMove()
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton
                cursorShape: root.hudVisible ? Qt.ArrowCursor : Qt.BlankCursor
                onClicked: {
                    if (root.ccMenuOpen) {
                        root.ccMenuOpen = false
                        root.revealHud()
                        return
                    }
                    if (videoMedia.playbackState === MediaPlayer.PlayingState) {
                        videoMedia.pause()
                    } else {
                        videoMedia.play()
                    }
                    root.revealHud()
                }
                onDoubleClicked: {
                    if (root.miniMode) {
                        root.setMiniMode(false)
                    } else {
                        root.toggleFullscreen()
                    }
                }
            }
        }

        Item {
            id: topDragStrip
            visible: !root.miniMode && !root.isWindowFullscreen
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.rightMargin: root.hasRightWindowControls ? root.topRightWindowInset : 0
            height: 44

            DragHandler {
                enabled: topDragStrip.visible
                target: null
                onActiveChanged: if (active) root.startSystemMove()
            }

            TapHandler {
                enabled: topDragStrip.visible && root.isLinuxCsdChrome
                onDoubleTapped: {
                    if (root.visibility === Window.Maximized) root.showNormal()
                    else root.showMaximized()
                }
            }
        }

        Rectangle {
            visible: root.activeCueText.length > 0
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: root.miniMode
                ? (root.hudVisible ? 52 : 12)
                : (root.hudVisible ? 156 : 36)
            Behavior on anchors.bottomMargin { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            width: Math.min(parent.width * 0.84, subtitleLabel.implicitWidth + (root.miniMode ? 16 : 30))
            height: subtitleLabel.implicitHeight + (root.miniMode ? 8 : 14)
            radius: root.miniMode ? 6 : 8
            color: "#b8000000"

            Text {
                id: subtitleLabel
                anchors.centerIn: parent
                width: Math.min(viewport.width * 0.80, implicitWidth)
                text: root.activeCueText
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.family: Typography.fontFamily
                font.pixelSize: root.miniMode ? 12 : 20
                font.weight: Font.Medium
                color: "#ffffff"
            }
        }

        Rectangle {
            id: topHud
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: root.miniMode ? 48 : 84
            opacity: root.hudVisible ? 1.0 : 0.0
            visible: opacity > 0.01
            enabled: root.hudVisible
            Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#bf000000" }
                GradientStop { position: 1.0; color: "#00000000" }
            }

            RowLayout {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.topMargin: root.miniMode ? 10 : ((root.hasNativeTrafficLights || root.hasRightWindowControls) ? 10 : 16)
                anchors.leftMargin: root.miniMode ? 10 : (root.hasNativeTrafficLights ? 78 : 18)
                anchors.rightMargin: root.miniMode ? 10 : (root.hasRightWindowControls ? (root.topRightWindowInset + 8) : 18)
                spacing: 8

                Item {
                    visible: !root.hasSystemCloseControl
                    Layout.preferredWidth: root.miniMode ? 26 : 32
                    Layout.preferredHeight: root.miniMode ? 26 : 32

                    FrostedPillBackdrop {
                        anchors.fill: parent
                        sourceItem: videoBackdropSource
                        pageBgColor: "#000000"
                        variant: "darkPlatter"
                        radius: width * 0.5
                        hovered: exitBtnMouse.containsMouse
                        pressed: exitBtnMouse.pressed
                        borderWidth: 1
                        borderColor: "#30ffffff"
                        active: root.hudVisible && parent.visible
                    }

                    SvgIcon {
                        anchors.centerIn: parent
                        width: root.miniMode ? 10 : 12
                        height: root.miniMode ? 10 : 12
                        iconWidth: width
                        iconHeight: height
                        source: "qrc:/icons/close.svg"
                        iconColor: "#ffffff"
                    }

                    MouseArea {
                        id: exitBtnMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        preventStealing: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.saveCurrentGeometry()
                            videoMedia.stop()
                            if (playerBridge) playerBridge.close_video()
                        }
                    }
                }

                Text {
                    visible: root.miniMode
                    Layout.fillWidth: true
                    text: playerBridge ? (playerBridge.track_title || "") : ""
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignHCenter
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    color: "#e6ffffff"
                }

                Item {
                    visible: !root.miniMode
                    Layout.fillWidth: true
                }

                Item {
                    visible: playerBridge && playerBridge.is_preview && !root.miniMode
                    Layout.preferredWidth: previewTxt.implicitWidth + 16
                    Layout.preferredHeight: 24

                    FrostedPillBackdrop {
                        anchors.fill: parent
                        sourceItem: videoBackdropSource
                        pageBgColor: "#000000"
                        variant: "darkPlatter"
                        radius: 12
                        borderWidth: 1
                        borderColor: "#26ffffff"
                        active: root.hudVisible && parent.visible
                    }

                    Text {
                        id: previewTxt
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.Preview.AllCaps")
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: "#ffffff"
                    }
                }

                Item {
                    Layout.preferredWidth: root.miniMode ? 26 : 32
                    Layout.preferredHeight: root.miniMode ? 26 : 32

                    FrostedPillBackdrop {
                        anchors.fill: parent
                        sourceItem: videoBackdropSource
                        pageBgColor: "#000000"
                        variant: "darkPlatter"
                        radius: width * 0.5
                        hovered: miniToggleMouse.containsMouse
                        pressed: miniToggleMouse.pressed
                        borderWidth: 1
                        borderColor: "#30ffffff"
                        active: root.hudVisible
                    }

                    SvgIcon {
                        anchors.centerIn: parent
                        width: root.miniMode ? 12 : 14
                        height: root.miniMode ? 12 : 14
                        iconWidth: width
                        iconHeight: height
                        source: root.miniMode ? "qrc:/icons/expand.svg" : "qrc:/icons/miniplayer.svg"
                        iconColor: "#ffffff"
                    }

                    MouseArea {
                        id: miniToggleMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        preventStealing: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.setMiniMode(!root.miniMode)
                    }
                }
            }
        }

        Row {
            id: miniCenterControls
            visible: root.miniMode && opacity > 0.01
            opacity: root.hudVisible ? 1.0 : 0.0
            enabled: root.miniMode && root.hudVisible
            anchors.centerIn: parent
            anchors.verticalCenterOffset: -4
            spacing: 16
            Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

            Item {
                width: 30
                height: 30
                anchors.verticalCenter: parent.verticalCenter
                scale: miniPrevMouse.pressed ? 0.92 : 1.0
                Behavior on scale { NumberAnimation { duration: 100 } }

                FrostedPillBackdrop {
                    anchors.fill: parent
                    sourceItem: videoBackdropSource
                    pageBgColor: "#000000"
                    variant: "darkPlatter"
                    radius: 15
                    hovered: miniPrevMouse.containsMouse
                    pressed: miniPrevMouse.pressed
                    borderWidth: 1
                    borderColor: "#2effffff"
                    active: miniCenterControls.visible
                }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 14
                    height: 14
                    iconWidth: 14
                    iconHeight: 14
                    source: "qrc:/icons/previous.svg"
                    iconColor: "#ffffff"
                }

                MouseArea {
                    id: miniPrevMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (playerBridge) playerBridge.previous_track()
                        root.revealHud()
                    }
                }
            }

            Item {
                width: 42
                height: 42
                anchors.verticalCenter: parent.verticalCenter
                scale: miniPlayMouse.pressed ? 0.92 : 1.0
                Behavior on scale { NumberAnimation { duration: 100 } }

                FrostedPillBackdrop {
                    anchors.fill: parent
                    sourceItem: videoBackdropSource
                    pageBgColor: "#000000"
                    variant: "darkPlatter"
                    radius: 21
                    hovered: miniPlayMouse.containsMouse
                    pressed: miniPlayMouse.pressed
                    borderWidth: 1
                    borderColor: "#38ffffff"
                    active: miniCenterControls.visible
                }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 17
                    height: 17
                    iconWidth: 17
                    iconHeight: 17
                    source: videoMedia.playbackState === MediaPlayer.PlayingState ? "qrc:/icons/pause.svg" : "qrc:/icons/play.svg"
                    iconColor: "#ffffff"
                }

                MouseArea {
                    id: miniPlayMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (videoMedia.playbackState === MediaPlayer.PlayingState) videoMedia.pause()
                        else videoMedia.play()
                        root.revealHud()
                    }
                }
            }

            Item {
                width: 30
                height: 30
                anchors.verticalCenter: parent.verticalCenter
                scale: miniNextMouse.pressed ? 0.92 : 1.0
                Behavior on scale { NumberAnimation { duration: 100 } }

                FrostedPillBackdrop {
                    anchors.fill: parent
                    sourceItem: videoBackdropSource
                    pageBgColor: "#000000"
                    variant: "darkPlatter"
                    radius: 15
                    hovered: miniNextMouse.containsMouse
                    pressed: miniNextMouse.pressed
                    borderWidth: 1
                    borderColor: "#2effffff"
                    active: miniCenterControls.visible
                }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 14
                    height: 14
                    iconWidth: 14
                    iconHeight: 14
                    source: "qrc:/icons/next.svg"
                    iconColor: "#ffffff"
                }

                MouseArea {
                    id: miniNextMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (playerBridge) playerBridge.next_track()
                        root.revealHud()
                    }
                }
            }
        }

        Item {
            id: ccMenuContainer
            visible: root.ccMenuOpen && root.hudVisible && !root.miniMode
            anchors.right: bottomHud.right
            anchors.bottom: bottomHud.top
            anchors.rightMargin: 24
            anchors.bottomMargin: 8
            width: 210
            height: ccMenuCol.implicitHeight + 16

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: videoBackdropSource
                pageBgColor: "#000000"
                variant: "darkPlatter"
                radius: 12
                borderWidth: 1
                borderColor: "#33ffffff"
                tintColor: "#cc1a1a1d"
                active: ccMenuContainer.visible
            }

            ColumnLayout {
                id: ccMenuCol
                anchors.fill: parent
                anchors.margins: 8
                spacing: 2

                Text {
                    Layout.leftMargin: 8
                    Layout.topMargin: 2
                    Layout.bottomMargin: 4
                    text: Strings.t("FUSE.OC.Languages.hasSubtitles")
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    font.weight: Font.Bold
                    color: "#99ffffff"
                }

                Rectangle {
                    Layout.fillWidth: true
                    height: 30
                    radius: 6
                    color: offRowMouse.containsMouse ? "#22ffffff" : "transparent"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8

                        Text {
                            Layout.fillWidth: true
                            text: Strings.t("ASE.Web.IPod.Settings.Value.Off")
                            font.family: Typography.fontFamily
                            font.pixelSize: 13
                            color: "#ffffff"
                        }

                        SvgIcon {
                            visible: root.selectedSubtitleIndex < 0
                            width: 12
                            height: 12
                            iconWidth: 12
                            iconHeight: 12
                            source: "qrc:/icons/checkmark.svg"
                            iconColor: "#ffffff"
                        }
                    }

                    MouseArea {
                        id: offRowMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        preventStealing: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.selectedSubtitleIndex = -1
                            root.ccMenuOpen = false
                            root.revealHud()
                        }
                    }
                }

                Repeater {
                    model: root.subtitleTracks
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        height: 30
                        radius: 6
                        color: langRowMouse.containsMouse ? "#22ffffff" : "transparent"

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8

                            Text {
                                Layout.fillWidth: true
                                text: modelData.name || modelData.language || Strings.t("Amuseic.Video.TrackNumber", { index: String(index + 1) })
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: 13
                                color: "#ffffff"
                            }

                            SvgIcon {
                                visible: root.selectedSubtitleIndex === index
                                width: 12
                                height: 12
                                iconWidth: 12
                                iconHeight: 12
                                source: "qrc:/icons/checkmark.svg"
                                iconColor: "#ffffff"
                            }
                        }

                        MouseArea {
                            id: langRowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            preventStealing: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.selectedSubtitleIndex = index
                                root.ccMenuOpen = false
                                root.revealHud()
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            id: bottomHud
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            height: root.miniMode ? 48 : 148
            opacity: root.hudVisible ? 1.0 : 0.0
            visible: opacity > 0.01
            enabled: root.hudVisible
            Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#00000000" }
                GradientStop { position: 0.4; color: "#9e000000" }
                GradientStop { position: 1.0; color: "#e6000000" }
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.leftMargin: root.miniMode ? 12 : 24
                anchors.rightMargin: root.miniMode ? 12 : 24
                anchors.bottomMargin: root.miniMode ? 8 : 18
                spacing: root.miniMode ? 0 : 8

                Item { Layout.fillHeight: true }

                ColumnLayout {
                    visible: !root.miniMode
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        Layout.fillWidth: true
                        text: playerBridge ? (playerBridge.track_title || "") : ""
                        elide: Text.ElideRight
                        font.family: Typography.fontFamily
                        font.pixelSize: 16
                        font.weight: Font.Bold
                        color: "#ffffff"
                    }

                    Text {
                        Layout.fillWidth: true
                        text: playerBridge ? (playerBridge.track_artist || "") : ""
                        elide: Text.ElideRight
                        font.family: Typography.fontFamily
                        font.pixelSize: 13
                        font.weight: Font.Medium
                        color: "#b8ffffff"
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: root.miniMode ? 8 : 12

                    Text {
                        text: root.formatClock(root.displayPosMs)
                        font.family: Typography.fontFamily
                        font.pixelSize: root.miniMode ? 10 : 12
                        font.weight: Font.Medium
                        color: "#d8ffffff"
                        Layout.preferredWidth: root.miniMode ? 28 : 38
                    }

                    Item {
                        id: scrubTrackContainer
                        Layout.fillWidth: true
                        Layout.preferredHeight: root.miniMode ? 24 : 26

                        Item {
                            id: hoverTimePill
                            visible: (scrubMouse.containsMouse || root.isScrubbing) && videoMedia.duration > 0
                            z: 5
                            x: {
                                const rawX = root.isScrubbing
                                    ? (root.displayFraction * scrubTrackContainer.width)
                                    : scrubMouse.mouseX
                                return Math.max(0, Math.min(scrubTrackContainer.width - width, rawX - width * 0.5))
                            }
                            y: -height - 4
                            width: hoverTimeText.implicitWidth + 12
                            height: 20

                            FrostedPillBackdrop {
                                anchors.fill: parent
                                sourceItem: videoBackdropSource
                                pageBgColor: "#000000"
                                variant: "darkPlatter"
                                radius: 6
                                borderWidth: 1
                                borderColor: "#2effffff"
                                active: hoverTimePill.visible
                            }

                            Text {
                                id: hoverTimeText
                                anchors.centerIn: parent
                                text: {
                                    if (videoMedia.duration <= 0) return "0:00"
                                    const frac = root.isScrubbing
                                        ? root.displayFraction
                                        : Math.max(0, Math.min(1, scrubMouse.mouseX / Math.max(1, scrubTrackContainer.width)))
                                    return root.formatClock(Math.round(frac * videoMedia.duration))
                                }
                                font.family: Typography.fontFamily
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                                color: "#ffffff"
                            }
                        }

                        Rectangle {
                            id: scrubBg
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            height: (scrubMouse.containsMouse || root.isScrubbing) ? 6 : 4
                            radius: height * 0.5
                            color: "#45ffffff"
                            Behavior on height { NumberAnimation { duration: 110 } }

                            Rectangle {
                                width: parent.width * root.displayFraction
                                height: parent.height
                                radius: height * 0.5
                                color: "#ffffff"
                            }
                        }

                        Rectangle {
                            id: scrubThumb
                            readonly property bool activeThumb: scrubMouse.containsMouse || root.isScrubbing
                            width: activeThumb ? (root.miniMode ? 12 : 14) : 0
                            height: width
                            radius: width * 0.5
                            color: "#ffffff"
                            anchors.verticalCenter: scrubBg.verticalCenter
                            x: Math.max(0, Math.min(scrubTrackContainer.width - width, scrubTrackContainer.width * root.displayFraction - width * 0.5))
                            opacity: activeThumb ? 1.0 : 0.0
                            Behavior on width { NumberAnimation { duration: 110 } }
                            Behavior on opacity { NumberAnimation { duration: 110 } }
                        }

                        MouseArea {
                            id: scrubMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            preventStealing: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: hudHideTimer.stop()
                            onExited: if (!root.isScrubbing) root.revealHud()
                            onPressed: (mouse) => {
                                mouse.accepted = true
                                hudHideTimer.stop()
                                root.isScrubbing = true
                                const frac = Math.max(0, Math.min(1, mouse.x / Math.max(1, width)))
                                root.scrubFraction = frac
                                root.applySeek(frac, true)
                            }
                            onPositionChanged: (mouse) => {
                                if (root.isScrubbing) {
                                    const frac = Math.max(0, Math.min(1, mouse.x / Math.max(1, width)))
                                    root.scrubFraction = frac
                                    root.applySeek(frac, false)
                                }
                            }
                            onReleased: (mouse) => {
                                if (root.isScrubbing) {
                                    const frac = Math.max(0, Math.min(1, mouse.x / Math.max(1, width)))
                                    root.scrubFraction = frac
                                    root.applySeek(frac, true)
                                    root.isScrubbing = false
                                }
                                root.revealHud()
                            }
                            onCanceled: {
                                root.isScrubbing = false
                                root.revealHud()
                            }
                        }
                    }

                    Text {
                        text: videoMedia.duration > 0
                            ? ("-" + root.formatClock(Math.max(0, videoMedia.duration - root.displayPosMs)))
                            : "0:00"
                        horizontalAlignment: Text.AlignRight
                        font.family: Typography.fontFamily
                        font.pixelSize: root.miniMode ? 10 : 12
                        font.weight: Font.Medium
                        color: "#d8ffffff"
                        Layout.preferredWidth: root.miniMode ? 34 : 44
                    }
                }

                RowLayout {
                    visible: !root.miniMode
                    Layout.fillWidth: true

                    RowLayout {
                        Layout.preferredWidth: 160
                        spacing: 8

                        SvgIcon {
                            width: 16
                            height: 16
                            iconWidth: 16
                            iconHeight: 16
                            source: {
                                if (!playerBridge || playerBridge.is_muted || playerBridge.volume <= 0.001) return "qrc:/icons/volume-mute.svg"
                                if (playerBridge.volume < 0.45) return "qrc:/icons/volume-low.svg"
                                return "qrc:/icons/volume.svg"
                            }
                            iconColor: "#ffffff"
                            opacity: playerBridge && playerBridge.is_muted ? 0.55 : 1.0

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (playerBridge) playerBridge.toggle_mute()
                                    root.revealHud()
                                }
                            }
                        }

                        Item {
                            id: volTrack
                            width: 96
                            height: 22

                            readonly property real volLevel: playerBridge ? (playerBridge.is_muted ? 0 : playerBridge.volume) : 0.8

                            Rectangle {
                                id: volBg
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                height: (volSliderMouse.containsMouse || volSliderMouse.pressed) ? 5 : 4
                                radius: height * 0.5
                                color: "#40ffffff"

                                Rectangle {
                                    width: parent.width * volTrack.volLevel
                                    height: parent.height
                                    radius: height * 0.5
                                    color: "#ffffff"
                                }
                            }

                            Rectangle {
                                readonly property bool showThumb: volSliderMouse.containsMouse || volSliderMouse.pressed
                                width: showThumb ? 11 : 0
                                height: width
                                radius: width * 0.5
                                color: "#ffffff"
                                anchors.verticalCenter: volBg.verticalCenter
                                x: Math.max(0, Math.min(volTrack.width - width, volTrack.width * volTrack.volLevel - width * 0.5))
                                opacity: showThumb ? 1.0 : 0.0
                                Behavior on width { NumberAnimation { duration: 100 } }
                                Behavior on opacity { NumberAnimation { duration: 100 } }
                            }

                            MouseArea {
                                id: volSliderMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onPressed: (m) => {
                                    hudHideTimer.stop()
                                    if (playerBridge) playerBridge.set_volume_level(Math.max(0, Math.min(1, m.x / width)))
                                }
                                onPositionChanged: (m) => {
                                    if (pressed && playerBridge) playerBridge.set_volume_level(Math.max(0, Math.min(1, m.x / width)))
                                }
                                onReleased: root.revealHud()
                                onCanceled: root.revealHud()
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    RowLayout {
                        spacing: 22

                        SvgIcon {
                            width: 20
                            height: 20
                            iconWidth: 20
                            iconHeight: 20
                            source: "qrc:/icons/previous.svg"
                            iconColor: "#e0ffffff"

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (playerBridge) playerBridge.previous_track()
                                    root.revealHud()
                                }
                            }
                        }

                        SvgIcon {
                            width: 24
                            height: 24
                            iconWidth: 24
                            iconHeight: 24
                            source: "qrc:/icons/seek-back-10.svg"
                            iconColor: "#e6ffffff"

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    videoMedia.position = Math.max(0, videoMedia.position - 10000)
                                    root.revealHud()
                                }
                            }
                        }

                        Item {
                            width: 44
                            height: 44
                            scale: fullPlayMouse.pressed ? 0.92 : 1.0
                            Behavior on scale { NumberAnimation { duration: 100 } }

                            FrostedPillBackdrop {
                                anchors.fill: parent
                                sourceItem: videoBackdropSource
                                pageBgColor: "#000000"
                                variant: "darkPlatter"
                                radius: 22
                                hovered: fullPlayMouse.containsMouse
                                pressed: fullPlayMouse.pressed
                                borderWidth: 1
                                borderColor: "#33ffffff"
                                active: root.hudVisible && !root.miniMode
                            }

                            SvgIcon {
                                anchors.centerIn: parent
                                width: 18
                                height: 18
                                iconWidth: 18
                                iconHeight: 18
                                source: videoMedia.playbackState === MediaPlayer.PlayingState ? "qrc:/icons/pause.svg" : "qrc:/icons/play.svg"
                                iconColor: "#ffffff"
                            }

                            MouseArea {
                                id: fullPlayMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (videoMedia.playbackState === MediaPlayer.PlayingState) videoMedia.pause()
                                    else videoMedia.play()
                                    root.revealHud()
                                }
                            }
                        }

                        SvgIcon {
                            width: 24
                            height: 24
                            iconWidth: 24
                            iconHeight: 24
                            source: "qrc:/icons/seek-forward-10.svg"
                            iconColor: "#e6ffffff"

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    const dur = videoMedia.duration > 0 ? videoMedia.duration : (videoMedia.position + 10000)
                                    videoMedia.position = Math.min(dur, videoMedia.position + 10000)
                                    root.revealHud()
                                }
                            }
                        }

                        SvgIcon {
                            width: 20
                            height: 20
                            iconWidth: 20
                            iconHeight: 20
                            source: "qrc:/icons/next.svg"
                            iconColor: "#e0ffffff"

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (playerBridge) playerBridge.next_track()
                                    root.revealHud()
                                }
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    RowLayout {
                        Layout.preferredWidth: 160
                        spacing: 10

                        Item { Layout.fillWidth: true }

                        Item {
                            width: 34
                            height: 26
                            opacity: root.subtitleTracks.length > 0 ? 1.0 : 0.4

                            FrostedPillBackdrop {
                                anchors.fill: parent
                                visible: root.selectedSubtitleIndex < 0
                                sourceItem: videoBackdropSource
                                pageBgColor: "#000000"
                                variant: "darkPlatter"
                                radius: 7
                                hovered: ccBtnMouse.containsMouse
                                pressed: ccBtnMouse.pressed
                                borderWidth: 1
                                borderColor: "#33ffffff"
                                active: root.hudVisible && !root.miniMode && visible
                            }

                            Rectangle {
                                anchors.fill: parent
                                visible: root.selectedSubtitleIndex >= 0
                                radius: 7
                                color: "#ffffff"
                            }

                            Text {
                                anchors.centerIn: parent
                                text: "CC"
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.weight: Font.Bold
                                color: root.selectedSubtitleIndex >= 0 ? "#000000" : "#ffffff"
                            }

                            MouseArea {
                                id: ccBtnMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                preventStealing: true
                                cursorShape: root.subtitleTracks.length > 0 ? Qt.PointingHandCursor : Qt.ArrowCursor
                                onClicked: {
                                    if (root.subtitleTracks.length > 0) {
                                        root.ccMenuOpen = !root.ccMenuOpen
                                        root.revealHud()
                                    }
                                }
                            }
                        }

                        Item {
                            width: 30
                            height: 26

                            FrostedPillBackdrop {
                                anchors.fill: parent
                                sourceItem: videoBackdropSource
                                pageBgColor: "#000000"
                                variant: "darkPlatter"
                                radius: 7
                                hovered: fsBtnMouse.containsMouse
                                pressed: fsBtnMouse.pressed
                                borderWidth: 1
                                borderColor: "#33ffffff"
                                active: root.hudVisible && !root.miniMode
                            }

                            SvgIcon {
                                anchors.centerIn: parent
                                width: 14
                                height: 14
                                iconWidth: 14
                                iconHeight: 14
                                source: "qrc:/icons/expand.svg"
                                iconColor: "#ffffff"
                            }

                            MouseArea {
                                id: fsBtnMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                preventStealing: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.toggleFullscreen()
                            }
                        }
                    }
                }
            }
        }

        MouseArea {
            visible: root.miniMode
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            width: 16
            height: 16
            z: 20
            preventStealing: true
            cursorShape: Qt.SizeFDiagCursor
            onPressed: root.startSystemResize(Qt.RightEdge | Qt.BottomEdge)
        }

        Row {
            id: linuxVideoWindowControls
            visible: root.isLinuxCsdChrome && !root.miniMode && !root.isWindowFullscreen && opacity > 0.01
            opacity: root.hudVisible ? 1.0 : 0.0
            enabled: root.hudVisible
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: 10
            anchors.rightMargin: 10
            spacing: 6
            z: 30
            Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

            Rectangle {
                width: 28
                height: 28
                radius: 14
                color: vidMinArea.containsMouse ? "#33ffffff" : "#4d000000"
                border.width: 1
                border.color: "#26ffffff"

                Rectangle {
                    anchors.centerIn: parent
                    width: 10
                    height: 1.5
                    radius: 1
                    color: "#f2ffffff"
                }

                MouseArea {
                    id: vidMinArea
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.showMinimized()
                }
            }

            Rectangle {
                width: 28
                height: 28
                radius: 14
                color: vidMaxArea.containsMouse ? "#33ffffff" : "#4d000000"
                border.width: 1
                border.color: "#26ffffff"

                Rectangle {
                    anchors.centerIn: parent
                    width: 9
                    height: 9
                    radius: 1.5
                    color: "transparent"
                    border.width: 1.5
                    border.color: "#f2ffffff"
                }

                MouseArea {
                    id: vidMaxArea
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (root.visibility === Window.Maximized) root.showNormal()
                        else root.showMaximized()
                    }
                }
            }

            Rectangle {
                width: 28
                height: 28
                radius: 14
                color: vidCloseArea.containsMouse ? "#e8fa233b" : "#4d000000"
                border.width: 1
                border.color: vidCloseArea.containsMouse ? "#e8fa233b" : "#26ffffff"

                Item {
                    anchors.centerIn: parent
                    width: 10
                    height: 10
                    Rectangle {
                        anchors.centerIn: parent
                        width: 11
                        height: 1.5
                        radius: 1
                        rotation: 45
                        color: "#ffffff"
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: 11
                        height: 1.5
                        radius: 1
                        rotation: -45
                        color: "#ffffff"
                    }
                }

                MouseArea {
                    id: vidCloseArea
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.close()
                }
            }
        }

        Item {
            visible: root.isLinuxCsdChrome && !root.miniMode && root.visibility === Window.Windowed
            anchors.fill: parent
            z: 35
            readonly property int edgeSize: 5
            readonly property int cornerSize: 10

            MouseArea { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; anchors.leftMargin: parent.cornerSize; anchors.rightMargin: parent.cornerSize; height: parent.edgeSize; cursorShape: Qt.SizeVerCursor; onPressed: root.startSystemResize(Qt.TopEdge) }
            MouseArea { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; anchors.leftMargin: parent.cornerSize; anchors.rightMargin: parent.cornerSize; height: parent.edgeSize; cursorShape: Qt.SizeVerCursor; onPressed: root.startSystemResize(Qt.BottomEdge) }
            MouseArea { anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom; anchors.topMargin: parent.cornerSize; anchors.bottomMargin: parent.cornerSize; width: parent.edgeSize; cursorShape: Qt.SizeHorCursor; onPressed: root.startSystemResize(Qt.LeftEdge) }
            MouseArea { anchors.right: parent.right; anchors.top: parent.top; anchors.bottom: parent.bottom; anchors.topMargin: parent.cornerSize; anchors.bottomMargin: parent.cornerSize; width: parent.edgeSize; cursorShape: Qt.SizeHorCursor; onPressed: root.startSystemResize(Qt.RightEdge) }
            MouseArea { anchors.top: parent.top; anchors.left: parent.left; width: parent.cornerSize; height: parent.cornerSize; cursorShape: Qt.SizeFDiagCursor; onPressed: root.startSystemResize(Qt.TopEdge | Qt.LeftEdge) }
            MouseArea { anchors.top: parent.top; anchors.right: parent.right; width: parent.cornerSize; height: parent.cornerSize; cursorShape: Qt.SizeBDiagCursor; onPressed: root.startSystemResize(Qt.TopEdge | Qt.RightEdge) }
            MouseArea { anchors.bottom: parent.bottom; anchors.left: parent.left; width: parent.cornerSize; height: parent.cornerSize; cursorShape: Qt.SizeBDiagCursor; onPressed: root.startSystemResize(Qt.BottomEdge | Qt.LeftEdge) }
            MouseArea { anchors.bottom: parent.bottom; anchors.right: parent.right; width: parent.cornerSize; height: parent.cornerSize; cursorShape: Qt.SizeFDiagCursor; onPressed: root.startSystemResize(Qt.BottomEdge | Qt.RightEdge) }
        }

        Rectangle {
            visible: root.miniMode
            anchors.fill: parent
            radius: 16
            color: "transparent"
            border.width: 1
            border.color: "#33ffffff"
            z: 25
        }
    }
}
