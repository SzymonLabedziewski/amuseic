import QtQuick
import QtQuick.Effects
import com.amuseic.rhi 1.0
import "../singletons"

// @slot ArtistViewportBackdrop heroArtworkUrl=artistViewportBackdrop.heroArtworkUrl
Item {
    id: artistViewportBackdrop
    property bool artistHeroFlush: false
    property string heroArtworkUrl: ""
    property string videoUrl: ""
    property string videoUrlMobile: ""
    property string artworkUrl: ""
    property string effectiveBgHex: ""
    property bool effectiveDarkAmbient: Theme.isDark
    property int heroH: 324
    property real contentY: 0
    property bool fullscreenCoversMain: false
    property int sidebarWidth: 0
    property real dockedRightInset: 0
    property bool entryVisible: false

    readonly property alias heroBackdropSource: sharedArtistHero
    readonly property bool hasVisual: heroArtworkUrl.length > 0 || videoUrl.length > 0
    readonly property color pageBaseColor: effectiveBgHex.length > 0 ? effectiveBgHex : Theme.pageBg
    readonly property real scrollP: artistHeroFlush
        ? Math.min(1.0, Math.max(0.0, contentY / Math.max(1.0, heroH)))
        : 0.0
    readonly property real scrollBlur: scrollP <= 0.08 ? 0.0 : Math.min(1.0, (scrollP - 0.08) / 0.55)
    readonly property real artworkOpacity: scrollP <= 0.15 ? 1.0 : Math.max(0.0, 1.0 - (scrollP - 0.15) / 0.65)
    readonly property real blurFrameOpacity: scrollP <= 0.20 ? 1.0 : Math.max(0.0, 1.0 - (scrollP - 0.20) / 0.65)
    readonly property real scrollScale: 1.0 + scrollP * 0.08
    readonly property real parallaxY: Math.min(heroH * 0.35, Math.max(0.0, contentY) * 0.35)
    readonly property real scrimOpacity: artworkOpacity > 0.01
        ? Math.min(0.28, scrollP * 0.35) * artworkOpacity
        : 0.0
    readonly property bool heroLiveUpdating: !fullscreenCoversMain
        && entryVisible
        && visible
        && hasVisual
        && artworkOpacity > 0.01
        && (sharedArtistHero.shouldPlay || heroStaticSettleTimer.running)

    visible: artistHeroFlush
    anchors.fill: parent
    clip: true

    Timer {
        id: heroStaticSettleTimer
        interval: 380
        repeat: false
        onTriggered: {
            if (artistViewportBackdrop.visible && artistViewportBackdrop.hasVisual) {
                leftMirrorSource.scheduleUpdate()
                if (artistViewportBackdrop.dockedRightInset > 0.5) rightMirrorSource.scheduleUpdate()
                bottomReflectSource.scheduleUpdate()
                heroCompositeSource.scheduleUpdate()
            }
        }
    }

    function _bumpHeroStaticSnapshot() {
        if (!entryVisible || !visible || !hasVisual) return
        heroStaticSettleTimer.restart()
    }

    Component.onCompleted: _bumpHeroStaticSnapshot()
    onVisibleChanged: if (visible) _bumpHeroStaticSnapshot()
    onEntryVisibleChanged: if (entryVisible) _bumpHeroStaticSnapshot()
    onHasVisualChanged: if (hasVisual) _bumpHeroStaticSnapshot()
    onWidthChanged: _bumpHeroStaticSnapshot()
    onHeroHChanged: _bumpHeroStaticSnapshot()
    onSidebarWidthChanged: _bumpHeroStaticSnapshot()
    onDockedRightInsetChanged: _bumpHeroStaticSnapshot()

    Item {
        id: heroParallaxStage
        readonly property int reflectH: Math.ceil(artistViewportBackdrop.heroH * 0.45)
        visible: artistViewportBackdrop.hasVisual && (artistViewportBackdrop.artworkOpacity > 0.01 || artistViewportBackdrop.blurFrameOpacity > 0.01)
        x: 0
        y: -Math.max(0.0, artistViewportBackdrop.contentY) + artistViewportBackdrop.parallaxY
        width: artistViewportBackdrop.width
        height: artistViewportBackdrop.heroH + reflectH
        transform: Scale {
            origin.x: artistViewportBackdrop.sidebarWidth + Math.max(1, artistViewportBackdrop.width - artistViewportBackdrop.sidebarWidth - artistViewportBackdrop.dockedRightInset) / 2
            origin.y: artistViewportBackdrop.heroH * 0.22
            xScale: artistViewportBackdrop.scrollScale
            yScale: artistViewportBackdrop.scrollScale
        }

        Item {
            id: heroReflections
            anchors.fill: parent
            opacity: artistViewportBackdrop.scrollBlur >= 0.15 ? 1.0 : artistViewportBackdrop.artworkOpacity

            Item {
                id: topRowWrap
                x: 0
                y: 0
                width: parent.width
                height: artistViewportBackdrop.heroH

                ArtworkImage {
                    id: sharedArtistHero
                    x: artistViewportBackdrop.sidebarWidth
                    y: 0
                    width: Math.max(100, parent.width - x - artistViewportBackdrop.dockedRightInset)
                    height: artistViewportBackdrop.heroH
                    cornerRadius: 0
                    artistPictures: true
                    verticalAlign: 0.0
                    videoCover: true
                    paused: artistViewportBackdrop.artworkOpacity <= 0.20
                    sourceUrl: (artistViewportBackdrop.artistHeroFlush && artistViewportBackdrop.hasVisual) ? artistViewportBackdrop.heroArtworkUrl : ""
                    videoUrl: (artistViewportBackdrop.artistHeroFlush && artistViewportBackdrop.hasVisual && artistViewportBackdrop.entryVisible) ? artistViewportBackdrop.videoUrl : ""
                    videoUrlMobile: (artistViewportBackdrop.artistHeroFlush && artistViewportBackdrop.hasVisual && artistViewportBackdrop.entryVisible) ? artistViewportBackdrop.videoUrlMobile : ""
                    layer.enabled: !artistViewportBackdrop.fullscreenCoversMain && artistViewportBackdrop.entryVisible && artistViewportBackdrop.visible && artistViewportBackdrop.hasVisual && artistViewportBackdrop.artworkOpacity > 0.01 && width > 0 && height > 0
                    layer.smooth: true
                    onImageReadyChanged: if (imageReady) artistViewportBackdrop._bumpHeroStaticSnapshot()
                    onSourceUrlChanged: artistViewportBackdrop._bumpHeroStaticSnapshot()
                    onShouldPlayChanged: artistViewportBackdrop._bumpHeroStaticSnapshot()
                }

                Item {
                    x: 0
                    y: 0
                    width: artistViewportBackdrop.sidebarWidth
                    height: artistViewportBackdrop.heroH
                    clip: true

                    ShaderEffectSource {
                        id: leftMirrorSource
                        anchors.fill: parent
                        sourceItem: artistViewportBackdrop.entryVisible ? sharedArtistHero : null
                        smooth: true
                        textureSize: Qt.size(Math.max(1, Math.round(width)), Math.max(1, Math.round(height)))
                        live: artistViewportBackdrop.heroLiveUpdating
                        sourceRect: Qt.rect(0, 0, Math.min(sharedArtistHero.width, Math.max(1, artistViewportBackdrop.sidebarWidth)), artistViewportBackdrop.heroH)
                        transform: Scale {
                            origin.x: artistViewportBackdrop.sidebarWidth / 2
                            xScale: -1
                        }
                    }
                }

                Item {
                    visible: artistViewportBackdrop.dockedRightInset > 0.5
                    x: parent.width - artistViewportBackdrop.dockedRightInset
                    y: 0
                    width: artistViewportBackdrop.dockedRightInset
                    height: artistViewportBackdrop.heroH
                    clip: true

                    ShaderEffectSource {
                        id: rightMirrorSource
                        anchors.fill: parent
                        sourceItem: (artistViewportBackdrop.entryVisible && artistViewportBackdrop.dockedRightInset > 0.5) ? sharedArtistHero : null
                        smooth: true
                        textureSize: Qt.size(Math.max(1, Math.round(width)), Math.max(1, Math.round(height)))
                        live: artistViewportBackdrop.heroLiveUpdating && artistViewportBackdrop.dockedRightInset > 0.5
                        readonly property real sliceW: Math.min(sharedArtistHero.width, Math.max(1, artistViewportBackdrop.dockedRightInset))
                        sourceRect: Qt.rect(Math.max(0, sharedArtistHero.width - sliceW), 0, sliceW, artistViewportBackdrop.heroH)
                        transform: Scale {
                            origin.x: artistViewportBackdrop.dockedRightInset / 2
                            xScale: -1
                        }
                    }
                }
            }

            Item {
                x: 0
                y: artistViewportBackdrop.heroH
                width: parent.width
                height: heroParallaxStage.reflectH
                clip: true

                ShaderEffectSource {
                    id: bottomReflectSource
                    anchors.fill: parent
                    sourceItem: artistViewportBackdrop.entryVisible ? topRowWrap : null
                    smooth: true
                    textureSize: Qt.size(Math.max(1, Math.round(width)), Math.max(1, Math.round(height)))
                    live: artistViewportBackdrop.heroLiveUpdating
                    sourceRect: Qt.rect(0, Math.max(0, artistViewportBackdrop.heroH - heroParallaxStage.reflectH), topRowWrap.width, heroParallaxStage.reflectH)
                    transform: Scale {
                        origin.y: heroParallaxStage.reflectH / 2
                        yScale: -1
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.00; color: Qt.rgba(artistViewportBackdrop.pageBaseColor.r, artistViewportBackdrop.pageBaseColor.g, artistViewportBackdrop.pageBaseColor.b, 0.0) }
                        GradientStop { position: 0.178; color: Qt.rgba(artistViewportBackdrop.pageBaseColor.r, artistViewportBackdrop.pageBaseColor.g, artistViewportBackdrop.pageBaseColor.b, 0.72) }
                        GradientStop { position: 0.489; color: Qt.rgba(artistViewportBackdrop.pageBaseColor.r, artistViewportBackdrop.pageBaseColor.g, artistViewportBackdrop.pageBaseColor.b, 0.94) }
                        GradientStop { position: 0.933; color: Qt.rgba(artistViewportBackdrop.pageBaseColor.r, artistViewportBackdrop.pageBaseColor.g, artistViewportBackdrop.pageBaseColor.b, 1.0) }
                        GradientStop { position: 1.00; color: Qt.rgba(artistViewportBackdrop.pageBaseColor.r, artistViewportBackdrop.pageBaseColor.g, artistViewportBackdrop.pageBaseColor.b, 1.0) }
                    }
                }
            }
        }

        ShaderEffectSource {
            id: heroCompositeSource
            anchors.fill: parent
            visible: artistViewportBackdrop.visible && artistViewportBackdrop.hasVisual && (artistViewportBackdrop.blurFrameOpacity > 0.01 || artistViewportBackdrop.scrollBlur > 0.005)
            opacity: 0.001
            hideSource: artistViewportBackdrop.scrollBlur >= 0.15
            smooth: true
            mipmap: false
            sourceItem: (artistViewportBackdrop.entryVisible && artistViewportBackdrop.visible && artistViewportBackdrop.hasVisual) ? heroReflections : null
            textureSize: Qt.size(Math.max(1, Math.round(width)), Math.max(1, Math.round(height)))
            live: artistViewportBackdrop.heroLiveUpdating && (artistViewportBackdrop.blurFrameOpacity > 0.01 || artistViewportBackdrop.scrollBlur > 0.005)
        }

        Item {
            id: heroScrollBlurWrap
            anchors.fill: parent
            clip: true
            readonly property real blendIn: Math.min(1.0, artistViewportBackdrop.scrollBlur / 0.15)
            visible: artistViewportBackdrop.scrollBlur > 0.005 && artistViewportBackdrop.artworkOpacity > 0.01
            opacity: artistViewportBackdrop.artworkOpacity * blendIn

            DualKawaseRhiBackdrop {
                id: heroScrollBlurPass
                anchors.fill: parent
                textureSource: heroCompositeSource
                blurStrength: Math.max(0.08, artistViewportBackdrop.scrollBlur * 0.90)
                saturation: 1.05
                iterations: 4
                cornerRadius: 0.0
            }
        }

        Canvas {
            id: progressiveBlurMask
            anchors.fill: parent
            readonly property int sbW: artistViewportBackdrop.sidebarWidth
            readonly property real rInset: artistViewportBackdrop.dockedRightInset
            readonly property int heroHRef: artistViewportBackdrop.heroH
            readonly property bool backdropVisible: artistViewportBackdrop.entryVisible && artistViewportBackdrop.visible && artistViewportBackdrop.hasVisual
            onWidthChanged: if (backdropVisible) requestPaint()
            onHeightChanged: if (backdropVisible) requestPaint()
            onSbWChanged: if (backdropVisible) requestPaint()
            onRInsetChanged: if (backdropVisible) requestPaint()
            onHeroHRefChanged: if (backdropVisible) requestPaint()
            onBackdropVisibleChanged: if (backdropVisible) requestPaint()
            onPaint: {
                if (!backdropVisible || width <= 0 || height <= 0) return
                const ctx = getContext("2d")
                ctx.clearRect(0, 0, width, height)

                const mainW = Math.max(100, width - sbW - rInset)
                const cx = sbW + mainW * 0.5
                const cy = 0
                const rx = mainW * 1.12
                const ry = heroHRef * 1.08

                ctx.save()
                ctx.translate(cx, cy)
                ctx.scale(rx, ry)
                const rg = ctx.createRadialGradient(0, 0, 0, 0, 0, 1)
                rg.addColorStop(0.00, "rgba(0, 0, 0, 0)")
                rg.addColorStop(0.52, "rgba(0, 0, 0, 0)")
                rg.addColorStop(0.66, "rgba(0, 0, 0, 0.30)")
                rg.addColorStop(0.78, "rgba(0, 0, 0, 0.74)")
                rg.addColorStop(0.88, "rgba(0, 0, 0, 0.96)")
                rg.addColorStop(1.00, "rgba(0, 0, 0, 1)")
                ctx.fillStyle = rg
                ctx.fillRect(-cx / rx - 1, -cy / ry - 1, (width / rx) + 2, (height / ry) + 2)
                ctx.restore()

                if (sbW > 0) {
                    const lg = ctx.createLinearGradient(Math.max(0, sbW - 16), 0, sbW + 32, 0)
                    lg.addColorStop(0.0, "rgba(0, 0, 0, 0.92)")
                    lg.addColorStop(0.45, "rgba(0, 0, 0, 0.45)")
                    lg.addColorStop(1.0, "rgba(0, 0, 0, 0)")
                    ctx.fillStyle = lg
                    ctx.fillRect(0, 0, sbW + 34, height)
                }
                progressiveBlurMaskSource.scheduleUpdate()
            }
        }

        ShaderEffectSource {
            id: progressiveBlurMaskSource
            anchors.fill: parent
            visible: false
            sourceItem: artistViewportBackdrop.entryVisible ? progressiveBlurMask : null
            hideSource: true
            live: false
        }

        Item {
            id: heroProgBlurWrap
            anchors.fill: parent
            clip: true
            readonly property real effOpacity: artistViewportBackdrop.blurFrameOpacity * Math.max(0.0, 1.0 - artistViewportBackdrop.scrollBlur * 2.0)
            visible: effOpacity > 0.01 && artistViewportBackdrop.artworkOpacity > 0.01
            opacity: effOpacity

            MultiEffect {
                id: heroProgBlurPass
                anchors.fill: parent
                smooth: true
                source: heroCompositeSource
                autoPaddingEnabled: false
                blurEnabled: true
                blur: 1.0
                blurMax: 32
                blurMultiplier: 0.5
                saturation: 1.08
                maskEnabled: true
                maskSource: progressiveBlurMaskSource
                maskThresholdMin: 0.35
                maskSpreadAtMin: 0.65
            }
        }

        Canvas {
            id: artworkTintCanvas
            anchors.fill: parent
            visible: artistViewportBackdrop.entryVisible && (artistViewportBackdrop.artworkOpacity > 0.01 || artistViewportBackdrop.blurFrameOpacity > 0.01)
            readonly property color tintColor: artistViewportBackdrop.pageBaseColor
            readonly property int sbW: artistViewportBackdrop.sidebarWidth
            readonly property real rInset: artistViewportBackdrop.dockedRightInset
            readonly property int heroHRef: artistViewportBackdrop.heroH
            readonly property bool backdropVisible: artistViewportBackdrop.visible && artistViewportBackdrop.hasVisual
            onTintColorChanged: if (backdropVisible) requestPaint()
            onWidthChanged: if (backdropVisible) requestPaint()
            onHeightChanged: if (backdropVisible) requestPaint()
            onSbWChanged: if (backdropVisible) requestPaint()
            onRInsetChanged: if (backdropVisible) requestPaint()
            onHeroHRefChanged: if (backdropVisible) requestPaint()
            onBackdropVisibleChanged: if (backdropVisible) requestPaint()
            onPaint: {
                if (!backdropVisible || width <= 0 || height <= 0) return
                const ctx = getContext("2d")
                ctx.clearRect(0, 0, width, height)

                const r = Math.round(tintColor.r * 255)
                const g = Math.round(tintColor.g * 255)
                const b = Math.round(tintColor.b * 255)
                const mainW = Math.max(100, width - sbW - rInset)
                const cx = sbW + mainW * 0.5
                const cy = 0
                const rx = mainW * 1.14
                const ry = heroHRef * 1.18

                ctx.save()
                ctx.translate(cx, cy)
                ctx.scale(rx, ry)
                const rg = ctx.createRadialGradient(0, 0, 0, 0, 0, 1)
                rg.addColorStop(0.00, `rgba(${r}, ${g}, ${b}, 0)`)
                rg.addColorStop(0.62, `rgba(${r}, ${g}, ${b}, 0)`)
                rg.addColorStop(0.74, `rgba(${r}, ${g}, ${b}, 0.32)`)
                rg.addColorStop(0.86, `rgba(${r}, ${g}, ${b}, 0.80)`)
                rg.addColorStop(0.94, `rgba(${r}, ${g}, ${b}, 0.97)`)
                rg.addColorStop(1.00, `rgba(${r}, ${g}, ${b}, 1)`)
                ctx.fillStyle = rg
                ctx.fillRect(-cx / rx - 1, -cy / ry - 1, (width / rx) + 2, (height / ry) + 2)
                ctx.restore()
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: artistViewportBackdrop.hasVisual && artistViewportBackdrop.scrimOpacity > 0.005
        color: "#000000"
        opacity: artistViewportBackdrop.scrimOpacity
    }

    Image {
        id: artistNoHeroSource
        width: 256
        height: 256
        visible: !artistViewportBackdrop.hasVisual && status === Image.Ready
        opacity: 0.001
        source: (artistViewportBackdrop.artistHeroFlush && !artistViewportBackdrop.hasVisual) ? artistViewportBackdrop.artworkUrl : ""
        sourceSize: Qt.size(256, 256)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        layer.enabled: visible && artistViewportBackdrop.entryVisible
        layer.smooth: true
    }

    Item {
        id: artistNoHeroBlurWrap
        visible: !artistViewportBackdrop.hasVisual && artistNoHeroSource.status === Image.Ready
        x: 0
        y: -artistViewportBackdrop.contentY
        width: parent.width
        height: 620
        clip: true
        opacity: (artistViewportBackdrop.effectiveDarkAmbient ? 0.56 : 0.34) * (1.0 - artistViewportBackdrop.scrollP * 0.75)

        DualKawaseRhiBackdrop {
            id: artistNoHeroBlurPass
            anchors.fill: parent
            textureSource: artistNoHeroSource
            sourceRect: {
                if (width <= 0 || height <= 0 || artistNoHeroSource.width <= 0 || artistNoHeroSource.height <= 0) {
                    return Qt.rect(0, 0, 0, 0)
                }
                const srcW = artistNoHeroSource.width
                const srcH = artistNoHeroSource.height
                const targetAspect = width / height
                const srcAspect = srcW / srcH
                if (targetAspect > srcAspect) {
                    const cropH = srcW / targetAspect
                    return Qt.rect(0, (srcH - cropH) * 0.5, srcW, cropH)
                } else {
                    const cropW = srcH * targetAspect
                    return Qt.rect((srcW - cropW) * 0.5, 0, cropW, srcH)
                }
            }
            blurStrength: 0.95
            saturation: 1.2
            iterations: 4
            cornerRadius: 0.0
        }
    }

    Rectangle {
        visible: !artistViewportBackdrop.hasVisual
        x: 0
        y: -artistViewportBackdrop.contentY
        width: parent.width
        height: 620
        gradient: Gradient {
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 0.28; color: Qt.rgba(artistViewportBackdrop.pageBaseColor.r, artistViewportBackdrop.pageBaseColor.g, artistViewportBackdrop.pageBaseColor.b, 0.38) }
            GradientStop { position: 0.88; color: Qt.rgba(artistViewportBackdrop.pageBaseColor.r, artistViewportBackdrop.pageBaseColor.g, artistViewportBackdrop.pageBaseColor.b, 1.0) }
            GradientStop { position: 1.0; color: artistViewportBackdrop.pageBaseColor }
        }
    }
}
