import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import "../singletons"
import "../components"
import "../js/MediaFormat.js" as MediaFormat

// @slot LcdDisplay
Item {
    id: root
    property bool darkSurface: Theme.isDark
    property string title: ""
    property bool isExplicit: false
    property string subtitle: ""
    property string artistName: ""
    property string albumName: ""
    property string artistId: ""
    property string artistsJson: "[]"

    readonly property var artistSegments: {
        const raw = (root.artistName || "").trim()
        const fallbackId = (root.artistId || "").trim()
        let credits = []
        try {
            const parsed = JSON.parse(root.artistsJson || "[]")
            if (Array.isArray(parsed)) credits = parsed
        } catch (e) {}
        const namedCredits = credits
            .filter(c => c && typeof c.name === "string" && c.name.trim().length > 0)
            .map(c => ({ id: (c.id || "").trim(), name: c.name.trim() }))

        if (namedCredits.length >= 1) {
            if (raw.length > 0) {
                const rawLower = raw.toLowerCase()
                const order = []
                for (let i = 0; i < namedCredits.length; i++) {
                    order.push(i)
                }
                order.sort((a, b) => namedCredits[b].name.length - namedCredits[a].name.length)
                const matched = []
                let allMatched = true
                for (let k = 0; k < order.length; k++) {
                    const cr = namedCredits[order[k]]
                    const needle = cr.name.toLowerCase()
                    let searchFrom = 0
                    let foundIdx = -1
                    while (searchFrom <= rawLower.length - needle.length) {
                        const idx = rawLower.indexOf(needle, searchFrom)
                        if (idx < 0) break
                        const end = idx + cr.name.length
                        let overlaps = false
                        for (let m = 0; m < matched.length; m++) {
                            if (idx < matched[m].end && end > matched[m].start) {
                                overlaps = true
                                break
                            }
                        }
                        if (!overlaps) {
                            foundIdx = idx
                            break
                        }
                        searchFrom = idx + 1
                    }
                    if (foundIdx < 0) {
                        allMatched = false
                        break
                    }
                    matched.push({ start: foundIdx, end: foundIdx + cr.name.length, cr: cr })
                }
                if (allMatched && matched.length === namedCredits.length) {
                    matched.sort((a, b) => a.start - b.start)
                    const segs = []
                    if (matched[0].start > 0) {
                        segs.push({ text: raw.slice(0, matched[0].start), isArtist: false, artistId: "", artistName: "" })
                    }
                    for (let i = 0; i < matched.length; i++) {
                        const m = matched[i]
                        segs.push({
                            text: raw.slice(m.start, m.end),
                            isArtist: true,
                            artistId: m.cr.id || (namedCredits.length === 1 ? fallbackId : ""),
                            artistName: m.cr.name
                        })
                        if (i + 1 < matched.length) {
                            const sep = raw.slice(m.end, matched[i + 1].start)
                            segs.push({ text: sep.length > 0 ? sep : ", ", isArtist: false, artistId: "", artistName: "" })
                        }
                    }
                    const tail = raw.slice(matched[matched.length - 1].end)
                    if (tail.length > 0) {
                        segs.push({ text: tail, isArtist: false, artistId: "", artistName: "" })
                    }
                    return segs
                }
            }
            const out = []
            for (let i = 0; i < namedCredits.length; i++) {
                if (i > 0) {
                    out.push({ text: i === namedCredits.length - 1 ? " & " : ", ", isArtist: false, artistId: "", artistName: "" })
                }
                const cr = namedCredits[i]
                out.push({ text: cr.name, isArtist: true, artistId: cr.id || (namedCredits.length === 1 ? fallbackId : ""), artistName: cr.name })
            }
            return out
        }

        if (raw.length > 0) {
            return [{ text: raw, isArtist: true, artistId: fallbackId, artistName: raw }]
        }
        return []
    }
    property string albumId: ""
    property string artworkUrl: ""
    property string audioBadge: ""
    property bool singEnabled: false
    property int positionMs: 0
    property int durationMs: 0
    property real progress: 0.0
    property bool hasTrack: false
    property bool isLoading: false
    property bool isPlaying: false
    property bool isFavorited: false

    signal seekRequested(real fraction)
    signal contextMenuRequested(real gx, real gy)
    signal expandRequested()
    signal favoriteRequested()
    signal artistClicked(string artistId, string artistName)
    signal albumClicked(string albumId, string albumName)

    readonly property color fgPrimary: darkSurface ? "#f2ffffff" : "#e8141417"
    readonly property color fgSecondary: darkSurface ? "#b3ffffff" : "#8f141417"
    readonly property color fgTertiary: darkSurface ? "#78ffffff" : "#66141417"
    readonly property color fgQuaternary: darkSurface ? "#26ffffff" : "#1a000000"
    readonly property color fgQuinary: darkSurface ? "#14ffffff" : "#0e000000"

    readonly property bool isLosslessAudio: root.audioBadge === "Lossless" || root.audioBadge === "Hi-Res Lossless"
    readonly property bool isDolbyAudio: root.audioBadge.toLowerCase().indexOf("dolby") !== -1
    readonly property bool showSingPill: root.singEnabled || root.audioBadge === "Sing"
    readonly property bool showOtherAudioPill: root.audioBadge.length > 0 && !isLosslessAudio && root.audioBadge !== "Sing"

    property bool isScrubbing: false
    property real scrubFraction: 0.0

    readonly property real displayedFraction: isScrubbing ? scrubFraction : Math.max(0.0, Math.min(1.0, progress))
    readonly property int displayedPosMs: isScrubbing ? Math.round(durationMs * scrubFraction) : positionMs

    function formatTime(ms) { return MediaFormat.formatTime(ms) }

    // @slot-height customProgressLoader "Math.max(Theme.lcdHeight, 56)"
    implicitHeight: Theme.lcdHeight

    SvgIcon {
        anchors.centerIn: parent
        visible: !root.hasTrack
        width: 20
        height: 24
        iconWidth: 20
        iconHeight: 24
        source: "qrc:/icons/apple-mark.svg"
        iconColor: root.fgTertiary
    }

    RowLayout {
        anchors.fill: parent
        anchors.topMargin: 1
        anchors.bottomMargin: 1
        visible: root.hasTrack
        spacing: 10

        Item {
            Layout.preferredWidth: 42
            Layout.preferredHeight: 42
            Layout.alignment: Qt.AlignVCenter
            scale: lcdExpandMouse.pressed ? 0.93 : 1.0
            Behavior on scale {
                enabled: !Theme.reducedMotion
                SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
            }

            ArtworkImage {
                anchors.fill: parent
                cornerRadius: Theme.radiusSm
                sourceUrl: root.artworkUrl
            }

            Rectangle {
                anchors.fill: parent
                radius: Theme.radiusSm
                opacity: lcdExpandMouse.containsMouse ? 1.0 : 0.0
                visible: opacity > 0.01
                color: "#66000000"
                Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutQuad } }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 16
                    height: 16
                    iconWidth: 16
                    iconHeight: 16
                    source: "qrc:/icons/expand.svg"
                    iconColor: "#ffffff"
                }
            }

            MouseArea {
                id: lcdExpandMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.expandRequested()
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.minimumWidth: 80
            Layout.alignment: Qt.AlignVCenter
            clip: true
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: 14
                spacing: 5

                MarqueeText {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    text: root.title
                    textColor: root.fgPrimary
                    fontSize: 13
                    fontWeight: Font.DemiBold
                    horizontalAlignment: Text.AlignHCenter
                    showExplicitBadge: root.isExplicit
                    badgeSize: 13
                    badgeBgColor: root.fgTertiary
                    badgeFgColor: root.darkSurface ? "#d9000000" : "#f2ffffff"
                    showLosslessBadge: root.isLosslessAudio
                    losslessColor: root.fgSecondary
                    showSingBadge: root.showSingPill
                    singBgColor: root.fgQuaternary
                    singFgColor: root.fgSecondary

                    MouseArea {
                        anchors.fill: parent
                        enabled: root.albumId.length > 0
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: root.albumClicked(root.albumId, root.albumName)
                    }
                }

                Rectangle {
                    id: audioBadgePill
                    visible: root.showOtherAudioPill
                    Layout.preferredWidth: badgeRow.implicitWidth + 8
                    Layout.preferredHeight: 13
                    Layout.alignment: Qt.AlignVCenter
                    radius: 3
                    color: root.audioBadge === "PREVIEW" ? Theme.accentColor : root.fgQuaternary

                    RowLayout {
                        id: badgeRow
                        anchors.centerIn: parent
                        spacing: 3

                        SvgIcon {
                            visible: root.isDolbyAudio
                            Layout.preferredWidth: 11
                            Layout.preferredHeight: 8
                            iconWidth: 11
                            iconHeight: 8
                            source: "qrc:/icons/dolby.svg"
                            iconColor: root.fgSecondary
                        }

                        Text {
                            id: badgeLbl
                            text: root.audioBadge
                            font.family: Typography.fontFamily
                            font.pixelSize: 8
                            font.weight: Font.Bold
                            color: root.audioBadge === "PREVIEW" ? "#ffffff" : root.fgSecondary
                        }
                    }
                }
            }

            Item {
                id: lcdSubClip
                Layout.fillWidth: true
                Layout.preferredHeight: 14
                visible: root.artistName.length > 0 || root.albumName.length > 0 || root.subtitle.length > 0
                readonly property real gapPx: 36
                readonly property real fadePx: 24
                readonly property real lcdDpr: (Window.window && Window.window.devicePixelRatio > 0) ? Window.window.devicePixelRatio : Screen.devicePixelRatio
                readonly property bool overflows: lcdSubCopy1.implicitWidth > width + 2
                readonly property real loopSpan: lcdSubCopy1.implicitWidth + gapPx
                readonly property real fadeStop: Math.min(0.22, fadePx / Math.max(1, width))
                readonly property real leftFadeStrength: !overflows ? 0.0 : Math.min(
                    Math.min(1.0, Math.max(0.0, -lcdSubTrack.x / fadePx)),
                    Math.min(1.0, Math.max(0.0, (loopSpan + lcdSubTrack.x) / fadePx))
                )
                property int artistHoverCount: 0
                readonly property bool subHovered: artistHoverCount > 0 || lcdAlbumM1.containsMouse || lcdAlbumM2.containsMouse

                Item {
                    id: lcdSubViewport
                    anchors.fill: parent
                    clip: true
                    layer.enabled: root.visible && lcdSubClip.overflows
                    layer.smooth: true
                    layer.textureSize: Qt.size(Math.max(1, Math.round(width * lcdSubClip.lcdDpr)), Math.max(1, Math.round(height * lcdSubClip.lcdDpr)))
                    layer.effect: ShaderEffect {
                        property real uFadeStop: lcdSubClip.fadeStop
                        property real uLeftStrength: lcdSubClip.leftFadeStrength
                        property real uRightStrength: 1.0
                        fragmentShader: "qrc:/shaders/marquee_fade.frag.qsb"
                    }

                    Row {
                        id: lcdSubTrack
                        x: lcdSubClip.overflows ? 0 : Math.max(0, (lcdSubViewport.width - lcdSubCopy1.implicitWidth) / 2)
                        y: (lcdSubViewport.height - lcdSubCopy1.implicitHeight) / 2
                        spacing: lcdSubClip.gapPx

                        Row {
                            id: lcdSubCopy1
                            spacing: 4

                            Row {
                                visible: root.artistSegments.length > 0
                                spacing: 0

                                Repeater {
                                    model: root.artistSegments
                                    delegate: Text {
                                        required property var modelData
                                        text: modelData.text
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 11
                                        font.underline: modelData.isArtist && segMouse.containsMouse
                                        color: (modelData.isArtist && segMouse.containsMouse) ? root.fgPrimary : root.fgSecondary

                                        MouseArea {
                                            id: segMouse
                                            anchors.fill: parent
                                            enabled: modelData.isArtist
                                            hoverEnabled: enabled
                                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                            onContainsMouseChanged: lcdSubClip.artistHoverCount = Math.max(0, lcdSubClip.artistHoverCount + (containsMouse ? 1 : -1))
                                            onClicked: root.artistClicked(modelData.artistId || "", modelData.artistName || "")
                                        }
                                    }
                                }
                            }

                            Text {
                                visible: root.artistSegments.length > 0 && root.albumName.length > 0
                                text: "—"
                                font.family: Typography.fontFamily
                                font.pixelSize: 10
                                color: root.fgTertiary
                            }

                            Text {
                                visible: root.albumName.length > 0
                                text: root.albumName
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.underline: lcdAlbumM1.containsMouse
                                color: lcdAlbumM1.containsMouse ? root.fgPrimary : root.fgSecondary

                                MouseArea {
                                    id: lcdAlbumM1
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.albumClicked(root.albumId, root.albumName)
                                }
                            }

                            Text {
                                visible: root.artistName.length === 0 && root.albumName.length === 0 && root.subtitle.length > 0
                                text: root.subtitle
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                color: root.fgSecondary
                            }
                        }

                        Row {
                            visible: lcdSubClip.overflows
                            spacing: 4

                            Row {
                                visible: root.artistSegments.length > 0
                                spacing: 0

                                Repeater {
                                    model: root.artistSegments
                                    delegate: Text {
                                        required property var modelData
                                        text: modelData.text
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 11
                                        font.underline: modelData.isArtist && segMouse2.containsMouse
                                        color: (modelData.isArtist && segMouse2.containsMouse) ? root.fgPrimary : root.fgSecondary

                                        MouseArea {
                                            id: segMouse2
                                            anchors.fill: parent
                                            enabled: modelData.isArtist
                                            hoverEnabled: enabled
                                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                            onContainsMouseChanged: lcdSubClip.artistHoverCount = Math.max(0, lcdSubClip.artistHoverCount + (containsMouse ? 1 : -1))
                                            onClicked: root.artistClicked(modelData.artistId || "", modelData.artistName || "")
                                        }
                                    }
                                }
                            }

                            Text {
                                visible: root.artistSegments.length > 0 && root.albumName.length > 0
                                text: "—"
                                font.family: Typography.fontFamily
                                font.pixelSize: 10
                                color: root.fgTertiary
                            }

                            Text {
                                visible: root.albumName.length > 0
                                text: root.albumName
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.underline: lcdAlbumM2.containsMouse
                                color: lcdAlbumM2.containsMouse ? root.fgPrimary : root.fgSecondary

                                MouseArea {
                                    id: lcdAlbumM2
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.albumClicked(root.albumId, root.albumName)
                                }
                            }

                            Text {
                                visible: root.artistName.length === 0 && root.albumName.length === 0 && root.subtitle.length > 0
                                text: root.subtitle
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                color: root.fgSecondary
                            }
                        }

                        SequentialAnimation on x {
                            running: root.visible && lcdSubClip.overflows && !Theme.reducedMotion && !lcdSubClip.subHovered
                                && root.Window.window !== null && root.Window.window.visibility !== Window.Minimized
                            loops: Animation.Infinite
                            PauseAnimation { duration: 1500 }
                            NumberAnimation {
                                from: 0
                                to: -(lcdSubCopy1.implicitWidth + lcdSubClip.gapPx)
                                duration: Math.max(2500, Math.round((lcdSubCopy1.implicitWidth + lcdSubClip.gapPx) * 28))
                                easing.type: Easing.Linear
                            }
                            PropertyAction { value: 0 }
                        }
                    }
                }


                function _resetSubTrackX() {
                    lcdSubTrack.x = Qt.binding(function() {
                        return lcdSubClip.overflows ? 0 : Math.max(0, (lcdSubViewport.width - lcdSubCopy1.implicitWidth) / 2)
                    })
                }
                onOverflowsChanged: if (!overflows) _resetSubTrackX()
                Connections {
                    target: root
                    function onArtistNameChanged() { lcdSubClip._resetSubTrackX() }
                    function onArtistsJsonChanged() { lcdSubClip._resetSubTrackX() }
                    function onAlbumNameChanged() { lcdSubClip._resetSubTrackX() }
                    function onSubtitleChanged() { lcdSubClip._resetSubTrackX() }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                // @slot-height customProgressLoader 20
                Layout.preferredHeight: 12
                spacing: 6

                Text {
                    Layout.preferredWidth: 28
                    horizontalAlignment: Text.AlignRight
                    text: root.durationMs > 0 ? root.formatTime(root.displayedPosMs) : Strings.t("ASE.Web.Music.MediaComponents.Common.Badge.Live")
                    font.family: Typography.fontFamily
                    font.pixelSize: 9
                    color: root.fgTertiary
                }

                // @slot ProgressSlider id=customProgressLoader selector="PlayerBar Slider" fraction="root.durationMs > 0 ? root.displayedFraction : 0" isPlaying=root.isPlaying isLoading=root.isLoading isScrubbing=root.isScrubbing pressed=scrubMouse.pressed durationMs=root.durationMs trackHeight=6 handleHeight=18 fixed-metrics inactiveFallback=root.fgQuaternary windowActive="root.Window.window !== null && root.Window.window.visibility !== Window.Minimized" slotHeight=20
                Item {
                    id: scrubTrackContainer
                    Layout.fillWidth: true
                    Layout.preferredHeight: 12

                    // @style "PlayerBar Slider::track" keep-radius
                    Rectangle {
                        id: lcdTrackBg
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: (root.durationMs > 0 && (scrubMouse.containsMouse || root.isScrubbing)) ? 5 : 3
                        radius: height / 2
                        color: root.fgQuaternary
                        clip: true
                        Behavior on height {
                            enabled: !Theme.reducedMotion
                            NumberAnimation { duration: 120; easing.type: Easing.OutQuad }
                        }

                        // @style "PlayerBar Slider::track:active" keep-radius
                        Rectangle {
                            width: root.durationMs > 0 ? (parent.width * root.displayedFraction) : (root.isLoading ? 0 : parent.width)
                            height: parent.height
                            radius: height / 2
                            color: (scrubMouse.containsMouse || root.isScrubbing) ? Theme.accentColor : root.fgSecondary
                            Behavior on color { ColorAnimation { duration: 120 } }
                        }

                        // Apple Music-style loading shimmer sweeping across the progress track
                        Rectangle {
                            id: lcdShimmerSweep
                            visible: root.isLoading && parent.width > 0
                            width: Math.max(56, parent.width * 0.72)
                            height: parent.height
                            radius: height / 2
                            y: 0
                            x: Theme.reducedMotion ? ((parent.width - width) * 0.5) : -width
                            readonly property color shimmerPeak: root.darkSurface ? "#d9ffffff" : "#80141417"
                            readonly property color shimmerEdge: root.darkSurface ? "#00ffffff" : "#00141417"
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0.0; color: lcdShimmerSweep.shimmerEdge }
                                GradientStop { position: 0.35; color: lcdShimmerSweep.shimmerPeak }
                                GradientStop { position: 0.65; color: lcdShimmerSweep.shimmerPeak }
                                GradientStop { position: 1.0; color: lcdShimmerSweep.shimmerEdge }
                            }

                            NumberAnimation on x {
                                running: root.isLoading && root.visible && lcdTrackBg.visible && !Theme.reducedMotion
                                    && root.Window.window !== null && root.Window.window.visibility !== Window.Minimized
                                from: -lcdShimmerSweep.width
                                to: lcdTrackBg.width
                                duration: 1500
                                easing.type: Easing.InOutSine
                                loops: Animation.Infinite
                            }
                        }
                    }

                    Rectangle {
                        width: 10
                        height: 10
                        radius: 5
                        anchors.verticalCenter: parent.verticalCenter
                        x: Math.max(0, Math.min(parent.width - width, parent.width * root.displayedFraction - width / 2))
                        color: "#ffffff"
                        border.width: 1
                        border.color: root.darkSurface ? "#33ffffff" : "#22000000"
                        scale: (root.durationMs > 0 && (scrubMouse.containsMouse || root.isScrubbing)) ? 1.0 : 0.0
                        opacity: scale
                        visible: scale > 0.05
                        Behavior on scale {
                            enabled: !Theme.reducedMotion
                            NumberAnimation { duration: 120; easing.type: Easing.OutQuad }
                        }
                    }

                    MouseArea {
                        id: scrubMouse
                        anchors.fill: parent
                        enabled: root.durationMs > 0
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onPressed: (mouse) => {
                            root.isScrubbing = true
                            root.scrubFraction = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                        }
                        onPositionChanged: (mouse) => {
                            if (root.isScrubbing) {
                                root.scrubFraction = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                            }
                        }
                        onReleased: (mouse) => {
                            const f = Math.max(0.0, Math.min(1.0, mouse.x / Math.max(1, width)))
                            root.scrubFraction = f
                            root.isScrubbing = false
                            root.seekRequested(f)
                        }
                        onCanceled: root.isScrubbing = false
                    }
                }

                Text {
                    Layout.preferredWidth: 32
                    horizontalAlignment: Text.AlignLeft
                    text: root.durationMs > 0
                        ? ("-" + root.formatTime(Math.max(0, root.durationMs - root.displayedPosMs)))
                        : ""
                    font.family: Typography.fontFamily
                    font.pixelSize: 9
                    color: root.fgTertiary
                }
            }
        }

        RowLayout {
            Layout.preferredWidth: 64
            Layout.preferredHeight: 42
            Layout.alignment: Qt.AlignVCenter
            spacing: 2

            Rectangle {
                id: lcdFavBtn
                width: 30
                height: 30
                radius: Theme.radiusSm + 2
                color: lcdFavMouse.pressed ? root.fgQuaternary : (lcdFavMouse.containsMouse ? root.fgQuinary : "transparent")
                scale: lcdFavMouse.pressed ? 0.9 : 1.0
                Behavior on scale {
                    enabled: !Theme.reducedMotion
                    SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
                }
                Behavior on color { ColorAnimation { duration: 100 } }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 16
                    height: 16
                    iconWidth: 16
                    iconHeight: 16
                    source: root.isFavorited ? "qrc:/icons/favorite-filled.svg" : "qrc:/icons/favorite.svg"
                    iconColor: root.isFavorited ? Theme.favoriteColor : (lcdFavMouse.containsMouse ? root.fgPrimary : root.fgSecondary)
                }

                MouseArea {
                    id: lcdFavMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.favoriteRequested()
                }
            }

            Rectangle {
                id: lcdMoreBtn
                width: 30
                height: 30
                radius: Theme.radiusSm + 2
                color: lcdMoreMouse.pressed ? root.fgQuaternary : (lcdMoreMouse.containsMouse ? root.fgQuinary : "transparent")
                scale: lcdMoreMouse.pressed ? 0.9 : 1.0
                Behavior on scale {
                    enabled: !Theme.reducedMotion
                    SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
                }
                Behavior on color { ColorAnimation { duration: 100 } }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 16
                    height: 16
                    iconWidth: 16
                    iconHeight: 16
                    source: "qrc:/icons/more.svg"
                    iconColor: lcdMoreMouse.containsMouse ? root.fgPrimary : root.fgSecondary
                }

                MouseArea {
                    id: lcdMoreMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const pt = lcdMoreBtn.mapToGlobal(lcdMoreBtn.width / 2, 0)
                        root.contextMenuRequested(pt.x, pt.y)
                    }
                }
            }
        }
    }
}
