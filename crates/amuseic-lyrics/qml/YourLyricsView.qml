import QtQuick
import QtQuick.Controls
import QtQuick.Window
import com.amuseic.lyrics.rhi 1.0

// Thin bridge adapting AMuseic's playerBridge + lyricsBridge to the unmodified
// official yourLyrics Qt port (`vendor/yourlyrics_qt/qml/LyricsColumn.qml`).
Item {
    id: root

    property var playerBridge: null
    property var lyricsBridge: null
    property bool fullscreenMode: true
    property bool active: true
    property var offscreenFrameHost: null
    property real baseFontSize: fullscreenMode ? 38 : 28
    property color defaultLyricColor: "#ffffff"
    property bool blurInactiveEnabled: true
    property bool relaxScroll: false
    property bool compactPronunciation: true
    property bool pronounceLatinWords: true
    property bool replaceWithRomanization: false
    property string writtenByLabel: "Written by:"
    property string providedByLabel: "Lyrics provided by:"
    property string syncedByLabel: "Submitted by "
    property string lyricsNotAvailableLabel: "Lyrics Not Available"
    property string timingResetToastText: "Lyrics timing reset (0 ms)"
    property string timingOffsetToastTemplate: "Lyrics offset: @@offset@@ ms"

    property real userOffsetMs: 0
    property bool userScrolling: columnLoader.item ? columnLoader.item.userScrolling : false

    property real currentTimeMs: playerBridge ? playerBridge.position_ms : 0
    property bool isPlaying: playerBridge ? playerBridge.is_playing : false
    readonly property bool showTranslit: lyricsBridge ? !!lyricsBridge.show_transliteration : false
    readonly property bool showTranslation: lyricsBridge ? !!lyricsBridge.show_translation : false
    readonly property bool isPlainTextMode: !!(lyricsBridge && lyricsBridge.has_lyrics && !lyricsBridge.is_synced)
    readonly property bool hasLyrics: !!(lyricsBridge && lyricsBridge.has_lyrics)

    property real _anchorPosMs: 0
    property real _anchorWallMs: Date.now()
    property string _toastText: ""
    property bool _toastVisible: false

    signal seekRequested(real timeMs)
    signal seekToMs(int targetMs)
    onSeekRequested: (t) => seekToMs(Math.round(t))

    function showToast(msg) {
        root._toastText = msg
        root._toastVisible = true
        toastHideTimer.restart()
    }

    function adjustUserOffsetMs(valueMs, isAbsolute) {
        const nextVal = isAbsolute ? valueMs : (root.userOffsetMs + valueMs)
        root.userOffsetMs = Math.max(-5000, Math.min(5000, Math.round(nextVal)))
        const sign = root.userOffsetMs > 0 ? "+" : ""
        const offsetText = sign + Math.round(root.userOffsetMs)
        showToast(root.userOffsetMs === 0
            ? root.timingResetToastText
            : root.timingOffsetToastTemplate.replace("@@offset@@", offsetText))
        nowPlayingAdapter.positionChanged()
    }

    function forceScrollToActive() {
        if (columnLoader.item) {
            columnLoader.item.forceScrollToActive()
            columnLoader.item.syncPlayback(
                nowPlayingAdapter.livePosition() + root.userOffsetMs / 1000.0,
                root.isPlaying,
                false
            )
        }
    }

    onCurrentTimeMsChanged: {
        const now = Date.now()
        const prevEst = root.isPlaying
            ? (root._anchorPosMs + Math.max(0, Math.min(2000, now - root._anchorWallMs)))
            : root._anchorPosMs
        const delta = Math.abs(root.currentTimeMs - prevEst)
        root._anchorPosMs = root.currentTimeMs
        root._anchorWallMs = now
        if (!root.isPlaying || delta > 350) {
            nowPlayingAdapter.positionChanged()
            if (delta > 600 && columnLoader.item) {
                columnLoader.item.syncPlayback(
                    nowPlayingAdapter.livePosition() + root.userOffsetMs / 1000.0,
                    root.isPlaying,
                    true
                )
            }
        }
    }

    onIsPlayingChanged: {
        root._anchorPosMs = root.currentTimeMs
        root._anchorWallMs = Date.now()
    }

    onFullscreenModeChanged: {
        if (columnLoader.item && typeof columnLoader.item.syncPlusLighter === "function") {
            columnLoader.item.syncPlusLighter()
        }
    }

    readonly property string plainTextFull: {
        if (!isPlainTextMode) return ""
        const raw = lyricsBridge ? (lyricsBridge.lines_json || "[]") : "[]"
        try {
            const arr = JSON.parse(raw)
            if (!Array.isArray(arr) || arr.length === 0) return ""
            let out = ""
            for (let i = 0; i < arr.length; ++i) {
                const t = arr[i].content || ""
                out += t.trim() ? (t + "\n") : "\n"
            }
            return out
        } catch (e) {
            return ""
        }
    }

    readonly property var songwritersList: {
        const raw = lyricsBridge ? (lyricsBridge.songwriters_json || "[]") : "[]"
        try {
            const arr = JSON.parse(raw)
            return Array.isArray(arr) ? arr : []
        } catch (e) {
            return []
        }
    }

    readonly property string lyricsSource: lyricsBridge ? (lyricsBridge.lyrics_source || "") : ""
    readonly property string lyricsSourceUrl: lyricsBridge ? (lyricsBridge.lyrics_source_url || "") : ""
    readonly property string lyricsCurator: lyricsBridge ? (lyricsBridge.lyrics_curator || "") : ""
    readonly property string lyricsCuratorUrl: lyricsBridge ? (lyricsBridge.lyrics_curator_url || "") : ""
    readonly property bool hasMetadataFooter: songwritersList.length > 0 || lyricsSource.length > 0 || lyricsCurator.length > 0

    function escapeHtml(s) {
        return String(s || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;")
    }

    // Mirrors upstream LyricsParser::hasNonLatinLetters (> U+024F, excluding punctuation/symbols)
    function _hasNonLatinLetters(s) {
        if (!s) return false
        for (let i = 0; i < s.length; ++i) {
            const c = s.charCodeAt(i)
            if (c <= 0x024F) continue
            if ((c >= 0x0370 && c <= 0x1FFF)      // Greek, Cyrillic, Armenian, Hebrew, Arabic, Indic, Thai, Hangul Jamo, etc.
                || (c >= 0x2C00 && c <= 0x2FEF)   // Glagolitic, Coptic, Georgian, Kangxi
                || (c >= 0x3040 && c <= 0x31FF)   // Hiragana, Katakana, Bopomofo, Hangul Compat
                || (c >= 0x3400 && c <= 0x9FFF)   // CJK Unified Ideographs
                || (c >= 0xA000 && c <= 0xD7AF)   // Yi, Hangul Syllables, etc.
                || (c >= 0xF900 && c <= 0xFDFF)   // CJK Compat, Arabic Presentation Forms-A
                || (c >= 0xFE70 && c <= 0xFEFF)   // Arabic Presentation Forms-B
                || (c >= 0xFF66 && c <= 0xFFDC))  // Halfwidth Katakana & Hangul
                return true
        }
        return false
    }

    // Mirrors upstream LyricsParser::normalizeAnnotationCompare (alphanumeric lowercase)
    function _normalizeAnnotationCompare(s) {
        if (!s) return ""
        return String(s).toLowerCase().replace(/[\s\u0021-\u002F\u003A-\u0040\u005B-\u0060\u007B-\u007E\u00A0-\u00BF\u2000-\u206F\u3000-\u303F\uFF00-\uFF0F\uFF1A-\uFF20\uFF3B-\uFF40\uFF5B-\uFF65]+/g, "")
    }

    readonly property var officialLines: {
        if (!root.active || !hasLyrics || isPlainTextMode) return []
        const raw = lyricsBridge ? (lyricsBridge.lines_json || "[]") : "[]"
        try {
            const arr = JSON.parse(raw)
            if (!Array.isArray(arr) || arr.length === 0) return []
            const out = []
            let maxTime = 0.0
            for (let i = 0; i < arr.length; ++i) {
                const l = arr[i]
                const beginSec = (l.begin_ms || 0) / 1000.0
                const endSec = (l.end_ms || l.begin_ms || 0) / 1000.0
                const lineTail = endSec > 0.0 ? endSec : (beginSec + 5.0)
                if (lineTail > maxTime) maxTime = lineTail

                const words = []
                if (Array.isArray(l.words)) {
                    for (let j = 0; j < l.words.length; ++j) {
                        const w = l.words[j]
                        const wb = (w.begin_ms || l.begin_ms || 0) / 1000.0
                        const we = (w.end_ms || w.begin_ms || l.begin_ms || 0) / 1000.0
                        if (we > maxTime) maxTime = we
                        words.push({
                            time: wb,
                            end: we,
                            text: (w.content || "") + (w.has_trailing_whitespace ? " " : "")
                        })
                    }
                }

                const trWords = []
                if (Array.isArray(l.transliteration) && l.transliteration.length > 0) {
                    for (let j = 0; j < l.transliteration.length; ++j) {
                        const tw = l.transliteration[j]
                        const twb = (tw.begin_ms || l.begin_ms || 0) / 1000.0
                        const twe = (tw.end_ms || tw.begin_ms || l.begin_ms || 0) / 1000.0
                        trWords.push({
                            time: twb,
                            end: twe,
                            text: (tw.content || "") + (tw.has_trailing_whitespace ? " " : "")
                        })
                    }
                }
                const lineText = l.content || ""
                const normLine = root._normalizeAnnotationCompare(lineText)
                const rawPronText = (l.transliteration_text && l.transliteration_text.trim().length > 0)
                    ? l.transliteration_text.trim()
                    : (trWords.length > 0 ? trWords.map(w => w.text).join("").trim() : "")
                // Never show pronunciation on pure-Latin lines or when identical to the lyric text
                // (matches upstream LyricsParser::parseTtml).
                const keepPron = rawPronText.length > 0
                    && root._hasNonLatinLetters(lineText)
                    && root._normalizeAnnotationCompare(rawPronText) !== normLine
                const rawTransText = (l.translation && String(l.translation).trim().length > 0)
                    ? String(l.translation).trim()
                    : ""
                const keepTrans = rawTransText.length > 0
                    && root._normalizeAnnotationCompare(rawTransText) !== normLine

                const entry = {
                    time: beginSec,
                    text: lineText,
                    words: words,
                    isBackground: false,
                    isCredit: false
                }
                if (endSec > beginSec) {
                    entry.end = endSec
                }
                if (keepPron) {
                    entry.pronunciation = rawPronText
                    if (trWords.length > 0) {
                        entry.pronunciationWords = trWords
                    }
                }
                if (keepTrans) {
                    entry.translation = rawTransText
                }
                if (l.agent && l.agent.length > 0) {
                    entry.voice = l.agent
                }
                if (typeof l.align_right === "boolean") {
                    entry.oppositeAligned = l.align_right
                }

                if (l.bg) {
                    const bgWords = []
                    if (Array.isArray(l.bg.words) && l.bg.words.length > 0) {
                        for (let j = 0; j < l.bg.words.length; ++j) {
                            const bw = l.bg.words[j]
                            const bwb = (bw.begin_ms || l.bg.begin_ms || l.begin_ms || 0) / 1000.0
                            const bwe = (bw.end_ms || bw.begin_ms || l.bg.begin_ms || l.begin_ms || 0) / 1000.0
                            if (bwe > maxTime) maxTime = bwe
                            bgWords.push({
                                time: bwb,
                                end: bwe,
                                text: (bw.content || "") + (bw.has_trailing_whitespace ? " " : "")
                            })
                        }
                    }
                    if (l.bg.content && l.bg.content.length > 0) {
                        entry.backgroundText = l.bg.content
                    }
                    if (bgWords.length > 0) {
                        entry.backgroundWords = bgWords
                    }
                    const firstMain = words.length > 0 ? words[0].time : beginSec
                    const firstBg = bgWords.length > 0
                        ? bgWords[0].time
                        : ((l.bg.begin_ms || l.begin_ms || 0) / 1000.0)
                    if (firstBg < firstMain - 0.001) {
                        entry.backgroundBefore = true
                    }
                }

                out.push(entry)
            }

            // Native yourLyrics credit lines (matching upstream LyricsParser::appendCreditLines)
            const creditTime = maxTime + 0.001
            if (root.songwritersList.length > 0) {
                out.push({
                    time: creditTime,
                    text: root.songwritersList.join(", "),
                    creditLabel: root.writtenByLabel.trim(),
                    isCredit: true,
                    creditUrl: ""
                })
            }
            if (root.lyricsSource.length > 0) {
                out.push({
                    time: creditTime,
                    text: root.lyricsSource,
                    creditLabel: root.providedByLabel.trim(),
                    isCredit: true,
                    creditUrl: root.lyricsSourceUrl || ""
                })
            }
            if (root.lyricsCurator.length > 0) {
                out.push({
                    time: creditTime,
                    text: root.lyricsCurator,
                    creditLabel: root.syncedByLabel.trim(),
                    isCredit: true,
                    creditUrl: root.lyricsCuratorUrl || ""
                })
            }

            return out
        } catch (e) {
            return []
        }
    }

    // Adapter matching the exact `nowPlaying` contract expected by official LyricsColumn.qml
    QtObject {
        id: nowPlayingAdapter
        property var lyrics: root.officialLines
        property bool playing: root.active && root.isPlaying
        readonly property bool lyricsLoading: !!(root.lyricsBridge && root.lyricsBridge.loading)

        signal positionChanged()

        function livePosition() {
            const now = Date.now()
            const posMs = root.isPlaying
                ? (root._anchorPosMs + Math.max(0, Math.min(2000, now - root._anchorWallMs)))
                : root._anchorPosMs
            return Math.max(0, posMs / 1000.0)
        }

        function seek(seconds) {
            const targetMs = Math.max(0, Number(seconds) * 1000.0)
            root._anchorPosMs = targetMs
            root._anchorWallMs = Date.now()
            root.seekRequested(targetMs)
        }
    }

    // Load untouched official yourLyrics Theme.qml for all upstream metrics
    Loader {
        id: officialThemeLoader
        source: "qrc:/yourlyrics_qt/qml/Theme.qml"
    }

    readonly property real _effWinW: (root.fullscreenMode && Window.window && Window.window.width > 0)
        ? Window.window.width
        : Math.max(320, root.width)
    readonly property real _effWinH: (root.fullscreenMode && Window.window && Window.window.height > 0)
        ? Window.window.height
        : Math.max(320, root.height)
    readonly property real _targetFontPx: Math.max(18, Math.min(72, root.baseFontSize))
    readonly property int horizontalPadding: Math.max(16, Math.ceil(root._targetFontPx * 0.45))
    readonly property real _contentWidth: Math.max(0, root.width - root.horizontalPadding * 2)

    QtObject {
        id: bridgedTheme
        readonly property var base: officialThemeLoader.item
        readonly property string fontFamily: base ? base.fontFamily : "SF Pro Display"
        readonly property string arabicFontFamily: base ? base.arabicFontFamily : "SF Arabic"
        readonly property real lyricsWidthCoefficient: 1.0
        readonly property real lyricsLineHeight: base ? base.lyricsLineHeight : 1.207
        readonly property real titlebarHeight: 0
    }

    // Adapter matching the `appSettings` context object expected by official LyricsColumn.qml
    QtObject {
        id: bridgedAppSettings
        property string fontFamily: bridgedTheme.fontFamily
        property int lyricsWeight: 700
        property string lyricsTextCase: "original"
        // Invert upstream's min(windowHeight * vh, windowWidth * vh * 1030/1376) so
        // LyricsColumn.fontSize resolves to root._targetFontPx at any window aspect.
        property real lyricsFontVh: {
            const refDim = Math.max(1.0, Math.min(root._effWinH, root._effWinW * (1030.0 / 1376.0)))
            return (root._targetFontPx / refDim) * 100.0
        }
        property real lyricsSpacing: 1.0
        property bool lineBlur: root.blurInactiveEnabled
        property bool swapPronunciation: root.replaceWithRomanization
        property bool animatePronunciation: false
        property bool compactPronunciation: root.compactPronunciation
        property bool pronounceLatinWords: root.pronounceLatinWords
        property real uiScale: 1.0
        property bool tapToSeek: true
        property int lyricsOffsetMs: Math.round(root.userOffsetMs)
    }

    // Padded wrapper matching upstream maskBox's (-32, -12, +64, +24) bleed so
    // non-fullscreen tint FBO never clips blur halos, hover plates, or glyph edges.
    Item {
        id: tintLayer
        x: root.horizontalPadding - 32
        y: -12
        width: root._contentWidth + 64
        height: root.height + 24
        layer.enabled: !root.fullscreenMode && columnLoader.active
        layer.smooth: true
        layer.effect: ShaderEffect {
            property color tintColor: root.defaultLyricColor
            vertexShader: "qrc:/shaders/default_300es.vert.qsb"
            fragmentShader: "qrc:/amuseic_lyrics/shaders/yourlyrics_tint.frag.qsb"
        }

        // Only instantiate LyricsColumn when this view is active, visible, and laid out.
        Loader {
            id: columnLoader
            x: 32
            y: 12
            width: root._contentWidth
            height: root.height
            active: root.active
                && root.visible
                && root._contentWidth >= 80
                && root.height >= 80
                && root.hasLyrics
                && !root.isPlainTextMode
                && root.officialLines.length > 0
                && officialThemeLoader.item !== null
            sourceComponent: Component {
                YourLyricsColumnHost {
                    id: columnHost
                    anchors.fill: parent
                    nowPlaying: nowPlayingAdapter
                    theme: bridgedTheme
                    appSettings: bridgedAppSettings
                    windowWidth: root._effWinW
                    windowHeight: root._effWinH
                    showPronunciation: root.showTranslit
                    showTranslation: root.showTranslation
                    lineBlur: root.blurInactiveEnabled
                    function syncPlusLighter() {
                        if (!columnItem) return
                        const kids = columnItem.children
                        for (let i = 0; i < kids.length; ++i) {
                            const c = kids[i]
                            if (c && c.layer && c.layer.effect) {
                                c.layer.enabled = root.fullscreenMode
                            }
                        }
                    }
                    onColumnItemChanged: syncPlusLighter()
                    Component.onCompleted: syncPlusLighter()
                }
            }
        }
    }

    // Plain-text (unsynced) lyrics fallback
    Flickable {
        id: plainTextFlick
        anchors.fill: parent
        anchors.leftMargin: root.horizontalPadding
        anchors.rightMargin: root.horizontalPadding
        anchors.topMargin: 24
        anchors.bottomMargin: 24
        visible: root.isPlainTextMode && root.plainTextFull.length > 0
        contentWidth: width
        contentHeight: plainTextCol.implicitHeight
        clip: true

        Column {
            id: plainTextCol
            width: plainTextFlick.width
            spacing: 18

            Text {
                id: plainTextLabel
                width: parent.width
                text: root.plainTextFull
                color: root.fullscreenMode ? "#ffffff" : root.defaultLyricColor
                font.family: bridgedTheme.fontFamily
                font.pixelSize: Math.max(18, root.baseFontSize * 0.72)
                font.weight: Font.Bold
                lineHeight: 1.35
                wrapMode: Text.WordWrap
            }

            Column {
                visible: root.hasMetadataFooter
                width: parent.width
                spacing: Math.max(3, root._targetFontPx * 0.56 * 0.3)

                Text {
                    visible: root.songwritersList.length > 0
                    width: parent.width
                    textFormat: Text.StyledText
                    text: "<b>" + root.escapeHtml(root.writtenByLabel.trim()) + "</b> " + root.escapeHtml(root.songwritersList.join(", "))
                    color: root.fullscreenMode ? "#ffffff" : root.defaultLyricColor
                    opacity: 0.55
                    font.family: bridgedTheme.fontFamily
                    font.pixelSize: Math.max(11, root._targetFontPx * 0.56)
                    font.weight: Font.Normal
                    lineHeight: 1.3
                    wrapMode: Text.WordWrap
                }

                Text {
                    visible: root.lyricsSource.length > 0
                    width: parent.width
                    textFormat: Text.StyledText
                    text: "<b>" + root.escapeHtml(root.providedByLabel.trim()) + "</b> " + root.escapeHtml(root.lyricsSource)
                    color: root.fullscreenMode ? "#ffffff" : root.defaultLyricColor
                    opacity: 0.55
                    font.family: bridgedTheme.fontFamily
                    font.pixelSize: Math.max(11, root._targetFontPx * 0.56)
                    font.weight: Font.Normal
                    lineHeight: 1.3
                    wrapMode: Text.WordWrap

                    MouseArea {
                        anchors.fill: parent
                        enabled: root.lyricsSourceUrl.length > 0
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: Qt.openUrlExternally(root.lyricsSourceUrl)
                    }
                }

                Text {
                    visible: root.lyricsCurator.length > 0
                    width: parent.width
                    textFormat: Text.StyledText
                    text: "<b>" + root.escapeHtml(root.syncedByLabel.trim()) + "</b> " + root.escapeHtml(root.lyricsCurator)
                    color: root.fullscreenMode ? "#ffffff" : root.defaultLyricColor
                    opacity: 0.55
                    font.family: bridgedTheme.fontFamily
                    font.pixelSize: Math.max(11, root._targetFontPx * 0.56)
                    font.weight: Font.Normal
                    lineHeight: 1.3
                    wrapMode: Text.WordWrap

                    MouseArea {
                        anchors.fill: parent
                        enabled: root.lyricsCuratorUrl.length > 0
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: Qt.openUrlExternally(root.lyricsCuratorUrl)
                    }
                }
            }
        }
    }

    // Loading spinner / empty state (matches YouLyLyricsView)
    Item {
        id: emptyStateLayer
        anchors.fill: parent
        readonly property bool isLoading: !!(root.lyricsBridge && root.lyricsBridge.loading)
        readonly property color fgColor: root.fullscreenMode ? "#ffffff" : root.defaultLyricColor
        visible: isLoading || !root.hasLyrics

        Item {
            id: appleSpinner
            anchors.centerIn: parent
            width: 28
            height: 28
            visible: emptyStateLayer.isLoading
            property int activeSpoke: 0

            Timer {
                interval: 80
                repeat: true
                running: appleSpinner.visible && root.active
                onTriggered: appleSpinner.activeSpoke = (appleSpinner.activeSpoke + 1) % 12
            }

            Repeater {
                model: 12
                Item {
                    required property int index
                    anchors.fill: parent
                    rotation: index * 30

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.top: parent.top
                        width: 2.5
                        height: 7.5
                        radius: 1.25
                        color: emptyStateLayer.fgColor
                        readonly property int dist: (appleSpinner.activeSpoke - parent.index + 12) % 12
                        opacity: Math.max(0.18, 1.0 - dist * 0.085)
                    }
                }
            }
        }

        Text {
            anchors.centerIn: parent
            visible: !emptyStateLayer.isLoading
            width: Math.min(parent.width - 48, 360)
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: (root.lyricsBridge && root.lyricsBridge.error_message && root.lyricsBridge.error_message.length > 0)
                ? root.lyricsBridge.error_message
                : root.lyricsNotAvailableLabel
            color: emptyStateLayer.fgColor
            opacity: 0.55
            font.family: bridgedTheme.fontFamily
            font.pixelSize: 20
            font.weight: Font.DemiBold
        }
    }

    // Offscreen frame stepping (Cast/recording hosts)
    Connections {
        target: root.offscreenFrameHost
        enabled: root.offscreenFrameHost !== null && root.active && root.visible && columnLoader.item !== null
        function onBeforeOffscreenFrame() {
            if (columnLoader.item) {
                columnLoader.item.stepOffscreen(
                    nowPlayingAdapter.livePosition() + root.userOffsetMs / 1000.0,
                    root.isPlaying
                )
            }
        }
    }

    Timer {
        id: toastHideTimer
        interval: 1800
        onTriggered: root._toastVisible = false
    }

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 24
        width: toastLabel.implicitWidth + 28
        height: toastLabel.implicitHeight + 14
        radius: height * 0.5
        color: "#cc1c1c1e"
        opacity: root._toastVisible ? 1.0 : 0.0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 180 } }

        Text {
            id: toastLabel
            anchors.centerIn: parent
            text: root._toastText
            color: "#ffffff"
            font.pixelSize: 13
            font.weight: Font.Medium
        }
    }
}
