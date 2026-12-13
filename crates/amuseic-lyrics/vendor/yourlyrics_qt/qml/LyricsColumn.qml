pragma ComponentBehavior: Bound

import QtQuick
import YourLyrics 1.0

// Word-by-word GPU lyrics view:
// C++ LyricLineItem (Retina glyph atlas + single-draw-call Metal karaoke sweep,
// whole-word lift spring, per-glyph emphasis stagger/scale/spread/glow, RTL &
// duet alignment) + C++ LyricsSpringEngine (exact timeline, 1s lead, dynamic
// lineSpringParams, 50ms wave cascade stagger, interlude breathing dots) +
// true 2-pass separable Gaussian line blur + hardware plus-lighter mask pass.
Item {
    id: root

    required property var nowPlaying
    required property var theme
    property string uiStyle: "macos"
    property bool controlsIdle: false
    property real windowWidth: 1335
    property real windowHeight: 935
    property bool showPronunciation: false
    property bool showTranslation: false
    // Overridable for standalone previews (HelloSetup) that run their own
    // engine instance with settings that are not saved yet.
    property var engine: lyricsEngine
    property int fontWeight: appSettings.lyricsWeight
    property bool useLineBlur: appSettings.lineBlur
    readonly property string themeFontFamily: theme.fontFamily
    onFontWeightChanged: scheduleLayout()
    onThemeFontFamilyChanged: scheduleLayout()
    readonly property bool swapPronunciation: appSettings.swapPronunciation

    signal shareLyricRequested(int lineIndex, var sourceGeom)

    readonly property var lines: nowPlaying.lyrics

    // Style-adaptive typography and spacing metrics.
    readonly property real fontSize: {
        const vh = appSettings.lyricsFontVh / 100.0
        if (uiStyle === "ios")
            return Math.max(18, Math.min(34, width * 0.094) * (appSettings.lyricsFontVh / 5.0))
        if (uiStyle === "phone_landscape")
            return Math.max(18, Math.min(windowHeight * vh * 1.15, Math.max(22, width * 0.074) * (appSettings.lyricsFontVh / 5.0)))
        if (uiStyle === "ipados")
            return Math.max(18, Math.min(windowHeight * vh * 1.242, width * 0.095))
        if (uiStyle === "tvos")
            return Math.max(22, Math.min(windowHeight * vh * 1.25, width * 0.115))
        return Math.max(18,
            Math.min(windowHeight * vh,
                     windowWidth * (appSettings.lyricsFontVh * 1030.0 / 1376.0 / 100.0)))
    }
    readonly property real effectiveLineHeight: {
        if (uiStyle === "ios" || uiStyle === "phone_landscape") return 1.18
        if (uiStyle === "ipados") return 1.0833
        if (uiStyle === "tvos") return 1.16
        return theme.lyricsLineHeight
    }
    readonly property real lineSpacing: {
        if (uiStyle === "ios") return Math.max(18, fontSize * 0.72) * appSettings.lyricsSpacing
        if (uiStyle === "phone_landscape") return Math.max(16, fontSize * 0.68) * appSettings.lyricsSpacing
        if (uiStyle === "ipados") return Math.max(24, fontSize * 0.85) * appSettings.lyricsSpacing
        if (uiStyle === "tvos") return Math.max(54, fontSize * 1.15) * appSettings.lyricsSpacing
        return Math.max(25, fontSize * 0.735) * appSettings.lyricsSpacing
    }
    // 0.0 = pin top edge of active line to anchorCenter (iOS portrait & iPadOS)
    // 0.5 = pin vertical center of active line to anchorCenter (phone landscape, macOS, tvOS)
    readonly property real anchorAlignment: (uiStyle === "ios" || uiStyle === "ipados") ? 0.0 : 0.5
    readonly property real anchorCenter: {
        if (uiStyle === "ios")
            return Math.max(0, windowHeight * 0.265 - y)
        if (uiStyle === "phone_landscape") {
            const topSolid = Math.max(12, Math.min(22, height * 0.13))
            const midBottom = Math.max(topSolid + 16, height - Math.max(20, height * 0.15))
            return (topSolid + midBottom) * 0.5
        }
        if (uiStyle === "ipados")
            return Math.max(0, windowHeight * 0.30 - y)
        if (uiStyle === "tvos")
            return Math.max(0, windowHeight * 0.50 - y)
        return Math.max(0, windowHeight * 0.3815 - y)
    }
    readonly property real lineWidth: (uiStyle === "ios" || uiStyle === "phone_landscape")
        ? root.width
        : (uiStyle === "tvos" ? root.width * 0.94 : root.width * root.theme.lyricsWidthCoefficient)

    // Top & bottom edge fade stops in local LyricsColumn Y coordinates,
    // matching yourMusic's PortraitPlayerLayout.lyricsMaskStops / phoneLandscapeLyricsMaskStops.
    property real maskOpen: ((uiStyle === "ios" || uiStyle === "tvos") && controlsIdle) ? 1.0 : 0.0
    Behavior on maskOpen {
        NumberAnimation { duration: 300; easing.type: Easing.InOutQuad }
    }
    readonly property vector4d maskStops: {
        const h = Math.max(1, height)
        if (uiStyle === "ios") {
            const topSolid = Math.max(24, windowHeight * 0.265 - y - 4)
            const midBottom = Math.max(topSolid + 20, windowHeight * 0.52 - y)
            const controlsFade = Math.max(midBottom + 20, windowHeight * 0.65 - y)
            const fullFadeStart = Math.max(controlsFade + 20, windowHeight * 0.88 - y)
            return Qt.vector4d(topSolid, midBottom, controlsFade, fullFadeStart)
        }
        if (uiStyle === "tvos") {
            const topSolid = Math.max(1, h * 0.12)
            const midBottom = Math.max(topSolid + 20, h * 0.74)
            const controlsFade = Math.max(midBottom + 20, h * 0.86)
            const fullFadeStart = Math.max(controlsFade + 20, h * 0.90)
            return Qt.vector4d(topSolid, midBottom, controlsFade, fullFadeStart)
        }
        if (uiStyle === "phone_landscape") {
            const topSolid = Math.max(12, Math.min(22, h * 0.13))
            const midBottom = Math.max(topSolid + 16, h - Math.max(20, h * 0.15))
            const controlsFade = Math.max(midBottom + 8, h - 4)
            return Qt.vector4d(topSolid, midBottom, controlsFade, h)
        }
        if (uiStyle === "ipados") {
            const topSolid = Math.max(1, h * 0.15)
            const midBottom = Math.max(topSolid + 20, h * 0.80)
            const controlsFade = Math.max(midBottom + 20, h * 0.96)
            return Qt.vector4d(topSolid, midBottom, controlsFade, h)
        }
        const topSolid = Math.max(1, h * 0.12)
        const midBottom = Math.max(topSolid + 20, h * 0.88)
        return Qt.vector4d(topSolid, midBottom, h, h)
    }

    property bool layoutDirty: false
    property double annotationTrackUntilMs: 0

    function startAnnotationLayoutTrack() {
        annotationTrackUntilMs = Date.now() + 740
        annotationTrackAnim.running = true
        syncLayoutNow(true)
    }

    function lyricsPosition() {
        return root.nowPlaying.livePosition() + appSettings.lyricsOffsetMs / 1000.0
    }

    function escapeHtml(str) {
        return String(str || "")
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;")
    }

    function syncLayoutNow(snapY) {
        const snap = Boolean(snapY)
        layoutDirty = false
        const count = lines ? lines.length : 0
        if (count === 0)
            return
        const offsets = []
        const heights = []
        let cursor = 0
        const creditGap = root.fontSize * 0.56 * 0.3
        for (let i = 0; i < count; ++i) {
            const item = linesRepeater.itemAt(i)
            if (!item) {
                retryTimer.restart()
                return
            }
            offsets.push(cursor)
            const h = Math.max(1, item.height)
            heights.push(h)
            const curCredit = Boolean(lines[i] && lines[i].isCredit)
            const nextCredit = Boolean(i + 1 < count && lines[i + 1] && lines[i + 1].isCredit)
            cursor += h + ((curCredit && nextCredit) ? creditGap : lineSpacing)
        }
        const interludeRowH = root.fontSize
        root.engine.setLayout(count, offsets, heights, root.height, root.anchorCenter, root.anchorAlignment, interludeRowH, root.lineSpacing, snap)
        if (!snap) {
            for (let i = 0; i < count; ++i) {
                const item = linesRepeater.itemAt(i)
                if (item) {
                    root.engine.bindItem(i, item, item.lineRenderer)
                    root.engine.bindPronunciation(i, item.pronRenderer)
                    if (item.hasBackground)
                        root.engine.bindBackground(i, item.bgContainer, item.bgRenderer, item.bgContentHeight, item.bgTopSpacing)
                }
            }
            root.engine.updatePlayback(root.lyricsPosition(), nowPlaying.playing, false)
        }
    }

    function scheduleLayout() {
        if (layoutDirty)
            return
        layoutDirty = true
        Qt.callLater(syncLayoutNow)
    }

    function loadCurrentLines() {
        scrollReturnTimer.stop()
        root.engine.setLines(root.lines || [])
        retryTimer.restart()
    }

    onLinesChanged: loadCurrentLines()
    onUiStyleChanged: {
        root.engine.lineDelay = (uiStyle === "tvos") ? 0.06 : 0.05
        scheduleLayout()
    }
    onYChanged: scheduleLayout()
    onHeightChanged: scheduleLayout()
    onWindowHeightChanged: scheduleLayout()
    onWindowWidthChanged: scheduleLayout()
    onFontSizeChanged: scheduleLayout()
    onLineSpacingChanged: scheduleLayout()
    onShowPronunciationChanged: startAnnotationLayoutTrack()
    onShowTranslationChanged: startAnnotationLayoutTrack()
    onSwapPronunciationChanged: startAnnotationLayoutTrack()
    readonly property bool compactPronunciation: appSettings.compactPronunciation
    readonly property bool pronounceLatinWords: appSettings.pronounceLatinWords
    onCompactPronunciationChanged: startAnnotationLayoutTrack()
    onPronounceLatinWordsChanged: startAnnotationLayoutTrack()

    Component.onCompleted: {
        root.engine.lineDelay = (uiStyle === "tvos") ? 0.06 : 0.05
        loadCurrentLines()
    }

    Connections {
        target: appSettings
        function onFontFamilyChanged() { root.scheduleLayout() }
        function onLyricsTextCaseChanged() { root.scheduleLayout() }
        function onLyricsOffsetMsChanged() {
            root.engine.updatePlayback(root.lyricsPosition(), root.nowPlaying.playing, false)
        }
    }

    Connections {
        target: root.nowPlaying
        function onPositionChanged() {
            // Pick up seeks while paused immediately
            if (!root.nowPlaying.playing)
                root.engine.updatePlayback(root.lyricsPosition(), false, false)
        }
        function onPlayingChanged() {
            root.engine.updatePlayback(root.lyricsPosition(), root.nowPlaying.playing, false)
        }
    }

    Timer {
        id: retryTimer
        interval: 16
        repeat: true
        onTriggered: {
            const count = root.lines ? root.lines.length : 0
            if (count === 0) {
                stop()
                return
            }
            if (linesRepeater.itemAt(count - 1)) {
                stop()
                root.syncLayoutNow()
            }
        }
    }

    Timer {
        id: scrollReturnTimer
        interval: 3000
        onTriggered: root.engine.endManualScroll()
    }

    // Runs at full display refresh rate (60/120Hz) whenever playing or springs are moving.
    FrameAnimation {
        running: root.visible
            && (Qt.platform.os !== "android" || Qt.application.state === Qt.ApplicationActive)
            && (root.nowPlaying.playing || root.engine.running)
        onTriggered: root.engine.step(root.lyricsPosition(), root.nowPlaying.playing)
    }

    // Locks line Y positions frame-by-frame during the 700ms pronunciation /
    // translation expand/collapse curve.
    FrameAnimation {
        id: annotationTrackAnim
        running: false
        onTriggered: {
            root.syncLayoutNow(true)
            if (Date.now() >= root.annotationTrackUntilMs)
                running = false
        }
    }

    onControlsIdleChanged: {
        if (controlsIdle)
            root.engine.setContainerHovered(false)
    }

    HoverHandler {
        id: containerHover
        enabled: !root.controlsIdle
        onHoveredChanged: root.engine.setContainerHovered(!root.controlsIdle && hovered)
    }

    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: function (event) {
            const deltaY = event.pixelDelta.y !== 0
                ? event.pixelDelta.y
                : (event.angleDelta.y / 120) * 48
            if (!deltaY)
                return
            root.engine.wheelScroll(deltaY)
            scrollReturnTimer.restart()
        }
    }

    // Touch & pointer vertical drag scrolling for Android / touchscreens
    DragHandler {
        id: touchDrag
        target: null
        xAxis.enabled: false
        yAxis.enabled: true
        dragThreshold: 8
        property real lastY: 0

        onActiveChanged: {
            if (active) {
                lastY = activeTranslation.y
                scrollReturnTimer.stop()
            } else {
                scrollReturnTimer.restart()
            }
        }

        onActiveTranslationChanged: {
            if (!active) return
            const dy = activeTranslation.y - lastY
            lastY = activeTranslation.y
            if (Math.abs(dy) > 0.01) {
                root.engine.wheelScroll(dy)
                scrollReturnTimer.restart()
            }
        }
    }

    // Inset by -32px horizontally and -12px vertically so blur halos never
    // clip; lyrics_blend.frag applies the
    // 12% top/bottom fade mask and hardware plus-lighter blend in one GPU pass.
    Item {
        id: maskBox
        x: -32
        y: -12
        width: root.width + 64
        height: root.height + 24

        layer.enabled: true
        layer.effect: ShaderEffect {
            property vector4d maskStops: root.maskStops
            property real viewHeight: Math.max(1, root.height)
            property real padY: 12.0
            property real maskOpen: root.maskOpen
            vertexShader: "qrc:/shaders/default_300es.vert.qsb"
            fragmentShader: "qrc:/shaders/lyrics_blend.frag.qsb"
        }

        LyricsSpinner {
            anchors.centerIn: parent
            active: Boolean(root.nowPlaying.lyricsLoading) && (!root.lines || root.lines.length === 0)
            z: 2
        }

        Item {
            id: track
            x: 32
            y: 12
            width: root.width
            height: root.height

            // Breathing instrumental interlude dots (gaps >= 7s)
            Item {
                id: interludeDots
                visible: root.engine.interludeActive && root.engine.interludeOpacity > 0.002
                x: root.engine.interludeRight ? (track.width - width) : 0
                y: root.engine.interludeY - height * 0.5
                width: dotsRow.implicitWidth
                height: dotsRow.implicitHeight
                opacity: root.engine.interludeOpacity
                scale: root.engine.interludeScale
                transformOrigin: Item.Center

                Row {
                    id: dotsRow
                    readonly property real dotFont: root.fontSize * 1.124
                    spacing: dotFont * 0.24
                    Rectangle {
                        width: dotsRow.dotFont * 0.4
                        height: width
                        radius: width * 0.5
                        color: "#ffffff"
                        opacity: root.engine.interludeDot0
                    }
                    Rectangle {
                        width: dotsRow.dotFont * 0.4
                        height: width
                        radius: width * 0.5
                        color: "#ffffff"
                        opacity: root.engine.interludeDot1
                    }
                    Rectangle {
                        width: dotsRow.dotFont * 0.4
                        height: width
                        radius: width * 0.5
                        color: "#ffffff"
                        opacity: root.engine.interludeDot2
                    }
                }
            }

            Repeater {
                id: linesRepeater
                model: root.lines

                delegate: Item {
                    id: lineItem

                    required property var modelData
                    required property int index

                    objectName: "lyricLine_" + index
                    readonly property bool isCredit: Boolean(modelData.isCredit)
                    readonly property string creditUrl: modelData.creditUrl || ""
                    readonly property alias lineRenderer: wordLine
                    readonly property var pronRenderer: pronWordLoader.item
                    readonly property bool rightAligned: root.engine.isRightAligned(index)
                    readonly property bool rtlLine: root.engine.isRtlLine(index)
                    readonly property bool hasBackground: !isCredit && (Boolean(modelData.backgroundText)
                        || Boolean(modelData.backgroundWords && modelData.backgroundWords.length > 0))
                    readonly property real bgTopSpacing: Math.max(15, root.fontSize * 0.44)
                    readonly property var bgContainer: bgLoader.item
                    readonly property var bgRenderer: bgLoader.item ? bgLoader.item.renderer : null
                    readonly property real bgContentHeight: bgLoader.item ? bgLoader.item.contentHeight : 0

                    // TTML pronunciation & translation state + reveal animations
                    // (700ms cubic-bezier(0.22, 1, 0.36, 1) geometry, 550ms opacity)
                    readonly property string pronText: isCredit ? "" : (modelData.pronunciation || "")
                    readonly property var pronWords: isCredit ? [] : (modelData.pronunciationWords || [])
                    readonly property var origWords: isCredit ? [] : (modelData.words || [])
                    readonly property string transText: isCredit ? "" : (modelData.translation || "")
                    readonly property bool hasPronunciation: pronText.length > 0
                    readonly property bool hasTimedPronunciation: hasPronunciation && pronWords.length > 0
                    readonly property bool hasTranslation: transText.length > 0
                    readonly property bool pronVisible: root.showPronunciation && hasPronunciation
                    readonly property bool transVisible: root.showTranslation && hasTranslation
                    readonly property bool swapped: root.swapPronunciation && pronVisible
                    readonly property bool hasTimedSubLine: swapped ? (origWords.length > 0) : hasTimedPronunciation
                    readonly property bool pronIsRtl: /[\u0590-\u05FF\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF]/.test(pronText)
                    readonly property bool transIsRtl: /[\u0590-\u05FF\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF]/.test(transText)

                    property real pronProgress: pronVisible ? 1.0 : 0.0
                    Behavior on pronProgress {
                        NumberAnimation {
                            duration: 700
                            easing.type: Easing.BezierSpline
                            easing.bezierCurve: [0.22, 1, 0.36, 1, 1, 1]
                        }
                    }
                    property real pronAlpha: pronVisible ? 1.0 : 0.0
                    Behavior on pronAlpha {
                        NumberAnimation {
                            duration: 550
                            easing.type: Easing.BezierSpline
                            easing.bezierCurve: [0.22, 1, 0.36, 1, 1, 1]
                        }
                    }

                    property real transProgress: transVisible ? 1.0 : 0.0
                    Behavior on transProgress {
                        NumberAnimation {
                            duration: 700
                            easing.type: Easing.BezierSpline
                            easing.bezierCurve: [0.22, 1, 0.36, 1, 1, 1]
                        }
                    }
                    property real transAlpha: transVisible ? 1.0 : 0.0
                    Behavior on transAlpha {
                        NumberAnimation {
                            duration: 550
                            easing.type: Easing.BezierSpline
                            easing.bezierCurve: [0.22, 1, 0.36, 1, 1, 1]
                        }
                    }

                    readonly property bool useWordPronunciation: wordLine.wordPronunciationActive
                    readonly property real pronNaturalHeight: (hasTimedSubLine && pronWordLoader.item)
                        ? pronWordLoader.item.contentHeight
                        : pronPlainText.implicitHeight
                    readonly property real pronMarginTop: root.fontSize * 0.14 * pronProgress
                    readonly property real pronTotalHeight: (hasPronunciation && !useWordPronunciation)
                        ? (pronMarginTop + pronNaturalHeight * pronProgress)
                        : 0

                    readonly property real transNaturalHeight: transPlainText.implicitHeight
                    readonly property real transMarginTop: root.fontSize * ((useWordPronunciation && pronVisible) ? 0.08 : 0.28) * transProgress
                    readonly property real transTotalHeight: hasTranslation ? (transMarginTop + transNaturalHeight * transProgress) : 0

                    property real hoverOpacity: 0.0
                    property real lineOpacity: 0.55
                    property bool lineActive: false
                    property real blurPx: 0.0
                    readonly property bool useBlur: root.useLineBlur

                    x: rightAligned ? (track.width - width) : 0
                    width: root.lineWidth
                    height: Math.max(1, isCredit ? creditText.implicitHeight : (wordLine.contentHeight + pronTotalHeight + transTotalHeight))
                    transformOrigin: rightAligned ? Item.Right : Item.Left

                    // Hover plate (outside text blur & opacity, matching .lyrics-line-hover)
                    Rectangle {
                        visible: !lineItem.isCredit
                        x: -root.fontSize * 0.266667
                        y: -root.fontSize * 0.233333
                        width: lineItem.width + root.fontSize * 0.533334
                        height: lineItem.height + root.fontSize * 0.466666
                        radius: root.fontSize * 0.266667
                        color: "#14ffffff"
                        opacity: lineItem.hoverOpacity
                    }

                    // Credit line renderer (.lyrics-line.is-credit: 0.56em, bold label + regular names)
                    Item {
                        id: creditSource
                        x: -20
                        y: -20
                        width: lineItem.width + 40
                        height: Math.max(1, creditText.implicitHeight) + 40
                        visible: lineItem.isCredit

                        Text {
                            id: creditText
                            x: 20
                            y: 20
                            width: lineItem.width
                            textFormat: Text.StyledText
                            text: lineItem.isCredit
                                ? ("<b>" + root.escapeHtml(lineItem.modelData.creditLabel || "") + "</b> "
                                   + root.escapeHtml(lineItem.modelData.text || ""))
                                : ""
                            color: "#ffffff"
                            opacity: lineItem.lineOpacity
                            font.family: root.theme.fontFamily
                            font.pixelSize: Math.max(11, root.fontSize * 0.56)
                            font.weight: Font.Normal
                            lineHeight: 1.3
                            wrapMode: Text.Wrap
                        }
                    }

                    // Composite line container (main lyric + animated TTML pronunciation &
                    // translation) so the 2-pass Gaussian blur covers all sub-lines together.
                    Item {
                        id: lineContent
                        x: -20
                        y: -20
                        width: lineItem.width + 40
                        height: lineItem.height + 40
                        visible: !lineItem.isCredit

                        // GPU word-by-word lyric renderer (Retina glyph atlas + single-draw-call
                        // karaoke sweep + word lift + per-glyph emphasis stagger/scale/glow).
                        // Fixed 20px transparent padding prevents FBO reallocation and halo clipping.
                        LyricLineItem {
                            id: wordLine
                            x: 0
                            y: 0
                            width: lineItem.width + 40
                            height: Math.max(1, contentHeight) + 40
                            padding: 20
                            text: lineItem.isCredit ? "" : ((!lineItem.useWordPronunciation && lineItem.swapped) ? lineItem.pronText : (lineItem.modelData.text || ""))
                            words: lineItem.isCredit ? [] : ((!lineItem.useWordPronunciation && lineItem.swapped) ? lineItem.pronWords : (lineItem.modelData.words || []))
                            pronunciationWords: lineItem.isCredit ? [] : lineItem.pronWords
                            pronunciationProgress: lineItem.pronProgress
                            pronunciationAlpha: lineItem.pronAlpha
                            swapPronunciation: lineItem.swapped
                            compactPronunciation: appSettings.compactPronunciation
                            pronounceLatinWords: appSettings.pronounceLatinWords
                            animatePronunciation: appSettings.animatePronunciation
                            fontFamily: root.theme.fontFamily
                            arabicFontFamily: root.theme.arabicFontFamily
                            fontSize: root.fontSize
                            fontWeight: root.fontWeight
                            textCase: appSettings.lyricsTextCase
                            lineHeightFactor: root.effectiveLineHeight
                            lineWidth: lineItem.width
                            rightAligned: lineItem.rightAligned
                            rtl: (!lineItem.useWordPronunciation && lineItem.swapped) ? lineItem.pronIsRtl : lineItem.rtlLine
                            dpr: Screen.devicePixelRatio * appSettings.uiScale
                        }

                        // Line-level TTML pronunciation fallback (used for Arabic/RTL lines
                        // and line-synced lyrics without word timings)
                        Item {
                            id: pronBox
                            visible: !lineItem.useWordPronunciation && lineItem.hasPronunciation && (lineItem.pronProgress > 0.001 || lineItem.pronAlpha > 0.001)
                            x: 20
                            y: 20 + wordLine.contentHeight + lineItem.pronMarginTop
                            width: lineItem.width
                            height: Math.max(0, lineItem.pronNaturalHeight * lineItem.pronProgress)

                            // Timed sub-line (pronunciation normally, or original lyric when swapped)
                            Loader {
                                id: pronWordLoader
                                active: !lineItem.useWordPronunciation && lineItem.hasTimedSubLine && (lineItem.pronProgress > 0.001 || lineItem.pronAlpha > 0.001)
                                x: -16
                                y: -16 - root.fontSize * 0.45 * (1.0 - lineItem.pronProgress)
                                sourceComponent: LyricLineItem {
                                    readonly property bool subIsRtl: lineItem.swapped ? lineItem.rtlLine : lineItem.pronIsRtl
                                    width: lineItem.width + 32
                                    height: Math.max(1, contentHeight) + 32
                                    padding: 16
                                    text: lineItem.swapped ? (lineItem.modelData.text || "") : lineItem.pronText
                                    words: lineItem.swapped ? lineItem.origWords : lineItem.pronWords
                                    fontFamily: subIsRtl ? root.theme.arabicFontFamily : root.theme.fontFamily
                                    arabicFontFamily: root.theme.arabicFontFamily
                                    fontSize: root.fontSize * (lineItem.swapped ? (subIsRtl ? 0.56 : 0.52) : (subIsRtl ? 0.56 : 0.48))
                                    fontWeight: root.fontWeight
                                    textCase: appSettings.lyricsTextCase
                                    lineHeightFactor: subIsRtl ? 1.35 : 1.22
                                    lineWidth: lineItem.width
                                    rightAligned: lineItem.rightAligned
                                    rtl: subIsRtl
                                    animateMotion: appSettings.animatePronunciation
                                    dpr: Screen.devicePixelRatio * appSettings.uiScale
                                    opacity: lineItem.pronAlpha * (lineItem.swapped ? 0.72 : 1.0)
                                    Component.onCompleted: root.engine.bindPronunciation(lineItem.index, this)
                                    Component.onDestruction: root.engine.bindPronunciation(lineItem.index, null)
                                }
                            }

                            // Plain fallback when the sub-line has no word timings
                            Text {
                                id: pronPlainText
                                visible: !lineItem.hasTimedSubLine
                                x: 0
                                y: -root.fontSize * 0.45 * (1.0 - lineItem.pronProgress)
                                width: lineItem.width
                                text: lineItem.swapped ? (lineItem.modelData.text || "") : lineItem.pronText
                                color: "#ffffff"
                                opacity: lineItem.lineOpacity * 0.72 * lineItem.pronAlpha
                                font.family: (!lineItem.swapped && lineItem.pronIsRtl)
                                    ? root.theme.arabicFontFamily
                                    : (lineItem.swapped && lineItem.rtlLine ? root.theme.arabicFontFamily : root.theme.fontFamily)
                                font.pixelSize: Math.max(10, root.fontSize * (lineItem.swapped ? 0.52 : (lineItem.pronIsRtl ? 0.56 : 0.48)))
                                font.weight: root.fontWeight
                                font.letterSpacing: root.fontSize * 0.48 * 0.005
                                lineHeight: (!lineItem.swapped && lineItem.pronIsRtl) ? 1.35 : 1.22
                                wrapMode: Text.Wrap
                                horizontalAlignment: lineItem.rightAligned ? Text.AlignRight : Text.AlignLeft
                            }
                        }

                        // TTML translation sub-line
                        Item {
                            id: transBox
                            visible: lineItem.hasTranslation && (lineItem.transProgress > 0.001 || lineItem.transAlpha > 0.001)
                            x: 20
                            y: 20 + wordLine.contentHeight + lineItem.pronTotalHeight + lineItem.transMarginTop
                            width: lineItem.width
                            height: Math.max(0, lineItem.transNaturalHeight * lineItem.transProgress)

                            Text {
                                id: transPlainText
                                x: 0
                                y: -root.fontSize * 0.45 * (1.0 - lineItem.transProgress)
                                width: lineItem.width
                                text: lineItem.transText
                                color: "#ffffff"
                                opacity: lineItem.lineOpacity * (lineItem.lineActive ? 0.62 : 1.0) * lineItem.transAlpha
                                font.family: lineItem.transIsRtl ? root.theme.arabicFontFamily : root.theme.fontFamily
                                font.pixelSize: Math.max(10, root.fontSize * 0.48)
                                font.weight: root.fontWeight
                                font.letterSpacing: root.fontSize * 0.48 * 0.005
                                lineHeight: 1.22
                                wrapMode: Text.Wrap
                                horizontalAlignment: lineItem.rightAligned ? Text.AlignRight : Text.AlignLeft
                            }
                        }
                    }

                    // True 2-pass separable Gaussian blur matching CSS filter: blur(blurPx).
                    // Loaded only while blurPx > 0.1 so unblurred rows bypass both FBOs cleanly.
                    Loader {
                        id: blurLoader
                        active: lineItem.useBlur
                        x: -20
                        y: -20
                        width: lineItem.width + 40
                        height: lineItem.height + 40
                        sourceComponent: Item {
                            anchors.fill: parent

                            ShaderEffectSource {
                                id: lineTex
                                sourceItem: lineItem.isCredit ? creditSource : lineContent
                                hideSource: true
                                live: true
                                smooth: true
                            }

                            ShaderEffect {
                                id: blurH
                                anchors.fill: parent
                                visible: false
                                layer.enabled: true
                                layer.smooth: true
                                property var sourceTexture: lineTex
                                property real sigma: lineItem.blurPx * Screen.devicePixelRatio * appSettings.uiScale
                                property int radius: sigma > 0.05 ? Math.min(48, Math.ceil(2.5 * sigma)) : 0
                                property vector2d direction: Qt.vector2d(1, 0)
                                property vector2d texel: Qt.vector2d(
                                    1.0 / Math.max(1.0, width * Screen.devicePixelRatio * appSettings.uiScale),
                                    1.0 / Math.max(1.0, height * Screen.devicePixelRatio * appSettings.uiScale))
                                vertexShader: "qrc:/shaders/default_300es.vert.qsb"
                                fragmentShader: "qrc:/shaders/line_blur.frag.qsb"
                            }

                            ShaderEffect {
                                id: blurV
                                anchors.fill: parent
                                property var sourceTexture: blurH
                                property real sigma: lineItem.blurPx * Screen.devicePixelRatio * appSettings.uiScale
                                property int radius: sigma > 0.05 ? Math.min(48, Math.ceil(2.5 * sigma)) : 0
                                property vector2d direction: Qt.vector2d(0, 1)
                                property vector2d texel: Qt.vector2d(
                                    1.0 / Math.max(1.0, width * Screen.devicePixelRatio * appSettings.uiScale),
                                    1.0 / Math.max(1.0, height * Screen.devicePixelRatio * appSettings.uiScale))
                                vertexShader: "qrc:/shaders/default_300es.vert.qsb"
                                fragmentShader: "qrc:/shaders/line_blur.frag.qsb"
                            }
                        }
                    }

                    // Folded background vocal phrase (0.5417em, independent slide/scale/opacity
                    // springs emerging from behind the lead line with word-timed karaoke sweep).
                    Loader {
                        id: bgLoader
                        z: -1
                        active: lineItem.hasBackground
                        sourceComponent: Item {
                            id: bgBox
                            readonly property alias renderer: bgWordLine
                            readonly property real contentHeight: bgWordLine.contentHeight
                            width: lineItem.width
                            height: Math.max(1, bgWordLine.contentHeight)
                            visible: false
                            transformOrigin: lineItem.rightAligned ? Item.TopRight : Item.TopLeft

                            LyricLineItem {
                                id: bgWordLine
                                x: -16
                                y: -16
                                width: bgBox.width + 32
                                height: Math.max(1, contentHeight) + 32
                                padding: 16
                                text: lineItem.modelData.backgroundText || ""
                                words: lineItem.modelData.backgroundWords || []
                                fontFamily: root.theme.fontFamily
                                arabicFontFamily: root.theme.arabicFontFamily
                                fontSize: root.fontSize * 0.5417
                                fontWeight: root.fontWeight
                                textCase: appSettings.lyricsTextCase
                                lineHeightFactor: root.effectiveLineHeight
                                lineWidth: bgBox.width
                                rightAligned: lineItem.rightAligned
                                rtl: lineItem.rtlLine
                                backgroundLine: true
                                dpr: Screen.devicePixelRatio * appSettings.uiScale
                                onContentHeightChanged: {
                                    root.engine.bindBackground(
                                        lineItem.index, bgBox, bgWordLine,
                                        bgWordLine.contentHeight, lineItem.bgTopSpacing)
                                }
                            }

                            Component.onCompleted: {
                                root.engine.bindBackground(
                                    lineItem.index, bgBox, bgWordLine,
                                    bgWordLine.contentHeight, lineItem.bgTopSpacing)
                            }
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        anchors.margins: -6
                        enabled: !root.controlsIdle
                        hoverEnabled: !root.controlsIdle
                        pressAndHoldInterval: 420
                        property bool heldForShare: false
                        property real holdStartX: 0
                        property real holdStartY: 0
                        property bool holdMoved: false
                        cursorShape: (lineItem.isCredit && lineItem.creditUrl.length > 0)
                            ? Qt.PointingHandCursor
                            : Qt.ArrowCursor
                        onEntered: if (!lineItem.isCredit && appSettings.tapToSeek) root.engine.setLineHovered(lineItem.index, true)
                        onExited: if (!lineItem.isCredit) root.engine.setLineHovered(lineItem.index, false)
                        onPressed: function (ev) {
                            heldForShare = false
                            holdMoved = false
                            holdStartX = ev.x
                            holdStartY = ev.y
                            if (!lineItem.isCredit)
                                root.engine.setLinePressed(lineItem.index, true)
                        }
                        onPositionChanged: function (ev) {
                            if (pressed && !holdMoved && Math.hypot(ev.x - holdStartX, ev.y - holdStartY) > 10)
                                holdMoved = true
                        }
                        onPressAndHold: {
                            if (lineItem.isCredit || holdMoved) return
                            heldForShare = true
                            // Capture exact transformed screen rect of the held lyric line.
                            const textH = Math.max(1, wordLine.contentHeight)
                            const tightW = wordLine.contentWidth > 4
                                ? Math.min(lineItem.width, wordLine.contentWidth)
                                : lineItem.width
                            const localLeft = lineItem.rightAligned ? (lineItem.width - tightW) : 0
                            const localRight = localLeft + tightW
                            const p0 = lineItem.mapToItem(null, localLeft, 0)
                            const p1 = lineItem.mapToItem(null, localRight, textH)
                            const rectW = Math.max(1, p1.x - p0.x)
                            const paintedFontPx = tightW > 0
                                ? root.fontSize * (rectW / tightW)
                                : root.fontSize
                            const geom = {
                                left: p0.x - 14,
                                top: p0.y - 4,
                                right: p1.x + 14,
                                bottom: p1.y + 4,
                                textLeft: p0.x,
                                textTop: p0.y,
                                textRight: p1.x,
                                fontPx: paintedFontPx
                            }
                            root.engine.setLinePressed(lineItem.index, false)
                            root.shareLyricRequested(lineItem.index, geom)
                        }
                        onReleased: {
                            if (heldForShare) {
                                heldForShare = false
                                return
                            }
                            if (lineItem.isCredit) {
                                if (containsMouse && lineItem.creditUrl.length > 0)
                                    Qt.openUrlExternally(lineItem.creditUrl)
                                return
                            }
                            root.engine.setLinePressed(lineItem.index, false)
                            if (containsMouse && appSettings.tapToSeek) {
                                scrollReturnTimer.stop()
                                const lyricTime = Number(lineItem.modelData.time) || 0
                                const audioTime = Math.max(0, lyricTime - appSettings.lyricsOffsetMs / 1000.0)
                                root.nowPlaying.seek(audioTime)
                                root.engine.updatePlayback(lyricTime, root.nowPlaying.playing, true)
                            }
                        }
                        onCanceled: {
                            heldForShare = false
                            if (!lineItem.isCredit) root.engine.setLinePressed(lineItem.index, false)
                        }
                    }

                    Component.onCompleted: {
                        root.engine.bindItem(index, lineItem, wordLine)
                        root.engine.bindPronunciation(index, pronWordLoader.item)
                        root.scheduleLayout()
                    }
                    onHeightChanged: {
                        if (!annotationTrackAnim.running)
                            root.scheduleLayout()
                    }
                }
            }
        }
    }
}
