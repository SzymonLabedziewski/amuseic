import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import QtQuick.Window
import com.amuseic.lyrics 1.0
import com.amuseic.lyrics.rhi 1.0

Item {
    id: root

    property var playerBridge: null
    property var lyricsBridge: null
    property bool fullscreenMode: true
    property bool active: true
    property var offscreenFrameHost: null
    property real baseFontSize: fullscreenMode ? 38 : 28
    property string writtenByLabel: "Written by:"
    property string providedByLabel: "Lyrics provided by:"
    property string syncedByLabel: "Submitted by "
    property string lyricsNotAvailableLabel: "Lyrics Not Available"
    property string timingResetToastText: "Lyrics timing reset (0 ms)"
    property string timingOffsetToastTemplate: "Lyrics offset: @@offset@@ ms"
    readonly property int lineBaseSidePad: Math.max(16, Math.ceil(root.fontSizePx * 0.45))

    property string lyricsPayloadJson: _bridgePayloadJson
    property real currentTimeMs: playerBridge ? playerBridge.position_ms : 0
    property bool isPlaying: playerBridge ? playerBridge.is_playing : false
    property real playbackRate: 1.0
    property bool blurInactiveEnabled: true
    property bool relaxScroll: false
    property bool lightweight: false
    property bool replaceWithRomanization: false
    property bool rtlSubrowsEnabled: true
    readonly property bool _debugDeactivate: bridge.is_debug_deactivate()
    property string fontFamily: Qt.application.font.family
    property real fontSizePx: baseFontSize
    property real scrollPaddingTopPx: Math.round(height * (fullscreenMode ? 0.36 : 0.25))
    property real blurAmountEm: 0.07
    property real blurAmountNearEm: 0.035
    readonly property real dpr: (Window.window && Window.window.devicePixelRatio > 0) ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    readonly property real mainLineHeightPx: Math.round(root.fontSizePx * (fullscreenMode ? 1.2 : 1.3))
    readonly property real mainRubyLineHeightPx: Math.round(root.fontSizePx * 1.5)
    readonly property real bgLineHeightPx: Math.round(root.fontSizePx * 0.6 * 1.2)
    readonly property real bgRubyFontSizePx: Math.max(10, Math.round(root.fontSizePx * 0.6 * 0.6))
    readonly property real bgRubyLineHeightPx: Math.round(root.fontSizePx * 0.6 * 1.5)
    readonly property real trLineHeightPx: Math.round(root.fontSizePx * 0.6 * 1.2)
    readonly property real trSubrowLineHeightPx: Math.round(root.fontSizePx * 0.6 * 1.3)
    readonly property real sylPadX: Math.round(root.fontSizePx * 0.25)
    readonly property real sylPadY: Math.round(root.fontSizePx * 0.5)
    readonly property real growSylPadX: Math.max(sylPadX, Math.ceil(root.fontSizePx * 0.45))
    readonly property real growSylPadY: Math.max(sylPadY, Math.ceil(root.fontSizePx * 0.55))
    readonly property real bgPadX: Math.max(4, Math.round(root.fontSizePx * 0.6 * 0.25))
    readonly property real bgPadY: Math.max(6, Math.round(root.fontSizePx * 0.6 * 0.5))
    readonly property real bgRubyPadX: Math.max(3, Math.round(root.fontSizePx * 0.36 * 0.25))
    readonly property real bgRubyPadY: Math.max(4, Math.round(root.fontSizePx * 0.36 * 0.5))
    readonly property real mainSpaceWidth: mainSpaceMetrics.advanceWidth
    readonly property real bgSpaceWidth: bgSpaceMetrics.advanceWidth
    readonly property real trSpaceWidth: trSpaceMetrics.advanceWidth
    readonly property real bgTrSpaceWidth: bgTrSpaceMetrics.advanceWidth

    TextMetrics {
        id: mainSpaceMetrics
        font.family: root.fontFamily
        font.pixelSize: Math.round(root.fontSizePx)
        font.weight: Font.Bold
        text: " "
    }
    TextMetrics {
        id: bgSpaceMetrics
        font.family: root.fontFamily
        font.pixelSize: Math.round(root.fontSizePx * 0.6)
        font.weight: Font.Bold
        text: " "
    }
    TextMetrics {
        id: trSpaceMetrics
        font.family: root.fontFamily
        font.pixelSize: Math.round(root.fontSizePx * 0.6)
        font.weight: Font.Bold
        text: " "
    }
    TextMetrics {
        id: bgTrSpaceMetrics
        font.family: root.fontFamily
        font.pixelSize: root.bgRubyFontSizePx
        font.weight: Font.Bold
        text: " "
    }
    property color defaultLyricColor: "#ffffff"
    readonly property color lyricColor: fullscreenMode ? "#ffffff" : defaultLyricColor
    readonly property bool isDarkSurface: fullscreenMode ? true : ((defaultLyricColor.r + defaultLyricColor.g + defaultLyricColor.b) > 1.5)
    readonly property bool _reqShowTranslation: lyricsBridge ? !!lyricsBridge.show_translation : false
    readonly property bool _reqShowTranslit: lyricsBridge ? !!lyricsBridge.show_transliteration : false
    // Plain values (NOT live bindings to _reqShow*) so _applyDisplayModeFlip always
    // captures the pre-mutation layout before toggling visibility.
    property bool showTranslation: false
    property bool showTranslit: false
    property int _primaryActiveIndex: -1
    property bool _displayFlipActive: false
    property var _pendingDisplayFlip: null
    readonly property bool isPlainTextMode: !!(lyricsBridge && lyricsBridge.has_lyrics && !lyricsBridge.is_synced)
    readonly property real userOffsetMs: bridge.user_offset_ms
    readonly property bool isNotFocused: root.userScrolling
    property bool _pauseSettleActive: false
    property real _animClockMs: 0
    property real _animClockAnchorWallMs: 0
    property bool _animClockRunning: false
    property string _toastText: ""
    property bool _toastVisible: false

    function _effectiveAnimWallMs(nowWallMs) {
        if (root._animClockAnchorWallMs <= 0) {
            root._animClockMs = nowWallMs;
            root._animClockAnchorWallMs = nowWallMs;
            root._animClockRunning = root.isPlaying || root._pauseSettleActive;
            return root._animClockMs;
        }
        if (root._animClockRunning) {
            root._animClockMs += Math.max(0, nowWallMs - root._animClockAnchorWallMs);
        }
        root._animClockAnchorWallMs = nowWallMs;
        return root._animClockMs;
    }

    function _setAnimClockRunning(nowWallMs, running) {
        root._effectiveAnimWallMs(nowWallMs);
        root._animClockRunning = running;
    }

    function showToast(msg) {
        root._toastText = msg;
        root._toastVisible = true;
        toastHideTimer.restart();
    }

    function adjustUserOffsetMs(valueMs, isAbsolute) {
        const nextVal = isAbsolute ? valueMs : (bridge.user_offset_ms + valueMs);
        bridge.apply_user_offset_ms(nextVal);
        const applied = bridge.user_offset_ms;
        const sign = applied > 0 ? "+" : "";
        const offsetText = sign + Math.round(applied);
        showToast(applied === 0
            ? root.timingResetToastText
            : root.timingOffsetToastTemplate.replace("@@offset@@", offsetText));
        root._forceNextScroll = true;
        if (root.active && root.visible && root.assembledData.lines && root.assembledData.lines.length > 0) {
            const now = Date.now();
            if (!root.isPlaying) {
                root._pauseSettleActive = true;
                pauseSettleTimer.restart();
                root._setAnimClockRunning(now, true);
            }
            bridge.tick_playback(
                root._effectivePositionMs(now),
                root._effectiveAnimWallMs(now),
                flick.contentY,
                true,
                root.relaxScroll,
                root.lightweight
            );
            root._forceNextScroll = false;
        }
    }

    function isRtlString(s) {
        if (!s) return false;
        return /[\u0600-\u06FF\u0750-\u077F\u0590-\u05FF\u08A0-\u08FF\uFB50-\uFDCF\uFDF0-\uFDFF\uFE70-\uFEFF]/.test(s);
    }

    signal seekRequested(real timeMs)
    signal seekToMs(int targetMs)
    onSeekRequested: (t) => seekToMs(Math.round(t))

    property real _anchorPosMs: 0
    property real _anchorWallMs: 0
    property bool _forceNextScroll: false
    property bool _settingContentY: false
    property bool _isResizing: false
    property bool _trackTransitionPending: false

    function _effectivePositionMs(nowMs) {
        if (!root.isPlaying) return root._anchorPosMs;
        const dt = Math.max(0, Math.min(2000, nowMs - root._anchorWallMs));
        return root._anchorPosMs + dt * root.playbackRate;
    }

    function forceScrollToActive() {
        root.userScrolling = false;
        userScrollIdleTimer.stop();
        root._forceNextScroll = true;
        if (root.active) {
            const now = Date.now();
            if (!root.isPlaying) {
                root._pauseSettleActive = true;
                pauseSettleTimer.restart();
                root._setAnimClockRunning(now, true);
            }
            bridge.tick_playback(
                root._effectivePositionMs(now),
                root._effectiveAnimWallMs(now),
                flick.contentY,
                true,
                root.relaxScroll,
                root.lightweight
            );
            root._forceNextScroll = false;
        }
    }

    readonly property string plainTextFull: {
        if (!isPlainTextMode) return "";
        const raw = lyricsBridge ? (lyricsBridge.lines_json || "[]") : "[]";
        try {
            const arr = JSON.parse(raw);
            if (!Array.isArray(arr) || arr.length === 0) return "";
            let fullText = "";
            for (let i = 0; i < arr.length; i++) {
                const t = (arr[i].content || "");
                if (!t.trim()) {
                    fullText += "\n";
                } else {
                    fullText += t + "\n";
                }
            }
            return fullText;
        } catch (e) {
            return "";
        }
    }

    readonly property var songwritersList: {
        const raw = lyricsBridge ? (lyricsBridge.songwriters_json || "[]") : "[]";
        try {
            const arr = JSON.parse(raw);
            return Array.isArray(arr) ? arr : [];
        } catch (e) {
            return [];
        }
    }

    readonly property string lyricsSource: lyricsBridge ? (lyricsBridge.lyrics_source || "") : ""
    readonly property string lyricsSourceUrl: lyricsBridge ? (lyricsBridge.lyrics_source_url || "") : ""
    readonly property string lyricsCurator: lyricsBridge ? (lyricsBridge.lyrics_curator || "") : ""
    readonly property string lyricsCuratorUrl: lyricsBridge ? (lyricsBridge.lyrics_curator_url || "") : ""
    readonly property bool hasMetadataFooter: songwritersList.length > 0 || lyricsSource.length > 0

    function escapeHtml(s) {
        return String(s || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
    }

    function buildSourceCreditHtml() {
        if (!lyricsSource) return "";
        const srcEsc = escapeHtml(lyricsSource);
        const srcPart = lyricsSourceUrl
            ? ("<a href=\"" + escapeHtml(lyricsSourceUrl) + "\" style=\"color:inherit;text-decoration:none;\">" + srcEsc + "</a>")
            : srcEsc;
        let out = escapeHtml(providedByLabel) + " " + srcPart;
        if (lyricsCurator) {
            const curEsc = escapeHtml(lyricsCurator);
            const curPart = lyricsCuratorUrl
                ? ("<a href=\"" + escapeHtml(lyricsCuratorUrl) + "\" style=\"color:inherit;text-decoration:none;\">" + curEsc + "</a>")
                : curEsc;
            out += " (" + escapeHtml(syncedByLabel) + curPart + ")";
        }
        return out;
    }

    readonly property string _bridgePayloadJson: {
        const raw = lyricsBridge ? (lyricsBridge.lines_json || "[]") : "[]";
        const agentsRaw = lyricsBridge ? (lyricsBridge.agents_json || "{}") : "{}";
        const wordSynced = lyricsBridge ? !!lyricsBridge.is_word_synced : true;
        try {
            const arr = JSON.parse(raw);
            if (!Array.isArray(arr) || arr.length === 0) return "";
            let agentsObj = {};
            try { agentsObj = JSON.parse(agentsRaw) || {}; } catch (e) {}
            const outLines = [];
            for (let i = 0; i < arr.length; i++) {
                const l = arr[i];
                const beginMs = l.begin_ms || 0;
                const endMs = l.end_ms || beginMs;
                const syl = [];
                const words = Array.isArray(l.words) ? l.words : [];
                for (let j = 0; j < words.length; j++) {
                    const w = words[j];
                    const wb = w.begin_ms || beginMs;
                    const we = w.end_ms || wb;
                    syl.push({
                        text: (w.content || "") + (w.has_trailing_whitespace ? " " : ""),
                        time: wb,
                        duration: Math.max(0, we - wb),
                        isBackground: false
                    });
                }
                if (l.bg && Array.isArray(l.bg.words) && l.bg.words.length > 0) {
                    for (let j = 0; j < l.bg.words.length; j++) {
                        const bw = l.bg.words[j];
                        const bwb = bw.begin_ms || beginMs;
                        const bwe = bw.end_ms || bwb;
                        syl.push({
                            text: (bw.content || "") + (bw.has_trailing_whitespace ? " " : ""),
                            time: bwb,
                            duration: Math.max(0, bwe - bwb),
                            isBackground: true
                        });
                    }
                } else if (l.bg && l.bg.content && l.bg.content.length > 0) {
                    const bgb = l.bg.begin_ms || beginMs;
                    const bge = l.bg.end_ms || endMs;
                    syl.push({
                        text: l.bg.content,
                        time: bgb,
                        duration: Math.max(0, bge - bgb),
                        isBackground: true
                    });
                }
                const trSyl = [];
                if (Array.isArray(l.transliteration) && l.transliteration.length > 0) {
                    for (let j = 0; j < l.transliteration.length; j++) {
                        const tw = l.transliteration[j];
                        const twb = tw.begin_ms || beginMs;
                        const twe = tw.end_ms || twb;
                        trSyl.push({
                            text: (tw.content || "") + (tw.has_trailing_whitespace ? " " : ""),
                            time: twb,
                            duration: Math.max(0, twe - twb),
                            isBackground: false
                        });
                    }
                }
                if (l.bg && Array.isArray(l.bg.transliteration) && l.bg.transliteration.length > 0) {
                    for (let j = 0; j < l.bg.transliteration.length; j++) {
                        const btw = l.bg.transliteration[j];
                        const btwb = btw.begin_ms || (l.bg.begin_ms || beginMs);
                        const btwe = btw.end_ms || btwb;
                        trSyl.push({
                            text: (btw.content || "") + (btw.has_trailing_whitespace ? " " : ""),
                            time: btwb,
                            duration: Math.max(0, btwe - btwb),
                            isBackground: true
                        });
                    }
                }
                outLines.push({
                    time: beginMs / 1000.0,
                    duration: Math.max(0, (endMs - beginMs) / 1000.0),
                    text: l.content || "",
                    syllabus: syl,
                    translitSyllabus: trSyl,
                    singer: (l.agent && l.agent.length > 0) ? l.agent : null,
                    translatedText: l.translation ? l.translation : null,
                    romanizedText: l.transliteration_text ? l.transliteration_text : null,
                    bgTranslatedText: (l.bg && l.bg.translation) ? l.bg.translation : null,
                    bgRomanizedText: (l.bg && l.bg.transliteration_text) ? l.bg.transliteration_text : null
                });
            }
            return JSON.stringify({
                lines: outLines,
                agents: agentsObj,
                wordByWord: wordSynced,
                largerTextMode: root.replaceWithRomanization ? "romanization" : "lyrics"
            });
        } catch (e) {
            return "";
        }
    }

    property bool userScrolling: false
    onUserScrollingChanged: bridge.set_user_scrolled(userScrolling)
    property var assembledData: ({ lines: [], isDualSide: false, isMixedDirection: false, isWordByWord: true })
    property var _lineStates: ([])

    YouLyRendererBridge {
        id: bridge

        onAssembled_jsonChanged: {
            let nextData = { lines: [], isDualSide: false, isMixedDirection: false, isWordByWord: true };
            try {
                nextData = JSON.parse(bridge.assembled_json);
            } catch (e) {}
            const prevLines = (root.assembledData && root.assembledData.lines) ? root.assembledData.lines : [];
            const nextLines = (nextData && nextData.lines) ? nextData.lines : [];
            const sameSongEnrichment = !root.isPlainTextMode
                && root.height > 1 && root.width > 1
                && lineRepeater.count > 0
                && prevLines.length > 0
                && prevLines.length === nextLines.length
                && prevLines[0].startTimeMs === nextLines[0].startTimeMs
                && prevLines[0].text === nextLines[0].text
                && prevLines[prevLines.length - 1].startTimeMs === nextLines[nextLines.length - 1].startTimeMs
                && prevLines[prevLines.length - 1].text === nextLines[nextLines.length - 1].text;

            if (sameSongEnrichment) {
                const flipSnap = root._captureDisplayModeFlipSnapshot(false, false);
                root._displayFlipActive = true;
                root.assembledData = nextData;
                root._commitDisplayModeFlip(flipSnap);
                return;
            }
            nativeScrollAnim.stop();
            userScrollIdleTimer.stop();
            root._trackTransitionPending = true;
            root._settingContentY = true;
            root.userScrolling = false;
            root._forceNextScroll = true;
            flick.contentY = 0;
            root._lineStates = [];
            root.assembledData = nextData;
            root._settingContentY = false;
            remeasureTimer.restart();
        }

        onFrame_jsonChanged: {
            const raw = bridge.frame_json;
            if (!raw || raw.length <= 2) return;
            try {
                const snap = JSON.parse(raw);
                if (snap.primaryActiveIndex !== undefined) {
                    root._primaryActiveIndex = snap.primaryActiveIndex;
                }
                const lines = snap.lines;
                if (Array.isArray(lines)) {
                    if (!snap.isDelta) {
                        root._lineStates = new Array(lines.length);
                    }
                    for (let i = 0; i < lines.length; ++i) {
                        const ln = lines[i];
                        const idx = ln.index;
                        if (idx >= 0 && idx < lineRepeater.count) {
                            const item = lineRepeater.itemAt(idx);
                            if (item) item.applyEvalState(ln);
                        }
                        if (snap.isDelta && root._lineStates[idx]) {
                            const prev = root._lineStates[idx];
                            if (ln.wordsUnchanged) {
                                ln.words = prev.words;
                            } else if (ln.wordsDelta && prev.words && ln.words) {
                                const mergedWords = prev.words.slice();
                                for (let j = 0; j < ln.words.length; ++j) {
                                    const nw = ln.words[j];
                                    let replaced = false;
                                    for (let k = 0; k < mergedWords.length; ++k) {
                                        if (mergedWords[k].track === nw.track && mergedWords[k].wordIndex === nw.wordIndex) {
                                            mergedWords[k] = nw;
                                            replaced = true;
                                            break;
                                        }
                                    }
                                    if (!replaced) mergedWords.push(nw);
                                }
                                ln.words = mergedWords;
                            }
                            ln.wordsDelta = false;
                            ln.wordsUnchanged = false;
                        }
                        root._lineStates[idx] = ln;
                        if (idx >= 0 && idx < gapOverlayRepeater.count) {
                            const gapItem = gapOverlayRepeater.itemAt(idx);
                            if (gapItem && gapItem.isGapLine) gapItem.evalState = ln;
                        }
                    }
                }
                if (!root._isResizing && snap.scrollCompensationTop !== undefined && snap.scrollCompensationTop !== null && Math.abs(flick.contentY - snap.scrollCompensationTop) >= 0.5) {
                    nativeScrollAnim.stop();
                    const maxY = Math.max(0, flick.contentHeight - flick.height);
                    root._settingContentY = true;
                    flick.contentY = Math.max(0, Math.min(maxY, snap.scrollCompensationTop));
                    root._settingContentY = false;
                } else if (!root.userScrolling && !root._isResizing && snap.targetScrollTop !== undefined && Math.abs(flick.contentY - snap.targetScrollTop) >= 0.5) {
                    if (snap.scrollMode === "native-smooth") {
                        if (!nativeScrollAnim.running || Math.abs(nativeScrollAnim.to - snap.targetScrollTop) >= 0.5) {
                            nativeScrollAnim.stop();
                            nativeScrollAnim.from = flick.contentY;
                            nativeScrollAnim.to = snap.targetScrollTop;
                            nativeScrollAnim.start();
                        }
                    } else {
                        nativeScrollAnim.stop();
                        root._settingContentY = true;
                        flick.contentY = snap.targetScrollTop;
                        root._settingContentY = false;
                    }
                }
            } catch (e) {}
        }

        onLayout_generationChanged: {
            remeasureTimer.restart();
        }
    }

    Component.onCompleted: {
        root.showTranslation = root._reqShowTranslation;
        root.showTranslit = root._reqShowTranslit;
        root._anchorPosMs = root.currentTimeMs;
        root._anchorWallMs = Date.now();
        if (lyricsPayloadJson.length > 0) {
            bridge.load_lyrics_json(lyricsPayloadJson);
        }
    }

    onLyricsPayloadJsonChanged: {
        const now = Date.now();
        root._anchorPosMs = root.currentTimeMs;
        root._anchorWallMs = now;
        if (lyricsPayloadJson.length > 0) {
            bridge.load_lyrics_json(lyricsPayloadJson);
        } else {
            nativeScrollAnim.stop();
            userScrollIdleTimer.stop();
            root._trackTransitionPending = true;
            root._settingContentY = true;
            root.userScrolling = false;
            flick.contentY = 0;
            root.assembledData = { lines: [], isDualSide: false, isMixedDirection: false, isWordByWord: true };
            root._lineStates = [];
            root._settingContentY = false;
        }
    }

    onVisibleChanged: {
        if (visible) remeasureTimer.restart();
    }

    onCurrentTimeMsChanged: {
        const now = Date.now();
        const predicted = root._effectivePositionMs(now);
        const drift = Math.abs(root.currentTimeMs - predicted);
        // Only hard-reanchor when paused or drift > 120ms
        // so quantized backend ticks never jitter the 60/120 FPS syllable wipe edge!)
        if (!root.isPlaying || root._anchorWallMs === 0 || drift > 120) {
            root._anchorPosMs = root.currentTimeMs;
            root._anchorWallMs = now;
        } else if (drift > 15) {
            root._anchorPosMs = predicted + (root.currentTimeMs - predicted) * 0.15;
            root._anchorWallMs = now;
        }
        if (drift > 1000) {
            root._forceNextScroll = true;
        }
        if (!root.isPlaying && root.active && root.visible && root.assembledData.lines && root.assembledData.lines.length > 0) {
            if (root._forceNextScroll) {
                root._pauseSettleActive = true;
                pauseSettleTimer.restart();
                root._setAnimClockRunning(now, true);
            }
            bridge.tick_playback(
                root._anchorPosMs,
                root._effectiveAnimWallMs(now),
                flick.contentY,
                root._forceNextScroll,
                root.relaxScroll,
                root.lightweight
            );
            root._forceNextScroll = false;
        }
    }

    onActiveChanged: {
        if (active) {
            const now = Date.now();
            root._anchorPosMs = root.currentTimeMs;
            root._anchorWallMs = now;
            root._forceNextScroll = true;
        }
    }

    onIsPlayingChanged: {
        const now = Date.now();
        if (!isPlaying) {
            const dt = root._anchorWallMs > 0 ? Math.max(0, Math.min(2000, now - root._anchorWallMs)) : 0;
            root._anchorPosMs = root._anchorPosMs + dt * root.playbackRate;
            root._anchorWallMs = now;
            // Parity with lyricsRenderer.js:3386-3447 (_syncActiveAnimationsPlaybackState):
            // freeze active spring/BG/gap/fill animations when playback pauses.
            root._pauseSettleActive = false;
            pauseSettleTimer.stop();
            root._setAnimClockRunning(now, false);
        } else {
            root._anchorPosMs = root.currentTimeMs;
            root._anchorWallMs = now;
            root._pauseSettleActive = false;
            pauseSettleTimer.stop();
            root._setAnimClockRunning(now, true);
        }
    }
    on_ReqShowTranslationChanged: root._applyDisplayModeFlip(root._reqShowTranslation, root._reqShowTranslit)
    on_ReqShowTranslitChanged: root._applyDisplayModeFlip(root._reqShowTranslation, root._reqShowTranslit)
    onReplaceWithRomanizationChanged: root._applyDisplayModeFlip(root._reqShowTranslation, root._reqShowTranslit)
    onRtlSubrowsEnabledChanged: root._applyDisplayModeFlip(root._reqShowTranslation, root._reqShowTranslit)

    function _captureDisplayModeFlipSnapshot(needWrapFlip, includeTransInWrap) {
        const lineCount = lineRepeater.count;
        const viewTop = flick.contentY;
        const viewBot = viewTop + flick.height;
        let visMin = lineCount;
        let visMax = -1;
        for (let i = 0; i < lineCount; ++i) {
            const it = lineRepeater.itemAt(i);
            if (!it || it.height < 0.5) continue;
            const top = linesColumn.y + it.y;
            const bot = top + it.height;
            if (bot >= viewTop && top <= viewBot) {
                if (i < visMin) visMin = i;
                if (i > visMax) visMax = i;
            }
        }
        if (visMax < visMin) {
            visMin = Math.max(0, Math.min(lineCount - 1, root._primaryActiveIndex >= 0 ? root._primaryActiveIndex : 0));
            visMax = visMin;
        }
        const lo = Math.max(0, visMin - 2);
        const hi = Math.min(lineCount - 1, visMax + 4);
        // Only anchor to the active line when NOT user-scrolling AND the active line is
        // actually in/near the viewport; otherwise anchor to the first visible line (visMin).
        const primaryVisible = root._primaryActiveIndex >= lo && root._primaryActiveIndex <= hi;
        const anchorIdx = (!root.userScrolling && primaryVisible && root._primaryActiveIndex >= 0 && root._primaryActiveIndex < lineCount)
            ? root._primaryActiveIndex
            : visMin;
        const anchorItem = lineRepeater.itemAt(anchorIdx);
        const scrollTopBefore = flick.contentY;
        const anchorTopBefore = anchorItem ? (linesColumn.y + anchorItem.y) : 0;

        const snapLines = [];
        for (let i = lo; i <= hi; ++i) {
            const it = lineRepeater.itemAt(i);
            if (!it) continue;
            const hovered = it.isHovered();
            const hoverHBefore = hovered ? it.hoverPlateHeight() : 0;
            const wrapPos = needWrapFlip ? it.snapshotWrapPositions(includeTransInWrap) : null;
            snapLines.push({
                idx: i,
                topBefore: linesColumn.y + it.y,
                hovered: hovered,
                hoverHBefore: hoverHBefore,
                wrapPos: wrapPos
            });
        }
        return {
            anchorIdx: anchorIdx,
            scrollTopBefore: scrollTopBefore,
            anchorTopBefore: anchorTopBefore,
            snapLines: snapLines
        };
    }

    function _commitDisplayModeFlip(st) {
        if (!st) {
            root._displayFlipActive = false;
            return;
        }
        // Synchronously flush bottom-up positioner layouts (sylWrap -> wordGroupRow ->
        // Flow -> contentCol -> linesColumn) so post-mutation coordinates are final
        // in the same frame before paint (matching JS synchronous reflow + WAAPI FLIP).
        for (let i = 0; i < lineRepeater.count; ++i) {
            const it = lineRepeater.itemAt(i);
            if (it) it.forceLayoutSync();
        }
        linesColumn.forceLayout();

        const anchorItem = (st.anchorIdx >= 0 && st.anchorIdx < lineRepeater.count) ? lineRepeater.itemAt(st.anchorIdx) : null;
        let scrollTopAfter = st.scrollTopBefore;
        if (anchorItem) {
            const anchorTopAfter = linesColumn.y + anchorItem.y;
            const anchorDelta = anchorTopAfter - st.anchorTopBefore;
            if (Math.abs(anchorDelta) >= 0.5) {
                nativeScrollAnim.stop();
                flick.cancelFlick();
                const freshContentH = linesColumn.y + linesColumn.height + Math.round(root.isPlainTextMode ? root.fontSizePx * 2 : root.height);
                const maxScroll = Math.max(0, Math.max(flick.contentHeight, freshContentH) - flick.height);
                scrollTopAfter = Math.max(0, Math.min(maxScroll, st.scrollTopBefore + anchorDelta));
                root._settingContentY = true;
                flick.contentY = scrollTopAfter;
                root._settingContentY = false;
                bridge.sync_scroll_top_after_reflow(scrollTopAfter);
            }
        }
        if (root.userScrolling) {
            userScrollIdleTimer.restart();
        }
        const durMs = 400;
        for (let k = 0; k < st.snapLines.length; ++k) {
            const rec = st.snapLines[k];
            const it = (rec.idx >= 0 && rec.idx < lineRepeater.count) ? lineRepeater.itemAt(rec.idx) : null;
            if (!it) continue;
            const topAfter = linesColumn.y + it.y;
            const dy = (rec.topBefore - st.scrollTopBefore) - (topAfter - scrollTopAfter);
            if (Math.abs(dy) >= 0.5) {
                it.startFlipY(dy, durMs);
            }
            if (rec.hovered && rec.hoverHBefore > 0.5) {
                const hoverHAfter = it.hoverPlateHeight();
                if (hoverHAfter > 0.5 && Math.abs(hoverHAfter - rec.hoverHBefore) >= 0.5) {
                    it.startHoverFlip(rec.hoverHBefore, hoverHAfter, durMs);
                }
            }
            if (rec.wrapPos && rec.wrapPos.length > 0) {
                it.applyWrapFlips(rec.wrapPos, durMs);
            }
        }
        root._displayFlipActive = false;
        remeasureTimer.stop();
        if (!root.isPlaying) {
            root._pauseSettleActive = true;
            pauseSettleTimer.restart();
            root._setAnimClockRunning(Date.now(), true);
        }
        root.collectAndPushGeometry();
        root._tickLyricsFrame();
    }

    function _applyDisplayModeFlip(nextTrans, nextTranslit) {
        const prevTrans = root.showTranslation;
        const prevTranslit = root.showTranslit;
        const lineCount = lineRepeater.count;
        if (root.isPlainTextMode || lineCount <= 0 || root.height <= 1 || root.width <= 1) {
            root.showTranslation = nextTrans;
            root.showTranslit = nextTranslit;
            remeasureTimer.restart();
            return;
        }
        const needWrapFlip = (prevTranslit !== nextTranslit) || nextTranslit;
        const includeTransInWrap = prevTrans && nextTrans;
        const st = root._captureDisplayModeFlipSnapshot(needWrapFlip, includeTransInWrap);
        root._displayFlipActive = true;
        root.showTranslation = nextTrans;
        root.showTranslit = nextTranslit;
        root._commitDisplayModeFlip(st);
    }

    Timer {
        id: pauseSettleTimer
        interval: 1500
        repeat: false
        onTriggered: {
            root._pauseSettleActive = false;
            if (!root.isPlaying) {
                root._setAnimClockRunning(Date.now(), false);
            }
        }
    }

    Timer {
        id: toastHideTimer
        interval: 3000
        repeat: false
        onTriggered: root._toastVisible = false
    }

    readonly property bool isOffscreenWindow: root.offscreenFrameHost !== null
    readonly property bool windowActive: isOffscreenWindow || (Window.window !== null && Window.window.visible && Window.window.visibility !== Window.Minimized)
    readonly property bool _shouldTickLyrics: root.active && root.visible && root.windowActive && !root.isPlainTextMode && (root.isPlaying || root._pauseSettleActive) && (root.assembledData.lines && root.assembledData.lines.length > 0)

    function _tickLyricsFrame() {
        const now = Date.now();
        const posMs = root._effectivePositionMs(now);
        const animWallMs = root._effectiveAnimWallMs(now);
        const force = root._forceNextScroll;
        root._forceNextScroll = false;
        bridge.tick_playback(
            posMs,
            animWallMs,
            flick.contentY,
            force,
            root.relaxScroll,
            root.lightweight
        );
    }

    FrameAnimation {
        id: frameDriver
        running: !root.isOffscreenWindow && root._shouldTickLyrics
        onTriggered: root._tickLyricsFrame()
    }

    Connections {
        target: root.offscreenFrameHost
        enabled: root.isOffscreenWindow && root._shouldTickLyrics
        function onBeforeOffscreenFrame() {
            root._tickLyricsFrame();
        }
    }

    function _scheduleResizeRemeasure() {
        root._isResizing = true;
        bridge.invalidate_layout();
        remeasureTimer.restart();
    }
    onWidthChanged: _scheduleResizeRemeasure()
    onHeightChanged: _scheduleResizeRemeasure()
    onFontSizePxChanged: _scheduleResizeRemeasure()
    onFontFamilyChanged: _scheduleResizeRemeasure()

    Timer {
        id: remeasureTimer
        interval: 100
        repeat: false
        onTriggered: root.collectAndPushGeometry()
    }

    Timer {
        id: userScrollIdleTimer
        interval: 5000
        repeat: false
        onTriggered: root.forceScrollToActive()
    }

    function collectAndPushGeometry() {
        if (root.width <= 1 || root.height <= 1) return;
        var wordsPayload = [];
        var linesPayload = [];
        const baseY = linesColumn.y;
        var runningY = 0;
        for (var i = 0; i < lineRepeater.count; ++i) {
            var lineItem = lineRepeater.itemAt(i);
            if (!lineItem) continue;
            lineItem.alignRowsIfNeeded();
            var itemY = (i > 0 && lineItem.y === 0 && runningY > 0) ? runningY : lineItem.y;
            linesPayload.push({
                offsetTop: baseY + itemY,
                offsetHeight: lineItem.height,
                bgHeight: lineItem.measuredBgHeight || 0
            });
            runningY = Math.max(runningY, itemY + lineItem.height);
            var wordList = lineItem.collectWordBoxes();
            for (var w = 0; w < wordList.length; ++w) {
                wordsPayload.push(wordList[w]);
            }
        }
        bridge.set_measured_geometry(
            JSON.stringify(wordsPayload),
            JSON.stringify(linesPayload),
            flick.contentHeight,
            flick.height,
            flick.contentY,
            root.scrollPaddingTopPx,
            root.fontSizePx
        );
        const wasResizing = root._isResizing;
        const wasTrackTransition = root._trackTransitionPending;
        root._isResizing = false;
        root._trackTransitionPending = false;
        const now = Date.now();
        bridge.tick_playback(
            root._effectivePositionMs(now),
            root._effectiveAnimWallMs(now),
            flick.contentY,
            wasResizing || wasTrackTransition,
            root.relaxScroll,
            root.lightweight
        );
        if ((wasResizing || wasTrackTransition) && !root.userScrolling) {
            nativeScrollAnim.stop();
            root._settingContentY = true;
            flick.contentY = Math.max(0, Math.min(Math.max(0, flick.contentHeight - flick.height), bridge.target_scroll_top));
            root._settingContentY = false;
        }
    }

    function lineEvalAt(idx) {
        if (!root._lineStates || idx < 0 || idx >= root._lineStates.length) {
            return null;
        }
        return root._lineStates[idx] || null;
    }

    NumberAnimation {
        id: nativeScrollAnim
        target: flick
        property: "contentY"
        duration: 420
        easing.type: Easing.OutCubic
        onStarted: root._settingContentY = true
        onStopped: root._settingContentY = false
    }

    Flickable {
        id: flick
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: linesColumn.y + linesColumn.height + Math.round(root.isPlainTextMode ? root.fontSizePx * 2 : root.height)
        boundsBehavior: Flickable.DragOverBounds



        onContentYChanged: {
            // Trackpad/mouse-wheel scrolling on macOS changes contentY without always
            // setting moving/dragging, so treat any non-programmatic contentY change
            // outside layout reflow/resize as user scroll.
            if (!root._settingContentY && !root._displayFlipActive && !root._isResizing && !root._trackTransitionPending) {
                root.userScrolling = true;
                userScrollIdleTimer.restart();
            }
        }
        onMovementStarted: {
            if (!root._settingContentY) {
                root._trackTransitionPending = false;
                root.userScrolling = true;
                userScrollIdleTimer.stop();
            }
        }
        onMovementEnded: {
            if (!root._settingContentY) {
                userScrollIdleTimer.restart();
            }
        }

        Column {
            id: linesColumn
            width: flick.width
            y: root.isPlainTextMode ? Math.round(root.fontSizePx) : Math.round(root.fontSizePx + root.scrollPaddingTopPx)
            spacing: 0

            Column {
                id: plainMetadataCol
                visible: root.isPlainTextMode && root.hasMetadataFooter
                x: root.lineBaseSidePad
                width: Math.max(1, parent.width - root.lineBaseSidePad * 2)
                bottomPadding: Math.round(root.fontSizePx * 0.5)
                spacing: 0

                Text {
                    id: plainMetadataText
                    visible: root.songwritersList.length > 0
                    width: parent.width
                    textFormat: Text.StyledText
                    text: "<b>" + root.escapeHtml(root.writtenByLabel) + "</b> " + root.escapeHtml(root.songwritersList.join(", "))
                    color: root.lyricColor
                    opacity: 0.75
                    font.family: root.fontFamily
                    font.pixelSize: Math.round(root.fontSizePx * 0.6)
                    font.weight: Font.Normal
                    wrapMode: Text.WordWrap
                }

                Text {
                    id: plainSourceText
                    visible: root.lyricsSource.length > 0
                    width: parent.width
                    textFormat: Text.StyledText
                    text: root.buildSourceCreditHtml()
                    color: root.lyricColor
                    linkColor: root.lyricColor
                    opacity: 0.65
                    font.family: root.fontFamily
                    font.pixelSize: Math.round(root.fontSizePx * 0.5)
                    font.weight: Font.Normal
                    wrapMode: Text.WordWrap
                    onLinkActivated: (link) => Qt.openUrlExternally(link)
                }
            }

            Text {
                id: plainTextBlock
                visible: root.isPlainTextMode && text.length > 0
                x: root.lineBaseSidePad
                width: Math.max(1, parent.width - root.lineBaseSidePad * 2)
                text: root.plainTextFull
                color: root.lyricColor
                opacity: 0.75
                font.family: root.fontFamily
                font.pixelSize: Math.round(root.fontSizePx * 0.6)
                font.weight: Font.Normal
                wrapMode: Text.WordWrap
            }

            Repeater {
                id: lineRepeater
                model: root.isPlainTextMode ? [] : (root.assembledData.lines || [])

                Item {
                    id: lineRoot
                    required property var modelData
                    required property int index

                    property bool isActive: false
                    property bool isCatchingUp: false
                    property bool isNoFade: false
                    property bool _isPastEval: false
                    property string posClass: ""
                    property real scrollTranslateY: 0
                    property real _flipTranslateY: 0
                    property real bgSiblingTranslateY: 0
                    property bool isGapOpen: false
                    property real _gapOpacity: 0
                    property real _bgProgress: 0
                    property real _bgOpacity: 0
                    property bool _hasBgEval: false
                    property var wordEvalMap: null

                    NumberAnimation {
                        id: lineFlipAnim
                        target: lineRoot
                        property: "_flipTranslateY"
                        to: 0
                        duration: 400
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: [0.41, 0.0, 0.12, 0.99, 1.0, 1.0]
                    }

                    function startFlipY(dy, durMs) {
                        const total = dy + lineRoot._flipTranslateY;
                        lineFlipAnim.stop();
                        lineRoot._flipTranslateY = total;
                        lineFlipAnim.from = total;
                        lineFlipAnim.to = 0;
                        lineFlipAnim.duration = durMs > 0 ? durMs : 400;
                        lineFlipAnim.start();
                    }

                    function cancelFlipY() {
                        lineFlipAnim.stop();
                        lineRoot._flipTranslateY = 0;
                    }

                    function isHovered() {
                        return lineMouse.containsMouse;
                    }

                    function hoverPlateHeight() {
                        return hoverPill.height;
                    }

                    function startHoverFlip(hBefore, hAfter, durMs) {
                        hoverPill.startHoverFlip(hBefore, hAfter, durMs);
                    }

                    function forceLayoutSync() {
                        if (isGapLine || isMetadataLine) return;
                        for (let wi = 0; wi < mainWordRepeater.count; ++wi) {
                            const wg = mainWordRepeater.itemAt(wi);
                            if (!wg) continue;
                            const wraps = wg.collectSylWraps();
                            for (let si = 0; si < wraps.length; ++si) {
                                wraps[si].forceLayout();
                            }
                            wg.forceLayout();
                        }
                        mainWordFlow.forceLayout();
                        if (translitFlow.visible) {
                            translitFlow.forceLayout();
                        }
                        if (bgWordGroups.length > 0) {
                            for (let wi = 0; wi < bgWordRepeater.count; ++wi) {
                                const bg = bgWordRepeater.itemAt(wi);
                                if (!bg) continue;
                                const wraps = bg.collectSylWraps();
                                for (let si = 0; si < wraps.length; ++si) {
                                    wraps[si].forceLayout();
                                }
                                bg.forceLayout();
                            }
                            bgWordFlow.forceLayout();
                            if (bgTranslitFlow.visible) {
                                bgTranslitFlow.forceLayout();
                            }
                            bgContentCol.forceLayout();
                        }
                        alignRowsIfNeeded();
                        contentCol.forceLayout();
                    }

                    function snapshotWrapPositions(includeTranslation) {
                        const out = [];
                        for (let wi = 0; wi < mainWordRepeater.count; ++wi) {
                            const wg = mainWordRepeater.itemAt(wi);
                            if (!wg) continue;
                            const wraps = wg.collectSylWraps();
                            for (let si = 0; si < wraps.length; ++si) {
                                const sw = wraps[si];
                                const pt = sw.mapToItem(contentCol, 0, 0);
                                out.push({ item: sw, ref: contentCol, x: pt.x, y: pt.y });
                                sw.cancelFlip();
                            }
                        }
                        if (lineRoot.hasBgWords && bgContainer.visible) {
                            for (let wi = 0; wi < bgWordRepeater.count; ++wi) {
                                const bg = bgWordRepeater.itemAt(wi);
                                if (!bg) continue;
                                const wraps = bg.collectSylWraps();
                                for (let si = 0; si < wraps.length; ++si) {
                                    const sw = wraps[si];
                                    const pt = sw.mapToItem(bgContentCol, 0, 0);
                                    out.push({ item: sw, ref: bgContentCol, x: pt.x, y: pt.y });
                                    sw.cancelFlip();
                                }
                            }
                        }
                        if (includeTranslation && translatedText.visible) {
                            const pt = translatedText.mapToItem(contentCol, 0, 0);
                            out.push({ item: translatedText, ref: contentCol, x: pt.x, y: pt.y });
                            translatedText.cancelFlip();
                        }
                        return out;
                    }

                    function applyWrapFlips(beforeList, durMs) {
                        for (let i = 0; i < beforeList.length; ++i) {
                            const rec = beforeList[i];
                            const it = rec.item;
                            if (!it || !it.visible) continue;
                            const pt = it.mapToItem(rec.ref || contentCol, 0, 0);
                            const dx = rec.x - pt.x;
                            const dy = rec.y - pt.y;
                            if (Math.abs(dx) >= 0.5 || Math.abs(dy) >= 0.5) {
                                it.startFlip(dx, dy, durMs);
                            }
                        }
                    }

                    function applyEvalState(ln) {
                        if (!ln) return;
                        const nextActive = !!ln.isActive;
                        if (isActive !== nextActive) isActive = nextActive;
                        const nextCatch = !!ln.isCatchingUp;
                        if (isCatchingUp !== nextCatch) isCatchingUp = nextCatch;
                        const nextNoFade = !!ln.isNoFade;
                        if (isNoFade !== nextNoFade) isNoFade = nextNoFade;
                        const nextPast = !!ln.isPast;
                        if (_isPastEval !== nextPast) _isPastEval = nextPast;
                        const nextPos = ln.positionClass || "";
                        if (posClass !== nextPos) posClass = nextPos;
                        const nextTy = ln.scrollTranslateY || 0;
                        if (scrollTranslateY !== nextTy) scrollTranslateY = nextTy;
                        const nextBgTy = (modelData.bgOnTop && ln.bgSiblingTranslateY) ? ln.bgSiblingTranslateY : 0;
                        if (bgSiblingTranslateY !== nextBgTy) bgSiblingTranslateY = nextBgTy;
                        const nextGapOpen = !!ln.isGapOpen;
                        if (isGapOpen !== nextGapOpen) isGapOpen = nextGapOpen;
                        const nextGapOp = ln.gapOpacity || 0;
                        if (_gapOpacity !== nextGapOp) _gapOpacity = nextGapOp;
                        const nextBgProg = ln.bgProgress || 0;
                        if (_bgProgress !== nextBgProg) _bgProgress = nextBgProg;
                        const nextBgOp = ln.bgOpacity || 0;
                        if (_bgOpacity !== nextBgOp) _bgOpacity = nextBgOp;
                        if (!_hasBgEval) _hasBgEval = true;

                        if (ln.wordsUnchanged) return;
                        const ws = ln.words;
                        if (ln.wordsDelta && wordEvalMap !== null) {
                            if (!ws || ws.length === 0) return;
                            const m = Object.assign({}, wordEvalMap);
                            for (let j = 0; j < ws.length; ++j) {
                                const w = ws[j];
                                m[(w.track << 16) | w.wordIndex] = w;
                            }
                            wordEvalMap = m;
                            return;
                        }
                        if (!ws || ws.length === 0) {
                            if (wordEvalMap !== null) wordEvalMap = null;
                            return;
                        }
                        const m = {};
                        for (let j = 0; j < ws.length; ++j) {
                            const w = ws[j];
                            m[(w.track << 16) | w.wordIndex] = w;
                        }
                        wordEvalMap = m;
                    }

                    Component.onCompleted: {
                        const initial = root.lineEvalAt(index);
                        if (initial) applyEvalState(initial);
                    }
                    readonly property bool inViewport: {
                        const itemTop = linesColumn.y + y + scrollTranslateY
                        const top = flick.contentY - 260
                        const bot = flick.contentY + flick.height + 260
                        return (itemTop + height) >= top && itemTop <= bot
                    }
                    readonly property bool isRightAligned: modelData.singerSide === "singer-right"
                    readonly property bool isRtlLine: !!modelData.isRtl
                    readonly property bool isGapLine: !!modelData.isGap
                    readonly property bool isMetadataLine: !!modelData.isMetadata
                    property real _lastGapY: 0
                    onYChanged: if (isGapLine && isGapOpen) _lastGapY = y
                    onIsGapOpenChanged: if (isGapLine && isGapOpen) _lastGapY = y
                    readonly property real measuredBgHeight: bgWordGroups.length > 0 ? (bgContentCol.implicitHeight + Math.round(root.fontSizePx * 0.36)) : 0
                    readonly property bool originIsRight: {
                        const mixedDual = !!root.assembledData.isMixedDirection && !!root.assembledData.isDualSide;
                        return (isRightAligned && !isRtlLine)
                            || (isRtlLine && !isRightAligned && !mixedDual)
                            || (mixedDual && isRtlLine && isRightAligned);
                    }

                    readonly property var mainWordGroups: {
                        const out = [];
                        const wgs = modelData.wordGroups;
                        const syls = modelData.syllables || [];
                        if (wgs && wgs.length > 0) {
                            for (let i = 0; i < wgs.length; ++i) {
                                if (!wgs[i].isBackground) {
                                    const wraps = [];
                                    let prevOrig = -1;
                                    let curWrap = null;
                                    for (let k = 0; k < wgs[i].syllableIndices.length; ++k) {
                                        const si = wgs[i].syllableIndices[k];
                                        if (si < 0 || si >= syls.length) continue;
                                        const s = syls[si];
                                        const isSplit = !!s.isSplitPiece;
                                        const oIdx = (s.origSylIdx !== undefined && s.origSylIdx !== null) ? s.origSylIdx : -1;
                                        if (curWrap && isSplit && oIdx >= 0 && oIdx === prevOrig) {
                                            curWrap.pieces.push({ syl: s, origIdx: si });
                                            if (!curWrap.rubyText && s.romanizedText) curWrap.rubyText = s.romanizedText;
                                        } else {
                                            curWrap = {
                                                pieces: [{ syl: s, origIdx: si }],
                                                rubyText: s.romanizedText || "",
                                                isSplit: isSplit
                                            };
                                            wraps.push(curWrap);
                                            prevOrig = isSplit ? oIdx : -1;
                                        }
                                    }
                                    if (wraps.length > 0) {
                                        if (wgs[i].allowBreak && !wgs[i].isGrowable && wraps.length > 1) {
                                            for (let m = 0; m < wraps.length; ++m) {
                                                out.push({
                                                    wg: {
                                                        isGrowable: false,
                                                        isBackground: false,
                                                        allowBreak: true,
                                                        hasTrailingSpace: (m === wraps.length - 1) ? !!wgs[i].hasTrailingSpace : false,
                                                        isRtlWord: !!wgs[i].isRtlWord
                                                    },
                                                    wraps: [wraps[m]]
                                                });
                                            }
                                        } else {
                                            out.push({ wg: wgs[i], wraps: wraps });
                                        }
                                    }
                                }
                            }
                        }
                        if (out.length === 0 && !isGapLine && !isMetadataLine && modelData.text) {
                            out.push({
                                wg: { isGrowable: false, isBackground: false, allowBreak: true },
                                wraps: [{
                                    pieces: [{
                                        syl: {
                                            text: modelData.text,
                                            startTimeMs: modelData.startTimeMs,
                                            durationMs: modelData.endTimeMs - modelData.startTimeMs,
                                            isBackground: false,
                                            isGrowable: false,
                                            graphemes: [],
                                            romanizedText: null
                                        },
                                        origIdx: 0
                                    }],
                                    rubyText: "",
                                    isSplit: false
                                }]
                            });
                        }
                        return out;
                    }

                    readonly property var bgWordGroups: {
                        const out = [];
                        const wgs = modelData.wordGroups;
                        const syls = modelData.syllables || [];
                        if (wgs && wgs.length > 0) {
                            for (let i = 0; i < wgs.length; ++i) {
                                if (wgs[i].isBackground) {
                                    const wraps = [];
                                    let prevOrig = -1;
                                    let curWrap = null;
                                    for (let k = 0; k < wgs[i].syllableIndices.length; ++k) {
                                        const si = wgs[i].syllableIndices[k];
                                        if (si < 0 || si >= syls.length) continue;
                                        const s = syls[si];
                                        const isSplit = !!s.isSplitPiece;
                                        const oIdx = (s.origSylIdx !== undefined && s.origSylIdx !== null) ? s.origSylIdx : -1;
                                        if (curWrap && isSplit && oIdx >= 0 && oIdx === prevOrig) {
                                            curWrap.pieces.push({ syl: s, origIdx: si });
                                            if (!curWrap.rubyText && s.romanizedText) curWrap.rubyText = s.romanizedText;
                                        } else {
                                            curWrap = {
                                                pieces: [{ syl: s, origIdx: si }],
                                                rubyText: s.romanizedText || "",
                                                isSplit: isSplit
                                            };
                                            wraps.push(curWrap);
                                            prevOrig = isSplit ? oIdx : -1;
                                        }
                                    }
                                    if (wraps.length > 0) {
                                        if (wgs[i].allowBreak && wraps.length > 1) {
                                            for (let m = 0; m < wraps.length; ++m) {
                                                out.push({
                                                    rawWgIdx: i,
                                                    wg: {
                                                        isGrowable: false,
                                                        isBackground: true,
                                                        allowBreak: true,
                                                        hasTrailingSpace: (m === wraps.length - 1) ? !!wgs[i].hasTrailingSpace : false,
                                                        isRtlWord: !!wgs[i].isRtlWord
                                                    },
                                                    wraps: [wraps[m]]
                                                });
                                            }
                                        } else {
                                            out.push({ rawWgIdx: i, wg: wgs[i], wraps: wraps });
                                        }
                                    }
                                }
                            }
                        }
                        return out;
                    }

                    readonly property bool hasInlinePerSylTranslit: {
                        if (!root.showTranslit) return false;
                        const syls = modelData.syllables;
                        if (!syls || syls.length === 0) return false;
                        for (let i = 0; i < syls.length; ++i) {
                            if (!syls[i].isBackground && syls[i].romanizedText && syls[i].romanizedText.length > 0) {
                                return true;
                            }
                        }
                        return false;
                    }
                    readonly property bool hasInlineBgTranslit: {
                        if (!root.showTranslit) return false;
                        const syls = modelData.syllables;
                        if (!syls || syls.length === 0) return false;
                        for (let i = 0; i < syls.length; ++i) {
                            if (syls[i].isBackground && syls[i].romanizedText && syls[i].romanizedText.length > 0) {
                                return true;
                            }
                        }
                        return false;
                    }
                    readonly property var standaloneTranslitSyls: {
                        if (hasInlinePerSylTranslit) return [];
                        const ts = modelData.translitSyllables;
                        if (!ts || ts.length === 0) return [];
                        const out = [];
                        for (let i = 0; i < ts.length; ++i) {
                            if (!ts[i].isBackground) {
                                out.push({ syl: ts[i], origIdx: i });
                            }
                        }
                        return out;
                    }
                    readonly property var standaloneTranslitGroups: {
                        const out = [];
                        let cur = [];
                        for (let i = 0; i < standaloneTranslitSyls.length; ++i) {
                            const item = standaloneTranslitSyls[i];
                            cur.push(item);
                            const txt = item.syl.text || "";
                            const endsSpace = /\s$/.test(txt);
                            if (endsSpace || i === standaloneTranslitSyls.length - 1) {
                                const wgIdx = (cur[0].syl.linkedWordGroupIdx !== undefined && cur[0].syl.linkedWordGroupIdx !== null)
                                    ? cur[0].syl.linkedWordGroupIdx : -1;
                                out.push({ items: cur, hasTrailingSpace: endsSpace, linkedWgIdx: wgIdx });
                                cur = [];
                            }
                        }
                        return out;
                    }
                    readonly property string standaloneTranslitJoined: {
                        if (standaloneTranslitSyls.length === 0) return "";
                        let s = "";
                        for (let i = 0; i < standaloneTranslitSyls.length; ++i) {
                            s += (standaloneTranslitSyls[i].syl.text || "");
                        }
                        return s;
                    }
                    readonly property bool standaloneTranslitIsRtl: root.isRtlString(standaloneTranslitJoined)
                    readonly property var bgStandaloneTranslitSyls: {
                        if (hasInlineBgTranslit) return [];
                        const ts = modelData.translitSyllables;
                        if (!ts || ts.length === 0) return [];
                        const out = [];
                        for (let i = 0; i < ts.length; ++i) {
                            if (ts[i].isBackground) {
                                out.push({ syl: ts[i], origIdx: i });
                            }
                        }
                        return out;
                    }
                    readonly property var bgStandaloneTranslitGroups: {
                        const out = [];
                        let cur = [];
                        for (let i = 0; i < bgStandaloneTranslitSyls.length; ++i) {
                            const item = bgStandaloneTranslitSyls[i];
                            cur.push(item);
                            const txt = item.syl.text || "";
                            const endsSpace = /\s$/.test(txt);
                            if (endsSpace || i === bgStandaloneTranslitSyls.length - 1) {
                                const wgIdx = (cur[0].syl.linkedWordGroupIdx !== undefined && cur[0].syl.linkedWordGroupIdx !== null)
                                    ? cur[0].syl.linkedWordGroupIdx : -1;
                                out.push({ items: cur, hasTrailingSpace: endsSpace, linkedWgIdx: wgIdx });
                                cur = [];
                            }
                        }
                        return out;
                    }
                    readonly property string bgStandaloneTranslitJoined: {
                        if (bgStandaloneTranslitSyls.length === 0) return "";
                        let s = "";
                        for (let i = 0; i < bgStandaloneTranslitSyls.length; ++i) {
                            s += (bgStandaloneTranslitSyls[i].syl.text || "");
                        }
                        return s;
                    }
                    readonly property bool bgStandaloneTranslitIsRtl: root.isRtlString(bgStandaloneTranslitJoined)
                    readonly property bool useRtlSubrows: root.rtlSubrowsEnabled && root.showTranslit && !root.replaceWithRomanization
                        && (lineRoot.isRtlLine || lineRoot.standaloneTranslitIsRtl)
                        && lineRoot.standaloneTranslitGroups.length > 0 && lineRoot.mainWordGroups.length > 0 && !vocalStack.usePlainLineText
                    property var rtlSubrowModels: []
                    property real rtlTotalSubrowsHeight: 0
                    property int _rtlMeasurePass: 0
                    property string _rtlLastPartitionKey: ""
                    readonly property bool bgUseRtlSubrows: root.rtlSubrowsEnabled && root.showTranslit && !root.replaceWithRomanization
                        && (lineRoot.isRtlLine || lineRoot.bgStandaloneTranslitIsRtl)
                        && lineRoot.bgStandaloneTranslitGroups.length > 0 && lineRoot.bgWordGroups.length > 0
                    property var bgRtlSubrowModels: []
                    property real bgRtlTotalSubrowsHeight: 0
                    property int _bgRtlMeasurePass: 0
                    property string _bgRtlLastPartitionKey: ""
                    onWidthChanged: { _rtlMeasurePass = 0; _bgRtlMeasurePass = 0; }
                    onModelDataChanged: { _rtlMeasurePass = 0; _bgRtlMeasurePass = 0; }
                    Connections {
                        target: root
                        function onFontSizePxChanged() { lineRoot._rtlMeasurePass = 0; lineRoot._bgRtlMeasurePass = 0; }
                        function onShowTranslitChanged() { lineRoot._rtlMeasurePass = 0; lineRoot._bgRtlMeasurePass = 0; }
                        function onRtlSubrowsEnabledChanged() { lineRoot._rtlMeasurePass = 0; lineRoot._bgRtlMeasurePass = 0; }
                    }

                    readonly property bool isMixedDual: !!root.assembledData.isMixedDirection && !!root.assembledData.isDualSide
                    readonly property real dualPadLeft: {
                        if (!root.assembledData.isDualSide) return 0;
                        if (!isRtlLine && isRightAligned) return Math.round(width * 0.20);
                        if (!root.assembledData.isMixedDirection && isRtlLine && !isRightAligned && modelData.singerSide === "singer-left") return Math.round(width * 0.20);
                        if (isMixedDual && isRtlLine && isRightAligned) return Math.round(width * 0.20);
                        return 0;
                    }
                    readonly property real dualPadRight: {
                        if (!root.assembledData.isDualSide) return 0;
                        if (!isRtlLine && !isRightAligned && modelData.singerSide === "singer-left") return Math.round(width * 0.20);
                        if (!root.assembledData.isMixedDirection && isRtlLine && isRightAligned) return Math.round(width * 0.20);
                        if (isMixedDual && isRtlLine && !isRightAligned && modelData.singerSide === "singer-left") return Math.round(width * 0.20);
                        return 0;
                    }
                    function resolveSubtextAlign(subText, isRom) {
                        const subRtl = root.isRtlString(subText);
                        if (isMixedDual) {
                            if (isRom && isRtlLine) {
                                return isRightAligned ? (subRtl ? Text.AlignLeft : Text.AlignRight) : (subRtl ? Text.AlignRight : Text.AlignLeft);
                            }
                            return isRightAligned ? Text.AlignRight : Text.AlignLeft;
                        }
                        if (isRom && root.assembledData.isDualSide && isRtlLine) {
                            return isRightAligned ? (subRtl ? Text.AlignRight : Text.AlignLeft) : (subRtl ? Text.AlignLeft : Text.AlignRight);
                        }
                        if (subRtl) return Text.AlignRight;
                        if (isRtlLine) return isRightAligned ? Text.AlignLeft : Text.AlignRight;
                        return isRightAligned ? Text.AlignRight : Text.AlignLeft;
                    }

                    function findWordEval(trackId, origIdx) {
                        return wordEvalMap ? (wordEvalMap[(trackId << 16) | origIdx] || null) : null;
                    }

                    function _alignFlowRows(flowItem, repeaterItem, targetRight, flowIsRtl) {
                        if (isGapLine || isMetadataLine || !flowItem || !repeaterItem) return;
                        const count = repeaterItem.count;
                        let rowStart = 0;
                        while (rowStart < count) {
                            const first = repeaterItem.itemAt(rowStart);
                            if (!first) { rowStart++; continue; }
                            const rowY = first.y;
                            let rowEnd = rowStart;
                            let minLeft = first.x;
                            let maxRight = first.x + first.width;
                            while (rowEnd + 1 < count) {
                                const nxt = repeaterItem.itemAt(rowEnd + 1);
                                if (!nxt || Math.abs(nxt.y - rowY) > 6) break;
                                rowEnd++;
                                minLeft = Math.min(minLeft, nxt.x);
                                maxRight = Math.max(maxRight, nxt.x + nxt.width);
                            }
                            const lastIt = repeaterItem.itemAt(rowEnd);
                            const trimRight = lastIt ? ((lastIt.trailingSpaceWidth || 0) + (lastIt.rtlBreakPad || 0)) : 0;
                            let shift = 0;
                            if (!flowIsRtl && targetRight) {
                                const visualRight = Math.max(0, maxRight - trimRight);
                                shift = Math.max(0, flowItem.width - visualRight);
                            } else if (flowIsRtl && !targetRight) {
                                shift = -minLeft;
                            }
                            for (let k = rowStart; k <= rowEnd; ++k) {
                                const it = repeaterItem.itemAt(k);
                                if (it) it.rowShiftX = shift;
                            }
                            rowStart = rowEnd + 1;
                        }
                    }

                    function _collectRtlSubrowBoxes(trackId) {
                        var boxes = [];
                        if (!lineRoot.useRtlSubrows) return boxes;
                        var nextRowIdx = 0;
                        for (var r = 0; r < rtlSubrowRepeater.count; ++r) {
                            var srItem = rtlSubrowRepeater.itemAt(r);
                            if (!srItem || !srItem.subrowFlow || !srItem.subrowRepeater) continue;
                            var subBoxes = _collectWordGroupBoxes(srItem.subrowFlow, srItem.subrowRepeater, trackId);
                            var maxLocalRow = 0;
                            for (var s = 0; s < subBoxes.length; ++s) {
                                if (subBoxes[s].rowIndex > maxLocalRow) maxLocalRow = subBoxes[s].rowIndex;
                                subBoxes[s].rowIndex = nextRowIdx + subBoxes[s].rowIndex;
                                boxes.push(subBoxes[s]);
                            }
                            nextRowIdx += maxLocalRow + 1;
                        }
                        return boxes;
                    }

                    function _measureRtlSubrowsDeferred() {
                        if (!lineRoot.useRtlSubrows) return;
                        if (rtlSubrowRepeater.count !== lineRoot.rtlSubrowModels.length) return;
                        const trRight = (resolveSubtextAlign(standaloneTranslitJoined, true) === Text.AlignRight);
                        let cumExtraY = 0;
                        for (let r = 0; r < rtlSubrowRepeater.count; ++r) {
                            const srItem = rtlSubrowRepeater.itemAt(r);
                            if (!srItem) continue;
                            if (srItem.subrowFlow && srItem.subrowRepeater) {
                                _alignFlowRows(srItem.subrowFlow, srItem.subrowRepeater, trRight, standaloneTranslitIsRtl);
                            }
                            const rowSpec = lineRoot.rtlSubrowModels[r];
                            const srH = srItem.height;
                            for (let w = rowSpec.startW; w < rowSpec.breakW; ++w) {
                                const wgIt = mainWordRepeater.itemAt(w);
                                if (wgIt) wgIt.rowOffsetY = cumExtraY;
                            }
                            srItem.y = rowSpec.rowY + cumExtraY + rowSpec.rowH;
                            cumExtraY += srH;
                        }
                        const changed = Math.abs(cumExtraY - lineRoot.rtlTotalSubrowsHeight) > 0.5;
                        lineRoot.rtlTotalSubrowsHeight = cumExtraY;
                        let anySubrowWrapped = false;
                        for (let r = 0; r < rtlSubrowRepeater.count; ++r) {
                            const srItem = rtlSubrowRepeater.itemAt(r);
                            if (!srItem || !srItem.subrowRepeater || srItem.subrowRepeater.count <= 1) continue;
                            const srRep = srItem.subrowRepeater;
                            const baseSrY = srRep.itemAt(0) ? srRep.itemAt(0).y : 0;
                            for (let k = 1; k < srRep.count; ++k) {
                                const srW = srRep.itemAt(k);
                                if (srW && Math.abs(srW.y - baseSrY) > 2) {
                                    anySubrowWrapped = true;
                                    break;
                                }
                            }
                            if (anySubrowWrapped) break;
                        }
                        if ((changed || anySubrowWrapped) && lineRoot._rtlMeasurePass < 4) {
                            lineRoot._rtlMeasurePass += 1;
                            remeasureTimer.restart();
                        }
                    }

                    function _layoutRtlSubrows() {
                        if (!lineRoot.useRtlSubrows) {
                            if (lineRoot.rtlSubrowModels.length > 0 || lineRoot.rtlTotalSubrowsHeight > 0) {
                                lineRoot.rtlSubrowModels = [];
                                lineRoot.rtlTotalSubrowsHeight = 0;
                                lineRoot._rtlLastPartitionKey = "";
                                for (let w = 0; w < mainWordRepeater.count; ++w) {
                                    const wgIt = mainWordRepeater.itemAt(w);
                                    if (wgIt) {
                                        wgIt.rowOffsetY = 0;
                                        wgIt.rtlBreakPad = 0;
                                    }
                                }
                            }
                            return;
                        }
                        const wLen = mainWordRepeater.count;
                        if (wLen === 0) return;
                        const rows = [];
                        let rowStart = 0;
                        let partKey = "";
                        while (rowStart < wLen) {
                            const firstWg = mainWordRepeater.itemAt(rowStart);
                            if (!firstWg) break;
                            let curTop = firstWg.y;
                            let prevH = firstWg.height;
                            let prevX = firstWg.x + firstWg.rowShiftX;
                            let prevRtl = (firstWg.modelData && firstWg.modelData.wg) ? !!firstWg.modelData.wg.isRtlWord : lineRoot.isRtlLine;
                            let maxRowH = firstWg.height;
                            let breakW = wLen;
                            for (let w = rowStart + 1; w < wLen; ++w) {
                                const wgIt = mainWordRepeater.itemAt(w);
                                if (!wgIt) continue;
                                const wordBaseX = wgIt.x + wgIt.rowShiftX;
                                const itemRtl = (wgIt.modelData && wgIt.modelData.wg) ? !!wgIt.modelData.wg.isRtlWord : lineRoot.isRtlLine;
                                const itemH = wgIt.height;
                                const minStep = Math.max(6, Math.min(prevH, itemH) * 0.6);
                                const verticalWrap = Math.abs(wgIt.y - curTop) > minStep;
                                const dirWrap = itemRtl !== prevRtl;
                                const horizontalWrap = !dirWrap && (!itemRtl ? (wordBaseX < prevX - 2) : (wordBaseX > prevX + 2));
                                if (verticalWrap || dirWrap || horizontalWrap) {
                                    breakW = w;
                                    break;
                                }
                                maxRowH = Math.max(maxRowH, itemH);
                                prevH = itemH;
                                prevX = wordBaseX;
                                prevRtl = itemRtl;
                            }
                            const rIdx = rows.length;
                            if (rIdx < rtlSubrowRepeater.count) {
                                const existingSr = rtlSubrowRepeater.itemAt(rIdx);
                                if (existingSr && existingSr.subrowRepeater && existingSr.subrowRepeater.count > 1) {
                                    const srRep = existingSr.subrowRepeater;
                                    const baseSrY = srRep.itemAt(0) ? srRep.itemAt(0).y : 0;
                                    for (let k = 1; k < srRep.count; ++k) {
                                        const srW = srRep.itemAt(k);
                                        if (srW && Math.abs(srW.y - baseSrY) > 2) {
                                            const wgLink = (srW.modelData && srW.modelData.linkedWgIdx !== undefined) ? srW.modelData.linkedWgIdx : -1;
                                            if (wgLink > rowStart && wgLink < breakW) {
                                                breakW = wgLink;
                                                // Parity with lyricsRenderer.js:1660-1700: force mainWordFlow to wrap word wgLink
                                                // onto the next visual row by padding word (wgLink - 1) to fill the remainder of this row.
                                                const prevWg = mainWordRepeater.itemAt(wgLink - 1);
                                                if (prevWg) {
                                                    let usedW = 0;
                                                    for (let u = rowStart; u < wgLink; ++u) {
                                                        const uIt = mainWordRepeater.itemAt(u);
                                                        if (uIt) usedW += (uIt.width - (uIt.rtlBreakPad || 0));
                                                    }
                                                    const padNeeded = Math.max(0, mainWordFlow.width - usedW - 1);
                                                    if (Math.abs((prevWg.rtlBreakPad || 0) - padNeeded) > 1) {
                                                        prevWg.rtlBreakPad = padNeeded;
                                                        if (lineRoot._rtlMeasurePass < 3) {
                                                            lineRoot._rtlMeasurePass += 1;
                                                            remeasureTimer.restart();
                                                        }
                                                    }
                                                }
                                            }
                                            break;
                                        }
                                    }
                                }
                            }
                            const trGroups = [];
                            for (let g = 0; g < lineRoot.standaloneTranslitGroups.length; ++g) {
                                const grp = lineRoot.standaloneTranslitGroups[g];
                                if (grp.linkedWgIdx >= rowStart && grp.linkedWgIdx < breakW) {
                                    trGroups.push(grp);
                                }
                            }
                            const cleanedGroups = [];
                            for (let g = 0; g < trGroups.length; ++g) {
                                const src = trGroups[g];
                                cleanedGroups.push({
                                    items: src.items,
                                    hasTrailingSpace: (g < trGroups.length - 1) ? src.hasTrailingSpace : false,
                                    linkedWgIdx: src.linkedWgIdx
                                });
                            }
                            partKey += rowStart + "-" + breakW + "@" + Math.round(curTop) + ";";
                            rows.push({
                                startW: rowStart,
                                breakW: breakW,
                                rowY: curTop,
                                rowH: maxRowH,
                                isLast: breakW >= wLen,
                                groups: cleanedGroups
                            });
                            rowStart = breakW;
                        }
                        if (partKey !== lineRoot._rtlLastPartitionKey) {
                            if (lineRoot._rtlLastPartitionKey === "") {
                                lineRoot._rtlMeasurePass = 0;
                            }
                            lineRoot._rtlLastPartitionKey = partKey;
                            lineRoot.rtlSubrowModels = rows;
                            Qt.callLater(lineRoot._measureRtlSubrowsDeferred);
                        } else {
                            _measureRtlSubrowsDeferred();
                        }
                    }

                    function _collectBgRtlSubrowBoxes(trackId) {
                        var boxes = [];
                        if (!lineRoot.bgUseRtlSubrows) return boxes;
                        var nextRowIdx = 0;
                        for (var r = 0; r < bgRtlSubrowRepeater.count; ++r) {
                            var srItem = bgRtlSubrowRepeater.itemAt(r);
                            if (!srItem || !srItem.subrowFlow || !srItem.subrowRepeater) continue;
                            var subBoxes = _collectWordGroupBoxes(srItem.subrowFlow, srItem.subrowRepeater, trackId);
                            var maxLocalRow = 0;
                            for (var s = 0; s < subBoxes.length; ++s) {
                                if (subBoxes[s].rowIndex > maxLocalRow) maxLocalRow = subBoxes[s].rowIndex;
                                subBoxes[s].rowIndex = nextRowIdx + subBoxes[s].rowIndex;
                                boxes.push(subBoxes[s]);
                            }
                            nextRowIdx += maxLocalRow + 1;
                        }
                        return boxes;
                    }

                    function _measureBgRtlSubrowsDeferred() {
                        if (!lineRoot.bgUseRtlSubrows) return;
                        if (bgRtlSubrowRepeater.count !== lineRoot.bgRtlSubrowModels.length) return;
                        const trRight = (resolveSubtextAlign(bgStandaloneTranslitJoined, true) === Text.AlignRight);
                        let cumExtraY = 0;
                        for (let r = 0; r < bgRtlSubrowRepeater.count; ++r) {
                            const srItem = bgRtlSubrowRepeater.itemAt(r);
                            if (!srItem) continue;
                            if (srItem.subrowFlow && srItem.subrowRepeater) {
                                _alignFlowRows(srItem.subrowFlow, srItem.subrowRepeater, trRight, bgStandaloneTranslitIsRtl);
                            }
                            const rowSpec = lineRoot.bgRtlSubrowModels[r];
                            const srH = srItem.height;
                            for (let w = rowSpec.startW; w < rowSpec.breakW; ++w) {
                                const wgIt = bgWordRepeater.itemAt(w);
                                if (wgIt) wgIt.rowOffsetY = cumExtraY;
                            }
                            srItem.y = rowSpec.rowY + cumExtraY + rowSpec.rowH;
                            cumExtraY += srH;
                        }
                        const changed = Math.abs(cumExtraY - lineRoot.bgRtlTotalSubrowsHeight) > 0.5;
                        lineRoot.bgRtlTotalSubrowsHeight = cumExtraY;
                        let anySubrowWrapped = false;
                        for (let r = 0; r < bgRtlSubrowRepeater.count; ++r) {
                            const srItem = bgRtlSubrowRepeater.itemAt(r);
                            if (!srItem || !srItem.subrowRepeater || srItem.subrowRepeater.count <= 1) continue;
                            const srRep = srItem.subrowRepeater;
                            const baseSrY = srRep.itemAt(0) ? srRep.itemAt(0).y : 0;
                            for (let k = 1; k < srRep.count; ++k) {
                                const srW = srRep.itemAt(k);
                                if (srW && Math.abs(srW.y - baseSrY) > 2) {
                                    anySubrowWrapped = true;
                                    break;
                                }
                            }
                            if (anySubrowWrapped) break;
                        }
                        if ((changed || anySubrowWrapped) && lineRoot._bgRtlMeasurePass < 4) {
                            lineRoot._bgRtlMeasurePass += 1;
                            remeasureTimer.restart();
                        }
                    }

                    function _layoutBgRtlSubrows() {
                        if (!lineRoot.bgUseRtlSubrows) {
                            if (lineRoot.bgRtlSubrowModels.length > 0 || lineRoot.bgRtlTotalSubrowsHeight > 0) {
                                lineRoot.bgRtlSubrowModels = [];
                                lineRoot.bgRtlTotalSubrowsHeight = 0;
                                lineRoot._bgRtlLastPartitionKey = "";
                                for (let w = 0; w < bgWordRepeater.count; ++w) {
                                    const wgIt = bgWordRepeater.itemAt(w);
                                    if (wgIt) {
                                        wgIt.rowOffsetY = 0;
                                        wgIt.rtlBreakPad = 0;
                                    }
                                }
                            }
                            return;
                        }
                        const wLen = bgWordRepeater.count;
                        if (wLen === 0) return;
                        const rows = [];
                        let rowStart = 0;
                        let partKey = "";
                        while (rowStart < wLen) {
                            const firstWg = bgWordRepeater.itemAt(rowStart);
                            if (!firstWg) break;
                            let curTop = firstWg.y;
                            let prevH = firstWg.height;
                            let prevX = firstWg.x + firstWg.rowShiftX;
                            let prevRtl = (firstWg.modelData && firstWg.modelData.wg) ? !!firstWg.modelData.wg.isRtlWord : lineRoot.isRtlLine;
                            let maxRowH = firstWg.height;
                            let breakW = wLen;
                            for (let w = rowStart + 1; w < wLen; ++w) {
                                const wgIt = bgWordRepeater.itemAt(w);
                                if (!wgIt) continue;
                                const wordBaseX = wgIt.x + wgIt.rowShiftX;
                                const itemRtl = (wgIt.modelData && wgIt.modelData.wg) ? !!wgIt.modelData.wg.isRtlWord : lineRoot.isRtlLine;
                                const itemH = wgIt.height;
                                const minStep = Math.max(6, Math.min(prevH, itemH) * 0.6);
                                const verticalWrap = Math.abs(wgIt.y - curTop) > minStep;
                                const dirWrap = itemRtl !== prevRtl;
                                const horizontalWrap = !dirWrap && (!itemRtl ? (wordBaseX < prevX - 2) : (wordBaseX > prevX + 2));
                                if (verticalWrap || dirWrap || horizontalWrap) {
                                    breakW = w;
                                    break;
                                }
                                maxRowH = Math.max(maxRowH, itemH);
                                prevH = itemH;
                                prevX = wordBaseX;
                                prevRtl = itemRtl;
                            }
                            const rIdx = rows.length;
                            if (rIdx < bgRtlSubrowRepeater.count) {
                                const existingSr = bgRtlSubrowRepeater.itemAt(rIdx);
                                if (existingSr && existingSr.subrowRepeater && existingSr.subrowRepeater.count > 1) {
                                    const srRep = existingSr.subrowRepeater;
                                    const baseSrY = srRep.itemAt(0) ? srRep.itemAt(0).y : 0;
                                    for (let k = 1; k < srRep.count; ++k) {
                                        const srW = srRep.itemAt(k);
                                        if (srW && Math.abs(srW.y - baseSrY) > 2) {
                                            const wgLink = (srW.modelData && srW.modelData.localBgIdx !== undefined) ? srW.modelData.localBgIdx : -1;
                                            if (wgLink > rowStart && wgLink < breakW) {
                                                breakW = wgLink;
                                                const prevWg = bgWordRepeater.itemAt(wgLink - 1);
                                                if (prevWg) {
                                                    let usedW = 0;
                                                    for (let u = rowStart; u < wgLink; ++u) {
                                                        const uIt = bgWordRepeater.itemAt(u);
                                                        if (uIt) usedW += (uIt.width - (uIt.rtlBreakPad || 0));
                                                    }
                                                    const padNeeded = Math.max(0, bgWordFlow.width - usedW - 1);
                                                    if (Math.abs((prevWg.rtlBreakPad || 0) - padNeeded) > 1) {
                                                        prevWg.rtlBreakPad = padNeeded;
                                                        if (lineRoot._bgRtlMeasurePass < 3) {
                                                            lineRoot._bgRtlMeasurePass += 1;
                                                            remeasureTimer.restart();
                                                        }
                                                    }
                                                }
                                            }
                                            break;
                                        }
                                    }
                                }
                            }
                            const rawSet = {};
                            for (let u = rowStart; u < breakW; ++u) {
                                const bgEntry = lineRoot.bgWordGroups[u];
                                if (bgEntry && bgEntry.rawWgIdx !== undefined) {
                                    rawSet[bgEntry.rawWgIdx] = u;
                                }
                            }
                            const trGroups = [];
                            for (let g = 0; g < lineRoot.bgStandaloneTranslitGroups.length; ++g) {
                                const grp = lineRoot.bgStandaloneTranslitGroups[g];
                                if (rawSet[grp.linkedWgIdx] !== undefined) {
                                    trGroups.push({ src: grp, localBgIdx: rawSet[grp.linkedWgIdx] });
                                }
                            }
                            const cleanedGroups = [];
                            for (let g = 0; g < trGroups.length; ++g) {
                                const src = trGroups[g].src;
                                cleanedGroups.push({
                                    items: src.items,
                                    hasTrailingSpace: (g < trGroups.length - 1) ? src.hasTrailingSpace : false,
                                    linkedWgIdx: src.linkedWgIdx,
                                    localBgIdx: trGroups[g].localBgIdx
                                });
                            }
                            partKey += rowStart + ":" + breakW + ":" + Math.round(curTop) + ":" + Math.round(maxRowH) + ";";
                            rows.push({
                                startW: rowStart,
                                breakW: breakW,
                                rowY: curTop,
                                rowH: maxRowH,
                                isLast: breakW >= wLen,
                                groups: cleanedGroups
                            });
                            rowStart = breakW;
                        }
                        if (partKey !== lineRoot._bgRtlLastPartitionKey) {
                            if (lineRoot._bgRtlLastPartitionKey === "") {
                                lineRoot._bgRtlMeasurePass = 0;
                            }
                            lineRoot._bgRtlLastPartitionKey = partKey;
                            lineRoot.bgRtlSubrowModels = rows;
                            Qt.callLater(lineRoot._measureBgRtlSubrowsDeferred);
                        } else {
                            _measureBgRtlSubrowsDeferred();
                        }
                    }

                    function alignRowsIfNeeded() {
                        const mainTargetRight = isMixedDual ? isRightAligned : (isRtlLine ? !isRightAligned : isRightAligned);
                        _alignFlowRows(mainWordFlow, mainWordRepeater, mainTargetRight, isRtlLine);
                        if (bgWordGroups.length > 0) {
                            _alignFlowRows(bgWordFlow, bgWordRepeater, mainTargetRight, isRtlLine);
                            if (lineRoot.bgUseRtlSubrows) {
                                _layoutBgRtlSubrows();
                            } else {
                                if (lineRoot.bgRtlSubrowModels.length > 0 || lineRoot.bgRtlTotalSubrowsHeight > 0) {
                                    _layoutBgRtlSubrows();
                                }
                                if (bgStandaloneTranslitGroups.length > 0) {
                                    const bgTrRight = (resolveSubtextAlign(bgStandaloneTranslitJoined, true) === Text.AlignRight);
                                    _alignFlowRows(bgTranslitFlow, bgTranslitRepeater, bgTrRight, bgStandaloneTranslitIsRtl);
                                }
                            }
                        }
                        if (lineRoot.useRtlSubrows) {
                            _layoutRtlSubrows();
                        } else {
                            if (lineRoot.rtlSubrowModels.length > 0 || lineRoot.rtlTotalSubrowsHeight > 0) {
                                _layoutRtlSubrows();
                            }
                            if (standaloneTranslitSyls.length > 0) {
                                const trRight = (resolveSubtextAlign(standaloneTranslitJoined, true) === Text.AlignRight);
                                _alignFlowRows(translitFlow, translitRepeater, trRight, standaloneTranslitIsRtl);
                            }
                        }
                    }

                    function _collectWordGroupBoxes(flowItem, wordRep, trackId) {
                        var boxes = [];
                        if (isGapLine || !flowItem || !wordRep) return boxes;
                        var curTop = 0;
                        var prevH = 0;
                        var prevX = 0;
                        var prevRtl = false;
                        var hasPrev = false;
                        var rowIdx = -1;
                        for (var w = 0; w < wordRep.count; ++w) {
                            var wgItem = wordRep.itemAt(w);
                            if (!wgItem) continue;
                            var wordBaseX = wgItem.x + wgItem.rowShiftX;
                            var itemRtl = (wgItem.modelData && wgItem.modelData.wg)
                                ? !!wgItem.modelData.wg.isRtlWord
                                : (trackId === 2
                                    ? lineRoot.standaloneTranslitIsRtl
                                    : (trackId === 5 ? lineRoot.bgStandaloneTranslitIsRtl : lineRoot.isRtlLine));
                            var itemH = wgItem.height;
                            if (!hasPrev) {
                                rowIdx = 0;
                                curTop = wgItem.y;
                                hasPrev = true;
                            } else {
                                var minStep = Math.max(6, Math.min(prevH, itemH) * 0.6);
                                var verticalWrap = Math.abs(wgItem.y - curTop) > minStep;
                                var dirWrap = itemRtl !== prevRtl;
                                var horizontalWrap = !dirWrap && (!itemRtl
                                    ? (wordBaseX < prevX - 2)
                                    : (wordBaseX > prevX + 2));
                                if (verticalWrap || dirWrap || horizontalWrap) {
                                    rowIdx += 1;
                                    curTop = wgItem.y;
                                }
                            }
                            prevH = itemH;
                            prevX = wordBaseX;
                            prevRtl = itemRtl;
                            var sylBoxes = wgItem.collectSyllableBoxes(lineRoot.index, trackId, rowIdx, wordBaseX, flowItem.width);
                            for (var s = 0; s < sylBoxes.length; ++s) {
                                sylBoxes[s].rtl = itemRtl;
                                boxes.push(sylBoxes[s]);
                            }
                        }
                        return boxes;
                    }

                    function _collectFlatBoxes(flowItem, rep, trackId) {
                        var boxes = [];
                        if (isGapLine || !flowItem || !rep) return boxes;
                        var lastY = -9999;
                        var rowIdx = -1;
                        for (var k = 0; k < rep.count; ++k) {
                            var it = rep.itemAt(k);
                            if (!it) continue;
                            if (Math.abs(it.y - lastY) > 6) {
                                rowIdx += 1;
                                lastY = it.y;
                            }
                            boxes.push({
                                lineIndex: lineRoot.index,
                                wordIndex: it.origIdx,
                                rowIndex: rowIdx,
                                rowX: it.x + it.rowShiftX,
                                width: it.width,
                                padding: 0.0,
                                gapAfter: 0.0,
                                rowContainerWidth: flowItem.width,
                                track: trackId
                            });
                        }
                        return boxes;
                    }

                    function collectWordBoxes() {
                        var boxes = _collectWordGroupBoxes(mainWordFlow, mainWordRepeater, 0);
                        if (bgWordGroups.length > 0) {
                            var bgBoxes = _collectWordGroupBoxes(bgWordFlow, bgWordRepeater, 1);
                            for (var i = 0; i < bgBoxes.length; ++i) boxes.push(bgBoxes[i]);
                            if (lineRoot.bgUseRtlSubrows) {
                                var bgSubBoxes = _collectBgRtlSubrowBoxes(5);
                                for (var b = 0; b < bgSubBoxes.length; ++b) boxes.push(bgSubBoxes[b]);
                            } else if (bgStandaloneTranslitGroups.length > 0) {
                                var bgTrBoxes = _collectWordGroupBoxes(bgTranslitFlow, bgTranslitRepeater, 5);
                                for (var b = 0; b < bgTrBoxes.length; ++b) boxes.push(bgTrBoxes[b]);
                            }
                        }
                        if (lineRoot.useRtlSubrows) {
                            var subBoxes = _collectRtlSubrowBoxes(2);
                            for (var k = 0; k < subBoxes.length; ++k) boxes.push(subBoxes[k]);
                        } else if (standaloneTranslitGroups.length > 0) {
                            var trBoxes = _collectWordGroupBoxes(translitFlow, translitRepeater, 2);
                            for (var j = 0; j < trBoxes.length; ++j) boxes.push(trBoxes[j]);
                        }
                        return boxes;
                    }

                    readonly property int lineMarginBottom: (!isGapLine && !isMetadataLine && !root.isPlainTextMode) ? Math.round(root.fontSizePx * 0.4) : 0
                    width: linesColumn.width
                    height: isMetadataLine
                        ? (root.hasMetadataFooter ? (metadataCol.implicitHeight + Math.round(root.fontSizePx * 1.1)) : 0)
                        : (isGapLine
                            ? (isGapOpen ? Math.round(root.fontSizePx * 1.8) : 0)
                            : (contentCol.implicitHeight + (root.isPlainTextMode ? 0 : 20) + lineMarginBottom))
                    // Keep gap lines `visible: true` even at height 0 so Qt Column always assigns their true vertical `y` (never `y == 0`)!
                    visible: isMetadataLine
                        ? root.hasMetadataFooter
                        : true

                    readonly property bool isPastLine: !isGapLine && !isMetadataLine && !isActive && !root.isPlainTextMode
                        && (_isPastEval || posClass === "past-line" || posClass === "post-active-line" || posClass.indexOf("prev-") === 0)
                    readonly property bool shouldHidePast: false
                    readonly property real _directLineOpacity: isMetadataLine
                        ? 1.0
                        : (isGapLine ? _gapOpacity : 1.0)
                    opacity: (isGapLine || isMetadataLine || root.isPlainTextMode)
                        ? _directLineOpacity
                        : (shouldHidePast ? 0.0 : (isActive ? 1.0 : 0.8))
                    state: (isGapLine || isMetadataLine || root.isPlainTextMode)
                        ? "direct"
                        : (shouldHidePast ? "pastHidden" : (isActive ? "active" : "inactive"))
                    states: [
                        State { name: "direct"; PropertyChanges { target: lineRoot; opacity: lineRoot._directLineOpacity } },
                        State { name: "active"; PropertyChanges { target: lineRoot; opacity: 1.0 } },
                        State { name: "inactive"; PropertyChanges { target: lineRoot; opacity: 0.8 } },
                        State { name: "pastHidden"; PropertyChanges { target: lineRoot; opacity: 0.0 } }
                    ]
                    transitions: [
                        Transition {
                            to: "pastHidden"
                            SequentialAnimation {
                                PauseAnimation { duration: 300 }
                                NumberAnimation {
                                    property: "opacity"
                                    duration: 300
                                    easing.type: Easing.BezierSpline
                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                }
                            }
                        },
                        Transition {
                            to: "active"
                            NumberAnimation {
                                property: "opacity"
                                duration: 300
                                easing.type: Easing.BezierSpline
                                easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                            }
                        },
                        Transition {
                            to: "inactive"
                            NumberAnimation {
                                property: "opacity"
                                duration: 300
                                easing.type: Easing.BezierSpline
                                easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                            }
                        }
                    ]

                    transform: Translate {
                        y: (lineRoot.inViewport || Math.abs(lineRoot._flipTranslateY) > 0.01)
                            ? (lineRoot.scrollTranslateY + lineRoot._flipTranslateY)
                            : 0
                    }

                    readonly property real targetBlurSigma: {
                        if (!root.blurInactiveEnabled || lineRoot.isGapLine || root.isNotFocused || root.isPlainTextMode) return 0.0;
                        if (lineRoot.isMetadataLine) {
                            return (posClass === "lyrics-activest") ? 0.0 : (root.blurAmountEm * root.fontSizePx);
                        }
                        if (lineRoot.isActive) return 0.0;
                        if (posClass === "post-active-line" || posClass === "next-active-line" || posClass === "lyrics-activest") {
                            return root.blurAmountNearEm * root.fontSizePx;
                        }
                        return root.blurAmountEm * root.fontSizePx;
                    }
                    property real animBlurSigma: targetBlurSigma
                    Behavior on animBlurSigma {
                        NumberAnimation {
                            duration: 300
                            easing.type: Easing.BezierSpline
                            easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                        }
                    }

                    Rectangle {
                        id: hoverPill
                        property real flipScaleY: 1.0
                        property real _lastHoverHeight: 0
                        visible: !lineRoot.isGapLine && !lineRoot.isMetadataLine && !root.isPlainTextMode && lineRoot.inViewport && (opacity > 0.002 || lineMouse.containsMouse)
                        anchors.fill: parent
                        anchors.topMargin: 0
                        anchors.bottomMargin: lineRoot.lineMarginBottom
                        radius: Math.round(root.fontSizePx * 0.6)
                        color: root.isDarkSurface ? "#21ffffff" : "#14000000"
                        opacity: lineMouse.containsMouse ? 1.0 : 0.0
                        Behavior on opacity {
                            NumberAnimation {
                                duration: 220
                                easing.type: Easing.BezierSpline
                                easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                            }
                        }
                        transform: Scale {
                            origin.x: hoverPill.width * 0.5
                            origin.y: 0
                            yScale: hoverPill.flipScaleY
                        }
                        NumberAnimation {
                            id: hoverFlipAnim
                            target: hoverPill
                            property: "flipScaleY"
                            to: 1.0
                            duration: 400
                            easing.type: Easing.BezierSpline
                            easing.bezierCurve: [0.41, 0.0, 0.12, 0.99, 1.0, 1.0]
                        }
                        function startHoverFlip(hBefore, hAfter, durMs) {
                            if (hBefore <= 0.5 || hAfter <= 0.5) return;
                            const startScale = hBefore / hAfter;
                            if (Math.abs(startScale - 1.0) < 0.005) return;
                            hoverFlipAnim.stop();
                            hoverPill.flipScaleY = startScale;
                            hoverFlipAnim.from = startScale;
                            hoverFlipAnim.to = 1.0;
                            hoverFlipAnim.duration = durMs > 0 ? durMs : 400;
                            hoverFlipAnim.start();
                        }
                        onHeightChanged: {
                            if (lineMouse.containsMouse && !root._displayFlipActive && _lastHoverHeight > 0.5 && height > 0.5 && Math.abs(height - _lastHoverHeight) >= 0.5) {
                                startHoverFlip(_lastHoverHeight, height, 400);
                            }
                            _lastHoverHeight = height;
                        }
                    }

                    MouseArea {
                        id: lineMouse
                        anchors.fill: hoverPill
                        enabled: !lineRoot.isMetadataLine && !root.isPlainTextMode && lineRoot.inViewport
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor

                        onClicked: {
                            const targetMs = Math.max(0, modelData.startTimeMs + root.userOffsetMs - 50);
                            const now = Date.now();
                            root.userScrolling = false;
                            userScrollIdleTimer.stop();
                            root._anchorPosMs = targetMs;
                            root._anchorWallMs = now;
                            root._forceNextScroll = true;
                            if (!root.isPlaying) {
                                root._pauseSettleActive = true;
                                pauseSettleTimer.restart();
                                root._setAnimClockRunning(now, true);
                            }
                            bridge.notify_lyric_click(targetMs, root._effectiveAnimWallMs(now));
                            root.seekRequested(targetMs);
                        }
                    }

                    Item {
                        id: metadataBlurWrap
                        readonly property int blurPad: Math.max(8, Math.min(root.lineBaseSidePad, Math.ceil(root.blurAmountEm * root.fontSizePx * 3.0)))
                        readonly property bool blurActive: root.active && root.visible && lineRoot.inViewport && lineRoot.isMetadataLine && lineRoot.animBlurSigma > 0.05
                        visible: lineRoot.isMetadataLine && root.hasMetadataFooter
                        opacity: lineRoot.inViewport ? 1.0 : 0.0
                        x: root.lineBaseSidePad - blurPad
                        y: Math.round(root.fontSizePx * 0.6) - blurPad
                        width: Math.max(1, lineRoot.width - root.lineBaseSidePad * 2) + blurPad * 2
                        height: metadataCol.implicitHeight + blurPad * 2

                        ShaderEffectSource {
                            id: metadataBlurSource
                            width: 1
                            height: 1
                            visible: metadataBlurWrap.blurActive
                            opacity: 0.001
                            smooth: true
                            mipmap: false
                            sourceItem: metadataBlurHost
                            live: metadataBlurWrap.blurActive
                            hideSource: metadataBlurWrap.blurActive
                            textureSize: Qt.size(Math.max(1, Math.ceil(metadataBlurWrap.width * root.dpr)), Math.max(1, Math.ceil(metadataBlurWrap.height * root.dpr)))
                        }

                        TextBlurRhi {
                            anchors.fill: parent
                            visible: metadataBlurWrap.blurActive
                            textureSource: metadataBlurSource
                            sigma: lineRoot.animBlurSigma
                        }

                        Item {
                            id: metadataBlurHost
                            anchors.fill: parent

                        Column {
                            id: metadataCol
                            x: metadataBlurWrap.blurPad
                            y: metadataBlurWrap.blurPad
                            width: Math.max(1, metadataBlurWrap.width - metadataBlurWrap.blurPad * 2)
                            spacing: 0

                            Text {
                                id: metadataText
                                visible: root.songwritersList.length > 0
                                width: parent.width
                                textFormat: Text.StyledText
                                text: "<b>" + root.escapeHtml(root.writtenByLabel) + "</b> " + root.escapeHtml(root.songwritersList.join(", "))
                                color: root.lyricColor
                                opacity: root.isPlainTextMode ? 0.75 : 0.45
                                font.family: root.fontFamily
                                font.pixelSize: Math.round(root.fontSizePx * 0.6)
                                font.weight: Font.Normal
                                wrapMode: Text.WordWrap
                            }

                            Text {
                                id: metadataSourceText
                                visible: root.lyricsSource.length > 0
                                width: parent.width
                                textFormat: Text.StyledText
                                text: root.buildSourceCreditHtml()
                                color: root.lyricColor
                                linkColor: root.lyricColor
                                opacity: root.isPlainTextMode ? 0.65 : 0.25
                                font.family: root.fontFamily
                                font.pixelSize: Math.round(root.fontSizePx * 0.5)
                                font.weight: Font.Normal
                                wrapMode: Text.WordWrap
                                onLinkActivated: (link) => Qt.openUrlExternally(link)
                            }
                        }
                        }
                    }

                    Item {
                        id: contentBlurWrap
                        readonly property int rawBlurPad: Math.max(10, Math.ceil(root.blurAmountEm * root.fontSizePx * 3.0))
                        visible: !lineRoot.isGapLine && !lineRoot.isMetadataLine
                        opacity: lineRoot.inViewport ? 1.0 : 0.0
                        readonly property bool blurActive: root.active && root.visible && lineRoot.inViewport && lineRoot.animBlurSigma > 0.05
                        readonly property real padLeft: lineRoot.dualPadLeft > 0 ? lineRoot.dualPadLeft : root.lineBaseSidePad
                        readonly property real padRight: lineRoot.dualPadRight > 0 ? lineRoot.dualPadRight : root.lineBaseSidePad
                        readonly property int blurPadX: Math.max(8, Math.min(Math.floor(Math.min(padLeft, padRight)), rawBlurPad + Math.ceil(root.fontSizePx * 0.15)))
                        readonly property int blurPadY: Math.max(12, rawBlurPad + Math.ceil(root.fontSizePx * 0.35))
                        readonly property int bgFlipPad: (modelData.bgOnTop && Math.abs(lineRoot.bgSiblingTranslateY) > 0.5)
                            ? Math.ceil(Math.max(lineRoot.measuredBgHeight, Math.abs(lineRoot.bgSiblingTranslateY)) * 1.15)
                            : 0
                        readonly property int blurPadTop: blurPadY + bgFlipPad
                        readonly property int blurPadBot: blurPadY + bgFlipPad
                        x: padLeft - blurPadX
                        y: (root.isPlainTextMode ? 0 : 10) - blurPadTop
                        width: Math.max(1, lineRoot.width - padLeft - padRight) + blurPadX * 2
                        height: contentCol.implicitHeight + blurPadTop + blurPadBot

                        ShaderEffectSource {
                            id: contentBlurSource
                            width: 1
                            height: 1
                            visible: contentBlurWrap.blurActive
                            opacity: 0.001
                            smooth: true
                            mipmap: false
                            sourceItem: contentBlurHost
                            live: contentBlurWrap.blurActive
                            hideSource: contentBlurWrap.blurActive
                            textureSize: Qt.size(Math.max(1, Math.ceil(contentBlurWrap.width * root.dpr)), Math.max(1, Math.ceil(contentBlurWrap.height * root.dpr)))
                        }

                        TextBlurRhi {
                            anchors.fill: parent
                            visible: contentBlurWrap.blurActive
                            textureSource: contentBlurSource
                            sigma: lineRoot.animBlurSigma
                        }

                        Item {
                            id: contentBlurHost
                            anchors.fill: parent

                    Column {
                        id: contentCol
                        x: contentBlurWrap.blurPadX
                        y: contentBlurWrap.blurPadTop
                        width: Math.max(1, contentBlurWrap.width - contentBlurWrap.blurPadX * 2)
                        spacing: 0

                        property real animScale: root.isPlainTextMode ? 1.0 : (lineRoot.isActive ? 1.001 : (root.relaxScroll ? 1.0 : 0.93))
                        state: root.isPlainTextMode ? "relax" : (lineRoot.isActive ? "active" : (root.relaxScroll ? "relax" : "inactive"))
                        states: [
                            State { name: "active"; PropertyChanges { target: contentCol; animScale: 1.001 } },
                            State { name: "inactive"; PropertyChanges { target: contentCol; animScale: 0.93 } },
                            State { name: "relax"; PropertyChanges { target: contentCol; animScale: 1.0 } }
                        ]
                        transitions: [
                            Transition {
                                to: "active"
                                NumberAnimation {
                                    properties: "animScale"
                                    duration: 500
                                    easing.type: Easing.BezierSpline
                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                }
                            },
                            Transition {
                                to: "inactive"
                                NumberAnimation {
                                    properties: "animScale"
                                    duration: 700
                                    easing.type: Easing.BezierSpline
                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                }
                            },
                            Transition {
                                to: "relax"
                                NumberAnimation {
                                    properties: "animScale"
                                    duration: 300
                                    easing.type: Easing.BezierSpline
                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                }
                            }
                        ]
                        transform: Scale {
                            xScale: contentCol.animScale
                            yScale: contentCol.animScale
                            origin.x: lineRoot.originIsRight ? contentCol.width : 0
                            origin.y: contentCol.height * 0.5
                        }

                        Item {
                            id: vocalStack
                            readonly property bool usePlainLineText: root.isPlainTextMode || !root.assembledData.isWordByWord || !(modelData.wordGroups && modelData.wordGroups.length > 0)
                            readonly property real mainVocalHeight: usePlainLineText ? plainLineText.implicitHeight : mainWordFlow.implicitHeight
                            width: parent.width
                            implicitHeight: mainVocalHeight + bgLayoutSpacer.height + lineRoot.rtlTotalSubrowsHeight
                            height: implicitHeight

                            Item {
                                id: bgLayoutSpacer
                                width: parent.width
                                height: (lineRoot.bgWordGroups.length > 0 && modelData.bgOnTop && lineRoot.isActive)
                                    ? Math.round(lineRoot.measuredBgHeight)
                                    : 0
                            }

                            Text {
                                id: plainLineText
                                visible: vocalStack.usePlainLineText
                                width: parent.width
                                y: (modelData.bgOnTop && bgLayoutSpacer.height > 0) ? bgLayoutSpacer.height : 0
                                transform: Translate { y: lineRoot.bgSiblingTranslateY }
                                text: modelData.text || ""
                                color: root.lyricColor
                                font.family: root.fontFamily
                                font.pixelSize: Math.round(root.fontSizePx * (root.isPlainTextMode ? 0.6 : 1.0))
                                font.weight: root.isPlainTextMode ? Font.Normal : Font.Bold
                                lineHeightMode: root.isPlainTextMode ? Text.ProportionalHeight : Text.FixedHeight
                                lineHeight: root.isPlainTextMode ? 1.45 : root.mainLineHeightPx
                                wrapMode: Text.Wrap
                                horizontalAlignment: {
                                    if (lineRoot.isMixedDual) return lineRoot.isRightAligned ? Text.AlignRight : Text.AlignLeft;
                                    if (lineRoot.isRtlLine) return lineRoot.isRightAligned ? Text.AlignLeft : Text.AlignRight;
                                    return lineRoot.isRightAligned ? Text.AlignRight : Text.AlignLeft;
                                }
                                opacity: root.isPlainTextMode ? 0.75 : (lineRoot.isActive ? 1.0 : 0.35)
                                state: root.isPlainTextMode ? "plain" : (lineRoot.isActive ? "active" : "inactive")
                                states: [
                                    State { name: "plain"; PropertyChanges { target: plainLineText; opacity: 0.75 } },
                                    State { name: "active"; PropertyChanges { target: plainLineText; opacity: 1.0 } },
                                    State { name: "inactive"; PropertyChanges { target: plainLineText; opacity: 0.35 } }
                                ]
                                transitions: [
                                    Transition {
                                        to: "active"
                                        NumberAnimation {
                                            properties: "opacity"
                                            duration: 180
                                            easing.type: Easing.BezierSpline
                                            easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                        }
                                    },
                                    Transition {
                                        to: "inactive"
                                        NumberAnimation {
                                            properties: "opacity"
                                            duration: 700
                                            easing.type: Easing.BezierSpline
                                            easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                        }
                                    }
                                ]
                            }

                        Flow {
                            id: mainWordFlow
                            visible: !vocalStack.usePlainLineText
                            width: parent.width
                            y: (modelData.bgOnTop && bgLayoutSpacer.height > 0) ? bgLayoutSpacer.height : 0
                            transform: Translate { y: lineRoot.bgSiblingTranslateY }
                            layoutDirection: lineRoot.isRtlLine ? Qt.RightToLeft : Qt.LeftToRight
                            spacing: 0

                            Repeater {
                                id: mainWordRepeater
                                model: lineRoot.mainWordGroups

                                Row {
                                    id: wordGroupRow
                                    required property var modelData
                                    required property int index

                                    property real rowShiftX: 0
                                    property real rowOffsetY: 0
                                    property real rtlBreakPad: 0
                                    readonly property real trailingSpaceWidth: (modelData.wg && modelData.wg.hasTrailingSpace) ? root.mainSpaceWidth : 0
                                    layoutDirection: (modelData.wg && modelData.wg.isRtlWord) ? Qt.RightToLeft : Qt.LeftToRight
                                    spacing: 0
                                    transform: Translate { x: wordGroupRow.rowShiftX; y: wordGroupRow.rowOffsetY }

                                    function collectSyllableBoxes(lineIdx, trackId, rowIdx, wordBaseX, containerW) {
                                        var out = [];
                                        var hasTrail = !!(wordGroupRow.modelData.wg && wordGroupRow.modelData.wg.hasTrailingSpace);
                                        for (var k = 0; k < sylRepeater.count; ++k) {
                                            var wrapIt = sylRepeater.itemAt(k);
                                            if (!wrapIt) continue;
                                            var isLastWrap = (k === sylRepeater.count - 1);
                                            var pieceBoxes = wrapIt.collectPieceBoxes(
                                                lineIdx,
                                                trackId,
                                                rowIdx,
                                                wordBaseX + wrapIt.x,
                                                containerW,
                                                isLastWrap && hasTrail ? root.mainSpaceWidth : 0.0
                                            );
                                            for (var p = 0; p < pieceBoxes.length; ++p) {
                                                out.push(pieceBoxes[p]);
                                            }
                                        }
                                        return out;
                                    }

                                    function collectSylWraps() {
                                        const out = [];
                                        for (let k = 0; k < sylRepeater.count; ++k) {
                                            const it = sylRepeater.itemAt(k);
                                            if (it) out.push(it);
                                        }
                                        return out;
                                    }

                                    Repeater {
                                        id: sylRepeater
                                        model: wordGroupRow.modelData.wraps

                                        Column {
                                            id: sylWrap
                                            required property var modelData
                                            required property int index

                                            property real flipX: 0
                                            property real flipY: 0
                                            readonly property var pieces: modelData.pieces || []
                                            readonly property string wrapRubyText: modelData.rubyText || ""
                                            readonly property bool showRubyTranslit: root.showTranslit && wrapRubyText.length > 0
                                            readonly property real sylHeight: showRubyTranslit ? root.mainRubyLineHeightPx : root.mainLineHeightPx
                                            spacing: 0
                                            transform: Translate { x: sylWrap.flipX; y: sylWrap.flipY }

                                            ParallelAnimation {
                                                id: sylFlipAnim
                                                NumberAnimation {
                                                    id: sylFlipAnimX
                                                    target: sylWrap
                                                    property: "flipX"
                                                    to: 0
                                                    duration: 400
                                                    easing.type: Easing.BezierSpline
                                                    easing.bezierCurve: [0.41, 0.0, 0.12, 0.99, 1.0, 1.0]
                                                }
                                                NumberAnimation {
                                                    id: sylFlipAnimY
                                                    target: sylWrap
                                                    property: "flipY"
                                                    to: 0
                                                    duration: 400
                                                    easing.type: Easing.BezierSpline
                                                    easing.bezierCurve: [0.41, 0.0, 0.12, 0.99, 1.0, 1.0]
                                                }
                                            }

                                            function cancelFlip() {
                                                sylFlipAnim.stop();
                                                sylWrap.flipX = 0;
                                                sylWrap.flipY = 0;
                                            }

                                            function startFlip(dx, dy, durMs) {
                                                const d = durMs > 0 ? durMs : 400;
                                                sylFlipAnim.stop();
                                                sylWrap.flipX = dx;
                                                sylWrap.flipY = dy;
                                                sylFlipAnimX.from = dx;
                                                sylFlipAnimX.to = 0;
                                                sylFlipAnimX.duration = d;
                                                sylFlipAnimY.from = dy;
                                                sylFlipAnimY.to = 0;
                                                sylFlipAnimY.duration = d;
                                                sylFlipAnim.start();
                                            }

                                            function collectPieceBoxes(lineIdx, trackId, rowIdx, wrapBaseX, containerW, trailingGap) {
                                                var out = [];
                                                for (var p = 0; p < pieceRepeater.count; ++p) {
                                                    var pi = pieceRepeater.itemAt(p);
                                                    if (!pi) continue;
                                                    var isLast = (p === pieceRepeater.count - 1);
                                                    out.push({
                                                        lineIndex: lineIdx,
                                                        wordIndex: pi.origIdx,
                                                        rowIndex: rowIdx,
                                                        rowX: wrapBaseX + sylLettersRow.x + pi.x,
                                                        width: pi.pieceWidth,
                                                        wrapWidth: sylWrap.width,
                                                        groupWidth: sylLettersRow.width,
                                                        padding: pi.piecePadX,
                                                        gapAfter: isLast ? trailingGap : 0.0,
                                                        rowContainerWidth: containerW,
                                                        track: trackId,
                                                        charWidths: pi.useGrowable ? pi.collectCharWidths() : []
                                                    });
                                                }
                                                if (trackId === 0 && sylWrap.showRubyTranslit && pieceRepeater.count > 0) {
                                                    var firstP = pieceRepeater.itemAt(0);
                                                    if (firstP) {
                                                        out.push({
                                                            lineIndex: lineIdx,
                                                            wordIndex: firstP.origIdx,
                                                            rowIndex: rowIdx,
                                                            rowX: wrapBaseX + rubyText.x,
                                                            width: rubyText.width,
                                                            wrapWidth: sylWrap.width,
                                                            groupWidth: rubyText.width,
                                                            padding: root.bgPadX,
                                                            gapAfter: 0.0,
                                                            rowContainerWidth: containerW,
                                                            track: 3
                                                        });
                                                    }
                                                }
                                                return out;
                                            }

                                            readonly property int wrapMaskState: {
                                                if (!lineRoot.isActive && !lineRoot.isCatchingUp) return 0;
                                                if (!root.assembledData.isWordByWord) return 2;
                                                let anyActive = false;
                                                let anyPlayed = false;
                                                let allFinished = pieces.length > 0;
                                                for (let i = 0; i < pieces.length; ++i) {
                                                    const ev = lineRoot.findWordEval(0, pieces[i].origIdx);
                                                    const st = ev ? ev.state : 0;
                                                    if (st === 1) anyActive = true;
                                                    if (st > 0) anyPlayed = true;
                                                    if (st !== 2) allFinished = false;
                                                }
                                                if (allFinished) return 2;
                                                if (anyActive || anyPlayed) return 1;
                                                return 0;
                                            }
                                            readonly property real wrapProgress: {
                                                if (wrapMaskState === 0) return 0.0;
                                                if (wrapMaskState === 2) return 1.0;
                                                const n = Math.max(1, pieces.length);
                                                let done = 0.0;
                                                for (let i = 0; i < pieces.length; ++i) {
                                                    const ev = lineRoot.findWordEval(0, pieces[i].origIdx);
                                                    if (!ev) continue;
                                                    if (ev.state === 2) {
                                                        done += 1.0;
                                                    } else if (ev.state === 1) {
                                                        const gw = Math.max(1.0, ev.itemWidth - root.sylPadX * 2);
                                                        const fw = ev.fadeWidth || (0.88 * root.fontSizePx);
                                                        const frac = Math.max(0.0, Math.min(1.0, (ev.maskPosX + root.sylPadX + gw + fw) / Math.max(1.0, gw + fw)));
                                                        done += frac;
                                                    }
                                                }
                                                return Math.max(0.0, Math.min(1.0, done / n));
                                            }

                                            Row {
                                                id: sylLettersRow
                                                spacing: 0

                                                Repeater {
                                                    id: pieceRepeater
                                                    model: sylWrap.pieces

                                                    Item {
                                                        id: pieceItem
                                                        required property var modelData
                                                        required property int index

                                                        readonly property var syl: modelData.syl
                                                        readonly property int origIdx: modelData.origIdx
                                                        readonly property var wordEval: lineRoot.findWordEval(0, origIdx)
                                                        readonly property int maskState: {
                                                            if (wordEval) return wordEval.state;
                                                            if (!lineRoot.isActive) return 0;
                                                            return root.assembledData.isWordByWord ? 0 : 2;
                                                        }
                                                        readonly property bool useGrowable: !root.lightweight && !!syl.isGrowable && syl.graphemes && syl.graphemes.length > 0
                                                        readonly property real piecePadX: useGrowable ? root.growSylPadX : root.sylPadX
                                                        readonly property real pieceWidth: useGrowable ? growRow.implicitWidth : wordText.implicitWidth
                                                        readonly property bool useMaskLayer: (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                                        property bool _wasBright: false
                                                        readonly property bool _isLastWord: wordGroupRow.index === lineRoot.mainWordGroups.length - 1
                                                        readonly property real _opacityTarget: useMaskLayer ? 1.0 : (maskState === 0 ? 0.35 : 1.0)
                                                        onMaskStateChanged: {
                                                            if (useMaskLayer && maskState >= 1) _wasBright = true;
                                                            else if (lineRoot.isActive && maskState === 0) _wasBright = false;
                                                            if (root._debugDeactivate && _isLastWord) {
                                                                console.log("[youly-deact-qml] line=" + lineRoot.index + " syl=" + origIdx + " event=maskStateChanged maskState=" + maskState + " useMaskLayer=" + useMaskLayer + " _wasBright=" + _wasBright + " opTarget=" + _opacityTarget);
                                                            }
                                                        }
                                                        onUseMaskLayerChanged: {
                                                            if (useMaskLayer) {
                                                                _wasBright = (maskState >= 1);
                                                            }
                                                            if (root._debugDeactivate && _isLastWord) {
                                                                console.log("[youly-deact-qml] line=" + lineRoot.index + " syl=" + origIdx + " event=useMaskLayerChanged maskState=" + maskState + " useMaskLayer=" + useMaskLayer + " _wasBright=" + _wasBright + " opTarget=" + _opacityTarget);
                                                            }
                                                        }
                                                        on_WasBrightChanged: {
                                                            if (root._debugDeactivate && _isLastWord) {
                                                                console.log("[youly-deact-qml] line=" + lineRoot.index + " syl=" + origIdx + " event=_wasBrightChanged maskState=" + maskState + " useMaskLayer=" + useMaskLayer + " _wasBright=" + _wasBright + " opTarget=" + _opacityTarget);
                                                            }
                                                        }
                                                        on_OpacityTargetChanged: {
                                                            if (root._debugDeactivate && _isLastWord) {
                                                                console.log("[youly-deact-qml] line=" + lineRoot.index + " syl=" + origIdx + " event=opacityTargetChanged maskState=" + maskState + " useMaskLayer=" + useMaskLayer + " _wasBright=" + _wasBright + " opTarget=" + _opacityTarget);
                                                            }
                                                        }

                                                        function collectCharWidths() {
                                                            var ws = [];
                                                            if (!pieceItem.useGrowable) return ws;
                                                            for (var ci = 0; ci < growCharRepeater.count; ++ci) {
                                                                var ch = growCharRepeater.itemAt(ci);
                                                                if (ch && ch.nonSpaceIdx >= 0) {
                                                                    ws.push(ch.width);
                                                                }
                                                            }
                                                            return ws;
                                                        }

                                                        width: pieceWidth
                                                        height: sylWrap.sylHeight

                                                        transform: Translate {
                                                            y: (!root.lightweight && !pieceItem.useGrowable && pieceItem.wordEval)
                                                                ? ((pieceItem.wordEval.liftEm || 0) * root.fontSizePx) : 0
                                                        }

                                                        Item {
                                                            visible: !pieceItem.useGrowable
                                                            x: -root.sylPadX
                                                            y: -root.sylPadY
                                                            width: wordText.implicitWidth + root.sylPadX * 2
                                                            height: sylWrap.sylHeight + root.sylPadY * 2
                                                            layer.enabled: lineRoot.inViewport && !pieceItem.useGrowable && pieceItem.useMaskLayer
                                                            layer.smooth: true
                                                            layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                            layer.effect: ShaderEffect {
                                                                property real uMaskPosX: pieceItem.wordEval ? pieceItem.wordEval.maskPosX : 0.0
                                                                property real uItemWidth: pieceItem.wordEval ? pieceItem.wordEval.itemWidth : Math.max(1.0, wordText.implicitWidth + root.sylPadX * 2)
                                                                property real uFadeWidth: pieceItem.wordEval ? pieceItem.wordEval.fadeWidth : (0.88 * root.fontSizePx)
                                                                property real uDimAlpha: pieceItem.wordEval ? pieceItem.wordEval.dimAlpha : 0.35
                                                                property real uRtl: (pieceItem.wordEval && pieceItem.wordEval.rtl) ? 1.0 : 0.0
                                                                property real uState: pieceItem.maskState
                                                                fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                            }
                                                            Text {
                                                                id: wordText
                                                                x: root.sylPadX
                                                                y: root.sylPadY
                                                                height: sylWrap.sylHeight
                                                                verticalAlignment: Text.AlignVCenter
                                                                text: (pieceItem.syl.text || "").replace(/\s+$/, "")
                                                                color: root.lyricColor
                                                                font.family: root.fontFamily
                                                                font.pixelSize: Math.round(root.fontSizePx)
                                                                font.weight: Font.Bold
                                                                font.features: lineRoot.isRtlLine ? ({}) : ({ "liga": 0 })
                                                                opacity: pieceItem.useMaskLayer ? 1.0 : (pieceItem.maskState === 0 ? 0.35 : 1.0)
                                                                Behavior on opacity {
                                                                    enabled: !pieceItem.useMaskLayer && pieceItem._wasBright && !lineRoot.isNoFade
                                                                    NumberAnimation {
                                                                        duration: 500
                                                                        easing.type: Easing.BezierSpline
                                                                        easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                                    }
                                                                }
                                                            }
                                                        }

                                                        Item {
                                                            visible: pieceItem.useGrowable
                                                            x: -root.growSylPadX
                                                            y: -root.growSylPadY
                                                            width: growRow.implicitWidth + root.growSylPadX * 2
                                                            height: sylWrap.sylHeight + root.growSylPadY * 2
                                                            layer.enabled: lineRoot.inViewport && pieceItem.useGrowable && pieceItem.useMaskLayer
                                                            layer.smooth: true
                                                            layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                            layer.effect: ShaderEffect {
                                                                property real uMaskPosX: pieceItem.wordEval ? pieceItem.wordEval.maskPosX : 0.0
                                                                property real uItemWidth: pieceItem.wordEval ? pieceItem.wordEval.itemWidth : Math.max(1.0, growRow.implicitWidth + root.growSylPadX * 2)
                                                                property real uFadeWidth: pieceItem.wordEval ? pieceItem.wordEval.fadeWidth : (0.88 * root.fontSizePx)
                                                                property real uDimAlpha: pieceItem.wordEval ? pieceItem.wordEval.dimAlpha : 0.35
                                                                property real uRtl: (pieceItem.wordEval && pieceItem.wordEval.rtl) ? 1.0 : 0.0
                                                                property real uState: pieceItem.maskState
                                                                fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                            }
                                                            Row {
                                                                id: growRow
                                                                x: root.growSylPadX
                                                                y: root.growSylPadY
                                                                spacing: 0

                                                                Repeater {
                                                                    id: growCharRepeater
                                                                    model: {
                                                                        if (!pieceItem.useGrowable) return [];
                                                                        const gs = pieceItem.syl.graphemes || [];
                                                                        if (gs.length > 0 && /^\s+$/.test(gs[gs.length - 1])) {
                                                                            return gs.slice(0, gs.length - 1);
                                                                        }
                                                                        return gs;
                                                                    }

                                                                    Item {
                                                                        id: charItem
                                                                        required property string modelData
                                                                        required property int index

                                                                        readonly property int nonSpaceIdx: {
                                                                            if (/^\s+$/.test(modelData)) return -1;
                                                                            let c = 0;
                                                                            const gs = pieceItem.syl.graphemes || [];
                                                                            for (let i = 0; i < index && i < gs.length; ++i) {
                                                                                if (!/^\s+$/.test(gs[i])) c++;
                                                                            }
                                                                            return c;
                                                                        }
                                                                        readonly property var cEmph: (nonSpaceIdx >= 0 && pieceItem.wordEval && pieceItem.wordEval.charEmphasis && nonSpaceIdx < pieceItem.wordEval.charEmphasis.length)
                                                                            ? pieceItem.wordEval.charEmphasis[nonSpaceIdx] : null
                                                                        readonly property real txPx: cEmph ? (cEmph.txEm * root.fontSizePx) : 0
                                                                        readonly property real tyPx: cEmph ? (cEmph.tyEm * root.fontSizePx) : 0
                                                                        readonly property real cScale: cEmph ? cEmph.scale : 1.0
                                                                        readonly property real cGlow: cEmph ? cEmph.glowOpacity : 0.0

                                                                        width: charText.implicitWidth
                                                                        height: sylWrap.sylHeight

                                                                        transform: [
                                                                            Scale {
                                                                                xScale: charItem.cScale
                                                                                yScale: charItem.cScale
                                                                                origin.x: charItem.width * 0.5
                                                                                origin.y: charItem.height * 0.8
                                                                            },
                                                                            Translate {
                                                                                x: charItem.txPx
                                                                                y: charItem.tyPx
                                                                            }
                                                                        ]

                                                                        Item {
                                                                            id: charGlowBox
                                                                            readonly property real glowPad: Math.max(10, Math.round(root.fontSizePx * 0.35))
                                                                            visible: lineRoot.inViewport && charItem.cGlow > 0.01
                                                                            x: -glowPad
                                                                            y: -glowPad
                                                                            width: charText.implicitWidth + glowPad * 2
                                                                            height: sylWrap.sylHeight + glowPad * 2
                                                                            opacity: Math.min(1.0, charItem.cGlow)

                                                                            ShaderEffectSource {
                                                                                id: charGlowSource
                                                                                width: 1
                                                                                height: 1
                                                                                visible: charGlowBox.visible
                                                                                opacity: 0.001
                                                                                smooth: true
                                                                                mipmap: false
                                                                                sourceItem: charGlowHost
                                                                                live: charGlowBox.visible
                                                                                hideSource: charGlowBox.visible
                                                                                textureSize: Qt.size(Math.max(1, Math.ceil(charGlowBox.width * root.dpr)), Math.max(1, Math.ceil(charGlowBox.height * root.dpr)))
                                                                            }

                                                                            TextBlurRhi {
                                                                                anchors.fill: parent
                                                                                visible: charGlowBox.visible
                                                                                textureSource: charGlowSource
                                                                                sigma: Math.max(1.0, root.fontSizePx * 0.147 * 0.5)
                                                                            }

                                                                            Item {
                                                                                id: charGlowHost
                                                                                anchors.fill: parent

                                                                                Text {
                                                                                    x: charGlowBox.glowPad
                                                                                    y: charGlowBox.glowPad
                                                                                    height: sylWrap.sylHeight
                                                                                    verticalAlignment: Text.AlignVCenter
                                                                                    text: charItem.modelData
                                                                                    color: "#ffffff"
                                                                                    font.family: root.fontFamily
                                                                                    font.pixelSize: Math.round(root.fontSizePx)
                                                                                    font.weight: Font.Bold
                                                                                }
                                                                            }
                                                                        }

                                                                        Text {
                                                                            id: charText
                                                                            height: sylWrap.sylHeight
                                                                            verticalAlignment: Text.AlignVCenter
                                                                            text: charItem.modelData
                                                                            color: root.lyricColor
                                                                            font.family: root.fontFamily
                                                                            font.pixelSize: Math.round(root.fontSizePx)
                                                                            font.weight: Font.Bold
                                                                            font.features: lineRoot.isRtlLine ? ({}) : ({ "liga": 0 })
                                                                            opacity: pieceItem.useMaskLayer ? 1.0 : (pieceItem.maskState === 0 ? 0.35 : 1.0)
                                                                            Behavior on opacity {
                                                                                enabled: !pieceItem.useMaskLayer && pieceItem._wasBright && !lineRoot.isNoFade
                                                                                NumberAnimation {
                                                                                    duration: 500
                                                                                    easing.type: Easing.BezierSpline
                                                                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            Item {
                                                id: rubyText
                                                visible: sylWrap.showRubyTranslit
                                                readonly property int rubyOrigIdx: sylWrap.pieces.length > 0 ? sylWrap.pieces[0].origIdx : -1
                                                readonly property var rubyEval: rubyOrigIdx >= 0 ? lineRoot.findWordEval(3, rubyOrigIdx) : null
                                                readonly property int rubyMaskState: {
                                                    if (rubyEval) return rubyEval.state;
                                                    return sylWrap.wrapMaskState;
                                                }
                                                readonly property string rubyString: (sylWrap.index === sylRepeater.count - 1 && wordGroupRow.trailingSpaceWidth > 0)
                                                    ? sylWrap.wrapRubyText.replace(/\s+$/, "")
                                                    : sylWrap.wrapRubyText
                                                readonly property bool isRubyRtl: root.isRtlString(rubyString)
                                                readonly property bool useRubyMask: sylWrap.showRubyTranslit && (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                                property bool _wasBright: false
                                                onRubyMaskStateChanged: {
                                                    if (useRubyMask && rubyMaskState >= 1) _wasBright = true;
                                                    else if (lineRoot.isActive && rubyMaskState === 0) _wasBright = false;
                                                }
                                                onUseRubyMaskChanged: { if (useRubyMask) _wasBright = (rubyMaskState >= 1); }
                                                anchors.right: isRubyRtl ? parent.right : undefined
                                                width: rubyTextInner.implicitWidth
                                                height: rubyTextInner.implicitHeight

                                                Item {
                                                    x: -root.bgPadX
                                                    y: -root.bgPadY
                                                    width: rubyTextInner.implicitWidth + root.bgPadX * 2
                                                    height: rubyTextInner.implicitHeight + root.bgPadY * 2
                                                    layer.enabled: lineRoot.inViewport && rubyText.useRubyMask
                                                    layer.smooth: true
                                                    layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                    layer.effect: ShaderEffect {
                                                        property real uMaskPosX: rubyText.rubyEval ? rubyText.rubyEval.maskPosX : 0.0
                                                        property real uItemWidth: rubyText.rubyEval ? rubyText.rubyEval.itemWidth : Math.max(1.0, rubyTextInner.implicitWidth + root.bgPadX * 2)
                                                        property real uFadeWidth: rubyText.rubyEval ? rubyText.rubyEval.fadeWidth : (0.88 * root.fontSizePx * 0.6)
                                                        property real uDimAlpha: rubyText.rubyEval ? rubyText.rubyEval.dimAlpha : 0.35
                                                        property real uRtl: (rubyText.rubyEval && rubyText.rubyEval.rtl) ? 1.0 : (rubyText.isRubyRtl ? 1.0 : 0.0)
                                                        property real uState: rubyText.rubyMaskState
                                                        fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                    }
                                                    Text {
                                                        id: rubyTextInner
                                                        x: root.bgPadX
                                                        y: root.bgPadY
                                                        text: rubyText.rubyString
                                                        color: root.lyricColor
                                                        font.family: root.fontFamily
                                                        font.pixelSize: Math.round(root.fontSizePx * 0.6)
                                                        font.weight: Font.Bold
                                                        opacity: rubyText.useRubyMask ? 1.0 : (rubyText.rubyMaskState === 0 ? 0.35 : 1.0)
                                                        Behavior on opacity {
                                                            enabled: !rubyText.useRubyMask && rubyText._wasBright && !lineRoot.isNoFade
                                                            NumberAnimation {
                                                                duration: 500
                                                                easing.type: Easing.BezierSpline
                                                                easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Item {
                                        visible: (wordGroupRow.trailingSpaceWidth + wordGroupRow.rtlBreakPad) > 0
                                        width: wordGroupRow.trailingSpaceWidth + wordGroupRow.rtlBreakPad
                                        height: 1
                                    }
                                }
                            }
                        }

                        Repeater {
                            id: rtlSubrowRepeater
                            model: lineRoot.useRtlSubrows ? lineRoot.rtlSubrowModels : []
                            onItemAdded: Qt.callLater(lineRoot._measureRtlSubrowsDeferred)

                            Item {
                                id: rtlSubrowItem
                                required property var modelData
                                required property int index

                                readonly property alias subrowFlow: rtlSubrowFlow
                                readonly property alias subrowRepeater: rtlSubrowWordRepeater
                                readonly property real topPad: Math.round(root.fontSizePx * 0.6 * 0.1)
                                readonly property real bottomPad: modelData.isLast ? 0 : Math.round(root.fontSizePx * 0.6 * 0.25)

                                x: 0
                                y: modelData.rowY + modelData.rowH
                                width: vocalStack.width
                                height: rtlSubrowFlow.implicitHeight + topPad + bottomPad
                                opacity: 0.8
                                transform: Translate { y: lineRoot.bgSiblingTranslateY }
                                onHeightChanged: Qt.callLater(lineRoot._measureRtlSubrowsDeferred)

                                Flow {
                                    id: rtlSubrowFlow
                                    width: parent.width
                                    y: rtlSubrowItem.topPad
                                    layoutDirection: lineRoot.standaloneTranslitIsRtl ? Qt.RightToLeft : Qt.LeftToRight
                                    spacing: 0

                                    Repeater {
                                        id: rtlSubrowWordRepeater
                                        model: rtlSubrowItem.modelData.groups

                                        Row {
                                            id: rtlSubWordRow
                                            required property var modelData
                                            required property int index

                                            property real rowShiftX: 0
                                            readonly property real trailingSpaceWidth: modelData.hasTrailingSpace ? root.trSpaceWidth : 0
                                            spacing: 0
                                            transform: Translate { x: rtlSubWordRow.rowShiftX }

                                            function collectSyllableBoxes(lineIdx, trackId, rowIdx, wordBaseX, containerW) {
                                                var out = [];
                                                for (var k = 0; k < rtlSubSylRepeater.count; ++k) {
                                                    var si = rtlSubSylRepeater.itemAt(k);
                                                    if (!si) continue;
                                                    var isLast = (k === rtlSubSylRepeater.count - 1);
                                                    out.push({
                                                        lineIndex: lineIdx,
                                                        wordIndex: si.origIdx,
                                                        rowIndex: rowIdx,
                                                        rowX: wordBaseX + si.x,
                                                        width: si.width,
                                                        padding: root.bgPadX,
                                                        gapAfter: (isLast && rtlSubWordRow.modelData.hasTrailingSpace) ? root.trSpaceWidth : 0.0,
                                                        rowContainerWidth: containerW,
                                                        track: trackId
                                                    });
                                                }
                                                return out;
                                            }

                                            Repeater {
                                                id: rtlSubSylRepeater
                                                model: rtlSubWordRow.modelData.items

                                                Item {
                                                    id: rtlSubSylItem
                                                    required property var modelData
                                                    required property int index

                                                    readonly property var syl: modelData.syl
                                                    readonly property int origIdx: modelData.origIdx
                                                    readonly property var wordEval: lineRoot.findWordEval(2, origIdx)
                                                    readonly property int maskState: {
                                                        if (wordEval) return wordEval.state;
                                                        if (!lineRoot.isActive) return 0;
                                                        return root.assembledData.isWordByWord ? 0 : 2;
                                                    }
                                                    readonly property bool useMaskLayer: (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                                    property bool _wasBright: false
                                                    onMaskStateChanged: {
                                                        if (useMaskLayer && maskState >= 1) _wasBright = true;
                                                        else if (lineRoot.isActive && maskState === 0) _wasBright = false;
                                                    }
                                                    onUseMaskLayerChanged: { if (useMaskLayer) _wasBright = (maskState >= 1); }

                                                    width: rtlSubSylText.implicitWidth
                                                    height: root.trSubrowLineHeightPx

                                                    Item {
                                                        x: -root.bgPadX
                                                        y: -root.bgPadY
                                                        width: rtlSubSylText.implicitWidth + root.bgPadX * 2
                                                        height: root.trSubrowLineHeightPx + root.bgPadY * 2
                                                        layer.enabled: lineRoot.inViewport && rtlSubSylItem.useMaskLayer
                                                        layer.smooth: true
                                                        layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                        layer.effect: ShaderEffect {
                                                            property real uMaskPosX: rtlSubSylItem.wordEval ? rtlSubSylItem.wordEval.maskPosX : 0.0
                                                            property real uItemWidth: rtlSubSylItem.wordEval ? rtlSubSylItem.wordEval.itemWidth : Math.max(1.0, rtlSubSylText.implicitWidth + root.bgPadX * 2)
                                                            property real uFadeWidth: rtlSubSylItem.wordEval ? rtlSubSylItem.wordEval.fadeWidth : (0.88 * root.fontSizePx * 0.6)
                                                            property real uDimAlpha: rtlSubSylItem.wordEval ? rtlSubSylItem.wordEval.dimAlpha : 0.35
                                                            property real uRtl: (rtlSubSylItem.wordEval && rtlSubSylItem.wordEval.rtl) ? 1.0 : 0.0
                                                            property real uState: rtlSubSylItem.maskState
                                                            fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                        }
                                                        Text {
                                                            id: rtlSubSylText
                                                            x: root.bgPadX
                                                            y: root.bgPadY
                                                            height: root.trSubrowLineHeightPx
                                                            verticalAlignment: Text.AlignVCenter
                                                            text: (rtlSubSylItem.index === rtlSubSylRepeater.count - 1 && rtlSubWordRow.trailingSpaceWidth > 0)
                                                                ? (rtlSubSylItem.syl.text || "").replace(/\s+$/, "")
                                                                : (rtlSubSylItem.syl.text || "")
                                                            color: root.lyricColor
                                                            font.family: root.fontFamily
                                                            font.pixelSize: Math.round(root.fontSizePx * 0.6)
                                                            font.weight: Font.Bold
                                                            font.features: lineRoot.standaloneTranslitIsRtl ? ({}) : ({ "liga": 0 })
                                                            opacity: rtlSubSylItem.useMaskLayer ? 1.0 : (rtlSubSylItem.maskState === 0 ? 0.35 : 1.0)
                                                            Behavior on opacity {
                                                                enabled: !rtlSubSylItem.useMaskLayer && rtlSubSylItem._wasBright && !lineRoot.isNoFade
                                                                NumberAnimation {
                                                                    duration: 500
                                                                    easing.type: Easing.BezierSpline
                                                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            Item {
                                                visible: rtlSubWordRow.trailingSpaceWidth > 0
                                                width: rtlSubWordRow.trailingSpaceWidth
                                                height: 1
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        }

                        Flow {
                            id: translitFlow
                            visible: !lineRoot.useRtlSubrows && root.showTranslit && !root.replaceWithRomanization && lineRoot.standaloneTranslitGroups.length > 0
                            width: parent.width
                            topPadding: Math.round(root.fontSizePx * 0.2)
                            opacity: 0.8
                            transform: Translate { y: lineRoot.bgSiblingTranslateY }
                            layoutDirection: lineRoot.standaloneTranslitIsRtl ? Qt.RightToLeft : Qt.LeftToRight
                            spacing: 0

                            Repeater {
                                id: translitRepeater
                                model: lineRoot.standaloneTranslitGroups

                                Row {
                                    id: trWordRow
                                    required property var modelData
                                    required property int index

                                    property real rowShiftX: 0
                                    readonly property real trailingSpaceWidth: modelData.hasTrailingSpace ? root.trSpaceWidth : 0
                                    spacing: 0
                                    transform: Translate { x: trWordRow.rowShiftX }

                                    function collectSyllableBoxes(lineIdx, trackId, rowIdx, wordBaseX, containerW) {
                                        var out = [];
                                        for (var k = 0; k < trSylRepeater.count; ++k) {
                                            var si = trSylRepeater.itemAt(k);
                                            if (!si) continue;
                                            var isLast = (k === trSylRepeater.count - 1);
                                            out.push({
                                                lineIndex: lineIdx,
                                                wordIndex: si.origIdx,
                                                rowIndex: rowIdx,
                                                rowX: wordBaseX + si.x,
                                                width: si.width,
                                                padding: root.bgPadX,
                                                gapAfter: (isLast && trWordRow.modelData.hasTrailingSpace) ? root.trSpaceWidth : 0.0,
                                                rowContainerWidth: containerW,
                                                track: trackId
                                            });
                                        }
                                        return out;
                                    }

                                    Repeater {
                                        id: trSylRepeater
                                        model: trWordRow.modelData.items

                                        Item {
                                            id: trSylItem
                                            required property var modelData
                                            required property int index

                                            readonly property var syl: modelData.syl
                                            readonly property int origIdx: modelData.origIdx
                                            readonly property var wordEval: lineRoot.findWordEval(2, origIdx)
                                            readonly property int maskState: {
                                                if (wordEval) return wordEval.state;
                                                if (!lineRoot.isActive) return 0;
                                                return root.assembledData.isWordByWord ? 0 : 2;
                                            }
                                            readonly property bool useMaskLayer: (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                            property bool _wasBright: false
                                            onMaskStateChanged: {
                                                if (useMaskLayer && maskState >= 1) _wasBright = true;
                                                else if (lineRoot.isActive && maskState === 0) _wasBright = false;
                                            }
                                            onUseMaskLayerChanged: { if (useMaskLayer) _wasBright = (maskState >= 1); }

                                            width: trSylText.implicitWidth
                                            height: root.trLineHeightPx

                                            Item {
                                                x: -root.bgPadX
                                                y: -root.bgPadY
                                                width: trSylText.implicitWidth + root.bgPadX * 2
                                                height: root.trLineHeightPx + root.bgPadY * 2
                                                layer.enabled: lineRoot.inViewport && trSylItem.useMaskLayer
                                                layer.smooth: true
                                                layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                layer.effect: ShaderEffect {
                                                    property real uMaskPosX: trSylItem.wordEval ? trSylItem.wordEval.maskPosX : 0.0
                                                    property real uItemWidth: trSylItem.wordEval ? trSylItem.wordEval.itemWidth : Math.max(1.0, trSylText.implicitWidth + root.bgPadX * 2)
                                                    property real uFadeWidth: trSylItem.wordEval ? trSylItem.wordEval.fadeWidth : (0.88 * root.fontSizePx * 0.6)
                                                    property real uDimAlpha: trSylItem.wordEval ? trSylItem.wordEval.dimAlpha : 0.35
                                                    property real uRtl: (trSylItem.wordEval && trSylItem.wordEval.rtl) ? 1.0 : 0.0
                                                    property real uState: trSylItem.maskState
                                                    fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                }
                                                Text {
                                                    id: trSylText
                                                    x: root.bgPadX
                                                    y: root.bgPadY
                                                    height: root.trLineHeightPx
                                                    verticalAlignment: Text.AlignVCenter
                                                    text: (trSylItem.index === trSylRepeater.count - 1 && trWordRow.trailingSpaceWidth > 0)
                                                        ? (trSylItem.syl.text || "").replace(/\s+$/, "")
                                                        : (trSylItem.syl.text || "")
                                                    color: root.lyricColor
                                                    font.family: root.fontFamily
                                                    font.pixelSize: Math.round(root.fontSizePx * 0.6)
                                                    font.weight: Font.Bold
                                                    font.features: lineRoot.standaloneTranslitIsRtl ? ({}) : ({ "liga": 0 })
                                                    opacity: trSylItem.useMaskLayer ? 1.0 : (trSylItem.maskState === 0 ? 0.35 : 1.0)
                                                    Behavior on opacity {
                                                        enabled: !trSylItem.useMaskLayer && trSylItem._wasBright && !lineRoot.isNoFade
                                                        NumberAnimation {
                                                            duration: 500
                                                            easing.type: Easing.BezierSpline
                                                            easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Item {
                                        visible: trWordRow.trailingSpaceWidth > 0
                                        width: trWordRow.trailingSpaceWidth
                                        height: 1
                                    }
                                }
                            }
                        }

                        Text {
                            visible: root.showTranslit && !root.replaceWithRomanization && !lineRoot.hasInlinePerSylTranslit && lineRoot.standaloneTranslitSyls.length === 0 && !!(modelData.romanizedText && modelData.romanizedText.length > 0)
                            width: parent.width
                            topPadding: Math.round(root.fontSizePx * 0.2)
                            transform: Translate { y: lineRoot.bgSiblingTranslateY }
                            text: modelData.romanizedText || ""
                            color: root.lyricColor
                            opacity: !root.assembledData.isWordByWord ? (lineRoot.isActive ? 1.0 : 0.6) : 0.8
                            Behavior on opacity {
                                NumberAnimation {
                                    duration: !root.assembledData.isWordByWord ? (lineRoot.isActive ? 180 : 700) : 300
                                    easing.type: Easing.BezierSpline
                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                }
                            }
                            font.family: root.fontFamily
                            font.pixelSize: Math.round(root.fontSizePx * 0.6)
                            font.weight: Font.Bold
                            wrapMode: Text.WordWrap
                            horizontalAlignment: lineRoot.resolveSubtextAlign(text, true)
                        }

                        Text {
                            id: translatedText
                            property real flipY: 0
                            visible: root.showTranslation && !!(modelData.translatedText && modelData.translatedText.length > 0)
                            width: parent.width
                            topPadding: Math.round(root.fontSizePx * 0.2)
                            transform: Translate { y: lineRoot.bgSiblingTranslateY + translatedText.flipY }
                            NumberAnimation {
                                id: translatedFlipAnim
                                target: translatedText
                                property: "flipY"
                                to: 0
                                duration: 400
                                easing.type: Easing.BezierSpline
                                easing.bezierCurve: [0.41, 0.0, 0.12, 0.99, 1.0, 1.0]
                            }
                            function cancelFlip() {
                                translatedFlipAnim.stop();
                                translatedText.flipY = 0;
                            }
                            function startFlip(dx, dy, durMs) {
                                translatedFlipAnim.stop();
                                translatedText.flipY = dy;
                                translatedFlipAnim.from = dy;
                                translatedFlipAnim.to = 0;
                                translatedFlipAnim.duration = durMs > 0 ? durMs : 400;
                                translatedFlipAnim.start();
                            }
                            text: modelData.translatedText || ""
                            color: root.lyricColor
                            opacity: 0.5
                            Behavior on opacity { NumberAnimation { duration: 300; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0] } }
                            font.family: root.fontFamily
                            font.pixelSize: Math.round(root.fontSizePx * 0.6)
                            font.weight: Font.Bold
                            wrapMode: Text.WordWrap
                            horizontalAlignment: lineRoot.resolveSubtextAlign(text, false)
                        }


                        Text {
                            visible: root.showTranslation && lineRoot.isActive && !!(modelData.bgTranslatedText && modelData.bgTranslatedText.length > 0)
                            width: parent.width
                            topPadding: Math.round(root.fontSizePx * 0.12)
                            transform: Translate { y: lineRoot.bgSiblingTranslateY }
                            text: modelData.bgTranslatedText || ""
                            color: root.lyricColor
                            opacity: 0.5
                            font.family: root.fontFamily
                            font.pixelSize: Math.round(root.fontSizePx * 0.52)
                            font.weight: Font.Bold
                            wrapMode: Text.WordWrap
                            horizontalAlignment: lineRoot.resolveSubtextAlign(text, false)
                        }

                        Item {
                            id: bottomBgSpacer
                            width: parent.width
                            height: (lineRoot.bgWordGroups.length > 0 && !modelData.bgOnTop && lineRoot.isActive)
                                ? Math.round(lineRoot.measuredBgHeight)
                                : 0
                        }
                    }

                    }
                    }

                    Item {
                        id: bgContainer
                        visible: !lineRoot.isGapLine && !lineRoot.isMetadataLine && lineRoot.bgWordGroups.length > 0
                        x: contentBlurWrap.x + contentCol.x
                        y: contentBlurWrap.y + contentCol.y + (modelData.bgOnTop ? 0 : Math.max(0, contentCol.height - bottomBgSpacer.height))
                        width: contentCol.width
                        height: lineRoot.measuredBgHeight
                        clip: false

                        readonly property real bgProg: lineRoot._hasBgEval ? lineRoot._bgProgress : (lineRoot.isActive ? 1.0 : 0.0)
                        opacity: lineRoot.inViewport
                            ? (lineRoot._hasBgEval ? lineRoot._bgOpacity : (lineRoot.isActive ? 0.6 : 0.0))
                            : 0.0
                        readonly property real bgSlideY: (1.0 - bgProg) * ((modelData.bgOnTop ? 1 : -1) * root.fontSizePx * 0.3)
                        readonly property real bgScale: 0.95 + 0.05 * bgProg

                        transform: [
                            Scale {
                                xScale: bgContainer.bgScale
                                yScale: bgContainer.bgScale
                                origin.x: lineRoot.originIsRight ? bgContainer.width : 0
                                origin.y: bgContainer.height * 0.5
                            },
                            Translate { y: bgContainer.bgSlideY },
                            Scale {
                                xScale: contentCol.animScale
                                yScale: contentCol.animScale
                                origin.x: lineRoot.originIsRight ? bgContainer.width : 0
                                origin.y: contentCol.height * 0.5 - (bgContainer.y - (contentBlurWrap.y + contentCol.y))
                            }
                        ]

                        readonly property int blurPad: lineRoot.animBlurSigma > 0.05 ? Math.max(8, Math.ceil(root.blurAmountEm * root.fontSizePx * 3.0) + Math.ceil(root.bgPadY)) : 0
                        readonly property bool blurActive: root.active && root.visible && lineRoot.inViewport && bgContainer.visible && bgContainer.opacity > 0.005 && lineRoot.animBlurSigma > 0.05

                        ShaderEffectSource {
                            id: bgBlurSource
                            width: 1
                            height: 1
                            visible: bgContainer.blurActive
                            opacity: 0.001
                            smooth: true
                            mipmap: false
                            sourceItem: bgBlurHost
                            live: bgContainer.blurActive
                            hideSource: bgContainer.blurActive
                            textureSize: Qt.size(Math.max(1, Math.ceil(bgBlurHost.width * root.dpr)), Math.max(1, Math.ceil(bgBlurHost.height * root.dpr)))
                        }

                        TextBlurRhi {
                            x: -bgContainer.blurPad
                            y: -bgContainer.blurPad
                            width: bgBlurHost.width
                            height: bgBlurHost.height
                            visible: bgContainer.blurActive
                            textureSource: bgBlurSource
                            sigma: lineRoot.animBlurSigma
                        }

                        Item {
                            id: bgBlurHost
                            x: -bgContainer.blurPad
                            y: -bgContainer.blurPad
                            width: bgContainer.width + bgContainer.blurPad * 2
                            height: bgContainer.height + bgContainer.blurPad * 2

                        Column {
                            id: bgContentCol
                            x: bgContainer.blurPad
                            width: bgContainer.width
                            y: bgContainer.blurPad + (modelData.bgOnTop ? 0 : Math.round(root.fontSizePx * 0.36))
                            spacing: 0

                        Item {
                            id: bgVocalStack
                            width: parent.width
                            implicitHeight: bgWordFlow.implicitHeight + lineRoot.bgRtlTotalSubrowsHeight
                            height: implicitHeight

                        Flow {
                            id: bgWordFlow
                            width: parent.width
                            layoutDirection: lineRoot.isRtlLine ? Qt.RightToLeft : Qt.LeftToRight
                            spacing: 0

                            Repeater {
                                id: bgWordRepeater
                                model: lineRoot.bgWordGroups

                                Row {
                                    id: bgGroupRow
                                    required property var modelData
                                    required property int index

                                    property real rowShiftX: 0
                                    property real rowOffsetY: 0
                                    property real rtlBreakPad: 0
                                    readonly property real trailingSpaceWidth: (modelData.wg && modelData.wg.hasTrailingSpace) ? root.bgSpaceWidth : 0
                                    layoutDirection: (modelData.wg && modelData.wg.isRtlWord) ? Qt.RightToLeft : Qt.LeftToRight
                                    spacing: 0
                                    transform: Translate { x: bgGroupRow.rowShiftX; y: bgGroupRow.rowOffsetY }

                                    function collectSyllableBoxes(lineIdx, trackId, rowIdx, wordBaseX, containerW) {
                                        var out = [];
                                        var hasTrail = !!(bgGroupRow.modelData.wg && bgGroupRow.modelData.wg.hasTrailingSpace);
                                        for (var k = 0; k < bgSylRepeater.count; ++k) {
                                            var wrapIt = bgSylRepeater.itemAt(k);
                                            if (!wrapIt) continue;
                                            var isLastWrap = (k === bgSylRepeater.count - 1);
                                            var pieceBoxes = wrapIt.collectPieceBoxes(
                                                lineIdx,
                                                trackId,
                                                rowIdx,
                                                wordBaseX + wrapIt.x,
                                                containerW,
                                                isLastWrap && hasTrail ? root.bgSpaceWidth : 0.0
                                            );
                                            for (var p = 0; p < pieceBoxes.length; ++p) {
                                                out.push(pieceBoxes[p]);
                                            }
                                        }
                                        return out;
                                    }

                                    function collectSylWraps() {
                                        const out = [];
                                        for (let k = 0; k < bgSylRepeater.count; ++k) {
                                            const it = bgSylRepeater.itemAt(k);
                                            if (it) out.push(it);
                                        }
                                        return out;
                                    }

                                    Repeater {
                                        id: bgSylRepeater
                                        model: bgGroupRow.modelData.wraps

                                        Column {
                                            id: bgSylWrap
                                            required property var modelData
                                            required property int index

                                            property real flipX: 0
                                            property real flipY: 0
                                            readonly property var pieces: modelData.pieces || []
                                            readonly property string wrapRubyText: modelData.rubyText || ""
                                            readonly property bool showRubyTranslit: root.showTranslit && wrapRubyText.length > 0
                                            readonly property real sylHeight: showRubyTranslit ? root.bgRubyLineHeightPx : root.bgLineHeightPx
                                            spacing: 0
                                            transform: Translate { x: bgSylWrap.flipX; y: bgSylWrap.flipY }

                                            ParallelAnimation {
                                                id: bgSylFlipAnim
                                                NumberAnimation {
                                                    id: bgSylFlipAnimX
                                                    target: bgSylWrap
                                                    property: "flipX"
                                                    to: 0
                                                    duration: 400
                                                    easing.type: Easing.BezierSpline
                                                    easing.bezierCurve: [0.41, 0.0, 0.12, 0.99, 1.0, 1.0]
                                                }
                                                NumberAnimation {
                                                    id: bgSylFlipAnimY
                                                    target: bgSylWrap
                                                    property: "flipY"
                                                    to: 0
                                                    duration: 400
                                                    easing.type: Easing.BezierSpline
                                                    easing.bezierCurve: [0.41, 0.0, 0.12, 0.99, 1.0, 1.0]
                                                }
                                            }

                                            function cancelFlip() {
                                                bgSylFlipAnim.stop();
                                                bgSylWrap.flipX = 0;
                                                bgSylWrap.flipY = 0;
                                            }

                                            function startFlip(dx, dy, durMs) {
                                                const d = durMs > 0 ? durMs : 400;
                                                bgSylFlipAnim.stop();
                                                bgSylWrap.flipX = dx;
                                                bgSylWrap.flipY = dy;
                                                bgSylFlipAnimX.from = dx;
                                                bgSylFlipAnimX.to = 0;
                                                bgSylFlipAnimX.duration = d;
                                                bgSylFlipAnimY.from = dy;
                                                bgSylFlipAnimY.to = 0;
                                                bgSylFlipAnimY.duration = d;
                                                bgSylFlipAnim.start();
                                            }

                                            function collectPieceBoxes(lineIdx, trackId, rowIdx, wrapBaseX, containerW, trailingGap) {
                                                var out = [];
                                                for (var p = 0; p < bgPieceRepeater.count; ++p) {
                                                    var pi = bgPieceRepeater.itemAt(p);
                                                    if (!pi) continue;
                                                    var isLast = (p === bgPieceRepeater.count - 1);
                                                    out.push({
                                                        lineIndex: lineIdx,
                                                        wordIndex: pi.origIdx,
                                                        rowIndex: rowIdx,
                                                        rowX: wrapBaseX + bgLettersRow.x + pi.x,
                                                        width: pi.width,
                                                        wrapWidth: bgSylWrap.width,
                                                        groupWidth: bgLettersRow.width,
                                                        padding: root.bgPadX,
                                                        gapAfter: isLast ? trailingGap : 0.0,
                                                        rowContainerWidth: containerW,
                                                        track: trackId
                                                    });
                                                }
                                                if (trackId === 1 && bgSylWrap.showRubyTranslit && bgPieceRepeater.count > 0) {
                                                    var firstP = bgPieceRepeater.itemAt(0);
                                                    if (firstP) {
                                                        out.push({
                                                            lineIndex: lineIdx,
                                                            wordIndex: firstP.origIdx,
                                                            rowIndex: rowIdx,
                                                            rowX: wrapBaseX + bgRubyText.x,
                                                            width: bgRubyText.width,
                                                            wrapWidth: bgSylWrap.width,
                                                            groupWidth: bgRubyText.width,
                                                            padding: root.bgRubyPadX,
                                                            gapAfter: 0.0,
                                                            rowContainerWidth: containerW,
                                                            track: 4
                                                        });
                                                    }
                                                }
                                                return out;
                                            }

                                            readonly property int wrapMaskState: {
                                                if (!lineRoot.isActive && !lineRoot.isCatchingUp) return 0;
                                                if (!root.assembledData.isWordByWord) return 2;
                                                if (pieces.length === 0) return 0;
                                                var we = lineRoot.findWordEval(1, pieces[0].origIdx);
                                                return we ? we.state : 0;
                                            }

                                            Row {
                                                id: bgLettersRow
                                                spacing: 0

                                                Repeater {
                                                    id: bgPieceRepeater
                                                    model: bgSylWrap.pieces

                                                    Item {
                                                        id: bgSylItem
                                                        required property var modelData
                                                        required property int index

                                                        readonly property var syl: modelData.syl
                                                        readonly property int origIdx: modelData.origIdx
                                                        readonly property var wordEval: lineRoot.findWordEval(1, origIdx)
                                                        readonly property int maskState: {
                                                            if (wordEval) return wordEval.state;
                                                            if (!lineRoot.isActive) return 0;
                                                            return root.assembledData.isWordByWord ? 0 : 2;
                                                        }
                                                        readonly property bool useMaskLayer: (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                                        property bool _wasBright: false
                                                        onMaskStateChanged: {
                                                            if (useMaskLayer && maskState >= 1) _wasBright = true;
                                                            else if (lineRoot.isActive && maskState === 0) _wasBright = false;
                                                        }
                                                        onUseMaskLayerChanged: { if (useMaskLayer) _wasBright = (maskState >= 1); }

                                                        width: bgText.implicitWidth
                                                        height: bgSylWrap.sylHeight
                                                        transform: Translate {
                                                            y: bgSylItem.wordEval ? ((bgSylItem.wordEval.liftEm || 0) * root.fontSizePx * 0.6) : 0
                                                        }

                                                        Item {
                                                            x: -root.bgPadX
                                                            y: -root.bgPadY
                                                            width: bgText.implicitWidth + root.bgPadX * 2
                                                            height: bgSylWrap.sylHeight + root.bgPadY * 2
                                                            layer.enabled: lineRoot.inViewport && bgSylItem.useMaskLayer
                                                            layer.smooth: true
                                                            layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                            layer.effect: ShaderEffect {
                                                                property real uMaskPosX: bgSylItem.wordEval ? bgSylItem.wordEval.maskPosX : 0.0
                                                                property real uItemWidth: bgSylItem.wordEval ? bgSylItem.wordEval.itemWidth : Math.max(1.0, bgText.implicitWidth + root.bgPadX * 2)
                                                                property real uFadeWidth: bgSylItem.wordEval ? bgSylItem.wordEval.fadeWidth : (0.88 * root.fontSizePx * 0.6)
                                                                property real uDimAlpha: bgSylItem.wordEval ? bgSylItem.wordEval.dimAlpha : 0.35
                                                                property real uRtl: (bgSylItem.wordEval && bgSylItem.wordEval.rtl) ? 1.0 : 0.0
                                                                property real uState: bgSylItem.maskState
                                                                fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                            }
                                                            Text {
                                                                id: bgText
                                                                x: root.bgPadX
                                                                y: root.bgPadY
                                                                height: bgSylWrap.sylHeight
                                                                verticalAlignment: Text.AlignVCenter
                                                                text: (bgSylItem.syl.text || "").replace(/\s+$/, "")
                                                                color: root.lyricColor
                                                                font.family: root.fontFamily
                                                                font.pixelSize: Math.round(root.fontSizePx * 0.6)
                                                                font.weight: Font.Bold
                                                                font.features: lineRoot.isRtlLine ? ({}) : ({ "liga": 0 })
                                                                opacity: bgSylItem.useMaskLayer ? 1.0 : (bgSylItem.maskState === 0 ? 0.35 : 1.0)
                                                                Behavior on opacity {
                                                                    enabled: !bgSylItem.useMaskLayer && bgSylItem._wasBright && !lineRoot.isNoFade
                                                                    NumberAnimation {
                                                                        duration: 500
                                                                        easing.type: Easing.BezierSpline
                                                                        easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            Item {
                                                id: bgRubyText
                                                visible: bgSylWrap.showRubyTranslit
                                                readonly property int rubyOrigIdx: bgSylWrap.pieces.length > 0 ? bgSylWrap.pieces[0].origIdx : -1
                                                readonly property var rubyEval: rubyOrigIdx >= 0 ? lineRoot.findWordEval(4, rubyOrigIdx) : null
                                                readonly property int rubyMaskState: {
                                                    if (rubyEval) return rubyEval.state;
                                                    return bgSylWrap.wrapMaskState;
                                                }
                                                readonly property string rubyString: (bgSylWrap.index === bgSylRepeater.count - 1 && bgGroupRow.trailingSpaceWidth > 0)
                                                    ? bgSylWrap.wrapRubyText.replace(/\s+$/, "")
                                                    : bgSylWrap.wrapRubyText
                                                readonly property bool isRubyRtl: root.isRtlString(rubyString)
                                                readonly property bool useRubyMask: bgSylWrap.showRubyTranslit && (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                                property bool _wasBright: false
                                                onRubyMaskStateChanged: {
                                                    if (useRubyMask && rubyMaskState >= 1) _wasBright = true;
                                                    else if (lineRoot.isActive && rubyMaskState === 0) _wasBright = false;
                                                }
                                                onUseRubyMaskChanged: { if (useRubyMask) _wasBright = (rubyMaskState >= 1); }
                                                anchors.right: isRubyRtl ? parent.right : undefined
                                                width: bgRubyTextInner.implicitWidth
                                                height: bgRubyTextInner.implicitHeight

                                                Item {
                                                    x: -root.bgRubyPadX
                                                    y: -root.bgRubyPadY
                                                    width: bgRubyTextInner.implicitWidth + root.bgRubyPadX * 2
                                                    height: bgRubyTextInner.implicitHeight + root.bgRubyPadY * 2
                                                    layer.enabled: lineRoot.inViewport && bgRubyText.useRubyMask
                                                    layer.smooth: true
                                                    layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                    layer.effect: ShaderEffect {
                                                        property real uMaskPosX: bgRubyText.rubyEval ? bgRubyText.rubyEval.maskPosX : 0.0
                                                        property real uItemWidth: bgRubyText.rubyEval ? bgRubyText.rubyEval.itemWidth : Math.max(1.0, bgRubyTextInner.implicitWidth + root.bgRubyPadX * 2)
                                                        property real uFadeWidth: bgRubyText.rubyEval ? bgRubyText.rubyEval.fadeWidth : (0.88 * root.bgRubyFontSizePx)
                                                        property real uDimAlpha: bgRubyText.rubyEval ? bgRubyText.rubyEval.dimAlpha : 0.35
                                                        property real uRtl: (bgRubyText.rubyEval && bgRubyText.rubyEval.rtl) ? 1.0 : (bgRubyText.isRubyRtl ? 1.0 : 0.0)
                                                        property real uState: bgRubyText.rubyMaskState
                                                        fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                    }
                                                    Text {
                                                        id: bgRubyTextInner
                                                        x: root.bgRubyPadX
                                                        y: root.bgRubyPadY
                                                        text: bgRubyText.rubyString
                                                        color: root.lyricColor
                                                        font.family: root.fontFamily
                                                        font.pixelSize: root.bgRubyFontSizePx
                                                        font.weight: Font.Bold
                                                        opacity: bgRubyText.useRubyMask ? 1.0 : (bgRubyText.rubyMaskState === 0 ? 0.35 : 1.0)
                                                        Behavior on opacity {
                                                            enabled: !bgRubyText.useRubyMask && bgRubyText._wasBright && !lineRoot.isNoFade
                                                            NumberAnimation {
                                                                duration: 500
                                                                easing.type: Easing.BezierSpline
                                                                easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Item {
                                        visible: (bgGroupRow.trailingSpaceWidth + bgGroupRow.rtlBreakPad) > 0
                                        width: bgGroupRow.trailingSpaceWidth + bgGroupRow.rtlBreakPad
                                        height: 1
                                    }
                                }
                            }
                        }

                        Repeater {
                            id: bgRtlSubrowRepeater
                            model: lineRoot.bgUseRtlSubrows ? lineRoot.bgRtlSubrowModels : []
                            onItemAdded: Qt.callLater(lineRoot._measureBgRtlSubrowsDeferred)

                            Item {
                                id: bgRtlSubrowItem
                                required property var modelData
                                required property int index

                                readonly property alias subrowFlow: bgRtlSubrowFlow
                                readonly property alias subrowRepeater: bgRtlSubrowWordRepeater
                                readonly property real topPad: Math.round(root.bgRubyFontSizePx * 0.1)
                                readonly property real bottomPad: modelData.isLast ? 0 : Math.round(root.bgRubyFontSizePx * 0.25)

                                x: 0
                                y: modelData.rowY + modelData.rowH
                                width: bgVocalStack.width
                                height: bgRtlSubrowFlow.implicitHeight + topPad + bottomPad
                                opacity: 0.8
                                onHeightChanged: Qt.callLater(lineRoot._measureBgRtlSubrowsDeferred)

                                Flow {
                                    id: bgRtlSubrowFlow
                                    width: parent.width
                                    y: bgRtlSubrowItem.topPad
                                    layoutDirection: lineRoot.bgStandaloneTranslitIsRtl ? Qt.RightToLeft : Qt.LeftToRight
                                    spacing: 0

                                    Repeater {
                                        id: bgRtlSubrowWordRepeater
                                        model: bgRtlSubrowItem.modelData.groups

                                        Row {
                                            id: bgRtlSubWordRow
                                            required property var modelData
                                            required property int index

                                            property real rowShiftX: 0
                                            readonly property real trailingSpaceWidth: modelData.hasTrailingSpace ? root.bgTrSpaceWidth : 0
                                            spacing: 0
                                            transform: Translate { x: bgRtlSubWordRow.rowShiftX }

                                            function collectSyllableBoxes(lineIdx, trackId, rowIdx, wordBaseX, containerW) {
                                                var out = [];
                                                for (var k = 0; k < bgRtlSubSylRepeater.count; ++k) {
                                                    var si = bgRtlSubSylRepeater.itemAt(k);
                                                    if (!si) continue;
                                                    var isLast = (k === bgRtlSubSylRepeater.count - 1);
                                                    out.push({
                                                        lineIndex: lineIdx,
                                                        wordIndex: si.origIdx,
                                                        rowIndex: rowIdx,
                                                        rowX: wordBaseX + si.x,
                                                        width: si.width,
                                                        padding: root.bgRubyPadX,
                                                        gapAfter: (isLast && bgRtlSubWordRow.modelData.hasTrailingSpace) ? root.bgTrSpaceWidth : 0.0,
                                                        rowContainerWidth: containerW,
                                                        track: trackId
                                                    });
                                                }
                                                return out;
                                            }

                                            Repeater {
                                                id: bgRtlSubSylRepeater
                                                model: bgRtlSubWordRow.modelData.items

                                                Item {
                                                    id: bgRtlSubSylItem
                                                    required property var modelData
                                                    required property int index

                                                    readonly property var syl: modelData.syl
                                                    readonly property int origIdx: modelData.origIdx
                                                    readonly property var wordEval: lineRoot.findWordEval(5, origIdx)
                                                    readonly property int maskState: {
                                                        if (wordEval) return wordEval.state;
                                                        if (!lineRoot.isActive) return 0;
                                                        return root.assembledData.isWordByWord ? 0 : 2;
                                                    }
                                                    readonly property bool useMaskLayer: (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                                    property bool _wasBright: false
                                                    onMaskStateChanged: {
                                                        if (useMaskLayer && maskState >= 1) _wasBright = true;
                                                        else if (lineRoot.isActive && maskState === 0) _wasBright = false;
                                                    }
                                                    onUseMaskLayerChanged: {
                                                        if (useMaskLayer) _wasBright = (maskState >= 1);
                                                    }

                                                    width: bgRtlSubSylText.implicitWidth
                                                    height: root.bgRubyLineHeightPx

                                                    Item {
                                                        x: -root.bgRubyPadX
                                                        y: -root.bgRubyPadY
                                                        width: bgRtlSubSylText.implicitWidth + root.bgRubyPadX * 2
                                                        height: root.bgRubyLineHeightPx + root.bgRubyPadY * 2
                                                        layer.enabled: lineRoot.inViewport && bgRtlSubSylItem.useMaskLayer
                                                        layer.smooth: true
                                                        layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                        layer.effect: ShaderEffect {
                                                            property variant src
                                                            property real maskPosX: bgRtlSubSylItem.wordEval ? bgRtlSubSylItem.wordEval.maskPosX : 0.0
                                                            property real itemWidth: Math.max(1.0, bgRtlSubSylText.implicitWidth + root.bgRubyPadX * 2)
                                                            property real fadeWidth: bgRtlSubSylItem.wordEval ? bgRtlSubSylItem.wordEval.fadeWidth : Math.max(1.0, 0.88 * root.fontSizePx)
                                                            property real dimAlpha: bgRtlSubSylItem.wordEval ? bgRtlSubSylItem.wordEval.dimAlpha : 0.35
                                                            property real maskState: bgRtlSubSylItem.maskState
                                                            property real rtl: (bgRtlSubSylItem.wordEval && bgRtlSubSylItem.wordEval.rtl) ? 1.0 : 0.0
                                                            fragmentShader: root.sweepShaderUrl
                                                        }
                                                        Text {
                                                            id: bgRtlSubSylText
                                                            x: root.bgRubyPadX
                                                            y: root.bgRubyPadY
                                                            text: bgRtlSubSylItem.syl.text || ""
                                                            color: root.lyricColor
                                                            opacity: bgRtlSubSylItem.useMaskLayer ? 1.0 : (bgRtlSubSylItem.maskState === 0 ? 0.35 : 1.0)
                                                            Behavior on opacity {
                                                                enabled: !bgRtlSubSylItem.useMaskLayer && bgRtlSubSylItem._wasBright && !lineRoot.isNoFade
                                                                NumberAnimation {
                                                                    duration: 500
                                                                    easing.type: Easing.BezierSpline
                                                                    easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                                }
                                                            }
                                                            font.family: root.fontFamily
                                                            font.pixelSize: root.bgRubyFontSizePx
                                                            font.weight: Font.Bold
                                                            font.features: lineRoot.bgStandaloneTranslitIsRtl ? ({}) : ({ "liga": 0 })
                                                            lineHeightMode: Text.FixedHeight
                                                            lineHeight: root.bgRubyLineHeightPx
                                                            verticalAlignment: Text.AlignVCenter
                                                            renderType: Text.QtRendering
                                                        }
                                                    }
                                                }
                                            }

                                            Item {
                                                visible: bgRtlSubWordRow.trailingSpaceWidth > 0
                                                width: bgRtlSubWordRow.trailingSpaceWidth
                                                height: 1
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        }

                        Flow {
                            id: bgTranslitFlow
                            visible: !lineRoot.bgUseRtlSubrows && root.showTranslit && !root.replaceWithRomanization && lineRoot.bgStandaloneTranslitGroups.length > 0
                            width: parent.width
                            topPadding: Math.round(root.fontSizePx * 0.12)
                            opacity: 0.8
                            layoutDirection: lineRoot.bgStandaloneTranslitIsRtl ? Qt.RightToLeft : Qt.LeftToRight
                            spacing: 0

                            Repeater {
                                id: bgTranslitRepeater
                                model: lineRoot.bgStandaloneTranslitGroups

                                Row {
                                    id: bgTrWordRow
                                    required property var modelData
                                    required property int index

                                    property real rowShiftX: 0
                                    readonly property real trailingSpaceWidth: modelData.hasTrailingSpace ? root.bgTrSpaceWidth : 0
                                    spacing: 0
                                    transform: Translate { x: bgTrWordRow.rowShiftX }

                                    function collectSyllableBoxes(lineIdx, trackId, rowIdx, wordBaseX, containerW) {
                                        var out = [];
                                        for (var k = 0; k < bgTrSylRepeater.count; ++k) {
                                            var si = bgTrSylRepeater.itemAt(k);
                                            if (!si) continue;
                                            var isLast = (k === bgTrSylRepeater.count - 1);
                                            out.push({
                                                lineIndex: lineIdx,
                                                wordIndex: si.origIdx,
                                                rowIndex: rowIdx,
                                                rowX: wordBaseX + si.x,
                                                width: si.width,
                                                padding: root.bgRubyPadX,
                                                gapAfter: (isLast && bgTrWordRow.modelData.hasTrailingSpace) ? root.bgTrSpaceWidth : 0.0,
                                                rowContainerWidth: containerW,
                                                track: trackId
                                            });
                                        }
                                        return out;
                                    }

                                    Repeater {
                                        id: bgTrSylRepeater
                                        model: bgTrWordRow.modelData.items

                                        Item {
                                            id: bgTrSylItem
                                            required property var modelData
                                            required property int index

                                            readonly property var syl: modelData.syl
                                            readonly property int origIdx: modelData.origIdx
                                            readonly property var wordEval: lineRoot.findWordEval(5, origIdx)
                                            readonly property int maskState: {
                                                if (wordEval) return wordEval.state;
                                                if (!lineRoot.isActive) return 0;
                                                return root.assembledData.isWordByWord ? 0 : 2;
                                            }
                                            readonly property bool useMaskLayer: (lineRoot.isActive || lineRoot.isCatchingUp) && root.assembledData.isWordByWord && !root.isPlainTextMode
                                            property bool _wasBright: false
                                            onMaskStateChanged: {
                                                if (useMaskLayer && maskState >= 1) _wasBright = true;
                                                else if (lineRoot.isActive && maskState === 0) _wasBright = false;
                                            }
                                            onUseMaskLayerChanged: { if (useMaskLayer) _wasBright = (maskState >= 1); }

                                            width: bgTrSylText.implicitWidth
                                            height: Math.round(root.bgRubyFontSizePx * 1.25)

                                            Item {
                                                x: -root.bgRubyPadX
                                                y: -root.bgRubyPadY
                                                width: bgTrSylText.implicitWidth + root.bgRubyPadX * 2
                                                height: Math.round(root.bgRubyFontSizePx * 1.25) + root.bgRubyPadY * 2
                                                layer.enabled: lineRoot.inViewport && bgTrSylItem.useMaskLayer
                                                layer.smooth: true
                                                layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * root.dpr)), Math.max(1, Math.ceil(height * root.dpr)))
                                                layer.effect: ShaderEffect {
                                                    property real uMaskPosX: bgTrSylItem.wordEval ? bgTrSylItem.wordEval.maskPosX : 0.0
                                                    property real uItemWidth: bgTrSylItem.wordEval ? bgTrSylItem.wordEval.itemWidth : Math.max(1.0, bgTrSylText.implicitWidth + root.bgRubyPadX * 2)
                                                    property real uFadeWidth: bgTrSylItem.wordEval ? bgTrSylItem.wordEval.fadeWidth : (0.88 * root.bgRubyFontSizePx)
                                                    property real uDimAlpha: bgTrSylItem.wordEval ? bgTrSylItem.wordEval.dimAlpha : 0.35
                                                    property real uRtl: (bgTrSylItem.wordEval && bgTrSylItem.wordEval.rtl) ? 1.0 : 0.0
                                                    property real uState: bgTrSylItem.maskState
                                                    fragmentShader: "qrc:/amuseic_lyrics/shaders/syllable_mask.frag.qsb"
                                                }
                                                Text {
                                                    id: bgTrSylText
                                                    x: root.bgRubyPadX
                                                    y: root.bgRubyPadY
                                                    height: Math.round(root.bgRubyFontSizePx * 1.25)
                                                    verticalAlignment: Text.AlignVCenter
                                                    text: (bgTrSylItem.index === bgTrSylRepeater.count - 1 && bgTrWordRow.trailingSpaceWidth > 0)
                                                        ? (bgTrSylItem.syl.text || "").replace(/\s+$/, "")
                                                        : (bgTrSylItem.syl.text || "")
                                                    color: root.lyricColor
                                                    font.family: root.fontFamily
                                                    font.pixelSize: root.bgRubyFontSizePx
                                                    font.weight: Font.Bold
                                                    font.features: lineRoot.bgStandaloneTranslitIsRtl ? ({}) : ({ "liga": 0 })
                                                    opacity: bgTrSylItem.useMaskLayer ? 1.0 : (bgTrSylItem.maskState === 0 ? 0.35 : 1.0)
                                                    Behavior on opacity {
                                                        enabled: !bgTrSylItem.useMaskLayer && bgTrSylItem._wasBright && !lineRoot.isNoFade
                                                        NumberAnimation {
                                                            duration: 500
                                                            easing.type: Easing.BezierSpline
                                                            easing.bezierCurve: [0.25, 0.1, 0.25, 1.0, 1.0, 1.0]
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Item {
                                        visible: bgTrWordRow.trailingSpaceWidth > 0
                                        width: bgTrWordRow.trailingSpaceWidth
                                        height: 1
                                    }
                                }
                            }
                        }

                        Text {
                            id: bgRomanizedFallback
                            visible: root.showTranslit && !root.replaceWithRomanization && !lineRoot.hasInlineBgTranslit && lineRoot.bgStandaloneTranslitSyls.length === 0 && !!(modelData.bgRomanizedText && modelData.bgRomanizedText.length > 0)
                            width: parent.width
                            topPadding: Math.round(root.fontSizePx * 0.12)
                            text: modelData.bgRomanizedText || ""
                            color: root.lyricColor
                            opacity: 0.72
                            font.family: root.fontFamily
                            font.pixelSize: root.bgRubyFontSizePx
                            font.weight: Font.Bold
                            wrapMode: Text.WordWrap
                            horizontalAlignment: lineRoot.resolveSubtextAlign(text, true)
                        }
                        }
                        }
                    }

                }
            }


        }

        Repeater {
            id: gapOverlayRepeater
            model: root.isPlainTextMode ? [] : (root.assembledData.lines || [])

            Item {
                id: gapOverlayItem
                required property var modelData
                required property int index

                readonly property bool isGapLine: !!modelData.isGap
                property var evalState: null
                Component.onCompleted: {
                    if (isGapLine) {
                        const initial = root.lineEvalAt(index);
                        if (initial) evalState = initial;
                    }
                }
                readonly property bool isActive: evalState ? !!evalState.isActive : false
                readonly property bool isGapOpen: evalState ? !!evalState.isGapOpen : false
                readonly property var lineItem: (isGapLine && index >= 0 && index < lineRepeater.count) ? lineRepeater.itemAt(index) : null
                readonly property bool isRightAligned: modelData.singerSide === "singer-right"
                readonly property bool isRtlLine: !!modelData.isRtl
                readonly property bool isMixedDual: !!root.assembledData.isMixedDirection && !!root.assembledData.isDualSide
                readonly property bool originIsRight: (isRightAligned && !isRtlLine)
                    || (isRtlLine && !isRightAligned && !isMixedDual)
                    || (isMixedDual && isRtlLine && isRightAligned)
                readonly property real dualPadLeft: lineItem ? lineItem.dualPadLeft : 0
                readonly property real dualPadRight: lineItem ? lineItem.dualPadRight : 0

                visible: isGapLine && (isActive
                    || (evalState && evalState.gapEndedScale !== undefined && evalState.gapEndedScale > 0.001))
                x: 0
                y: linesColumn.y + (lineItem ? ((isGapOpen || lineItem._lastGapY <= 0) ? lineItem.y : lineItem._lastGapY) : 0)
                width: linesColumn.width
                height: Math.round(root.fontSizePx * 1.8)
                opacity: evalState && evalState.gapOpacity !== undefined ? evalState.gapOpacity : 0.0
                z: 2
                transform: Translate {
                    y: gapOverlayItem.visible
                        ? ((gapOverlayItem.evalState ? (gapOverlayItem.evalState.scrollTranslateY || 0) : 0)
                            + (gapOverlayItem.lineItem ? gapOverlayItem.lineItem._flipTranslateY : 0))
                        : 0
                }

                Row {
                    id: gapDotsRow
                    y: Math.round(root.fontSizePx * 0.4) + Math.round((gapOverlayItem.height - height) * 0.25)
                    anchors.left: gapOverlayItem.originIsRight ? undefined : parent.left
                    anchors.right: gapOverlayItem.originIsRight ? parent.right : undefined
                    anchors.leftMargin: Math.round(root.fontSizePx * 0.5) + gapOverlayItem.dualPadLeft
                    anchors.rightMargin: Math.round(root.fontSizePx * 0.5) + gapOverlayItem.dualPadRight
                    spacing: Math.round(root.fontSizePx * 0.2)
                    transformOrigin: Item.Center
                    scale: gapOverlayItem.isActive
                        ? (gapOverlayItem.evalState ? (gapOverlayItem.evalState.gapLoopScale || 1.0) : 1.0)
                        : (gapOverlayItem.evalState ? (gapOverlayItem.evalState.gapEndedScale !== undefined ? gapOverlayItem.evalState.gapEndedScale : 0.0) : 0.0)

                    Repeater {
                        model: 3
                        Item {
                            required property int index
                            readonly property real dotAlpha: (gapOverlayItem.evalState && gapOverlayItem.evalState.gapDotAlphas && index < gapOverlayItem.evalState.gapDotAlphas.length)
                                ? gapOverlayItem.evalState.gapDotAlphas[index] : 0.35
                            readonly property real dotScale: (gapOverlayItem.evalState && gapOverlayItem.evalState.gapDotScales && index < gapOverlayItem.evalState.gapDotScales.length)
                                ? gapOverlayItem.evalState.gapDotScales[index] : 1.0
                            width: Math.round(root.fontSizePx * 0.4)
                            height: width
                            scale: dotScale

                            Rectangle {
                                anchors.fill: parent
                                radius: width * 0.5
                                color: root.lyricColor
                                opacity: 0x55 / 255
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: width * 0.5
                                color: root.lyricColor
                                opacity: Math.max(0.0, Math.min(1.0, (parent.dotAlpha - 0.35) / 0.65))
                            }
                        }
                    }
                }
            }
        }
    }

    Item {
        id: emptyStateLayer
        anchors.fill: parent
        readonly property bool isLoading: !!(root.lyricsBridge && root.lyricsBridge.loading)
        visible: isLoading || (root.isPlainTextMode ? root.plainTextFull.length === 0 : lineRepeater.count === 0)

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
                        color: root.lyricColor
                        readonly property int dist: (appleSpinner.activeSpoke - parent.index + 12) % 12
                        opacity: Math.max(0.18, 1.0 - dist * 0.085)
                    }
                }
            }
        }

        Text {
            id: notFoundText
            anchors.centerIn: parent
            visible: !emptyStateLayer.isLoading
            width: Math.min(parent.width - 48, 360)
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: (root.lyricsBridge && root.lyricsBridge.error_message && root.lyricsBridge.error_message.length > 0)
                ? root.lyricsBridge.error_message
                : root.lyricsNotAvailableLabel
            font.family: root.fontFamily
            font.pixelSize: 20
            font.weight: Font.DemiBold
            color: root.lyricColor
            property real _fadeY: 0
            opacity: 0.55
            transform: Translate { y: notFoundText._fadeY }

            onVisibleChanged: {
                if (visible) {
                    notFoundFadeIn.restart();
                }
            }

            ParallelAnimation {
                id: notFoundFadeIn
                NumberAnimation {
                    target: notFoundText
                    property: "opacity"
                    from: 0.0
                    to: 0.55
                    duration: 450
                    easing.type: Easing.OutQuad
                }
                NumberAnimation {
                    target: notFoundText
                    property: "_fadeY"
                    from: 12
                    to: 0
                    duration: 450
                    easing.type: Easing.OutQuad
                }
            }
        }
    }

    Rectangle {
        id: lyricsToast
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Math.round(root.fontSizePx * 5)
        visible: opacity > 0.01
        opacity: root._toastVisible ? 1.0 : 0.0
        width: toastLabel.implicitWidth + 28
        height: toastLabel.implicitHeight + 14
        radius: 6
        color: "#eb1e1e1e"
        border.width: 1
        border.color: "#1affffff"
        z: 30
        property real _slideY: root._toastVisible ? 0 : 6
        transform: Translate { y: lyricsToast._slideY }

        Behavior on opacity {
            NumberAnimation {
                duration: root._toastVisible ? 200 : 250
                easing.type: root._toastVisible ? Easing.OutQuad : Easing.InOutQuad
            }
        }
        Behavior on _slideY {
            NumberAnimation {
                duration: root._toastVisible ? 200 : 250
                easing.type: root._toastVisible ? Easing.OutQuad : Easing.InOutQuad
            }
        }

        Text {
            id: toastLabel
            anchors.centerIn: parent
            text: root._toastText
            color: "#e6ffffff"
            font.family: root.fontFamily
            font.pixelSize: 12
            font.weight: Font.Medium
        }
    }
}
