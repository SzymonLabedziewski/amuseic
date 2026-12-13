pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes

Item {
    id: slotRoot
    property real fraction: 0.0
    property bool isPlaying: false
    property bool isLoading: false
    property bool isScrubbing: false
    property bool pressed: false
    property int durationMs: 0
    property int trackHeight: 6
    property int handleHeight: 18
    property var themeConfig: ({})
    property color activeColor: "#ffb596"
    property color inactiveColor: "#54432a"
    property color thumbColor: "#ffb596"
    property bool reducedMotion: false
    property bool windowActive: true

    readonly property bool wavyEnabled: !(themeConfig && (themeConfig.wavy_progress === false || themeConfig.wavy_progress === "false"))
    readonly property bool isWavyActive: wavyEnabled && (isLoading || (isPlaying && !isScrubbing && durationMs > 0))
    readonly property real handleW: (pressed || isScrubbing) ? 2.0 : 4.0
    readonly property real handleGap: 6.0
    readonly property real loadingGap: 8.0
    readonly property real frac: durationMs > 0 ? Math.max(0.0, Math.min(1.0, fraction)) : 1.0
    readonly property real handleCenterX: Math.max(handleW / 2, Math.min(width - handleW / 2, frac * width))
    readonly property real activeLen: Math.max(0, handleCenterX - handleW / 2 - handleGap)
    readonly property real inactiveStart: Math.min(width, handleCenterX + handleW / 2 + handleGap)
    readonly property real inactiveLen: Math.max(0, width - inactiveStart)
    readonly property real effTrackH: Math.max(4, Math.min(trackHeight, Math.max(4, height - 6)))
    readonly property real effHandleH: Math.min(height, Math.max(14, handleHeight))
    readonly property real strokeW: effTrackH >= 12 ? 4.0 : 3.5
    readonly property real waveLen: 28.0
    readonly property real waveK: (Math.PI * 2.0) / waveLen
    readonly property real waveSpan: Math.max(waveLen * 2.0, width + waveLen * 2.0)
    readonly property real inactiveTrackH: wavyEnabled ? Math.max(4, strokeW) : effTrackH

    property real waveShift: 0.0
    NumberAnimation on waveShift {
        from: 0.0
        to: slotRoot.waveLen
        duration: 1000
        loops: Animation.Infinite
        running: slotRoot.isWavyActive && slotRoot.visible && !slotRoot.reducedMotion && slotRoot.windowActive
            && (slotRoot.isLoading || slotRoot.activeLen > 0)
    }

    property real waveAmp: isWavyActive ? 3.0 : 0.0
    readonly property real effectiveAmp: waveAmp < 0.08 ? 0.0 : waveAmp
    Behavior on waveAmp {
        enabled: !slotRoot.reducedMotion
        NumberAnimation { duration: 240; easing.type: Easing.OutCubic }
    }

    // Android Material 3 Expressive indeterminate linear timing (1800ms two-wave disjoint cycle)
    property real loadingPhase: 0.0
    NumberAnimation on loadingPhase {
        from: 0.0
        to: 1.0
        duration: 1800
        easing.type: Easing.Linear
        loops: Animation.Infinite
        running: slotRoot.isLoading && slotRoot.visible && !slotRoot.reducedMotion && slotRoot.windowActive
    }

    function _easeInOutQuad(u) {
        const c = Math.max(0.0, Math.min(1.0, u))
        return c < 0.5 ? (2.0 * c * c) : (1.0 - Math.pow(-2.0 * c + 2.0, 2.0) / 2.0)
    }

    readonly property real loadSeg1StartFrac: reducedMotion ? 0.30 : _easeInOutQuad((loadingPhase - 0.12) / 0.54)
    readonly property real loadSeg1EndFrac: reducedMotion ? 0.70 : _easeInOutQuad(loadingPhase / 0.52)
    readonly property real loadSeg2StartFrac: reducedMotion ? 0.0 : _easeInOutQuad((loadingPhase - 0.62) / 0.36)
    readonly property real loadSeg2EndFrac: reducedMotion ? 0.0 : _easeInOutQuad((loadingPhase - 0.56) / 0.34)

    readonly property real loadSeg1X: Math.max(0, Math.min(width, loadSeg1StartFrac * width))
    readonly property real loadSeg1End: Math.max(loadSeg1X, Math.min(width, loadSeg1EndFrac * width))
    readonly property real loadSeg1W: Math.max(0, loadSeg1End - loadSeg1X)

    readonly property real loadSeg2X: Math.max(0, Math.min(width, loadSeg2StartFrac * width))
    readonly property real loadSeg2End: Math.max(loadSeg2X, Math.min(width, loadSeg2EndFrac * width))
    readonly property real loadSeg2W: Math.max(0, loadSeg2End - loadSeg2X)

    // Sorted active loading spans in [0, width] (seg2 enters from left while seg1 exits right)
    readonly property var _loadingSpans: {
        const spans = []
        if (loadSeg2W > 1.0) spans.push({ s: loadSeg2X, e: loadSeg2End })
        if (loadSeg1W > 1.0) spans.push({ s: loadSeg1X, e: loadSeg1End })
        if (spans.length === 2 && spans[0].s > spans[1].s) {
            const tmp = spans[0]
            spans[0] = spans[1]
            spans[1] = tmp
        }
        return spans
    }

    // Dimmer straight inactive track segments with clean M3 gaps around active wavy segments
    readonly property real loadBg0X: 0
    readonly property real loadBg0W: {
        const sp = _loadingSpans
        if (sp.length === 0) return width
        return Math.max(0, sp[0].s - loadingGap)
    }
    readonly property real loadBg1X: {
        const sp = _loadingSpans
        return sp.length >= 1 ? Math.min(width, sp[0].e + loadingGap) : width
    }
    readonly property real loadBg1W: {
        const sp = _loadingSpans
        if (sp.length === 0) return 0
        if (sp.length === 1) return Math.max(0, width - loadBg1X)
        return Math.max(0, (sp[1].s - loadingGap) - loadBg1X)
    }
    readonly property real loadBg2X: {
        const sp = _loadingSpans
        return sp.length === 2 ? Math.min(width, sp[1].e + loadingGap) : width
    }
    readonly property real loadBg2W: {
        const sp = _loadingSpans
        return sp.length === 2 ? Math.max(0, width - loadBg2X) : 0
    }

    // --- Normal playback mode ---

    Rectangle {
        visible: !slotRoot.isLoading && !slotRoot.wavyEnabled && slotRoot.activeLen > 0
        anchors.verticalCenter: parent.verticalCenter
        x: 0
        width: slotRoot.activeLen
        height: slotRoot.effTrackH
        topLeftRadius: height / 2
        bottomLeftRadius: height / 2
        topRightRadius: 2
        bottomRightRadius: 2
        color: slotRoot.activeColor
    }

    Item {
        id: waveClip
        anchors.verticalCenter: parent.verticalCenter
        x: slotRoot.strokeW / 2.0
        width: Math.max(0, slotRoot.activeLen - slotRoot.strokeW)
        height: Math.min(slotRoot.height, Math.max(16, slotRoot.strokeW + 10))
        clip: true
        visible: !slotRoot.isLoading && slotRoot.wavyEnabled && slotRoot.activeLen >= slotRoot.strokeW

        Shape {
            id: waveShape
            x: -slotRoot.waveShift
            y: 0
            width: slotRoot.waveSpan
            height: waveClip.height
            preferredRendererType: Shape.CurveRenderer

            ShapePath {
                strokeColor: slotRoot.activeColor
                strokeWidth: slotRoot.strokeW
                fillColor: "transparent"
                capStyle: ShapePath.FlatCap
                joinStyle: ShapePath.RoundJoin

                PathPolyline {
                    path: {
                        const midY = waveShape.height / 2.0
                        const span = slotRoot.waveSpan
                        const amp = slotRoot.effectiveAmp
                        if (amp === 0.0) {
                            return [Qt.point(0, midY), Qt.point(span, midY)]
                        }
                        const pts = []
                        const step = 2.0
                        const k = slotRoot.waveK
                        for (let px = 0; px < span; px += step) {
                            pts.push(Qt.point(px, midY + Math.sin(px * k) * amp))
                        }
                        pts.push(Qt.point(span, midY + Math.sin(span * k) * amp))
                        return pts
                    }
                }
            }
        }
    }

    Rectangle {
        visible: !slotRoot.isLoading && slotRoot.wavyEnabled && slotRoot.activeLen >= slotRoot.strokeW
        width: slotRoot.strokeW
        height: slotRoot.strokeW
        radius: width / 2.0
        x: waveClip.x - width / 2.0
        y: waveClip.y + waveClip.height / 2.0 + Math.sin(slotRoot.waveShift * slotRoot.waveK) * slotRoot.effectiveAmp - height / 2.0
        color: slotRoot.activeColor
    }

    Rectangle {
        visible: !slotRoot.isLoading && slotRoot.wavyEnabled && slotRoot.activeLen >= slotRoot.strokeW
        width: slotRoot.strokeW
        height: slotRoot.strokeW
        radius: width / 2.0
        x: waveClip.x + waveClip.width - width / 2.0
        y: waveClip.y + waveClip.height / 2.0 + Math.sin((waveClip.width + slotRoot.waveShift) * slotRoot.waveK) * slotRoot.effectiveAmp - height / 2.0
        color: slotRoot.activeColor
    }

    Rectangle {
        visible: !slotRoot.isLoading && slotRoot.wavyEnabled && slotRoot.activeLen > 0 && slotRoot.activeLen < slotRoot.strokeW
        anchors.verticalCenter: parent.verticalCenter
        x: 0
        width: slotRoot.activeLen
        height: slotRoot.strokeW
        radius: width / 2
        color: slotRoot.activeColor
    }

    Rectangle {
        visible: !slotRoot.isLoading && slotRoot.inactiveLen > 0
        anchors.verticalCenter: parent.verticalCenter
        x: slotRoot.inactiveStart
        width: slotRoot.inactiveLen
        height: slotRoot.inactiveTrackH
        topLeftRadius: 2
        bottomLeftRadius: 2
        topRightRadius: height / 2
        bottomRightRadius: height / 2
        color: slotRoot.inactiveColor

        Rectangle {
            visible: slotRoot.durationMs > 0 && slotRoot.frac < 0.96 && parent.width >= 10
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            anchors.rightMargin: Math.max(2, Math.round((parent.height - 4) / 2))
            width: 4
            height: 4
            radius: 2
            color: slotRoot.activeColor
        }
    }

    Rectangle {
        visible: !slotRoot.isLoading && slotRoot.durationMs > 0
        x: slotRoot.handleCenterX - width / 2
        anchors.verticalCenter: parent.verticalCenter
        width: slotRoot.handleW
        height: slotRoot.effHandleH
        radius: width / 2
        color: slotRoot.thumbColor

        Behavior on width {
            enabled: !slotRoot.reducedMotion
            SpringAnimation { spring: 6.0; damping: 0.45 }
        }
    }

    // --- Android Material 3 Expressive loading mode (brighter wavy segments over dimmer straight track) ---

    Rectangle {
        visible: slotRoot.isLoading && slotRoot.loadBg0W > 1.0
        anchors.verticalCenter: parent.verticalCenter
        x: slotRoot.loadBg0X
        width: slotRoot.loadBg0W
        height: slotRoot.inactiveTrackH
        radius: height / 2
        color: slotRoot.inactiveColor
    }

    Rectangle {
        visible: slotRoot.isLoading && slotRoot.loadBg1W > 1.0
        anchors.verticalCenter: parent.verticalCenter
        x: slotRoot.loadBg1X
        width: slotRoot.loadBg1W
        height: slotRoot.inactiveTrackH
        radius: height / 2
        color: slotRoot.inactiveColor
    }

    Rectangle {
        visible: slotRoot.isLoading && slotRoot.loadBg2W > 1.0
        anchors.verticalCenter: parent.verticalCenter
        x: slotRoot.loadBg2X
        width: slotRoot.loadBg2W
        height: slotRoot.inactiveTrackH
        radius: height / 2
        color: slotRoot.inactiveColor
    }

    component LoadingWaveSegment: Item {
        id: segRoot
        property real segX: 0
        property real segW: 0
        visible: slotRoot.isLoading && segW > 1.0
        anchors.fill: parent

        Rectangle {
            visible: !slotRoot.wavyEnabled
            anchors.verticalCenter: parent.verticalCenter
            x: segRoot.segX
            width: segRoot.segW
            height: slotRoot.effTrackH
            radius: height / 2
            color: slotRoot.activeColor
        }

        Item {
            id: segWaveClip
            anchors.verticalCenter: parent.verticalCenter
            x: segRoot.segX + slotRoot.strokeW / 2.0
            width: Math.max(0, segRoot.segW - slotRoot.strokeW)
            height: Math.min(slotRoot.height, Math.max(16, slotRoot.strokeW + 10))
            clip: true
            visible: slotRoot.wavyEnabled && segRoot.segW >= slotRoot.strokeW

            Shape {
                id: segWaveShape
                x: -(segWaveClip.x + slotRoot.waveShift)
                y: 0
                width: slotRoot.waveSpan
                height: segWaveClip.height
                preferredRendererType: Shape.CurveRenderer

                ShapePath {
                    strokeColor: slotRoot.activeColor
                    strokeWidth: slotRoot.strokeW
                    fillColor: "transparent"
                    capStyle: ShapePath.FlatCap
                    joinStyle: ShapePath.RoundJoin

                    PathPolyline {
                        path: {
                            const midY = segWaveShape.height / 2.0
                            const span = slotRoot.waveSpan
                            const amp = slotRoot.effectiveAmp
                            if (amp === 0.0) {
                                return [Qt.point(0, midY), Qt.point(span, midY)]
                            }
                            const pts = []
                            const step = 2.0
                            const k = slotRoot.waveK
                            for (let px = 0; px < span; px += step) {
                                pts.push(Qt.point(px, midY + Math.sin(px * k) * amp))
                            }
                            pts.push(Qt.point(span, midY + Math.sin(span * k) * amp))
                            return pts
                        }
                    }
                }
            }
        }

        Rectangle {
            visible: slotRoot.wavyEnabled && segRoot.segW >= slotRoot.strokeW
            width: slotRoot.strokeW
            height: slotRoot.strokeW
            radius: width / 2.0
            x: segWaveClip.x - width / 2.0
            y: segWaveClip.y + segWaveClip.height / 2.0
                + Math.sin((segWaveClip.x + slotRoot.waveShift) * slotRoot.waveK) * slotRoot.effectiveAmp
                - height / 2.0
            color: slotRoot.activeColor
        }

        Rectangle {
            visible: slotRoot.wavyEnabled && segRoot.segW >= slotRoot.strokeW
            width: slotRoot.strokeW
            height: slotRoot.strokeW
            radius: width / 2.0
            x: segWaveClip.x + segWaveClip.width - width / 2.0
            y: segWaveClip.y + segWaveClip.height / 2.0
                + Math.sin((segWaveClip.x + segWaveClip.width + slotRoot.waveShift) * slotRoot.waveK) * slotRoot.effectiveAmp
                - height / 2.0
            color: slotRoot.activeColor
        }

        Rectangle {
            visible: slotRoot.wavyEnabled && segRoot.segW > 0 && segRoot.segW < slotRoot.strokeW
            anchors.verticalCenter: parent.verticalCenter
            x: segRoot.segX
            width: segRoot.segW
            height: slotRoot.strokeW
            radius: width / 2
            color: slotRoot.activeColor
        }
    }

    LoadingWaveSegment {
        segX: slotRoot.loadSeg1X
        segW: slotRoot.loadSeg1W
    }

    LoadingWaveSegment {
        segX: slotRoot.loadSeg2X
        segW: slotRoot.loadSeg2W
    }
}
