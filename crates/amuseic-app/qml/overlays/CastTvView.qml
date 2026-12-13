import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"
import "../js/MediaFormat.js" as MediaFormat
import com.amuseic.lyrics 1.0
import com.amuseic.rhi 1.0

// @slot CastTvView playerBridge=tvWin.playerBridge
Item {
    id: tvWin
    width: Theme.castTvWidth
    height: Theme.castTvHeight
    readonly property real uiScale: width / 1280.0
    x: -4000
    y: -4000
    z: -1000
    visible: true
    opacity: 1.0

    property var playerBridge: null
    property var lyricsBridge: null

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

    CastTvEncoder {
        id: tvEncoder
        active: tvWin.visible && tvWin.playerBridge && (tvWin.playerBridge.cast_connecting || tvWin.playerBridge.cast_tv_visuals_active)
        targetItem: tvCanvas
        captureWidth: Theme.castTvWidth
        captureHeight: Theme.castTvHeight
        fps: Theme.castTvFps
    }

    Item {
        id: tvCanvas
        x: 0
        y: 0
        width: tvWin.width
        height: tvWin.height

        Item {
            id: tvBackdropLayer
            anchors.fill: parent

            Rectangle {
                anchors.fill: parent
                color: "#0e0e14"
            }

            YouLyDynamicBkg {
                anchors.fill: parent
                artworkUrl: tvWin.artworkUrl
                active: tvWin.visible && tvWin.hasLyrics
                playing: active
                pinchEnabled: tvWin.hasLyrics
                reducedMotion: !tvWin.visible || Theme.reducedMotion
            }
        }

        ShaderEffectSource {
            id: tvBgSource
            anchors.fill: parent
            z: 0
            sourceItem: tvBackdropLayer
            textureSize: Qt.size(tvWin.width, tvWin.height)
            live: tvWin.visible
            hideSource: true
            visible: tvWin.visible
            smooth: true
        }

        Item {
            id: tvLyricsPane
            visible: opacity > 0.01
            opacity: tvWin.hasLyrics ? 1.0 : 0.0
            Behavior on opacity { NumberAnimation { duration: Theme.reducedMotion ? 0 : 220; easing.type: Easing.OutCubic } }
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.leftMargin: Math.round(tvCanvas.width * 0.46)
            anchors.right: parent.right
            z: 2
            layer.enabled: visible && tvWin.visible && Theme.lyricsRenderer !== "yourLyrics"
            layer.smooth: true
            layer.textureSize: Qt.size(Math.max(1, Math.round(width)), Math.max(1, Math.round(height)))
            layer.effect: ShaderEffect {
                property variant bgSource: tvBgSource
                property real uEdgeFade: 1.0
                property vector4d uRect: Qt.vector4d(
                    tvLyricsPane.x / Math.max(1, tvCanvas.width),
                    0.0,
                    tvLyricsPane.width / Math.max(1, tvCanvas.width),
                    1.0
                )
                fragmentShader: "qrc:/shaders/plus_lighter.frag.qsb"
            }

            LyricsView {
                rendererId: Theme.lyricsRenderer
                anchors.fill: parent
                anchors.rightMargin: Math.max(24, Math.round(tvCanvas.width * 0.10 * 0.55))
                playerBridge: tvWin.playerBridge
                lyricsBridge: tvWin.lyricsBridge
                fullscreenMode: true
                active: tvWin.visible
                offscreenFrameHost: tvEncoder
                baseFontSize: Math.round(42 * tvWin.uiScale)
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
            id: tvMainArea
            anchors.fill: parent
            anchors.topMargin: Math.round(48 * tvWin.uiScale)
            anchors.bottomMargin: Math.round(28 * tvWin.uiScale)
            anchors.leftMargin: Math.max(28, Math.round(parent.width * 0.055))
            anchors.rightMargin: Math.max(28, Math.round(parent.width * 0.055))
            z: 3

            readonly property real controlsColWidth: Math.min(Math.round(420 * tvWin.uiScale), tvWin.hasLyrics ? Math.round(width * 0.37) : Math.min(Math.round(440 * tvWin.uiScale), width - 32))

            Item {
                id: tvLeftPlayerCol
                width: tvMainArea.controlsColWidth
                height: tvPlayerStack.implicitHeight
                x: tvWin.hasLyrics
                    ? Math.max(0, Math.round((tvMainArea.width * 0.43 - width) * 0.5))
                    : Math.round((tvMainArea.width - width) * 0.5)
                anchors.verticalCenter: parent.verticalCenter

                Behavior on x {
                    enabled: !Theme.reducedMotion
                    SpringAnimation { spring: 3.4; damping: 0.28; epsilon: 0.25 }
                }

                ColumnLayout {
                    id: tvPlayerStack
                    width: parent.width
                    spacing: 12

                    Item {
                        Layout.alignment: Qt.AlignHCenter
                        readonly property real side: Math.min(parent.width, Math.max(Math.round(200 * tvWin.uiScale), tvMainArea.height - Math.round(160 * tvWin.uiScale)))
                        Layout.preferredWidth: side
                        Layout.preferredHeight: side
                        scale: tvWin.isPlaying ? 1.0 : 0.93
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
                            sourceUrl: tvWin.artworkUrl
                            videoUrl: tvWin.artworkVideoUrl
                            pauseForFullScreenModal: false
                            forceAnimation: tvWin.visible
                            paused: !tvWin.visible
                        }
                    }

                    ColumnLayout {
                        id: tvMetaCol
                        Layout.fillWidth: true
                        Layout.topMargin: 6
                        spacing: 3
                        layer.enabled: tvWin.visible
                        layer.smooth: true
                        layer.textureSize: Qt.size(Math.max(1, Math.round(width)), Math.max(1, Math.round(height)))
                        layer.effect: ShaderEffect {
                            property variant bgSource: tvBgSource
                            property real uEdgeFade: 0.0
                            property vector4d uRect: Qt.vector4d(
                                (tvMainArea.x + tvLeftPlayerCol.x + tvMetaCol.x) / Math.max(1, tvCanvas.width),
                                (tvMainArea.y + tvLeftPlayerCol.y + tvMetaCol.y) / Math.max(1, tvCanvas.height),
                                tvMetaCol.width / Math.max(1, tvCanvas.width),
                                tvMetaCol.height / Math.max(1, tvCanvas.height)
                            )
                            fragmentShader: "qrc:/shaders/plus_lighter.frag.qsb"
                        }

                        Text {
                            Layout.fillWidth: true
                            text: tvWin.trackTitle
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: Math.round(19 * tvWin.uiScale)
                            font.weight: Font.Bold
                            color: "#ebffffff"
                        }

                        Row {
                            Layout.fillWidth: true
                            spacing: 0
                            clip: true

                            Text {
                                visible: tvWin.trackArtist.length > 0
                                text: tvWin.trackArtist
                                font.family: Typography.fontFamily
                                font.pixelSize: Math.round(15 * tvWin.uiScale)
                                font.weight: Font.Medium
                                color: "#99ffffff"
                            }

                            Text {
                                visible: tvWin.trackArtist.length > 0 && tvWin.trackAlbum.length > 0
                                text: " — "
                                font.family: Typography.fontFamily
                                font.pixelSize: Math.round(15 * tvWin.uiScale)
                                color: "#70ffffff"
                            }

                            Text {
                                visible: tvWin.trackAlbum.length > 0
                                text: tvWin.trackAlbum
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: Math.round(15 * tvWin.uiScale)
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
                                    width: tvWin.isLiveStream ? parent.width : (parent.width * tvWin.progressFrac)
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
                                    text: tvWin.isLiveStream
                                        ? Strings.t("ASE.Web.Music.MediaComponents.Common.Badge.Live")
                                        : tvWin.formatTime(tvWin.posMs)
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Math.round(11 * tvWin.uiScale)
                                    font.weight: Font.Medium
                                    font.features: ({ "tnum": 1 })
                                    color: "#99ffffff"
                                }

                                Item { Layout.fillWidth: true }

                                Text {
                                    text: tvWin.isLiveStream
                                        ? "Apple Music Radio"
                                        : (tvWin.durMs > 0 ? ("-" + tvWin.formatTime(Math.max(0, tvWin.durMs - tvWin.posMs))) : "0:00")
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Math.round(11 * tvWin.uiScale)
                                    font.weight: Font.Medium
                                    font.features: ({ "tnum": 1 })
                                    color: "#99ffffff"
                                }
                            }

                            RowLayout {
                                visible: tvWin.badgeText.length > 0 && !tvWin.isLiveStream
                                anchors.centerIn: parent
                                spacing: 4

                                SvgIcon {
                                    visible: tvWin.isLossless || tvWin.isDolby
                                    Layout.preferredWidth: 14
                                    Layout.preferredHeight: tvWin.isDolby ? 10 : 9
                                    iconWidth: 14
                                    iconHeight: tvWin.isDolby ? 10 : 9
                                    source: tvWin.isDolby ? "qrc:/icons/dolby.svg" : "qrc:/icons/lossless.svg"
                                    iconColor: "#ccffffff"
                                }

                                Text {
                                    text: tvWin.badgeText
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Math.round((tvWin.isSingBadge ? 11 : 10) * tvWin.uiScale)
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
