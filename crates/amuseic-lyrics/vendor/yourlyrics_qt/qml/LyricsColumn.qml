pragma ComponentBehavior: Bound

import QtQuick
import YourLyrics 1.0

// Full Apple Music / Electron word-by-word lyrics view:
// C++ LyricLineItem (Retina glyph atlas + single-draw-call Metal karaoke sweep,
// whole-word lift spring, per-glyph emphasis stagger/scale/spread/glow, RTL &
// duet alignment) + C++ LyricsSpringEngine (exact timeline, 1s lead, dynamic
// lineSpringParams, 50ms wave cascade stagger, interlude breathing dots) +
// true 2-pass separable Gaussian line blur + hardware plus-lighter mask pass.
Item {
    id: root

    required property var nowPlaying
    required property var theme
    property real windowWidth: 1335
    property real windowHeight: 935

    readonly property var lines: nowPlaying.lyrics

    // Exact Electron metrics: min(5vh, 3.843vw), anchor ratio 0.3815 on macOS.
    readonly property real fontSize: Math.max(18,
        Math.min(windowHeight * theme.lyricsFontHeightRatio,
                 windowWidth * theme.lyricsFontWidthRatio))
    readonly property real lineSpacing: Math.max(25, fontSize * 0.735)
    readonly property real anchorCenter: Math.max(80,
        windowHeight * 0.3815 - theme.titlebarHeight)
    readonly property real lineWidth: root.width * root.theme.lyricsWidthCoefficient

    property bool layoutDirty: false

    function syncLayoutNow() {
        layoutDirty = false
        const count = lines ? lines.length : 0
        if (count === 0)
            return
        const offsets = []
        const heights = []
        let cursor = 0
        for (let i = 0; i < count; ++i) {
            const item = linesRepeater.itemAt(i)
            if (!item) {
                retryTimer.restart()
                return
            }
            offsets.push(cursor)
            const h = Math.max(1, item.height)
            heights.push(h)
            cursor += h + lineSpacing
        }
        lyricsEngine.setLayout(count, offsets, heights, root.height, root.anchorCenter, root.fontSize, root.lineSpacing)
        for (let i = 0; i < count; ++i) {
            const item = linesRepeater.itemAt(i)
            if (item) {
                lyricsEngine.bindItem(i, item, item.lineRenderer)
                if (item.hasBackground)
                    lyricsEngine.bindBackground(i, item.bgContainer, item.bgRenderer, item.bgContentHeight, item.bgTopSpacing)
            }
        }
        lyricsEngine.updatePlayback(nowPlaying.livePosition(), nowPlaying.playing, false)
    }

    function scheduleLayout() {
        if (layoutDirty)
            return
        layoutDirty = true
        Qt.callLater(syncLayoutNow)
    }

    function loadCurrentLines() {
        scrollReturnTimer.stop()
        lyricsEngine.setLines(root.lines || [])
        retryTimer.restart()
    }

    onLinesChanged: loadCurrentLines()
    onWindowHeightChanged: scheduleLayout()
    onWindowWidthChanged: scheduleLayout()

    Component.onCompleted: loadCurrentLines()

    Connections {
        target: root.nowPlaying
        function onPositionChanged() {
            // Pick up seeks while paused immediately
            if (!root.nowPlaying.playing)
                lyricsEngine.updatePlayback(root.nowPlaying.livePosition(), false, false)
        }
        function onPlayingChanged() {
            lyricsEngine.updatePlayback(root.nowPlaying.livePosition(), root.nowPlaying.playing, false)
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
        onTriggered: lyricsEngine.endManualScroll()
    }

    // Runs at full display refresh rate (60/120Hz) whenever playing or springs are moving.
    function stepOffscreen() {
        if (root.visible && (root.nowPlaying.playing || lyricsEngine.running)) {
            lyricsEngine.step(root.nowPlaying.livePosition(), root.nowPlaying.playing)
        }
    }

    FrameAnimation {
        running: root.visible && (root.nowPlaying.playing || lyricsEngine.running)
        onTriggered: lyricsEngine.step(root.nowPlaying.livePosition(), root.nowPlaying.playing)
    }

    HoverHandler {
        id: containerHover
        onHoveredChanged: lyricsEngine.setContainerHovered(hovered)
    }

    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: function (event) {
            const deltaY = event.pixelDelta.y !== 0
                ? event.pixelDelta.y
                : (event.angleDelta.y / 120) * 48
            if (!deltaY)
                return
            lyricsEngine.wheelScroll(deltaY)
            scrollReturnTimer.restart()
        }
    }

    // Inset by -32px horizontally and -12px vertically (matching Electron's
    // .lyrics-mask) so blur halos never clip; lyrics_blend.frag applies the
    // 12% top/bottom fade mask and hardware plus-lighter blend in one GPU pass.
    Item {
        id: maskBox
        x: -32
        y: -12
        width: root.width + 64
        height: root.height + 24

        layer.enabled: true
        layer.effect: ShaderEffect {
            fragmentShader: "qrc:/shaders/lyrics_blend.frag.qsb"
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
                visible: lyricsEngine.interludeActive && lyricsEngine.interludeOpacity > 0.002
                x: lyricsEngine.interludeRight ? (track.width - width) : 0
                y: lyricsEngine.interludeY - height * 0.5
                width: dotsRow.implicitWidth
                height: dotsRow.implicitHeight
                opacity: lyricsEngine.interludeOpacity
                scale: lyricsEngine.interludeScale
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
                        opacity: lyricsEngine.interludeDot0
                    }
                    Rectangle {
                        width: dotsRow.dotFont * 0.4
                        height: width
                        radius: width * 0.5
                        color: "#ffffff"
                        opacity: lyricsEngine.interludeDot1
                    }
                    Rectangle {
                        width: dotsRow.dotFont * 0.4
                        height: width
                        radius: width * 0.5
                        color: "#ffffff"
                        opacity: lyricsEngine.interludeDot2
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
                    readonly property alias lineRenderer: wordLine
                    readonly property bool rightAligned: lyricsEngine.isRightAligned(index)
                    readonly property bool hasBackground: Boolean(modelData.backgroundText)
                        || Boolean(modelData.backgroundWords && modelData.backgroundWords.length > 0)
                    readonly property real bgTopSpacing: Math.max(15, root.fontSize * 0.44)
                    readonly property var bgContainer: bgLoader.item
                    readonly property var bgRenderer: bgLoader.item ? bgLoader.item.renderer : null
                    readonly property real bgContentHeight: bgLoader.item ? bgLoader.item.contentHeight : 0
                    property real hoverOpacity: 0.0
                    property real blurPx: 0.0

                    x: rightAligned ? (track.width - width) : 0
                    width: root.lineWidth
                    height: Math.max(1, wordLine.contentHeight)
                    transformOrigin: rightAligned ? Item.Right : Item.Left

                    // Hover plate (outside text blur & opacity, matching .lyrics-line-hover)
                    Rectangle {
                        x: -root.fontSize * 0.266667
                        y: -root.fontSize * 0.233333
                        width: lineItem.width + root.fontSize * 0.533334
                        height: lineItem.height + root.fontSize * 0.466666
                        radius: root.fontSize * 0.266667
                        color: "#14ffffff"
                        opacity: lineItem.hoverOpacity
                    }

                    // GPU word-by-word lyric renderer (Retina glyph atlas + single-draw-call
                    // karaoke sweep + word lift + per-glyph emphasis stagger/scale/glow).
                    // Fixed 20px transparent padding prevents FBO reallocation and halo clipping.
                    LyricLineItem {
                        id: wordLine
                        x: -20
                        y: -20
                        width: lineItem.width + 40
                        height: Math.max(1, contentHeight) + 40
                        padding: 20
                        text: lineItem.modelData.text || ""
                        words: lineItem.modelData.words || []
                        fontFamily: root.theme.fontFamily
                        arabicFontFamily: root.theme.arabicFontFamily
                        fontSize: root.fontSize
                        lineHeightFactor: root.theme.lyricsLineHeight
                        lineWidth: lineItem.width
                        rightAligned: lineItem.rightAligned
                        dpr: Screen.devicePixelRatio
                        visible: false
                        layer.enabled: true
                        layer.smooth: true
                    }

                    // True 2-pass separable Gaussian blur matching CSS filter: blur(blurPx)
                    ShaderEffect {
                        id: blurH
                        x: wordLine.x
                        y: wordLine.y
                        width: wordLine.width
                        height: wordLine.height
                        visible: false
                        layer.enabled: true
                        layer.smooth: true
                        property var sourceTexture: wordLine
                        property real sigma: lineItem.blurPx * Screen.devicePixelRatio
                        property int radius: sigma > 0.05 ? Math.min(48, Math.ceil(2.5 * sigma)) : 0
                        property vector2d direction: Qt.vector2d(1, 0)
                        property vector2d texel: Qt.vector2d(
                            1.0 / Math.max(1.0, width * Screen.devicePixelRatio),
                            1.0 / Math.max(1.0, height * Screen.devicePixelRatio))
                        fragmentShader: "qrc:/shaders/line_blur.frag.qsb"
                    }

                    ShaderEffect {
                        id: blurV
                        x: wordLine.x
                        y: wordLine.y
                        width: wordLine.width
                        height: wordLine.height
                        property var sourceTexture: blurH
                        property real sigma: lineItem.blurPx * Screen.devicePixelRatio
                        property int radius: sigma > 0.05 ? Math.min(48, Math.ceil(2.5 * sigma)) : 0
                        property vector2d direction: Qt.vector2d(0, 1)
                        property vector2d texel: Qt.vector2d(
                            1.0 / Math.max(1.0, width * Screen.devicePixelRatio),
                            1.0 / Math.max(1.0, height * Screen.devicePixelRatio))
                        fragmentShader: "qrc:/shaders/line_blur.frag.qsb"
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
                                lineHeightFactor: root.theme.lyricsLineHeight
                                lineWidth: bgBox.width
                                rightAligned: lineItem.rightAligned
                                backgroundLine: true
                                dpr: Screen.devicePixelRatio
                                onContentHeightChanged: {
                                    lyricsEngine.bindBackground(
                                        lineItem.index, bgBox, bgWordLine,
                                        bgWordLine.contentHeight, lineItem.bgTopSpacing)
                                }
                            }

                            Component.onCompleted: {
                                lyricsEngine.bindBackground(
                                    lineItem.index, bgBox, bgWordLine,
                                    bgWordLine.contentHeight, lineItem.bgTopSpacing)
                            }
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        anchors.margins: -6
                        hoverEnabled: true
                        cursorShape: Qt.ArrowCursor
                        onEntered: lyricsEngine.setLineHovered(lineItem.index, true)
                        onExited: lyricsEngine.setLineHovered(lineItem.index, false)
                        onPressed: lyricsEngine.setLinePressed(lineItem.index, true)
                        onReleased: {
                            lyricsEngine.setLinePressed(lineItem.index, false)
                            if (containsMouse) {
                                scrollReturnTimer.stop()
                                const targetTime = Number(lineItem.modelData.time) || 0
                                root.nowPlaying.seek(targetTime)
                                lyricsEngine.updatePlayback(targetTime, root.nowPlaying.playing, true)
                            }
                        }
                        onCanceled: lyricsEngine.setLinePressed(lineItem.index, false)
                    }

                    Component.onCompleted: {
                        lyricsEngine.bindItem(index, lineItem, wordLine)
                        root.scheduleLayout()
                    }
                    onHeightChanged: root.scheduleLayout()
                }
            }
        }
    }
}
