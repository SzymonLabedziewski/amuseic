import QtQuick
import com.amuseic.lyrics 1.0

Item {
    id: root

    property string rendererId: "youly"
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

    readonly property real userOffsetMs: rendererLoader.item ? rendererLoader.item.userOffsetMs : 0
    property bool userScrolling: false

    signal seekRequested(real timeMs)
    signal seekToMs(int targetMs)

    onUserScrollingChanged: {
        if (rendererLoader.item && rendererLoader.item.userScrolling !== userScrolling) {
            rendererLoader.item.userScrolling = userScrolling;
        }
    }

    function showToast(msg) {
        if (rendererLoader.item && typeof rendererLoader.item.showToast === "function") {
            rendererLoader.item.showToast(msg);
        }
    }

    function adjustUserOffsetMs(valueMs, isAbsolute) {
        if (rendererLoader.item && typeof rendererLoader.item.adjustUserOffsetMs === "function") {
            rendererLoader.item.adjustUserOffsetMs(valueMs, isAbsolute);
        }
    }

    function forceScrollToActive() {
        if (rendererLoader.item && typeof rendererLoader.item.forceScrollToActive === "function") {
            rendererLoader.item.forceScrollToActive();
        }
    }

    Loader {
        id: rendererLoader
        anchors.fill: parent
        sourceComponent: root.rendererId === "yourLyrics" ? yourLyricsComponent : youLyComponent
    }

    Component {
        id: youLyComponent
        YouLyLyricsView {
            anchors.fill: parent
            playerBridge: root.playerBridge
            lyricsBridge: root.lyricsBridge
            fullscreenMode: root.fullscreenMode
            defaultLyricColor: root.defaultLyricColor
            active: root.active
            offscreenFrameHost: root.offscreenFrameHost
            baseFontSize: root.baseFontSize
            blurInactiveEnabled: root.blurInactiveEnabled
            relaxScroll: root.relaxScroll
            replaceWithRomanization: root.replaceWithRomanization
            writtenByLabel: root.writtenByLabel
            providedByLabel: root.providedByLabel
            syncedByLabel: root.syncedByLabel
            lyricsNotAvailableLabel: root.lyricsNotAvailableLabel
            timingResetToastText: root.timingResetToastText
            timingOffsetToastTemplate: root.timingOffsetToastTemplate
            onSeekRequested: (t) => root.seekRequested(t)
            onSeekToMs: (ms) => root.seekToMs(ms)
        }
    }

    Component {
        id: yourLyricsComponent
        YourLyricsView {
            anchors.fill: parent
            playerBridge: root.playerBridge
            lyricsBridge: root.lyricsBridge
            fullscreenMode: root.fullscreenMode
            defaultLyricColor: root.defaultLyricColor
            active: root.active
            offscreenFrameHost: root.offscreenFrameHost
            baseFontSize: root.baseFontSize
            blurInactiveEnabled: root.blurInactiveEnabled
            relaxScroll: root.relaxScroll
            compactPronunciation: root.compactPronunciation
            pronounceLatinWords: root.pronounceLatinWords
            replaceWithRomanization: root.replaceWithRomanization
            writtenByLabel: root.writtenByLabel
            providedByLabel: root.providedByLabel
            syncedByLabel: root.syncedByLabel
            lyricsNotAvailableLabel: root.lyricsNotAvailableLabel
            timingResetToastText: root.timingResetToastText
            timingOffsetToastTemplate: root.timingOffsetToastTemplate
            onSeekRequested: (t) => root.seekRequested(t)
            onSeekToMs: (ms) => root.seekToMs(ms)
        }
    }
}
