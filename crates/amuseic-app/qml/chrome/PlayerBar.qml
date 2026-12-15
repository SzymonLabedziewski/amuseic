pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import QtQuick.Window
import "../singletons"
import "../components"

Item {
    id: root
    property var playerBridge: null
    property Item backdropSource: null
    property bool lyricsAvailable: false
    property bool darkAmbient: false
    property bool fullscreen: false
    property bool hasLeftTrafficLights: false
    property string dockMode: Theme.layoutPlayerBarDock
    readonly property bool isDocked: dockMode === "top-docked" || dockMode === "bottom-docked"
    property bool sleepTimerMenuOpen: false
    property bool customSleepEntryOpen: false
    property double sleepTimerDeadline: 0
    property int sleepTimerDurationMs: 0
    property real sleepTimerBaseVolume: 0.8
    property real sleepTimerLastVolume: -1
    property bool sleepTimerFadeStarted: false
    property int sleepTimerClockTick: 0

    signal contextMenuRequested(var payload, real gx, real gy)
    signal expandRequested()
    signal favoriteRequested()
    signal artistClicked(string artistId, string artistName)
    signal albumClicked(string albumId, string albumName)

    readonly property bool activeTrack: playerBridge ? playerBridge.has_track : false
    readonly property int posMs: playerBridge ? playerBridge.position_ms : 0
    readonly property int durMs: playerBridge ? playerBridge.duration_ms : 0
    readonly property bool isLiveStream: playerBridge ? (playerBridge.track_kind === "stations" && durMs <= 0) : false
    readonly property bool isRadioEpisode: playerBridge ? ((playerBridge.track_kind === "stations" && durMs > 0) || playerBridge.track_kind === "uploaded-audios" || playerBridge.track_kind === "station-events") : false
    readonly property bool barIsDark: root.darkAmbient || Theme.isDark
    // @style-prop PlayerBar color
    readonly property color barFgPrimary: barIsDark ? "#f2ffffff" : "#e8141417"
    // @style-prop "PlayerBar > .subtitle" color
    readonly property color barFgSecondary: barIsDark ? "#b3ffffff" : "#8f141417"
    readonly property color barFgTertiary: barIsDark ? "#78ffffff" : "#66141417"
    readonly property color barFgQuaternary: barIsDark ? "#24ffffff" : "#1a000000"
    readonly property color barFgQuinary: barIsDark ? "#14ffffff" : "#0e000000"
    readonly property bool sleepTimerActive: sleepTimerDeadline > 0
    readonly property int sleepTimerRemainingSeconds: {
        const tick = sleepTimerClockTick
        return Math.max(0, Math.ceil((sleepTimerDeadline - Date.now()) / 1000))
    }

    implicitHeight: Theme.chromePlayerHeight

    function formatSleepTime(seconds) {
        const total = Math.max(0, seconds)
        const mins = Math.floor(total / 60)
        const secs = total % 60
        const hours = Math.floor(mins / 60)
        if (hours > 0) {
            const remainingMins = mins % 60
            return hours + ":" + (remainingMins < 10 ? "0" : "") + remainingMins
        }
        return mins + ":" + (secs < 10 ? "0" : "") + secs
    }

    function openSleepTimerMenu() {
        customSleepEntryOpen = false
        sleepTimerMenuOpen = true
    }

    function closeSleepTimerMenu() {
        sleepTimerMenuOpen = false
        customSleepEntryOpen = false
    }

    function startSleepTimer(minutes) {
        if (!playerBridge || !Number.isInteger(minutes) || minutes < 1 || minutes > 1440) return
        const volume = sleepTimerActive && sleepTimerFadeStarted
            ? sleepTimerBaseVolume
            : playerBridge.volume
        if (sleepTimerActive && sleepTimerFadeStarted)
            playerBridge.set_volume_level(volume)
        sleepTimerBaseVolume = volume
        sleepTimerLastVolume = volume
        sleepTimerDurationMs = minutes * 60 * 1000
        sleepTimerDeadline = Date.now() + sleepTimerDurationMs
        sleepTimerFadeStarted = false
        sleepTimerMenuOpen = false
        customSleepEntryOpen = false
        customSleepInput.text = ""
        sleepTimerClockTick++
        sleepTimerClock.start()
    }

    function restoreSleepTimerVolume() {
        if (!playerBridge || !sleepTimerFadeStarted) return
        playerBridge.set_volume_level(sleepTimerBaseVolume)
        sleepTimerLastVolume = sleepTimerBaseVolume
        sleepTimerFadeStarted = false
    }

    function cancelSleepTimer() {
        sleepTimerClock.stop()
        restoreSleepTimerVolume()
        sleepTimerDeadline = 0
        sleepTimerLastVolume = -1
        sleepTimerClockTick++
    }

    function setVolumeFromUser(volume) {
        if (!playerBridge) return
        if (sleepTimerActive) {
            sleepTimerBaseVolume = volume
            sleepTimerLastVolume = volume
        }
        playerBridge.set_volume_level(volume)
    }

    Timer {
        id: sleepTimerClock
        interval: 1000
        repeat: true
        onTriggered: {
            root.sleepTimerClockTick++
            const remainingMs = root.sleepTimerDeadline - Date.now()
            if (remainingMs <= 0) {
                stop()
                root.restoreSleepTimerVolume()
                root.sleepTimerDeadline = 0
                root.sleepTimerFadeStarted = false
                if (root.playerBridge) {
                    root.playerBridge.pause_playback()
                }
                return
            }

            const fadeDurationMs = Math.min(30000, root.sleepTimerDurationMs)
            if (remainingMs <= fadeDurationMs && root.playerBridge && root.playerBridge.is_playing) {
                root.sleepTimerFadeStarted = true
                const targetVolume = root.sleepTimerBaseVolume * remainingMs / fadeDurationMs
                if (Math.abs(targetVolume - root.sleepTimerLastVolume) >= 0.01) {
                    root.playerBridge.set_volume_level(targetVolume)
                    root.sleepTimerLastVolume = targetVolume
                }
            }
        }
    }

    Connections {
        target: root.playerBridge
        function onIs_playingChanged() {
            if (root.playerBridge && !root.playerBridge.is_playing)
                root.restoreSleepTimerVolume()
        }
    }

    Item {
        id: bar
        anchors.centerIn: parent
        width: root.isDocked ? parent.width : Math.min(Theme.chromePlayerMaxWidth, parent.width - 24)
        height: Theme.chromePlayerHeight
        visible: !root.fullscreen

        readonly property int barRadius: root.isDocked ? 0 : (Theme.layoutPlayerBarRadius >= 0 ? Theme.layoutPlayerBarRadius : (Theme.radiusLg + 2))
        readonly property bool wideLayout: width >= 560

        // @style PlayerBar kind=shadow keep-radius
        RectShadow {
            visible: !root.isDocked
            radius: bar.barRadius
            offsetX: 0
            offsetY: 10
            blur: 40
            spread: 0
            color: root.barIsDark ? "#59000000" : Theme.glassMaterialShadowColor
            hollow: true
        }

        // @style PlayerBar kind=backdrop keep-radius
        GlassBackdrop {
            anchors.fill: parent
            visible: !Theme.increasedContrast && root.backdropSource !== null
            sourceItem: root.backdropSource
            live: root.visible && !Theme.increasedContrast && root.backdropSource !== null
            blurStrength: Theme.hasCustomTheme ? Theme.effectiveGlassBlurStrength : 0.85
            saturation: Theme.hasCustomTheme ? Theme.effectiveGlassSaturation : 1.35
            downscale: 2.0
            cornerRadius: bar.barRadius
            sourceRect: {
                if (!root.backdropSource) return Qt.rect(0, 0, 1, 1)
                const bw = root.backdropSource.width
                const bh = root.backdropSource.height
                if (bw <= 0 || bh <= 0 || bar.width <= 0 || bar.height <= 0) return Qt.rect(0, 0, 1, 1)
                const srcOffsetX = root.backdropSource.x + (root.backdropSource.parent ? root.backdropSource.parent.x : 0)
                const srcOffsetY = root.backdropSource.y + (root.backdropSource.parent ? root.backdropSource.parent.y : 0)
                const rx = Math.max(0, Math.min(bw - 1, root.x + bar.x - srcOffsetX))
                const ry = Math.max(0, Math.min(bh - 1, root.y + bar.y - srcOffsetY))
                const rw = Math.max(1, Math.min(bw - rx, bar.width))
                const rh = Math.max(1, Math.min(bh - ry, bar.height))
                return Qt.rect(rx, ry, rw, rh)
            }
        }

        // @style PlayerBar gradient keep-radius gradient-radius=bar.barRadius gradient-fallback=Theme.playerBackground
        Rectangle {
            id: glassBg
            anchors.fill: parent
            radius: bar.barRadius
            color: {
                if (Theme.hasCustomTheme) {
                    const c = Theme.playerBackground
                    if (Theme.increasedContrast) return Qt.rgba(c.r, c.g, c.b, 1.0)
                    return c.a >= 0.99 ? Qt.rgba(c.r, c.g, c.b, Theme.effectiveGlassTintOpacity) : c
                }
                return Theme.increasedContrast
                    ? (root.barIsDark ? "#16161a" : "#f0f0f3")
                    : (root.barIsDark ? "#b81e1e22" : "#ccf7f7f9")
            }
            border.width: root.isDocked ? 0 : 1
            border.color: Theme.increasedContrast
                ? Theme.glassMaterialInnerStroke
                : (Theme.hasCustomTheme ? Theme.glassMaterialInnerStroke : (root.barIsDark ? "#2bffffff" : "#1f000000"))
        }

        Rectangle {
            visible: root.isDocked
            x: 0
            y: root.dockMode === "top-docked" ? (parent.height - 1) : 0
            width: parent.width
            height: 1
            color: Theme.navigationBorderColor
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
        }
        DragHandler {
            enabled: root.dockMode === "top-docked"
            target: null
            onActiveChanged: if (active && root.Window.window) root.Window.window.startSystemMove()
        }
        WheelHandler {
            acceptedDevices: PointerDevice.AllDevices
            onWheel: (wheel) => { wheel.accepted = true }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: (root.dockMode === "top-docked" && root.hasLeftTrafficLights) ? 84 : 14
            anchors.rightMargin: 14
            spacing: 12

            Item {
                Layout.preferredWidth: bar.wideLayout ? 184 : leftControls.implicitWidth
                Layout.fillHeight: true

                RowLayout {
                    id: leftControls
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    opacity: root.activeTrack ? 1.0 : 0.35

                    PlayerIconButton {
                        iconSource: "qrc:/icons/shuffle.svg"
                        iconSize: 17
                        enabled: root.activeTrack && !root.isRadioEpisode && !root.isLiveStream
                        opacity: (root.isRadioEpisode || root.isLiveStream) ? 0.3 : 1.0
                        active: enabled && (root.playerBridge ? root.playerBridge.is_shuffled : false)
                        visible: bar.width >= 520
                        onClicked: if (root.playerBridge) root.playerBridge.toggle_shuffle()
                    }

                    PlayerIconButton {
                        iconSource: root.isRadioEpisode ? "qrc:/icons/seek-back-30.svg" : "qrc:/icons/previous.svg"
                        iconSize: root.isRadioEpisode ? 21 : 20
                        enabled: root.activeTrack && !root.isLiveStream
                        opacity: root.isLiveStream ? 0.3 : 1.0
                        onClicked: {
                            if (!root.playerBridge) return
                            if (root.isRadioEpisode) {
                                root.playerBridge.seek_ms(Math.max(0, root.posMs - 30000))
                            } else {
                                root.playerBridge.previous_track()
                            }
                        }
                    }

                    PlayerIconButton {
                        objectName: "playPauseButton"
                        iconSource: (root.playerBridge && root.playerBridge.is_playing) ? "qrc:/icons/pause.svg" : "qrc:/icons/play.svg"
                        iconSize: 22
                        buttonSize: 38
                        isHero: true
                        enabled: root.activeTrack
                        triggerOnPress: true
                        iconColorOverride: root.barFgPrimary
                        onClicked: if (root.playerBridge) root.playerBridge.toggle_play()
                    }

                    PlayerIconButton {
                        iconSource: root.isRadioEpisode ? "qrc:/icons/seek-forward-30.svg" : "qrc:/icons/next.svg"
                        iconSize: root.isRadioEpisode ? 21 : 20
                        enabled: root.activeTrack && !root.isLiveStream
                        opacity: root.isLiveStream ? 0.3 : 1.0
                        onClicked: {
                            if (!root.playerBridge) return
                            if (root.isRadioEpisode) {
                                root.playerBridge.seek_ms(root.durMs > 0 ? Math.min(root.durMs, root.posMs + 30000) : (root.posMs + 30000))
                            } else {
                                root.playerBridge.next_track()
                            }
                        }
                    }

                    PlayerIconButton {
                        iconSource: (root.playerBridge && root.playerBridge.repeat_mode === 1) ? "qrc:/icons/repeat-one.svg" : "qrc:/icons/repeat.svg"
                        iconSize: 17
                        enabled: root.activeTrack && !root.isRadioEpisode && !root.isLiveStream
                        opacity: (root.isRadioEpisode || root.isLiveStream) ? 0.3 : 1.0
                        active: enabled && (root.playerBridge ? root.playerBridge.repeat_mode > 0 : false)
                        visible: bar.width >= 520
                        onClicked: if (root.playerBridge) root.playerBridge.cycle_repeat()
                    }
                }
            }

            LcdDisplay {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignVCenter
                darkSurface: root.barIsDark
                hasTrack: root.activeTrack
                isLoading: root.playerBridge ? root.playerBridge.is_loading : false
                isPlaying: root.playerBridge ? root.playerBridge.is_playing : false
                isFavorited: root.playerBridge ? root.playerBridge.track_is_favorited : false
                title: root.playerBridge ? root.playerBridge.track_title : ""
                isExplicit: root.playerBridge ? root.playerBridge.track_is_explicit : false
                subtitle: root.playerBridge ? root.playerBridge.track_subtitle : ""
                artistName: root.playerBridge ? root.playerBridge.track_artist : ""
                albumName: root.playerBridge ? root.playerBridge.track_album : ""
                artistId: root.playerBridge ? root.playerBridge.track_artist_id : ""
                artistsJson: root.playerBridge ? root.playerBridge.track_artists_json : "[]"
                albumId: root.playerBridge ? root.playerBridge.track_album_id : ""
                artworkUrl: root.playerBridge ? root.playerBridge.track_artwork_url : ""
                audioBadge: root.playerBridge ? root.playerBridge.audio_badge : ""
                singEnabled: root.playerBridge ? !!root.playerBridge.sing_enabled : false
                positionMs: root.playerBridge ? root.playerBridge.position_ms : 0
                durationMs: root.playerBridge ? root.playerBridge.duration_ms : 0
                progress: root.playerBridge ? root.playerBridge.progress : 0.0
                onSeekRequested: (fraction) => {
                    if (root.playerBridge) root.playerBridge.seek_fraction(fraction)
                }
                onExpandRequested: root.expandRequested()
                onFavoriteRequested: root.favoriteRequested()
                onArtistClicked: (aid, aname) => root.artistClicked(aid, aname)
                onAlbumClicked: (albid, albname) => root.albumClicked(albid, albname)
                onContextMenuRequested: (gx, gy) => {
                    if (!root.playerBridge || !root.playerBridge.has_track) return
                    root.contextMenuRequested({
                        id: root.playerBridge.track_id,
                        kind: root.playerBridge.track_kind || "songs",
                        title: root.playerBridge.track_title,
                        artist_name: root.playerBridge.track_artist,
                        album_name: root.playerBridge.track_album,
                        artwork_url: root.playerBridge.track_artwork_url,
                        artist_id: root.playerBridge.track_artist_id,
                        album_id: root.playerBridge.track_album_id
                    }, gx, gy)
                }
            }

            Item {
                Layout.preferredWidth: rightControls.implicitWidth
                Layout.fillHeight: true

                RowLayout {
                    id: rightControls
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6

                    PlayerIconButton {
                        id: lyricsBtn
                        iconSource: (root.playerBridge && root.playerBridge.lyrics_open) ? "qrc:/icons/lyrics-filled.svg" : "qrc:/icons/lyrics.svg"
                        iconSize: 19
                        active: root.playerBridge ? root.playerBridge.lyrics_open : false
                        enabled: root.activeTrack
                        opacity: (root.activeTrack && !enabled) ? 0.35 : 1.0
                        onClicked: {
                            if (!root.playerBridge) return
                            var next = !root.playerBridge.lyrics_open
                            root.playerBridge.lyrics_open = next
                            if (next) root.playerBridge.queue_open = false
                        }
                    }

                    PlayerIconButton {
                        iconSource: (root.playerBridge && root.playerBridge.queue_open) ? "qrc:/icons/queue-filled.svg" : "qrc:/icons/queue.svg"
                        iconSize: 19
                        active: root.playerBridge ? root.playerBridge.queue_open : false
                        onClicked: {
                            if (!root.playerBridge) return
                            var next = !root.playerBridge.queue_open
                            root.playerBridge.queue_open = next
                            if (next) root.playerBridge.lyrics_open = false
                        }
                    }

                    VolumeControl {
                        darkSurface: root.barIsDark
                        volume: root.playerBridge ? root.playerBridge.volume : 0.8
                        muted: root.playerBridge ? root.playerBridge.is_muted : false
                        compact: !bar.wideLayout
                        onToggleMute: if (root.playerBridge) root.playerBridge.toggle_mute()
                        onVolumeChangedByUser: (v) => root.setVolumeFromUser(v)
                    }
                }
            }
        }

        // @style ContextMenu
        Item {
            id: sleepTimerPanel
            parent: root
            x: bar.x + bar.width - width
            y: root.dockMode === "top-docked" ? (bar.y + bar.height + 8) : (bar.y - height - 8)
            z: 20
            width: 208
            height: root.sleepTimerActive ? 264 : 208
            visible: opacity > 0.01
            opacity: root.sleepTimerMenuOpen ? 1.0 : 0.0
            scale: root.sleepTimerMenuOpen ? 1.0 : 0.96
            enabled: root.sleepTimerMenuOpen
            transformOrigin: root.dockMode === "top-docked" ? Item.TopRight : Item.BottomRight

            Behavior on opacity {
                NumberAnimation {
                    duration: Theme.reducedMotion ? 0 : Theme.animBottomSheetMs
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Theme.bezierStandardDecelerate
                }
            }
            Behavior on scale {
                enabled: !Theme.reducedMotion
                SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
            }

            RectShadow {
                radius: Theme.radiusMd
                offsetY: 8
                blur: 24
                color: "#44000000"
                hollow: true
            }

            GlassBackdrop {
                anchors.fill: parent
                visible: sleepTimerPanel.visible && !Theme.increasedContrast && root.backdropSource !== null
                sourceItem: root.backdropSource
                live: sleepTimerPanel.visible && !Theme.increasedContrast && root.backdropSource !== null
                blurStrength: Theme.glassBlurStrength
                saturation: Theme.glassSaturation
                cornerRadius: Theme.radiusMd
                sourceRect: {
                    const _deps = sleepTimerPanel.x + sleepTimerPanel.y + sleepTimerPanel.width + sleepTimerPanel.height + root.x + root.y
                    if (!root.backdropSource || root.backdropSource.width <= 0 || root.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                    const pt = sleepTimerPanel.mapToItem(root.backdropSource, 0, 0)
                    return Qt.rect(pt.x, pt.y, Math.max(1, sleepTimerPanel.width), Math.max(1, sleepTimerPanel.height))
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: Theme.radiusMd
                color: Theme.increasedContrast
                    ? Theme.glassMaterialBackground
                    : (root.barIsDark ? "#c4222228" : "#d8ffffff")
                border.width: 1
                border.color: root.barIsDark ? "#33ffffff" : "#1f000000"
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 12
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        Layout.fillWidth: true
                        text: Strings.t("Amuseic.Player.SleepTimer")
                        color: root.barFgPrimary
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                    }

                    Item {
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24
                        Accessible.name: Strings.t("Amuseic.Player.SleepTimerClose")

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 12
                            height: 12
                            iconWidth: 12
                            iconHeight: 12
                            source: "qrc:/icons/close.svg"
                            iconColor: closeTimerMouse.containsMouse ? root.barFgPrimary : root.barFgSecondary
                        }

                        MouseArea {
                            id: closeTimerMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.closeSleepTimerMenu()
                        }
                    }
                }

                Text {
                    visible: root.sleepTimerActive
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Player.SleepTimerRemaining", { time: root.formatSleepTime(root.sleepTimerRemainingSeconds) })
                    color: root.barFgSecondary
                    font.pixelSize: 12
                }

                GridLayout {
                    Layout.fillWidth: true
                    columns: 3
                    rowSpacing: 6
                    columnSpacing: 6

                    Repeater {
                        model: [5, 10, 15, 30, 45, 60]

                        Rectangle {
                            required property int modelData
                            Layout.fillWidth: true
                            Layout.preferredHeight: 30
                            radius: Theme.radiusSm
                            color: durationMouse.pressed
                                ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, 0.24)
                                : (durationMouse.containsMouse
                                    ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, 0.14)
                                    : (root.barIsDark ? "#18ffffff" : "#0d000000"))

                            Text {
                                anchors.centerIn: parent
                                text: Strings.t("Amuseic.Player.SleepTimerMinutes", { minutes: String(parent.modelData) })
                                color: root.barFgPrimary
                                font.pixelSize: 12
                            }

                            MouseArea {
                                id: durationMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.startSleepTimer(parent.modelData)
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    visible: !root.customSleepEntryOpen

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 30
                        radius: Theme.radiusSm
                        color: customDurationMouse.pressed
                            ? root.barFgQuaternary
                            : (customDurationMouse.containsMouse ? root.barFgQuinary : "transparent")

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("Amuseic.Player.SleepTimerCustomAction")
                            color: root.barFgSecondary
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: customDurationMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.customSleepEntryOpen = true
                                customSleepInput.forceActiveFocus()
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    visible: root.customSleepEntryOpen

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 30
                        radius: Theme.radiusSm
                        color: root.barIsDark ? "#18ffffff" : "#0d000000"

                        TextInput {
                            id: customSleepInput
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            verticalAlignment: TextInput.AlignVCenter
                            color: root.barFgPrimary
                            font.pixelSize: 11
                            validator: IntValidator { bottom: 1; top: 1440 }
                            inputMethodHints: Qt.ImhDigitsOnly
                            Accessible.name: Strings.t("Amuseic.Player.SleepTimerCustom")
                            Keys.onReturnPressed: {
                                if (acceptableInput)
                                    root.startSleepTimer(Number(text))
                            }

                            Text {
                                anchors.fill: parent
                                verticalAlignment: Text.AlignVCenter
                                text: Strings.t("Amuseic.Player.SleepTimerCustom")
                                color: root.barFgTertiary
                                font: customSleepInput.font
                                visible: customSleepInput.text.length === 0
                                elide: Text.ElideRight
                            }
                        }
                    }

                    Rectangle {
                        Layout.preferredWidth: 54
                        Layout.preferredHeight: 30
                        radius: Theme.radiusSm
                        color: customSleepInput.acceptableInput
                            ? (customStartMouse.pressed
                                ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, 0.24)
                                : Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, 0.14))
                            : (root.barIsDark ? "#18ffffff" : "#0d000000")
                        opacity: customSleepInput.acceptableInput ? 1 : 0.45

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("Amuseic.Player.SleepTimerStart")
                            color: root.barFgPrimary
                            font.pixelSize: 12
                        }

                        MouseArea {
                            id: customStartMouse
                            anchors.fill: parent
                            enabled: customSleepInput.acceptableInput
                            hoverEnabled: enabled
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: root.startSleepTimer(Number(customSleepInput.text))
                        }
                    }
                }

                Rectangle {
                    visible: root.sleepTimerActive
                    Layout.fillWidth: true
                    Layout.preferredHeight: 30
                    radius: Theme.radiusSm
                    color: cancelMouse.pressed
                        ? root.barFgQuaternary
                        : (cancelMouse.containsMouse ? root.barFgQuinary : "transparent")

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Player.SleepTimerOff")
                        color: root.barFgSecondary
                        font.pixelSize: 12
                    }

                    MouseArea {
                        id: cancelMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.cancelSleepTimer()
                            root.closeSleepTimerMenu()
                        }
                    }
                }
            }
        }
    }

    component PlayerIconButton: Item {
        id: btnRoot
        property url iconSource: ""
        property int iconSize: 18
        property int buttonSize: 32
        property bool active: false
        property bool isHero: false
        property color iconColorOverride: active ? Theme.accentColor : root.barFgSecondary
        property bool triggerOnPress: false
        signal clicked()

        width: buttonSize
        height: buttonSize
        scale: (btnRoot.enabled && btnMouse.pressed) ? 0.88 : 1.0
        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        // @style "PlayerBar > .controls" kind=transport hero=btnRoot.isHero active=btnRoot.active pressed=btnMouse.pressed hovered=btnMouse.containsMouse enabled=btnRoot.enabled morph
        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusSm + 2
            color: !btnRoot.enabled
                ? "transparent"
                : (btnRoot.active
                    ? (btnMouse.pressed ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, 0.28) : Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, 0.16))
                    : (btnMouse.pressed ? root.barFgQuaternary : (btnMouse.containsMouse ? root.barFgQuinary : "transparent")))
            Behavior on color { ColorAnimation { duration: 110 } }
        }

        // @style "PlayerBar > .controls" kind=transport-icon hero=btnRoot.isHero active=btnRoot.active
        SvgIcon {
            anchors.centerIn: parent
            width: iconSize
            height: iconSize
            iconWidth: iconSize
            iconHeight: iconSize
            source: iconSource
            iconColor: iconColorOverride
        }

        MouseArea {
            id: btnMouse
            anchors.fill: parent
            enabled: btnRoot.enabled
            hoverEnabled: btnRoot.enabled
            cursorShape: btnRoot.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onPressed: (mouse) => {
                if (btnRoot.enabled && btnRoot.triggerOnPress && mouse.button === Qt.LeftButton) btnRoot.clicked()
            }
            onClicked: if (btnRoot.enabled && !btnRoot.triggerOnPress) btnRoot.clicked()
        }
    }
}
