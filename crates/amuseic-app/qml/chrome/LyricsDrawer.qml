import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import QtQuick.Window
import "../singletons"
import "../components"
import com.amuseic.lyrics 1.0

Item {
    id: root
    implicitWidth: Theme.rightPanelWidth
    width: Theme.rightPanelWidth
    property var playerBridge: null
    property var lyricsBridge: null
    property Item backdropSource: null
    property bool docked: false
    property int topWindowInset: 0
    property string ambientBgColor: ""
    property bool ambientIsDark: false
    property bool langMenuOpen: false
    property bool optionsMenuOpen: false

    signal closeRequested()

    readonly property bool hasTranslations: lyricsBridge ? lyricsBridge.has_translations : false
    readonly property bool hasTransliterations: lyricsBridge ? lyricsBridge.has_transliterations : false
    readonly property bool showTranslation: lyricsBridge ? lyricsBridge.show_translation : false
    readonly property bool showTransliteration: lyricsBridge ? lyricsBridge.show_transliteration : false
    readonly property bool effDark: root.ambientBgColor.length > 0 ? root.ambientIsDark : Theme.isDark
    readonly property color effFg: root.ambientBgColor.length > 0
        ? (root.ambientIsDark ? "#f2ffffff" : "#e8141417")
        : Theme.systemPrimary

    // @style-prop LyricsDrawer borderRadius
    readonly property int panelRadius: Theme.radiusLg

    onVisibleChanged: if (!visible) { langMenuOpen = false; optionsMenuOpen = false }

    // @style LyricsDrawer kind=shadow keep-radius
    RectShadow {
        visible: !root.docked && !Theme.increasedContrast && root.visible && root.width > 0 && root.height > 0
        radius: root.panelRadius
        offsetX: 0
        offsetY: 10
        blur: 40
        spread: 0
        color: Theme.glassMaterialShadowColor
        hollow: true
    }

    // @style LyricsDrawer kind=backdrop keep-radius
    GlassBackdrop {
        anchors.fill: parent
        visible: !Theme.increasedContrast && root.backdropSource !== null
        sourceItem: root.backdropSource
        live: root.visible && !Theme.increasedContrast && root.backdropSource !== null
        blurStrength: Theme.effectiveGlassBlurStrength
        saturation: Theme.effectiveGlassSaturation
        downscale: 2.0
        cornerRadius: root.docked ? 0 : root.panelRadius
        sourceRect: {
            if (!root.backdropSource) return Qt.rect(0, 0, 1, 1)
            const bw = root.backdropSource.width
            const bh = root.backdropSource.height
            if (bw <= 0 || bh <= 0) return Qt.rect(0, 0, 1, 1)
            const srcOffsetY = root.backdropSource.parent ? root.backdropSource.parent.y : 0
            const rx = Math.max(0, Math.min(bw - 1, root.x))
            const ry = Math.max(0, Math.min(bh - 1, root.y - srcOffsetY))
            return Qt.rect(rx, ry, Math.max(1, root.width), Math.max(1, root.height))
        }
    }

    // @style LyricsDrawer keep-radius
    Rectangle {
        anchors.fill: parent
        radius: root.docked ? 0 : root.panelRadius
        color: root.docked
            ? Theme.sidebarGlassTint(root.ambientBgColor.length > 0, root.ambientIsDark)
            : (Theme.increasedContrast
                ? Theme.glassMaterialBackground
                : (Theme.isDark ? "#eb202024" : "#f0ffffff"))
        border.width: root.docked ? 0 : 1
        border.color: Theme.glassMaterialInnerStroke

        Rectangle {
            visible: root.docked
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: 1
            color: Theme.navigationBorderColor
        }
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onClicked: { root.langMenuOpen = false; root.optionsMenuOpen = false }
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    readonly property real drawerDpr: (Window.window && Window.window.devicePixelRatio > 0) ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    Rectangle {
        id: lyricsEdgeMask
        anchors.fill: parent
        anchors.topMargin: root.docked ? root.topWindowInset : 0
        visible: false
        layer.enabled: root.visible
        layer.smooth: true
        layer.textureSize: Qt.size(4, Math.max(1, Math.round(height)))
        gradient: Gradient {
            GradientStop { position: 0.00; color: "#00ffffff" }
            GradientStop { position: 0.12; color: "#ffffffff" }
            GradientStop { position: 0.82; color: "#ffffffff" }
            GradientStop { position: 1.00; color: "#00ffffff" }
        }
    }

    // The masked layer spans the full drawer width so line blur halos aren't
    // cut off at the text's left/right edges by the layer texture bounds.
    Item {
        id: drawerLyricsLayer
        anchors.fill: parent
        anchors.topMargin: root.docked ? root.topWindowInset : 0
        layer.enabled: root.visible
        layer.smooth: true
        layer.textureSize: Qt.size(Math.max(1, Math.round(width * root.drawerDpr)), Math.max(1, Math.round(height * root.drawerDpr)))
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: lyricsEdgeMask
            maskThresholdMin: 0.0
            maskSpreadAtMin: 1.0
        }

        LyricsView {
            id: drawerYouLyView
            rendererId: Theme.lyricsRenderer
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 16
            playerBridge: root.playerBridge
            lyricsBridge: root.lyricsBridge
            fullscreenMode: false
            defaultLyricColor: root.effFg
            active: root.visible
            baseFontSize: Theme.lyricsFontSize
            blurInactiveEnabled: Theme.lyricsBlurInactive
            replaceWithRomanization: Theme.lyricsLargerTextMode === "romanization"
            relaxScroll: true
            writtenByLabel: Strings.t("Amuseic.Lyrics.WrittenBy")
            providedByLabel: Strings.t("Amuseic.Lyrics.ProvidedBy")
            syncedByLabel: Strings.t("Amuseic.Lyrics.SyncedBy")
            lyricsNotAvailableLabel: Strings.t("Amuseic.Lyrics.NotAvailable")
            timingResetToastText: Strings.t("Amuseic.Lyrics.TimingReset")
            timingOffsetToastTemplate: Strings.t("Amuseic.Lyrics.TimingOffset")
            onSeekToMs: (ms) => {
                root.langMenuOpen = false
                root.optionsMenuOpen = false
                if (root.playerBridge) root.playerBridge.seek_ms(ms)
            }
        }
    }

    Item {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: root.topWindowInset > 0 ? root.topWindowInset : 32
        visible: root.docked
        z: 5

        DragHandler {
            enabled: root.docked
            target: null
            onActiveChanged: if (active && root.Window.window) root.Window.window.startSystemMove()
        }
    }

    Rectangle {
        id: langPopover
        visible: opacity > 0.01 && (root.hasTranslations || root.hasTransliterations || (Theme.lyricsOfflineRomanization && root.lyricsBridge && root.lyricsBridge.has_lyrics))
        opacity: root.langMenuOpen ? 1.0 : 0.0
        scale: root.langMenuOpen ? 1.0 : 0.92
        transformOrigin: Item.BottomRight
        anchors.right: parent.right
        anchors.bottom: floatingControlsRow.top
        anchors.rightMargin: 16
        anchors.bottomMargin: 8
        width: 196
        height: langMenuCol.implicitHeight + 12
        radius: Theme.radiusMd
        color: root.effDark ? "#eb2c2c30" : "#f5ffffff"
        border.width: 1
        border.color: root.effDark ? "#28ffffff" : "#1f000000"
        z: 10

        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.AllButtons
        }

        Behavior on opacity {
            NumberAnimation {
                duration: Theme.reducedMotion ? 0 : Theme.animBottomSheetMs
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.bezierStandardDecelerate
            }
        }
        Behavior on scale {
            enabled: !Theme.reducedMotion
            NumberAnimation {
                duration: Theme.animBottomSheetMs
                easing.type: Easing.BezierSpline
                easing.bezierCurve: Theme.bezierEmphasizedDecelerate
            }
        }

        ColumnLayout {
            id: langMenuCol
            anchors.fill: parent
            anchors.margins: 6
            spacing: 2

            Rectangle {
                visible: root.hasTranslations || (Theme.lyricsOfflineRomanization && root.lyricsBridge && root.lyricsBridge.has_lyrics)
                Layout.fillWidth: true
                height: 32
                radius: Theme.radiusSm
                color: trMenuM.containsMouse ? (root.effDark ? "#22ffffff" : "#12000000") : "transparent"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 8

                    SvgIcon {
                        width: 16
                        height: 16
                        iconWidth: 16
                        iconHeight: 16
                        source: root.showTranslation ? "qrc:/icons/translate-on.svg" : "qrc:/icons/translate.svg"
                        iconColor: root.showTranslation ? Theme.accentColor : root.effFg
                    }

                    Text {
                        Layout.fillWidth: true
                        text: (root.lyricsBridge && root.lyricsBridge.translation_loading)
                            ? Strings.t("Amuseic.Lyrics.Translating")
                            : (root.showTranslation ? Strings.t("Amuseic.Lyrics.HideTranslation") : Strings.t("Amuseic.Lyrics.ShowTranslation"))
                        font.family: Typography.fontFamily
                        font.pixelSize: 13
                        color: root.effFg
                    }
                }

                MouseArea {
                    id: trMenuM
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        if (root.lyricsBridge) {
                            root.lyricsBridge.set_translation_enabled(!root.showTranslation)
                        }
                        root.langMenuOpen = false
                    }
                }
            }

            Rectangle {
                visible: root.hasTransliterations || (Theme.lyricsOfflineRomanization && root.lyricsBridge && root.lyricsBridge.has_lyrics)
                Layout.fillWidth: true
                height: 32
                radius: Theme.radiusSm
                color: tlMenuM.containsMouse ? (root.effDark ? "#22ffffff" : "#12000000") : "transparent"

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 8

                    Text {
                        text: "Aa"
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        font.weight: Font.Bold
                        color: root.showTransliteration ? Theme.accentColor : root.effFg
                    }

                    Text {
                        Layout.fillWidth: true
                        text: (root.lyricsBridge && root.lyricsBridge.transliteration_loading)
                            ? Strings.t("Amuseic.Lyrics.Transliterating")
                            : (root.showTransliteration ? Strings.t("Amuseic.Lyrics.HidePronunciation") : Strings.t("Amuseic.Lyrics.ShowPronunciation"))
                        font.family: Typography.fontFamily
                        font.pixelSize: 13
                        color: root.effFg
                    }
                }

                MouseArea {
                    id: tlMenuM
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        if (root.lyricsBridge) {
                            root.lyricsBridge.set_transliteration_enabled(!root.showTransliteration)
                        }
                        root.langMenuOpen = false
                    }
                }
            }
        }
    }

    Rectangle {
        id: optionsPopover
        visible: opacity > 0.01
        opacity: root.optionsMenuOpen ? 1.0 : 0.0
        scale: root.optionsMenuOpen ? 1.0 : 0.92
        transformOrigin: Item.BottomRight
        anchors.right: parent.right
        anchors.bottom: floatingControlsRow.top
        anchors.rightMargin: 16
        anchors.bottomMargin: 8
        width: 224
        height: optionsCol.implicitHeight + 16
        radius: 8
        color: root.effDark ? "#f218181a" : "#f5ffffff"
        border.width: 1
        border.color: root.effDark ? "#24ffffff" : "#1f000000"
        z: 11

        Behavior on opacity { NumberAnimation { duration: Theme.reducedMotion ? 0 : 140; easing.type: Easing.OutQuad } }
        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        ColumnLayout {
            id: optionsCol
            anchors.fill: parent
            anchors.margins: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: {
                    const v = Math.round(drawerYouLyView.userOffsetMs);
                    return (v > 0 ? "+" : "") + v + " ms";
                }
                font.family: Typography.fontFamily
                font.pixelSize: 18
                font.weight: Font.DemiBold
                color: root.effFg
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: [-500, -100, 100, 500]
                    Rectangle {
                        required property int modelData
                        Layout.fillWidth: true
                        height: 28
                        radius: 6
                        color: stepM.containsMouse ? (root.effDark ? "#29ffffff" : "#1a000000") : (root.effDark ? "#14ffffff" : "#0d000000")
                        border.width: 1
                        border.color: root.effDark ? "#14ffffff" : "#12000000"

                        Text {
                            anchors.centerIn: parent
                            text: (modelData > 0 ? "+" : "") + modelData
                            font.family: Typography.fontFamily
                            font.pixelSize: 11
                            font.weight: Font.Medium
                            color: root.effFg
                        }

                        MouseArea {
                            id: stepM
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: drawerYouLyView.adjustUserOffsetMs(modelData, false)
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Rectangle {
                    Layout.fillWidth: true
                    height: 26
                    radius: 5
                    color: rstM.containsMouse ? (root.effDark ? "#22ffffff" : "#12000000") : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("Reset")
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: root.effFg
                        opacity: 0.7
                    }

                    MouseArea {
                        id: rstM
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: drawerYouLyView.adjustUserOffsetMs(0, true)
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    height: 26
                    radius: 5
                    color: relM.containsMouse ? (root.effDark ? "#22ffffff" : "#12000000") : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Lyrics.Reload")
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: root.effFg
                        opacity: 0.85
                    }

                    MouseArea {
                        id: relM
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            if (root.lyricsBridge && root.lyricsBridge.song_id) {
                                root.lyricsBridge.reload_with_provider("");
                                drawerYouLyView.showToast(Strings.t("Amuseic.Lyrics.Reloading"));
                            }
                            root.optionsMenuOpen = false;
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                height: 1
                color: root.effDark ? "#1affffff" : "#14000000"
            }

            Text {
                Layout.fillWidth: true
                text: Strings.t("Amuseic.Lyrics.Source")
                font.family: Typography.fontFamily
                font.pixelSize: 10
                font.weight: Font.DemiBold
                color: root.effFg
                opacity: 0.55
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 3
                columnSpacing: 4
                rowSpacing: 4

                Repeater {
                    model: {
                        const base = [
                            { id: "auto", label: "Auto" },
                            { id: "apple", label: "Apple" },
                            { id: "kpoe", label: "Lyrics+" },
                            { id: "lrcred", label: "lrc.red" },
                            { id: "unison", label: "Unison" },
                            { id: "lrclib", label: "LRCLIB" }
                        ];
                        if (Theme.lyricsCustomKpoeUrl && Theme.lyricsCustomKpoeUrl.trim().length > 0) {
                            base.push({ id: "customkpoe", label: "Custom" });
                        }
                        return base;
                    }

                    Rectangle {
                        required property var modelData
                        readonly property bool isCurrent: root.lyricsBridge
                            && (root.lyricsBridge.active_provider === modelData.id
                                || (modelData.id === "auto" && root.lyricsBridge.active_provider === ""))
                        Layout.fillWidth: true
                        height: 24
                        radius: 5
                        color: isCurrent
                            ? Theme.accentColor
                            : (provM.containsMouse ? (root.effDark ? "#29ffffff" : "#1a000000") : (root.effDark ? "#14ffffff" : "#0d000000"))

                        Text {
                            anchors.centerIn: parent
                            text: modelData.label
                            font.family: Typography.fontFamily
                            font.pixelSize: 10
                            font.weight: isCurrent ? Font.DemiBold : Font.Normal
                            color: isCurrent ? "#ffffff" : root.effFg
                        }

                        MouseArea {
                            id: provM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (root.lyricsBridge && root.lyricsBridge.song_id) {
                                    root.lyricsBridge.reload_with_provider(modelData.id);
                                    drawerYouLyView.showToast(Strings.t("Amuseic.Lyrics.Reloading"));
                                }
                                root.optionsMenuOpen = false;
                            }
                        }
                    }
                }
            }
        }
    }

    Row {
        id: floatingControlsRow
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 16
        anchors.bottomMargin: 16
        spacing: 8
        z: 10

        Rectangle {
            id: offsetTriggerBtn
            width: 36
            height: 36
            radius: 7
            color: (root.optionsMenuOpen || drawerYouLyView.userOffsetMs !== 0)
                ? Theme.accentColor
                : (optBtnM.containsMouse ? (root.effDark ? "#29ffffff" : "#1a000000") : (root.effDark ? "#14ffffff" : "#0f000000"))
            border.width: 1
            border.color: root.effDark ? "#1affffff" : "#14000000"
            scale: optBtnM.pressed ? 0.94 : 1.0

            Behavior on scale { enabled: !Theme.reducedMotion; SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast } }
            Behavior on color { ColorAnimation { duration: 140 } }

            Text {
                anchors.centerIn: parent
                text: "±"
                font.family: Typography.fontFamily
                font.pixelSize: 15
                font.weight: Font.Bold
                color: (root.optionsMenuOpen || drawerYouLyView.userOffsetMs !== 0) ? "#ffffff" : root.effFg
            }

            MouseArea {
                id: optBtnM
                anchors.fill: parent
                hoverEnabled: true
                onClicked: {
                    root.langMenuOpen = false;
                    root.optionsMenuOpen = !root.optionsMenuOpen;
                }
            }
        }

        Rectangle {
            id: langTriggerBtn
            visible: root.hasTranslations || root.hasTransliterations || (Theme.lyricsOfflineRomanization && !!(root.lyricsBridge && root.lyricsBridge.has_lyrics))
            width: 36
            height: 36
            radius: 7
            color: (root.langMenuOpen || root.showTranslation || root.showTransliteration)
                ? Theme.accentColor
                : (langBtnM.containsMouse ? (root.effDark ? "#29ffffff" : "#1a000000") : (root.effDark ? "#14ffffff" : "#0f000000"))
            border.width: 1
            border.color: root.effDark ? "#1affffff" : "#14000000"
            scale: langBtnM.pressed ? 0.94 : 1.0

            Behavior on scale { enabled: !Theme.reducedMotion; SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast } }
            Behavior on color { ColorAnimation { duration: 140 } }

            Text {
                anchors.centerIn: parent
                text: "文A"
                font.family: Typography.fontFamily
                font.pixelSize: 12
                font.weight: Font.Bold
                color: (root.langMenuOpen || root.showTranslation || root.showTransliteration) ? "#ffffff" : root.effFg
            }

            MouseArea {
                id: langBtnM
                anchors.fill: parent
                hoverEnabled: true
                onClicked: {
                    root.optionsMenuOpen = false;
                    root.langMenuOpen = !root.langMenuOpen;
                }
            }
        }
    }
}
