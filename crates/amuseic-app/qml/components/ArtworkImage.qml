import QtQuick
import QtQuick.Window
import QtMultimedia
import com.amuseic.rhi 1.0
import "../singletons"

Item {
    id: root
    property string sourceUrl: ""
    property string bgColor: ""
    readonly property color effectivePlaceholderColor: {
        const raw = String(root.bgColor || "").trim()
        if (raw.length === 0) return Theme.playerMissingArtworkBg
        const hex = raw.charAt(0) === "#" ? raw : ("#" + raw)
        if (!/^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(hex)) return Theme.playerMissingArtworkBg
        // Match Apple Music web CSS: override #ebebeb fallback in dark mode so tiles don't flash white
        if (Theme.isDark && hex.toLowerCase() === "#ebebeb") return "#323232"
        return hex
    }
    property string videoUrl: ""
    property string videoUrlMobile: ""
    readonly property string effectiveVideoUrl: ((root.height > root.width * 1.15 || (Window.window && Theme.isXSmall(Window.window.width))) && root.videoUrlMobile.length > 0)
        ? root.videoUrlMobile
        : root.videoUrl
    readonly property string resolvedVideoUrl: root.effectiveVideoUrl.length > 0 ? Theme.cachedVideoUrl(root.effectiveVideoUrl) : ""
    property int cornerRadius: Theme.artworkRadius
    property bool circular: false
    // True when sourceUrl is an artist portrait, so it lands in the artist
    // picture cache instead of the much larger cover art cache.
    property bool artistPictures: false
    property real verticalAlign: 0.5
    property bool videoCover: false
    property bool paused: false
    property bool forceAnimation: false
    property bool pauseForFullScreenModal: true
    property real viewportThreshold: 0.25

    readonly property real effectiveVerticalAlign: root.videoCover ? 0.0 : root.verticalAlign

    readonly property int effectiveScale: {
        const rawDpr = (Window.window && Window.window.devicePixelRatio > 0)
            ? Window.window.devicePixelRatio
            : Screen.devicePixelRatio
        return rawDpr >= 1.5 ? 2 : 1
    }
    readonly property real dpr: (Window.window && Window.window.devicePixelRatio > 0)
        ? Window.window.devicePixelRatio
        : Screen.devicePixelRatio

    property int _lockedW: 0
    property int _lockedH: 0
    property bool lazyLoad: true
    property bool _imageRequested: false
    property bool _videoLoaded: false
    property bool _videoOpaque: false
    property var _scrollAncestors: []

    function _bucketPx(px) {
        const buckets = [80, 120, 240, 380, 486, 632, 900, 1200, 1600, 2400]
        for (let i = 0; i < buckets.length; i++) {
            if (px <= buckets[i]) return buckets[i]
        }
        return 2400
    }

    function _updateBucket() {
        if (root.width <= 0 || root.height <= 0) return
        const imgScale = (root.width >= 120 || root.height >= 120)
            ? Math.max(2, root.effectiveScale)
            : root.effectiveScale
        let bw = _bucketPx(Math.ceil(root.width * imgScale))
        let bh = _bucketPx(Math.ceil(root.height * imgScale))
        if (root.width >= 120 && root.height >= 120) {
            bw = Math.max(632, bw)
            bh = Math.max(632, bh)
        }
        if (bw > root._lockedW) root._lockedW = bw
        if (bh > root._lockedH) root._lockedH = bh
    }

    onSourceUrlChanged: {
        if (_lockedW <= 0 || _lockedH <= 0) _updateBucket()
        if (!lazyLoad || forceAnimation || nearViewport) {
            _imageRequested = true
        } else {
            scheduleViewportCheck()
        }
    }
    onEffectiveScaleChanged: _updateBucket()

    readonly property string resolvedSourceUrl: {
        const raw = root.sourceUrl || ""
        if (raw.length === 0 || raw.indexOf("mzstatic.com") < 0) return raw
        if (raw.indexOf("/image/thumb/gen/") >= 0 || raw.indexOf("signature=") >= 0 || raw.indexOf("X-Amz-Signature=") >= 0) {
            return raw
        }
        if (root._lockedW <= 0 || root._lockedH <= 0) return ""

        const qIdx = raw.indexOf("?")
        const base = qIdx >= 0 ? raw.slice(0, qIdx) : raw
        const query = qIdx >= 0 ? raw.slice(qIdx) : ""
        const useWebp = roundedImg.webpSupported
        const ext = useWebp ? "webp" : "jpg"
        const qualSuffix = useWebp ? "" : "-60"
        const defaultCrop = root.circular ? "cc" : "bb"

        if (base.indexOf("{w}") >= 0 || base.indexOf("{h}") >= 0) {
            let replaced = base
                .replace(/\{w\}/g, String(root._lockedW))
                .replace(/\{h\}/g, String(root._lockedH))
                .replace(/\{c\}/g, defaultCrop)
                .replace(/\{f\}/g, ext)
            if (qualSuffix.length > 0) {
                replaced = replaced.replace(/(-[0-9]+)?\.([a-zA-Z]{2,4})$/, qualSuffix + ".$2")
            }
            return replaced + query
        }

        const m = base.match(/^(.*\/)(\d+)x(\d+)([^/]*)\.(\w+)$/)
        if (!m) return raw
        const curW = parseInt(m[2], 10)
        const curH = parseInt(m[3], 10)
        if (isNaN(curW) || isNaN(curH) || curW <= 0 || curH <= 0) return raw

        const cropOnly = (m[4] || "").replace(/-\d+$/, "")
        const isComposite = /^[A-Za-z]{1,6}\.[\w]{1,8}$/.test(cropOnly)
        const finalCrop = isComposite ? cropOnly : (cropOnly.length > 0 ? cropOnly : defaultCrop)

        const scale = Math.max(root._lockedW / curW, root._lockedH / curH)
        let newW = curW
        let newH = curH
        if (scale > 1.05 || scale < 0.74) {
            newW = Math.max(1, Math.round(curW * scale))
            newH = Math.max(1, Math.round(curH * scale))
        }
        return m[1] + String(newW) + "x" + String(newH) + finalCrop + qualSuffix + "." + ext + query
    }

    readonly property int effectiveRadius: circular ? Math.min(width, height) / 2 : cornerRadius
    readonly property bool imageReady: roundedImg.ready

    property bool inViewport: false
    property bool nearViewport: false

    readonly property bool windowActive: Window.window !== null
        && (Boolean(Window.window._amuseicOffscreen)
            || (Window.window.visible
                && Window.window.visibility !== Window.Hidden
                && Window.window.visibility !== Window.Minimized))

    readonly property bool shouldPlay: root.effectiveVideoUrl.length > 0
        && root.visible
        && !root.paused
        && (root.forceAnimation || (
            Theme.effectiveAnimatedArt
            && !Theme.effectiveReducedMotion
            && root.windowActive
            && (!root.pauseForFullScreenModal || !Theme.fullScreenModalOpen)
            && root.inViewport
        ))

    readonly property bool videoAllowed: root.effectiveVideoUrl.length > 0
        && (root.forceAnimation || (Theme.effectiveAnimatedArt && !Theme.effectiveReducedMotion))

    readonly property bool wantVideoLoaded: root.videoAllowed && (
        root.forceAnimation || (
            root.visible
            && root.windowActive
            && !root.paused
            && (!root.pauseForFullScreenModal || !Theme.fullScreenModalOpen)
            && root.nearViewport
        )
    )

    function _needsViewportTracking() {
        if (!root.visible || !root.windowActive) return false
        const needVideoTrack = root.videoAllowed && !root.paused && (!root.pauseForFullScreenModal || !Theme.fullScreenModalOpen)
        const needLazyImg = root.sourceUrl.length > 0 && root.lazyLoad && !root._imageRequested && !root.forceAnimation
        return needVideoTrack || needLazyImg
    }

    readonly property bool _trackingActive: root._needsViewportTracking()

    function _refreshScrollAncestors() {
        const list = []
        let p = root.parent
        while (p) {
            if ("contentX" in p && "contentY" in p) {
                list.push(p)
                if (list.length >= 2) break
            }
            p = p.parent
        }
        root._scrollAncestors = list
    }

    function scheduleViewportCheck() {
        if (!root || !root._needsViewportTracking()) return
        if (!viewportCheckTimer.running) viewportCheckTimer.start()
    }

    function updateViewportVisibility() {
        if (!root) return
        if ((root.effectiveVideoUrl.length === 0 && root.sourceUrl.length === 0) || !root.visible || root.width <= 0 || root.height <= 0) {
            root.inViewport = false
            root.nearViewport = false
            return
        }
        const win = root.Window.window
        if (!win || !win.contentItem || win.contentItem.width <= 0 || win.contentItem.height <= 0) {
            root.inViewport = false
            root.nearViewport = false
            return
        }
        const wc = win.contentItem
        const winW = wc.width
        const winH = wc.height

        const clippers = []
        let p = root.parent
        while (p && p !== wc) {
            if (!p.visible || p.opacity <= 0.01) {
                root.inViewport = false
                root.nearViewport = false
                return
            }
            if (p.clip || ("contentX" in p && "contentY" in p)) clippers.push(p)
            p = p.parent
        }

        const tl = root.mapToItem(wc, 0, 0)
        const br = root.mapToItem(wc, root.width, root.height)
        const rx1 = Math.min(tl.x, br.x), ry1 = Math.min(tl.y, br.y)
        const rx2 = Math.max(tl.x, br.x), ry2 = Math.max(tl.y, br.y)
        const totalArea = (rx2 - rx1) * (ry2 - ry1)
        if (totalArea <= 0) {
            root.inViewport = false
            root.nearViewport = false
            return
        }

        const padX = Math.max(160, winW * 0.25)
        const padY = Math.max(240, winH * 0.45)
        let near = rx2 > -padX && rx1 < (winW + padX) && ry2 > -padY && ry1 < (winH + padY)

        let ix1 = Math.max(0, rx1), iy1 = Math.max(0, ry1)
        let ix2 = Math.min(winW, rx2), iy2 = Math.min(winH, ry2)

        for (let i = 0; i < clippers.length; i++) {
            const c = clippers[i]
            if (c.width <= 0 || c.height <= 0) {
                root.inViewport = false
                root.nearViewport = false
                return
            }
            const ctl = c.mapToItem(wc, 0, 0)
            const cbr = c.mapToItem(wc, c.width, c.height)
            const cx1 = Math.min(ctl.x, cbr.x), cy1 = Math.min(ctl.y, cbr.y)
            const cx2 = Math.max(ctl.x, cbr.x), cy2 = Math.max(ctl.y, cbr.y)

            const cPadX = Math.max(120, (cx2 - cx1) * 0.5)
            const cPadY = Math.max(180, (cy2 - cy1) * 0.5)
            if (rx2 <= cx1 - cPadX || rx1 >= cx2 + cPadX || ry2 <= cy1 - cPadY || ry1 >= cy2 + cPadY) {
                near = false
            }

            ix1 = Math.max(ix1, cx1); iy1 = Math.max(iy1, cy1)
            ix2 = Math.min(ix2, cx2); iy2 = Math.min(iy2, cy2)
        }

        const visRatio = (Math.max(0, ix2 - ix1) * Math.max(0, iy2 - iy1)) / totalArea
        root.nearViewport = near
        root.inViewport = visRatio >= root.viewportThreshold
    }

    Connections {
        target: root._scrollAncestors.length > 0 ? root._scrollAncestors[0] : null
        enabled: root._trackingActive
        ignoreUnknownSignals: true
        function onContentXChanged() { root.scheduleViewportCheck() }
        function onContentYChanged() { root.scheduleViewportCheck() }
    }

    Connections {
        target: root._scrollAncestors.length > 1 ? root._scrollAncestors[1] : null
        enabled: root._trackingActive
        ignoreUnknownSignals: true
        function onContentXChanged() { root.scheduleViewportCheck() }
        function onContentYChanged() { root.scheduleViewportCheck() }
    }

    Connections {
        target: root.Window.window
        enabled: root._trackingActive
        ignoreUnknownSignals: true
        function onWidthChanged() { root.scheduleViewportCheck() }
        function onHeightChanged() { root.scheduleViewportCheck() }
    }

    Timer {
        id: viewportCheckTimer
        interval: 45
        repeat: false
        onTriggered: root.updateViewportVisibility()
    }

    Timer {
        id: videoLoadTimer
        interval: 180
        repeat: false
        onTriggered: {
            if (root.wantVideoLoaded) root._videoLoaded = true
        }
    }

    Timer {
        id: videoUnloadTimer
        interval: 18000
        repeat: false
        onTriggered: {
            if (!root.wantVideoLoaded && !root.forceAnimation) {
                root._videoLoaded = false
                root._videoOpaque = false
            }
        }
    }

    function _syncVideoLifecycle() {
        if (!root.videoAllowed) {
            videoLoadTimer.stop()
            videoUnloadTimer.stop()
            root._videoLoaded = false
            root._videoOpaque = false
            return
        }
        if (root.wantVideoLoaded) {
            videoUnloadTimer.stop()
            if (root._videoLoaded) {
                videoLoadTimer.stop()
            } else if (root.forceAnimation) {
                videoLoadTimer.stop()
                root._videoLoaded = true
            } else {
                let h = 0
                const u = root.effectiveVideoUrl
                for (let i = 0; i < u.length; i++) {
                    h = (h * 31 + u.charCodeAt(i)) & 0x7fffffff
                }
                const stagger = (h % 5) * 55
                const nextInterval = (root.inViewport ? 120 : 320) + stagger
                if (!videoLoadTimer.running || nextInterval < videoLoadTimer.interval) {
                    videoLoadTimer.interval = nextInterval
                    videoLoadTimer.restart()
                }
            }
        } else {
            videoLoadTimer.stop()
            if (root._videoLoaded) {
                const hidden = !root.visible || !root.windowActive || (root.pauseForFullScreenModal && Theme.fullScreenModalOpen)
                const nextInterval = hidden ? 6000 : 18000
                if (!videoUnloadTimer.running || nextInterval < videoUnloadTimer.interval) {
                    videoUnloadTimer.interval = nextInterval
                    videoUnloadTimer.restart()
                }
            } else {
                videoUnloadTimer.stop()
            }
        }
    }

    onNearViewportChanged: {
        if (nearViewport && root.sourceUrl.length > 0 && !root._imageRequested) {
            root._imageRequested = true
        }
        _syncVideoLifecycle()
    }
    onInViewportChanged: _syncVideoLifecycle()
    onWantVideoLoadedChanged: _syncVideoLifecycle()
    onVisibleChanged: {
        if (visible && (effectiveVideoUrl.length > 0 || (sourceUrl.length > 0 && !_imageRequested))) {
            scheduleViewportCheck()
            Qt.callLater(updateViewportVisibility)
        } else if (!visible) {
            root.inViewport = false
            root.nearViewport = false
        }
        _syncVideoLifecycle()
    }
    onEffectiveVideoUrlChanged: {
        if (effectiveVideoUrl.length === 0) {
            videoLoadTimer.stop()
            videoUnloadTimer.stop()
            _videoLoaded = false
            _videoOpaque = false
        }
        updateViewportVisibility()
        if (effectiveVideoUrl.length > 0) Qt.callLater(updateViewportVisibility)
        _syncVideoLifecycle()
    }
    onWidthChanged: { _updateBucket(); scheduleViewportCheck() }
    onHeightChanged: { _updateBucket(); scheduleViewportCheck() }
    onXChanged: scheduleViewportCheck()
    onYChanged: scheduleViewportCheck()
    onPausedChanged: {
        if (videoAllowed) updateViewportVisibility()
        _syncVideoLifecycle()
    }
    onForceAnimationChanged: {
        if (forceAnimation && sourceUrl.length > 0) _imageRequested = true
        updateViewportVisibility()
        _syncVideoLifecycle()
    }
    onVideoAllowedChanged: {
        updateViewportVisibility()
        _syncVideoLifecycle()
    }
    onWindowActiveChanged: {
        if (root.windowActive) scheduleViewportCheck()
        _syncVideoLifecycle()
    }
    onParentChanged: { _refreshScrollAncestors(); scheduleViewportCheck() }
    Window.onWindowChanged: { _refreshScrollAncestors(); scheduleViewportCheck() }
    Component.onCompleted: {
        _refreshScrollAncestors()
        _updateBucket()
        if (!lazyLoad || forceAnimation) _imageRequested = true
        updateViewportVisibility()
        _syncVideoLifecycle()
        if (_trackingActive) Qt.callLater(updateViewportVisibility)
    }

    Rectangle {
        id: bg
        anchors.fill: parent
        radius: root.effectiveRadius
        color: root.effectivePlaceholderColor
        visible: (!root.imageReady || roundedImg.opacity < 0.999) && !(videoLoader.active && root._videoOpaque)

        SvgIcon {
            visible: root.sourceUrl.length === 0 && root.effectiveVideoUrl.length === 0
            anchors.centerIn: parent
            width: Math.min(40, parent.width * 0.35)
            height: width
            iconWidth: width
            iconHeight: height
            source: "qrc:/icons/app-icon.svg"
            iconColor: Theme.playerMissingArtworkIcon
        }
    }

    RoundedArtworkItem {
        id: roundedImg
        anchors.fill: parent
        radius: root.effectiveRadius
        verticalAlign: root.effectiveVerticalAlign
        sourceSize: (root._lockedW > 0 && root._lockedH > 0) ? Qt.size(root._lockedW, root._lockedH) : Qt.size(486, 486)
        artistPictures: root.artistPictures
        source: (root._imageRequested || !root.lazyLoad || root.forceAnimation) ? root.resolvedSourceUrl : ""
        opacity: 0.0
        visible: (roundedImg.ready || opacity > 0.001) && !(videoLoader.active && root._videoOpaque)

        NumberAnimation {
            id: imgFadeIn
            target: roundedImg
            property: "opacity"
            from: 0.0
            to: 1.0
            duration: 220
            easing.type: Easing.OutQuad
        }

        onReadyChanged: {
            if (ready) {
                if (Theme.reducedMotion) {
                    imgFadeIn.stop()
                    opacity = 1.0
                } else {
                    imgFadeIn.restart()
                }
            } else {
                imgFadeIn.stop()
                opacity = 0.0
            }
        }

        Component.onCompleted: {
            if (ready) {
                if (Theme.reducedMotion) opacity = 1.0
                else imgFadeIn.restart()
            }
        }
    }

    Item {
        id: artContent
        anchors.fill: parent
        visible: videoLoader.active
        layer.enabled: root.effectiveRadius > 0 && videoLoader.active
        layer.smooth: true
        layer.textureSize: Qt.size(Math.max(1, Math.round(width * root.dpr)), Math.max(1, Math.round(height * root.dpr)))
        layer.effect: ShaderEffect {
            readonly property vector2d uSize: Qt.vector2d(artContent.width, artContent.height)
            readonly property real uRadius: root.effectiveRadius
            fragmentShader: "qrc:/shaders/rounded_mask.frag.qsb"
        }

        Loader {
            id: videoLoader
            anchors.fill: parent
            asynchronous: !root.forceAnimation
            active: root.videoAllowed && (root.forceAnimation || root._videoLoaded)
            sourceComponent: Item {
                id: videoItem
                anchors.fill: parent
                clip: true

                MediaPlayer {
                    id: motionPlayer
                    property bool hasDecodedFrame: false
                    property bool videoReady: false
                    property int retryCount: 0
                    property int frameCounter: 0
                    property int _frameMark: 0
                    readonly property bool wantPlay: root.shouldPlay
                    source: root.resolvedVideoUrl
                    loops: MediaPlayer.Infinite
                    autoPlay: root.shouldPlay
                    videoOutput: motionOutput

                    function _syncVideoReady() {
                        if (hasDecodedFrame && playbackState === MediaPlayer.PlayingState) {
                            videoReady = true
                            retryCount = 0
                        }
                    }

                    onWantPlayChanged: {
                        if (wantPlay) {
                            retryCount = 0
                            if (source.toString().length === 0 && root.resolvedVideoUrl.length > 0) {
                                source = root.resolvedVideoUrl
                            }
                            play()
                            _frameMark = frameCounter
                            resumeWatchdog.restart()
                        } else {
                            resumeWatchdog.stop()
                            pause()
                        }
                    }
                    onPlaybackStateChanged: _syncVideoReady()
                    property string _lastResolvedUrl: root.resolvedVideoUrl
                    onSourceChanged: {
                        hasDecodedFrame = false
                        videoReady = false
                        if (_lastResolvedUrl !== root.resolvedVideoUrl) {
                            _lastResolvedUrl = root.resolvedVideoUrl
                            retryCount = 0
                        }
                        if (wantPlay && source.toString().length > 0) {
                            Qt.callLater(function() {
                                if (motionPlayer && motionPlayer.wantPlay && motionPlayer.playbackState !== MediaPlayer.PlayingState) {
                                    motionPlayer.play()
                                }
                            })
                        }
                    }
                    onMediaStatusChanged: {
                        if (mediaStatus === MediaPlayer.NoMedia || mediaStatus === MediaPlayer.InvalidMedia) {
                            if (mediaStatus === MediaPlayer.InvalidMedia) {
                                console.warn("[amuseic-art-video] InvalidMedia src=", source, "raw=", root.effectiveVideoUrl, "wantPlay=", wantPlay)
                            }
                            hasDecodedFrame = false
                            videoReady = false
                        } else if (mediaStatus === MediaPlayer.StalledMedia) {
                            console.warn("[amuseic-art-video] StalledMedia src=", source, "state=", playbackState, "wantPlay=", wantPlay)
                        } else if ((mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia || mediaStatus === MediaPlayer.BufferingMedia) && root.shouldPlay && playbackState !== MediaPlayer.PlayingState) {
                            play()
                        } else if (mediaStatus === MediaPlayer.EndOfMedia && root.shouldPlay) {
                            setPosition(0)
                            play()
                        }
                        _syncVideoReady()
                    }
                    onErrorOccurred: (error, errorString) => {
                        console.warn("[amuseic-art-video] MediaPlayer error:", error, errorString, "src=", source, "raw=", root.effectiveVideoUrl)
                        hasDecodedFrame = false
                        videoReady = false
                    }
                    Component.onCompleted: {
                        if (root.shouldPlay) play()
                    }
                    Component.onDestruction: {
                        stop()
                        source = ""
                    }
                }

                Timer {
                    id: resumeWatchdog
                    interval: 1200
                    repeat: false
                    onTriggered: {
                        if (!motionPlayer.wantPlay) return
                        if (motionPlayer.frameCounter !== motionPlayer._frameMark) return
                        const url = root.resolvedVideoUrl
                        if (url.length === 0) return
                        console.warn("[amuseic-art-video] frozen after resume, reloading src=", url)
                        motionPlayer.hasDecodedFrame = false
                        motionPlayer.videoReady = false
                        motionPlayer.stop()
                        motionPlayer.source = ""
                        motionPlayer.source = url
                        motionPlayer.play()
                    }
                }

                Timer {
                    id: playbackWatchdog
                    interval: 8000
                    repeat: true
                    running: motionPlayer.wantPlay && !motionPlayer.videoReady && motionPlayer.retryCount < 3
                    onTriggered: {
                        if (!motionPlayer.wantPlay || motionPlayer.videoReady) return
                        if (motionPlayer.hasDecodedFrame && motionPlayer.playbackState === MediaPlayer.PlayingState) {
                            motionPlayer._syncVideoReady()
                            return
                        }
                        if ((motionPlayer.mediaStatus === MediaPlayer.LoadingMedia
                            || motionPlayer.mediaStatus === MediaPlayer.BufferingMedia)
                            && motionPlayer.retryCount === 0) {
                            motionPlayer.retryCount = 1
                            return
                        }
                        motionPlayer.retryCount += 1
                        const url = root.resolvedVideoUrl
                        if (url.length > 0) {
                            if (motionPlayer.mediaStatus === MediaPlayer.InvalidMedia
                                || motionPlayer.mediaStatus === MediaPlayer.NoMedia
                                || (motionPlayer.mediaStatus === MediaPlayer.StalledMedia && motionPlayer.retryCount >= 2)) {
                                motionPlayer.stop()
                                motionPlayer.source = ""
                                motionPlayer.source = url
                            }
                            motionPlayer.play()
                        }
                    }
                }

                Connections {
                    target: motionOutput.videoSink
                    function onVideoFrameChanged() {
                        motionPlayer.frameCounter++
                        if (!motionPlayer.hasDecodedFrame) motionPlayer.hasDecodedFrame = true
                        motionPlayer._syncVideoReady()
                    }
                }

                Item {
                    id: videoFadeWrap
                    anchors.fill: parent
                    clip: true
                    opacity: motionPlayer.videoReady ? 1.0 : 0.0
                    onOpacityChanged: root._videoOpaque = (opacity >= 0.99)
                    Component.onCompleted: root._videoOpaque = (opacity >= 0.99)
                    Component.onDestruction: root._videoOpaque = false
                    Behavior on opacity {
                        enabled: motionPlayer.videoReady
                        NumberAnimation { duration: 200; easing.type: Easing.OutQuad }
                    }

                    VideoOutput {
                        id: motionOutput
                        readonly property size natSize: motionOutput.videoSink ? motionOutput.videoSink.videoSize : Qt.size(0, 0)
                        readonly property bool hasNatSize: natSize.width > 0 && natSize.height > 0
                        readonly property real vAspect: hasNatSize ? (natSize.width / natSize.height) : 1.0
                        readonly property real cAspect: (parent.width > 0 && parent.height > 0) ? (parent.width / parent.height) : 1.0
                        readonly property bool fitByHeight: hasNatSize && (vAspect > cAspect)

                        x: !hasNatSize ? 0 : (fitByHeight ? (parent.width - width) * 0.5 : 0)
                        y: !hasNatSize ? 0 : (fitByHeight ? 0 : (parent.height - height) * root.effectiveVerticalAlign)
                        width: !hasNatSize ? parent.width : (fitByHeight ? parent.height * vAspect : parent.width)
                        height: !hasNatSize ? parent.height : (fitByHeight ? parent.height : parent.width / vAspect)
                        fillMode: hasNatSize ? VideoOutput.Stretch : VideoOutput.PreserveAspectCrop
                    }
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: root.effectiveRadius
        visible: root.effectiveRadius > 0
        color: "transparent"
        border.width: 1
        border.color: Theme.glassMaterialInnerStroke
    }
}
