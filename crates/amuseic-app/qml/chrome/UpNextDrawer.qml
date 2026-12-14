import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import QtQuick.Window
import "../singletons"
import "../components"

Item {
    id: root
    implicitWidth: Theme.rightPanelWidth
    width: Theme.rightPanelWidth
    property var playerBridge: null
    property Item backdropSource: null
    property bool docked: false
    property int topWindowInset: 0
    property string ambientBgColor: ""
    property bool ambientIsDark: false

    readonly property bool effectiveDark: (root.docked && root.ambientBgColor.length > 0) ? root.ambientIsDark : Theme.isDark
    readonly property color fgPrimary: effectiveDark ? "#f2ffffff" : "#e8141417"
    readonly property color fgSecondary: effectiveDark ? "#a3ffffff" : "#8f141417"
    readonly property color subtleBg: effectiveDark ? "#1affffff" : "#0e000000"
    readonly property color hoverBg: effectiveDark ? "#18ffffff" : "#0c000000"
    readonly property color borderCol: effectiveDark ? "#22ffffff" : "#18000000"
    readonly property color activePillBg: effectiveDark ? "#e6ffffff" : "#e61c1c1e"
    readonly property color activePillFg: effectiveDark ? "#1c1c1e" : "#ffffff"

    // @style-prop UpNextDrawer borderRadius
    readonly property int panelRadius: Theme.radiusLg

    signal closeRequested()
    signal contextMenuRequested(var payload, real gx, real gy)

    // @style UpNextDrawer kind=shadow keep-radius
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

    // @style UpNextDrawer kind=backdrop keep-radius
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

    // @style UpNextDrawer keep-radius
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
            color: root.borderCol
        }
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    Item {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: 44
        visible: root.docked

        DragHandler {
            enabled: root.docked
            target: null
            onActiveChanged: if (active && root.Window.window) root.Window.window.startSystemMove()
        }
    }

    AppleQueueView {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14
        anchors.bottomMargin: 12
        anchors.topMargin: 14 + (root.docked ? root.topWindowInset : 0)
        playerBridge: root.playerBridge
        compact: true
        panelOpen: root.visible && (root.playerBridge ? root.playerBridge.queue_open : true)
        fgPrimary: root.fgPrimary
        fgSecondary: root.fgSecondary
        subtleBg: root.subtleBg
        hoverBg: root.hoverBg
        dividerColor: root.borderCol
        activePillBg: root.activePillBg
        stickyHeaderBg: root.effectiveDark ? "#eb1c1c20" : "#f2f8f8fa"
        activePillFg: root.activePillFg
        clearColor: Theme.destructiveColor
        dragGhostBg: root.effectiveDark ? "#eb2c2c32" : "#f2f4f4f8"
        dragGhostBorder: root.effectiveDark ? "#44ffffff" : "#26000000"
        selectedBg: root.effectiveDark ? "#2bffffff" : "#17000000"
        onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
    }
}
