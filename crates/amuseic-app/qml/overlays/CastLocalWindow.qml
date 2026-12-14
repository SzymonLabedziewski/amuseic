import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "../singletons"
import "../components"
import "../js/MediaFormat.js" as MediaFormat
import com.amuseic.lyrics 1.0
import com.amuseic.rhi 1.0

Window {
    id: win
    width: 1280
    height: 720
    minimumWidth: 640
    minimumHeight: 360
    visible: true
    color: "#0e0e14"
    title: Strings.t("Amuseic.Cast.WindowTitle")

    property var playerBridge: null
    property var lyricsBridge: null

    signal closedByUser()

    function highResArt(url) { return MediaFormat.highResArt(url) }

    function formatTime(ms) { return MediaFormat.formatTime(ms) }

    readonly property string artworkUrl: highResArt(playerBridge ? (playerBridge.track_artwork_url || "") : "")
    readonly property string artworkVideoUrl: playerBridge ? (playerBridge.track_artwork_video_url || "") : ""
    readonly property string trackTitle: playerBridge ? (playerBridge.track_title || "AMuseic") : "AMuseic"
    readonly property string trackArtist: playerBridge ? (playerBridge.track_artist || "") : ""
    readonly property string trackAlbum: playerBridge ? (playerBridge.track_album || "") : ""
    readonly property bool isPlaying: playerBridge ? playerBridge.is_playing : false
    readonly property bool hasLyrics: lyricsBridge ? lyricsBridge.has_lyrics : false
    readonly property int posMs: playerBridge ? playerBridge.position_ms : 0
    readonly property int durMs: playerBridge ? playerBridge.duration_ms : 0
    readonly property bool isLiveStream: playerBridge ? (playerBridge.track_kind === "stations" && durMs <= 0) : false
    readonly property real progressFrac: Math.max(0.0, Math.min(1.0, playerBridge ? playerBridge.progress : 0.0))
    readonly property string badgeText: playerBridge ? (playerBridge.audio_badge || "") : ""
    readonly property bool isLossless: badgeText === "Lossless" || badgeText === "Hi-Res Lossless"
    readonly property bool isDolby: badgeText.toLowerCase().indexOf("dolby") !== -1
    readonly property bool isSingBadge: badgeText === "Sing"

    function toggleFullscreen() {
        if (win.visibility === Window.FullScreen) {
            win.showNormal()
        } else {
            win.showFullScreen()
        }
    }

    onClosing: (close) => {
        close.accepted = true
        win.closedByUser()
    }

    // @slot CastLocalWindow playerBridge=win.playerBridge
    Item {
        id: rootFocus
        anchors.fill: parent
        focus: true

        Keys.onPressed: (event) => {
            if (event.key === Qt.Key_F11) {
                win.toggleFullscreen()
                event.accepted = true
            } else if (event.key === Qt.Key_Escape && win.visibility === Window.FullScreen) {
                win.showNormal()
                event.accepted = true
            }
        }

        Item {
            id: localBackdropLayer
            anchors.fill: parent

            Rectangle {
                anchors.fill: parent
                color: "#0e0e14"
            }

            YouLyDynamicBkg {
                anchors.fill: parent
                artworkUrl: win.artworkUrl
                active: win.visible
                playing: active
                pinchEnabled: win.hasLyrics
                reducedMotion: !win.visible || Theme.reducedMotion
            }
        }

        ShaderEffectSource {
            id: localBgSource
            anchors.fill: parent
            z: 0
            sourceItem: localBackdropLayer
            live: win.visible
            hideSource: true
            visible: win.visible
            smooth: true
        }

        MouseArea {
            anchors.fill: parent
            z: 1
            onDoubleClicked: win.toggleFullscreen()
        }

        Item {
            id: localLyricsPane
            visible: opacity > 0.01
            opacity: win.hasLyrics ? 1.0 : 0.0
            Behavior on opacity { NumberAnimation { duration: Theme.reducedMotion ? 0 : 220; easing.type: Easing.OutCubic } }
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.leftMargin: Math.round(win.width * 0.46)
            anchors.right: parent.right
            z: 2
            layer.enabled: visible && win.visible && Theme.lyricsRenderer !== "yourLyrics"
            layer.smooth: true
            layer.effect: ShaderEffect {
                property variant bgSource: localBgSource
                property real uEdgeFade: 1.0
                property vector4d uRect: Qt.vector4d(
                    localLyricsPane.x / Math.max(1, win.width),
                    0.0,
                    localLyricsPane.width / Math.max(1, win.width),
                    1.0
                )
                fragmentShader: "qrc:/shaders/plus_lighter.frag.qsb"
            }

            LyricsView {
                rendererId: Theme.lyricsRenderer
                anchors.fill: parent
                anchors.rightMargin: Math.max(24, Math.round(win.width * 0.10 * 0.55))
                playerBridge: win.playerBridge
                lyricsBridge: win.lyricsBridge
                fullscreenMode: true
                active: win.visible && win.hasLyrics
                baseFontSize: Math.max(24, Math.min(64, Math.round(42 * Math.max(0.7, Math.min(1.4, win.width / 1280.0)))))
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
            }
        }

        Item {
            id: localMainArea
            anchors.fill: parent
            anchors.topMargin: 48
            anchors.bottomMargin: 28
            anchors.leftMargin: Math.max(28, Math.round(parent.width * 0.055))
            anchors.rightMargin: Math.max(28, Math.round(parent.width * 0.055))
            z: 3

            readonly property real controlsColWidth: Math.min(420, win.hasLyrics ? Math.round(width * 0.37) : Math.min(440, width - 32))

            Item {
                id: localLeftPlayerCol
                width: localMainArea.controlsColWidth
                height: localPlayerStack.implicitHeight
                x: win.hasLyrics
                    ? Math.max(0, Math.round((localMainArea.width * 0.43 - width) * 0.5))
                    : Math.round((localMainArea.width - width) * 0.5)
                anchors.verticalCenter: parent.verticalCenter

                Behavior on x {
                    enabled: !Theme.reducedMotion
                    SpringAnimation { spring: 3.4; damping: 0.28; epsilon: 0.25 }
                }

                ColumnLayout {
                    id: localPlayerStack
                    width: parent.width
                    spacing: 12

                    Item {
                        Layout.alignment: Qt.AlignHCenter
                        readonly property real side: Math.min(parent.width, Math.max(200, localMainArea.height - 160))
                        Layout.preferredWidth: side
                        Layout.preferredHeight: side
                        scale: win.isPlaying ? 1.0 : 0.93
                        Behavior on scale {
                            enabled: !Theme.reducedMotion
                            SpringAnimation { spring: Theme.springGentle; damping: Theme.dampingGentle }
                        }

                        RectShadow {
                            radius: 12
                            offsetY: 18
                            blur: 32
                            spread: -8
                            color: "#80000000"
                        }

                        ArtworkImage {
                            anchors.fill: parent
                            cornerRadius: 12
                            lazyLoad: false
                            sourceUrl: win.artworkUrl
                            videoUrl: win.artworkVideoUrl
                            pauseForFullScreenModal: false
                            forceAnimation: win.visible
                            paused: !win.visible
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: 6
                        spacing: 3

                        Text {
                            Layout.fillWidth: true
                            text: win.trackTitle
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: 19
                            font.weight: Font.Bold
                            color: "#ebffffff"
                        }

                        Row {
                            Layout.fillWidth: true
                            spacing: 0
                            clip: true

                            Text {
                                visible: win.trackArtist.length > 0
                                text: win.trackArtist
                                font.family: Typography.fontFamily
                                font.pixelSize: 15
                                font.weight: Font.Medium
                                color: "#99ffffff"
                            }

                            Text {
                                visible: win.trackArtist.length > 0 && win.trackAlbum.length > 0
                                text: " — "
                                font.family: Typography.fontFamily
                                font.pixelSize: 15
                                color: "#70ffffff"
                            }

                            Text {
                                visible: win.trackAlbum.length > 0
                                text: win.trackAlbum
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: 15
                                color: "#88ffffff"
                            }
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        Item {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 16

                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                height: 5
                                radius: height / 2
                                color: "#38ffffff"

                                Rectangle {
                                    width: win.isLiveStream ? parent.width : (parent.width * win.progressFrac)
                                    height: parent.height
                                    radius: height / 2
                                    color: "#ebffffff"
                                }
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 18

                            RowLayout {
                                anchors.fill: parent

                                Text {
                                    text: win.isLiveStream
                                        ? Strings.t("ASE.Web.Music.MediaComponents.Common.Badge.Live")
                                        : win.formatTime(win.posMs)
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                    font.features: ({ "tnum": 1 })
                                    color: "#99ffffff"
                                }

                                Item { Layout.fillWidth: true }

                                Text {
                                    text: win.isLiveStream
                                        ? "Apple Music Radio"
                                        : (win.durMs > 0 ? ("-" + win.formatTime(Math.max(0, win.durMs - win.posMs))) : "0:00")
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                    font.features: ({ "tnum": 1 })
                                    color: "#99ffffff"
                                }
                            }

                            RowLayout {
                                visible: win.badgeText.length > 0 && !win.isLiveStream
                                anchors.centerIn: parent
                                spacing: 4

                                SvgIcon {
                                    visible: win.isLossless || win.isDolby
                                    Layout.preferredWidth: 14
                                    Layout.preferredHeight: win.isDolby ? 10 : 9
                                    iconWidth: 14
                                    iconHeight: win.isDolby ? 10 : 9
                                    source: win.isDolby ? "qrc:/icons/dolby.svg" : "qrc:/icons/lossless.svg"
                                    iconColor: "#ccffffff"
                                }

                                Text {
                                    text: win.badgeText
                                    font.family: Typography.fontFamily
                                    font.pixelSize: win.isSingBadge ? 11 : 10
                                    font.weight: Font.DemiBold
                                    color: "#ccffffff"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
