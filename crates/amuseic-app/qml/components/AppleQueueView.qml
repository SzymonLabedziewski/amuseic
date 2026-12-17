import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import "../singletons"

// @slot AppleQueueView
Item {
    id: root

    property var playerBridge: null
    property bool compact: true
    property bool panelOpen: false

    // Visual palette (customizable by UpNextDrawer vs FullscreenPlayer)
    // @style-prop AppleQueueView color
    property color fgPrimary: "#f2ffffff"
    // @style-prop "AppleQueueView > .secondary" color
    property color fgSecondary: "#99ffffff"
    property color subtleBg: "#1affffff"
    property color hoverBg: "#18ffffff"
    // @style-prop "AppleQueueView > .divider" background
    property color dividerColor: "#18ffffff"
    property color activePillBg: "#e6ffffff"
    property color activePillFg: "#1c1c1e"
    property color clearColor: Theme.destructiveColor
    property color dragGhostBg: "#332c2c30"
    property color dragGhostBorder: "#44ffffff"
    property color selectedBg: "#26ffffff"
    property color stickyHeaderBg: Theme.isDark ? "#eb202024" : "#f2ffffff"

    signal contextMenuRequested(var payload, real gx, real gy)

    readonly property int artSize: compact ? 38 : 42
    readonly property int trackRowHeight: compact ? 54 : 58
    readonly property int historyHeaderHeight: compact ? 34 : 38
    readonly property int continueHeaderHeight: (continueSubtitle.length > 0)
        ? (compact ? 52 : 58)
        : (compact ? 36 : 40)
    readonly property int autoplayHeaderHeight: compact ? 54 : 60

    readonly property bool isAutoplayEnabled: playerBridge ? playerBridge.autoplay_enabled : true
    readonly property int curIdx: playerBridge ? playerBridge.current_index : -1

    readonly property var allQueueItems: {
        const raw = playerBridge ? (playerBridge.queue_json || "[]") : "[]"
        try {
            const arr = JSON.parse(raw)
            return Array.isArray(arr) ? arr : []
        } catch (e) {
            return []
        }
    }

    // Chronological order (oldest at top, most recently played right above Continue Playing / AutoPlay)
    readonly property var historyEntries: {
        const raw = playerBridge ? (playerBridge.history_json || "[]") : "[]"
        try {
            const arr = JSON.parse(raw)
            return Array.isArray(arr) ? arr : []
        } catch (e) {
            return []
        }
    }

    readonly property var continueEntries: {
        const out = []
        const start = root.curIdx >= 0 ? root.curIdx + 1 : 0
        for (let i = start; i < root.allQueueItems.length; i++) {
            const it = root.allQueueItems[i]
            if (it && !it.is_autoplay) {
                out.push({ queueIndex: i, item: it })
            }
        }
        return out
    }

    readonly property var autoplayEntries: {
        const out = []
        const start = root.curIdx >= 0 ? root.curIdx + 1 : 0
        for (let i = start; i < root.allQueueItems.length; i++) {
            const it = root.allQueueItems[i]
            if (it && it.is_autoplay) {
                out.push({ queueIndex: i, item: it })
            }
        }
        return out
    }

    readonly property bool showAutoplaySection: root.isAutoplayEnabled && (root.autoplayEntries.length > 0 || root.curIdx >= 0)
    readonly property bool showContinueSection: root.continueEntries.length > 0 || !root.showAutoplaySection

    readonly property string continueSubtitle: {
        const ctx = playerBridge ? (playerBridge.queue_context_title || "").trim() : ""
        if (ctx.length > 0) {
            return Strings.t("Amuseic.UpNext.FromAlbum", { name: ctx })
        }
        const curAlbum = playerBridge ? (playerBridge.track_album || "").trim() : ""
        if (continueEntries.length > 0) {
            if (curAlbum.length === 0) return ""
            for (let i = 0; i < continueEntries.length; i++) {
                const a = ((continueEntries[i].item && continueEntries[i].item.album_name) || "").trim()
                if (a !== curAlbum) return ""
            }
            return Strings.t("Amuseic.UpNext.FromAlbum", { name: curAlbum })
        }
        if (curAlbum.length > 0) {
            return Strings.t("Amuseic.UpNext.FromAlbum", { name: curAlbum })
        }
        return ""
    }

    // Exact deterministic heights so anchorY and tailSpacerHeight are always exact on frame 1
    readonly property real historyBlockHeight: historyEntries.length > 0
        ? (historyHeaderHeight + historyEntries.length * trackRowHeight)
        : 0
    readonly property real continueTopGap: (showContinueSection && historyEntries.length > 0) ? 14 : 0
    readonly property real continueBodyHeight: showContinueSection
        ? (continueHeaderHeight + (continueEntries.length > 0 ? continueEntries.length * trackRowHeight : 48))
        : 0
    readonly property real autoplayTopGap: (showAutoplaySection && (historyEntries.length > 0 || showContinueSection)) ? 16 : 0
    readonly property real autoplayBodyHeight: showAutoplaySection
        ? (autoplayHeaderHeight + autoplayEntries.length * trackRowHeight)
        : 0

    // Scroll anchor: Continue Playing header if present, otherwise AutoPlay header (never History)
    readonly property real anchorY: showContinueSection
        ? (historyBlockHeight + continueTopGap)
        : (historyBlockHeight + autoplayTopGap)

    readonly property real belowAnchorHeight: showContinueSection
        ? (continueBodyHeight + autoplayTopGap + autoplayBodyHeight)
        : autoplayBodyHeight

    // Apple-style bottom empty space so History stays completely hidden above the viewport
    readonly property real tailSpacerHeight: {
        if (historyEntries.length === 0) return 16
        return Math.max(16, flick.height - belowAnchorHeight)
    }

    // Synchronous full content height so snapToAnchor() never clamps early before Repeater finishes layout
    readonly property real expectedContentHeight:
        historyBlockHeight
        + (showContinueSection ? (continueTopGap + continueBodyHeight) : 0)
        + (showAutoplaySection ? (autoplayTopGap + autoplayBodyHeight) : 0)
        + tailSpacerHeight

    property real prevAnchorY: 0
    property bool initialAnchorDone: false

    // Drag-to-reorder state
    property bool dragActive: false
    property bool justFinishedDrag: false
    property int dragSourceQueueIdx: -1
    property int dragTargetQueueIdx: -1
    property bool dragInsertAfter: false
    property real dragOffsetY: 0
    property real dragVisualY: 0
    property real dragPointerY: 0
    property real dropIndicatorContentY: -1
    property var dragItemData: null
    property var dragBlockIndices: []
    property bool externalDropActive: false

    // Click-to-select state. A selection is always a contiguous run in on-screen order.
    property var selectedQueueIndices: []
    property int selectionAnchor: -1

    function formatSubtitle(item) {
        if (!item) return ""
        const artist = item.artist_name || ""
        const album = item.album_name || ""
        if (artist.length > 0 && album.length > 0) return artist + " \u2014 " + album
        return artist || album || item.subtitle || ""
    }

    function openItemContextMenu(item, queueIndex, gx, gy) {
        if (!item) return
        const payload = Object.assign({}, item)
        if (typeof queueIndex === "number" && queueIndex >= 0) {
            payload.queue_index = queueIndex
        }
        root.contextMenuRequested(payload, gx, gy)
    }

    // Queue indices in the order they appear on screen (Continue Playing, then Autoplay).
    function selectableQueueIndices() {
        const out = []
        for (let i = 0; i < root.continueEntries.length; i++) {
            out.push(root.continueEntries[i].queueIndex)
        }
        for (let i = 0; i < root.autoplayEntries.length; i++) {
            out.push(root.autoplayEntries[i].queueIndex)
        }
        return out
    }

    function isSelected(queueIndex) {
        return queueIndex >= 0 && root.selectedQueueIndices.indexOf(queueIndex) >= 0
    }

    function selectSingle(queueIndex) {
        root.selectionAnchor = queueIndex
        root.selectedQueueIndices = queueIndex >= 0 ? [queueIndex] : []
    }

    function toggleSelection(queueIndex) {
        const out = root.selectedQueueIndices.slice()
        const at = out.indexOf(queueIndex)
        if (at >= 0) out.splice(at, 1)
        else if (queueIndex >= 0) out.push(queueIndex)
        root.selectedQueueIndices = out
        root.selectionAnchor = queueIndex
    }

    function extendSelectionTo(queueIndex) {
        const list = root.selectableQueueIndices()
        const anchorPos = list.indexOf(root.selectionAnchor)
        const targetPos = list.indexOf(queueIndex)
        if (anchorPos < 0 || targetPos < 0) {
            root.selectSingle(queueIndex)
            return
        }
        const lo = Math.min(anchorPos, targetPos)
        const hi = Math.max(anchorPos, targetPos)
        root.selectedQueueIndices = list.slice(lo, hi + 1)
    }

    function clearSelection() {
        root.selectedQueueIndices = []
        root.selectionAnchor = -1
    }

    function deleteSelection() {
        if (!root.playerBridge || root.dragActive || root.selectedQueueIndices.length === 0) return
        const indices = root.selectedQueueIndices.join(",")
        root.clearSelection()
        root.playerBridge.remove_queue_items(indices)
    }

    onCurIdxChanged: root.clearSelection()

    // Drop selected indices that fall outside the queue after it shrinks or is replaced.
    onAllQueueItemsChanged: {
        if (root.selectedQueueIndices.length === 0) return
        const valid = root.selectedQueueIndices.filter(i => i >= 0 && i < root.allQueueItems.length)
        if (valid.length !== root.selectedQueueIndices.length) {
            root.selectedQueueIndices = valid
            if (valid.indexOf(root.selectionAnchor) < 0) {
                root.selectionAnchor = valid.length > 0 ? valid[0] : -1
            }
        }
    }

    Keys.onPressed: (event) => {
        if (event.key === Qt.Key_Backspace) {
            root.deleteSelection()
            event.accepted = true
        }
    }

    readonly property real _anchorHeaderOffset: root.showContinueSection
        ? root.continueHeaderHeight
        : (root.showAutoplaySection ? root.autoplayHeaderHeight : 0)

    function snapToAnchor() {
        if (flick.height <= 0) return
        const effH = Math.max(flick.contentHeight, root.expectedContentHeight)
        const minY = -flick.topMargin
        const maxY = Math.max(minY, effH - flick.height)
        const desired = root.anchorY
        const targetY = Math.max(minY, Math.min(desired, maxY))
        flick.contentY = targetY
        root.prevAnchorY = root.anchorY
        if (desired <= minY || Math.abs(targetY - desired) <= 1.0) {
            root.initialAnchorDone = true
        }
    }

    function beginDrag(queueIdx, itemData, pointerYInFlick, offsetInRow) {
        if (!root.isSelected(queueIdx)) {
            root.selectSingle(queueIdx)
        }
        root.dragBlockIndices = root.selectedQueueIndices.slice()
        root.dragActive = true
        root.justFinishedDrag = false
        root.dragSourceQueueIdx = queueIdx
        root.dragTargetQueueIdx = queueIdx
        root.dragInsertAfter = false
        root.dragItemData = itemData
        root.dragOffsetY = offsetInRow
        root.dragPointerY = pointerYInFlick
        root.dragVisualY = Math.max(0, Math.min(flick.height - root.trackRowHeight, pointerYInFlick - offsetInRow))
        recomputeDropTarget(pointerYInFlick)
        dragAutoScrollTimer.start()
    }

    function buildReorderableSlots() {
        const slots = []
        if (root.showContinueSection && root.continueEntries.length > 0) {
            const baseY = root.historyBlockHeight + root.continueTopGap + root.continueHeaderHeight
            for (let i = 0; i < root.continueEntries.length; i++) {
                slots.push({
                    queueIndex: root.continueEntries[i].queueIndex,
                    yPos: baseY + i * root.trackRowHeight,
                    rowHeight: root.trackRowHeight
                })
            }
        }
        // Dropped tracks are not autoplay items, so external drops only target Continue Playing.
        if (root.showAutoplaySection && root.autoplayEntries.length > 0 && !root.externalDropActive) {
            const baseY = root.historyBlockHeight
                + (root.showContinueSection ? (root.continueTopGap + root.continueBodyHeight) : 0)
                + root.autoplayTopGap + root.autoplayHeaderHeight
            for (let i = 0; i < root.autoplayEntries.length; i++) {
                slots.push({
                    queueIndex: root.autoplayEntries[i].queueIndex,
                    yPos: baseY + i * root.trackRowHeight,
                    rowHeight: root.trackRowHeight
                })
            }
        }
        return slots
    }

    function recomputeDropTarget(pointerYInFlick) {
        const contentPosY = pointerYInFlick + flick.contentY
        const slots = buildReorderableSlots()
        let best = null
        let bestDist = 1e9

        for (let i = 0; i < slots.length; i++) {
            const s = slots[i]
            const mid = s.yPos + s.rowHeight * 0.5
            const d = Math.abs(contentPosY - mid)
            if (d < bestDist) {
                bestDist = d
                best = s
            }
        }

        if (!best) {
            root.dragTargetQueueIdx = -1
            root.dropIndicatorContentY = -1
            return
        }

        const mid = best.yPos + best.rowHeight * 0.5
        root.dragTargetQueueIdx = best.queueIndex
        root.dragInsertAfter = contentPosY >= mid
        root.dropIndicatorContentY = root.dragInsertAfter
            ? (best.yPos + best.rowHeight)
            : best.yPos
    }

    function updateDrag(pointerYInFlick) {
        if (!root.dragActive) return
        root.dragPointerY = pointerYInFlick
        root.dragVisualY = Math.max(0, Math.min(flick.height - root.trackRowHeight, pointerYInFlick - root.dragOffsetY))
        recomputeDropTarget(pointerYInFlick)
    }

    function commitDrag() {
        dragAutoScrollTimer.stop()
        if (!root.dragActive) return
        const fromIdx = root.dragSourceQueueIdx
        const targetIdx = root.dragTargetQueueIdx
        const after = root.dragInsertAfter
        const block = root.dragBlockIndices.slice()

        root.dragActive = false
        root.justFinishedDrag = true
        root.dragSourceQueueIdx = -1
        root.dragTargetQueueIdx = -1
        root.dragBlockIndices = []
        root.dropIndicatorContentY = -1
        root.dragItemData = null

        if (root.playerBridge && fromIdx >= 0 && targetIdx >= 0 && block.length > 0) {
            const slot = after ? (targetIdx + 1) : targetIdx
            const sorted = block.slice().sort((a, b) => a - b)
            const first = sorted[0]
            const last = sorted[sorted.length - 1]
            // Dropping the block inside itself leaves it where it is.
            if (slot <= first || slot > last) {
                const insertAt = slot - sorted.filter(i => i < slot).length
                root.playerBridge.move_queue_items(sorted.join(","), slot)
                root.selectionAnchor = insertAt
                root.selectedQueueIndices = sorted.map((_, k) => insertAt + k)
            }
        }
        Qt.callLater(function() { root.justFinishedDrag = false })
    }

    function cancelDrag() {
        dragAutoScrollTimer.stop()
        root.dragActive = false
        root.dragSourceQueueIdx = -1
        root.dragTargetQueueIdx = -1
        root.dragBlockIndices = []
        root.dropIndicatorContentY = -1
        root.dragItemData = null
    }

    onPanelOpenChanged: {
        if (panelOpen) {
            root.initialAnchorDone = false
            Qt.callLater(root.snapToAnchor)
        } else {
            root.cancelDrag()
        }
    }

    // When History grows or shrinks above Continue Playing, compensate contentY so the
    // viewport stays anchored to Continue Playing / AutoPlay instead of jumping to History.
    onAnchorYChanged: {
        const delta = root.anchorY - root.prevAnchorY
        if (!root.panelOpen || !root.initialAnchorDone) {
            root.prevAnchorY = root.anchorY
            if (root.panelOpen) Qt.callLater(root.snapToAnchor)
            return
        }
        const wasAtOrBelowAnchor = flick.contentY >= (root.prevAnchorY - 8)
        root.prevAnchorY = root.anchorY
        if (wasAtOrBelowAnchor && delta !== 0) {
            const nextY = flick.contentY + delta
            Qt.callLater(function() {
                const effH = Math.max(flick.contentHeight, root.expectedContentHeight)
                const maxY = Math.max(0, effH - flick.height)
                flick.contentY = Math.max(0, Math.min(nextY, maxY))
            })
        }
    }

    Component.onCompleted: {
        root.prevAnchorY = root.anchorY
        if (root.panelOpen) {
            Qt.callLater(root.snapToAnchor)
        }
    }

    Timer {
        id: dragAutoScrollTimer
        interval: 16
        repeat: true
        onTriggered: {
            if (!root.dragActive) {
                stop()
                return
            }
            const edge = 44
            const maxY = Math.max(0, flick.contentHeight - flick.height)
            let delta = 0
            if (root.dragPointerY < edge) {
                delta = -Math.max(2, (edge - root.dragPointerY) * 0.28)
            } else if (root.dragPointerY > flick.height - edge) {
                delta = Math.max(2, (root.dragPointerY - (flick.height - edge)) * 0.28)
            }
            if (delta !== 0) {
                const nextY = Math.max(0, Math.min(maxY, flick.contentY + delta))
                if (nextY !== flick.contentY) {
                    flick.contentY = nextY
                    root.recomputeDropTarget(root.dragPointerY)
                }
            }
        }
    }

    component QueueTrackRow: Rectangle {
        id: rowRoot
        property var itemObj: ({})
        property int queueIndex: -1
        property bool isHistory: false
        property bool showDivider: false

        readonly property bool isReorderable: !isHistory && queueIndex >= 0
        readonly property bool isDraggedSource: root.dragActive && isReorderable
            && root.dragBlockIndices.indexOf(queueIndex) >= 0
        property real pressStartX: 0
        property real pressStartY: 0
        property bool pendingDoubleClick: false

        width: parent ? parent.width : 0
        height: root.trackRowHeight
        radius: 8
        opacity: isDraggedSource ? 0.25 : 1.0
        color: root.dragActive
            ? "transparent"
            : (root.isSelected(queueIndex)
                ? root.selectedBg
                : ((trackMouse.containsMouse || moreMouse.containsMouse) ? root.hoverBg : "transparent"))

        MouseArea {
            id: trackMouse
            anchors.fill: parent
            anchors.rightMargin: 32
            hoverEnabled: true
            preventStealing: rowRoot.isReorderable
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: rowRoot.isDraggedSource ? Qt.ClosedHandCursor : Qt.PointingHandCursor

            onPressed: (mouse) => {
                rowRoot.pendingDoubleClick = false
                if (mouse.button !== Qt.LeftButton) return
                rowRoot.pressStartX = mouse.x
                rowRoot.pressStartY = mouse.y
            }

            onPositionChanged: (mouse) => {
                if (!pressed || !(mouse.buttons & Qt.LeftButton) || !rowRoot.isReorderable) return
                if (!root.dragActive) {
                    const dx = mouse.x - rowRoot.pressStartX
                    const dy = mouse.y - rowRoot.pressStartY
                    if (Math.abs(dy) <= 8 || Math.abs(dx) > Math.abs(dy)) return
                    rowRoot.pendingDoubleClick = false
                    const ptInFlick = trackMouse.mapToItem(flick, mouse.x, mouse.y)
                    root.beginDrag(rowRoot.queueIndex, rowRoot.itemObj, ptInFlick.y, rowRoot.pressStartY)
                } else if (rowRoot.isDraggedSource) {
                    const ptInFlick = trackMouse.mapToItem(flick, mouse.x, mouse.y)
                    root.updateDrag(ptInFlick.y)
                }
            }

            onReleased: {
                rowRoot.pressStartX = 0
                rowRoot.pressStartY = 0
                if (root.dragActive) {
                    root.commitDrag()
                    return
                }
                if (rowRoot.pendingDoubleClick) {
                    rowRoot.pendingDoubleClick = false
                    if (root.playerBridge) root.playerBridge.play_queue_index(rowRoot.queueIndex)
                }
            }

            onCanceled: {
                rowRoot.pendingDoubleClick = false
                if (root.dragActive) root.cancelDrag()
            }

            onClicked: (mouse) => {
                if (root.justFinishedDrag || root.dragActive) return
                root.forceActiveFocus()
                if (mouse.button === Qt.RightButton) {
                    const pt = trackMouse.mapToGlobal(mouse.x, mouse.y)
                    root.openItemContextMenu(rowRoot.itemObj, rowRoot.queueIndex, pt.x, pt.y)
                    return
                }
                if (mouse.button !== Qt.LeftButton) return
                if (rowRoot.isHistory) {
                    if (root.playerBridge) {
                        root.playerBridge.play_payload_json(JSON.stringify(rowRoot.itemObj), false)
                    }
                    return
                }
                if (rowRoot.queueIndex < 0) return
                if ((mouse.modifiers & (Qt.ControlModifier | Qt.MetaModifier)) !== 0) {
                    root.toggleSelection(rowRoot.queueIndex)
                } else if (mouse.modifiers & Qt.ShiftModifier) {
                    root.extendSelectionTo(rowRoot.queueIndex)
                } else {
                    root.selectSingle(rowRoot.queueIndex)
                }
            }

            onDoubleClicked: (mouse) => {
                if (root.justFinishedDrag || root.dragActive) return
                if (mouse.button !== Qt.LeftButton) return
                if (rowRoot.isHistory || rowRoot.queueIndex < 0) return
                rowRoot.pendingDoubleClick = true
            }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 4
            anchors.rightMargin: 4
            spacing: root.compact ? 10 : 12

            ArtworkImage {
                Layout.preferredWidth: root.artSize
                Layout.preferredHeight: root.artSize
                cornerRadius: 6
                sourceUrl: (rowRoot.itemObj && rowRoot.itemObj.artwork_url) || ""
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Item {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.max(queueTitleTxt.implicitHeight, 15)
                    clip: true

                    Text {
                        id: queueTitleTxt
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, Math.max(0, parent.width - (queueExplicitBadge.visible ? 18 : 0)))
                        text: (rowRoot.itemObj && rowRoot.itemObj.title) || ""
                        elide: Text.ElideRight
                        font.family: Typography.fontFamily
                        font.pixelSize: 13
                        font.weight: Font.Medium
                        color: root.fgPrimary
                    }

                    Rectangle {
                        id: queueExplicitBadge
                        visible: !!(rowRoot.itemObj && rowRoot.itemObj.is_explicit)
                        anchors.left: queueTitleTxt.right
                        anchors.leftMargin: 5
                        anchors.verticalCenter: parent.verticalCenter
                        width: 13
                        height: 13
                        radius: 2.5
                        color: root.fgSecondary

                        Text {
                            anchors.centerIn: parent
                            text: "E"
                            font.family: Typography.fontFamily
                            font.pixelSize: 9
                            font.weight: Font.Bold
                            color: (root.fgPrimary.r + root.fgPrimary.g + root.fgPrimary.b) > 1.5 ? "#d9000000" : "#f2ffffff"
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: root.formatSubtitle(rowRoot.itemObj)
                    elide: Text.ElideRight
                    font.family: Typography.fontFamily
                    font.pixelSize: root.compact ? 11 : 12
                    color: root.fgSecondary
                }
            }

            Rectangle {
                id: moreBtn
                Layout.preferredWidth: 26
                Layout.preferredHeight: 26
                radius: 13
                color: moreMouse.containsMouse ? root.subtleBg : "transparent"

                SvgIcon {
                    anchors.centerIn: parent
                    width: 14
                    height: 14
                    iconWidth: 14
                    iconHeight: 14
                    source: "qrc:/icons/more.svg"
                    iconColor: moreMouse.containsMouse ? root.fgPrimary : root.fgSecondary
                }

                MouseArea {
                    id: moreMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const pt = moreBtn.mapToGlobal(moreBtn.width * 0.5, moreBtn.height)
                        root.openItemContextMenu(rowRoot.itemObj, rowRoot.queueIndex, pt.x, pt.y)
                    }
                }
            }
        }

        Rectangle {
            visible: rowRoot.showDivider
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: root.artSize + (root.compact ? 14 : 16)
            anchors.bottom: parent.bottom
            height: 1
            color: root.dividerColor
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: root.compact ? 10 : 12

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                id: autoPlayPill
                Layout.fillWidth: true
                height: root.compact ? 32 : 36
                radius: height * 0.5
                color: root.isAutoplayEnabled
                    ? root.activePillBg
                    : (autoPillMouse.containsMouse ? root.hoverBg : root.subtleBg)
                Behavior on color { ColorAnimation { duration: 120 } }

                RowLayout {
                    anchors.centerIn: parent
                    spacing: 6

                    SvgIcon {
                        width: 16
                        height: 16
                        iconWidth: 16
                        iconHeight: 16
                        source: "qrc:/icons/autoplay.svg"
                        iconColor: root.isAutoplayEnabled ? root.activePillFg : root.fgPrimary
                    }

                    Text {
                        text: Strings.t("ASE.Web.Music.UpNext.Autoplay.Heading")
                        font.family: Typography.fontFamily
                        font.pixelSize: root.compact ? 12 : 13
                        font.weight: Font.DemiBold
                        color: root.isAutoplayEnabled ? root.activePillFg : root.fgPrimary
                    }
                }

                MouseArea {
                    id: autoPillMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: if (root.playerBridge) root.playerBridge.toggle_autoplay()
                }
            }
        }

        Item {
            id: queueViewport
            Layout.fillWidth: true
            Layout.fillHeight: true

            readonly property real continueSecTop: root.historyBlockHeight + root.continueTopGap
            readonly property real autoplaySecTop: root.historyBlockHeight
                + (root.showContinueSection ? (root.continueTopGap + root.continueBodyHeight) : 0)
                + root.autoplayTopGap
            // Use each section's own header height; stickyHeaderBar.height is derived from this property.
            readonly property string activeStickySection: {
                const y = flick.contentY + 2
                if (root.showAutoplaySection && y + root.autoplayHeaderHeight >= autoplaySecTop) return "autoplay"
                if (root.showContinueSection && y + root.continueHeaderHeight >= continueSecTop) return "continue"
                if (root.historyEntries.length > 0) return "history"
                if (root.showContinueSection) return "continue"
                if (root.showAutoplaySection) return "autoplay"
                return ""
            }

            // Vertical top + bottom opacity fade mask for the queue list.
            // Uses a 4px-wide live ShaderEffectSource (hideSource: true) so it never goes stale
            // when panelOpen toggles or queueViewport resizes.
            Rectangle {
                id: queueTopFadeMask
                width: 4
                height: Math.max(16, queueViewport.height)
                readonly property real h: Math.max(16, height)
                readonly property real stopTopZero: Math.max(0.0, Math.min(0.35, (stickyHeaderBar.height + 1) / h))
                readonly property real stopTopFull: Math.max(stopTopZero + 0.005, Math.min(0.48, (stickyHeaderBar.height + 20) / h))
                readonly property real stopBotFull: Math.max(stopTopFull + 0.01, Math.min(0.99, (h - 36) / h))
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#00ffffff" }
                    GradientStop { position: queueTopFadeMask.stopTopZero; color: "#00ffffff" }
                    GradientStop { position: queueTopFadeMask.stopTopFull; color: "#ffffffff" }
                    GradientStop { position: queueTopFadeMask.stopBotFull; color: "#ffffffff" }
                    GradientStop { position: 1.0; color: "#00ffffff" }
                }
            }

            ShaderEffectSource {
                id: queueFadeMaskSrc
                anchors.fill: queueTopFadeMask
                visible: false
                sourceItem: queueTopFadeMask
                hideSource: true
                live: root.panelOpen && queueViewport.height > 0
                smooth: true
                textureSize: Qt.size(4, Math.max(16, Math.round(queueViewport.height)))
            }

            // Pinned section header floating over flickMaskWrap: sharp tracks are masked out
            // behind this bar while stickyBlurSrc samples unmasked flick for a soft blurred glow.
            Item {
                id: stickyHeaderBar
                visible: queueViewport.activeStickySection.length > 0
                z: 30
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                height: !visible ? 0
                    : (queueViewport.activeStickySection === "history" ? root.historyHeaderHeight
                    : (queueViewport.activeStickySection === "continue" ? root.continueHeaderHeight
                    : root.autoplayHeaderHeight))

                ShaderEffectSource {
                    id: stickyBlurSrc
                    anchors.fill: parent
                    visible: false
                    sourceItem: flick
                    sourceRect: Qt.rect(0, 0, Math.max(1, stickyHeaderBar.width), Math.max(1, stickyHeaderBar.height))
                    live: root.panelOpen && stickyHeaderBar.visible && !Theme.increasedContrast && flick.height > 0
                    smooth: true
                }

                MultiEffect {
                    anchors.fill: parent
                    visible: stickyHeaderBar.visible && !Theme.increasedContrast && flick.height > 0
                    source: stickyBlurSrc
                    blurEnabled: true
                    blur: 1.0
                    blurMax: 48
                    autoPaddingEnabled: false
                    opacity: 0.42
                }

                RowLayout {
                    visible: queueViewport.activeStickySection === "history"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: Strings.t("Amuseic.UpNext.History")
                        font.family: Typography.fontFamily
                        font.pixelSize: root.compact ? 15 : 17
                        font.weight: Font.Bold
                        color: root.fgPrimary
                    }

                    Text {
                        text: Strings.t("ASE.Web.Music.UpNext.Clear")
                        font.family: Typography.fontFamily
                        font.pixelSize: root.compact ? 12 : 13
                        font.weight: Font.Medium
                        color: root.clearColor
                        opacity: stickyHistClearM.containsMouse ? 0.78 : 1.0

                        MouseArea {
                            id: stickyHistClearM
                            anchors.fill: parent
                            anchors.margins: -4
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (root.playerBridge) root.playerBridge.clear_history()
                        }
                    }
                }

                RowLayout {
                    visible: queueViewport.activeStickySection === "continue"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Text {
                            Layout.fillWidth: true
                            text: Strings.t("Amuseic.UpNext.ContinuePlaying")
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: root.compact ? 15 : 17
                            font.weight: Font.Bold
                            color: root.fgPrimary
                        }

                        Text {
                            visible: root.continueSubtitle.length > 0
                            Layout.fillWidth: true
                            text: root.continueSubtitle
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: root.compact ? 12 : 13
                            color: root.fgSecondary
                        }
                    }

                    Text {
                        visible: root.continueEntries.length > 0
                        text: Strings.t("ASE.Web.Music.UpNext.Clear")
                        font.family: Typography.fontFamily
                        font.pixelSize: root.compact ? 12 : 13
                        font.weight: Font.Medium
                        color: root.clearColor
                        opacity: stickyContClearM.containsMouse ? 0.78 : 1.0

                        MouseArea {
                            id: stickyContClearM
                            anchors.fill: parent
                            anchors.margins: -4
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (root.playerBridge) root.playerBridge.clear_up_next()
                        }
                    }
                }

                ColumnLayout {
                    visible: queueViewport.activeStickySection === "autoplay"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        SvgIcon {
                            width: root.compact ? 16 : 18
                            height: root.compact ? 16 : 18
                            iconWidth: root.compact ? 16 : 18
                            iconHeight: root.compact ? 16 : 18
                            source: "qrc:/icons/autoplay.svg"
                            iconColor: root.fgPrimary
                        }

                        Text {
                            Layout.fillWidth: true
                            text: Strings.t("ASE.Web.Music.UpNext.Autoplay.Heading")
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: root.compact ? 15 : 17
                            font.weight: Font.Bold
                            color: root.fgPrimary
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: Strings.t("ASE.Web.Music.UpNext.Autoplay.Description")
                        elide: Text.ElideRight
                        font.family: Typography.fontFamily
                        font.pixelSize: root.compact ? 12 : 13
                        color: root.fgSecondary
                    }
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: root.dividerColor
                }
            }

            Item {
                id: flickMaskWrap
                anchors.fill: parent
                z: 10
                layer.enabled: root.panelOpen && !Theme.increasedContrast && width > 0 && height > 0 && stickyHeaderBar.visible
                layer.smooth: true
                layer.effect: MultiEffect {
                    maskEnabled: true
                    maskSource: queueFadeMaskSrc
                }

            Flickable {
                id: flick
                anchors.fill: parent
                topMargin: stickyHeaderBar.height
                clip: true
                contentWidth: width
                contentHeight: Math.max(queueCol.height, root.expectedContentHeight)
                interactive: !root.dragActive
                boundsBehavior: Flickable.StopAtBounds
                flickableDirection: Flickable.VerticalFlick

                onHeightChanged: {
                    if (height > 0 && root.panelOpen && !root.initialAnchorDone) {
                        Qt.callLater(root.snapToAnchor)
                    }
                }

                onContentHeightChanged: {
                    if (height > 0 && root.panelOpen && !root.initialAnchorDone) {
                        Qt.callLater(root.snapToAnchor)
                    }
                }

                Column {
                    id: queueCol
                    width: flick.width
                    spacing: 0

                    Column {
                        id: historySection
                        width: parent.width
                        visible: root.historyEntries.length > 0
                        spacing: 0

                        Item {
                            id: historyHeaderItem
                            width: parent.width
                            height: root.historyHeaderHeight
                            opacity: queueViewport.activeStickySection === "history" ? 0.0 : 1.0

                            RowLayout {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 8

                                Text {
                                    Layout.fillWidth: true
                                    text: Strings.t("Amuseic.UpNext.History")
                                    font.family: Typography.fontFamily
                                    font.pixelSize: root.compact ? 15 : 17
                                    font.weight: Font.Bold
                                    color: root.fgPrimary
                                }

                                Text {
                                    text: Strings.t("ASE.Web.Music.UpNext.Clear")
                                    font.family: Typography.fontFamily
                                    font.pixelSize: root.compact ? 12 : 13
                                    font.weight: Font.Medium
                                    color: root.clearColor
                                    opacity: histClearMouse.containsMouse ? 0.78 : 1.0

                                    MouseArea {
                                        id: histClearMouse
                                        anchors.fill: parent
                                        anchors.margins: -4
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: if (root.playerBridge) root.playerBridge.clear_history()
                                    }
                                }
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 1
                                color: root.dividerColor
                            }
                        }

                        Repeater {
                            model: root.panelOpen ? root.historyEntries : []
                            delegate: Item {
                                id: historySlot
                                required property var modelData
                                required property int index
                                width: parent ? parent.width : 0
                                height: root.trackRowHeight
                                readonly property bool inWindow: {
                                    if (!flick || flick.height <= 0) return true
                                    const top = historySection.y + historySlot.y
                                    return top + height >= flick.contentY - height * 3
                                        && top <= flick.contentY + flick.height + height * 3
                                }
                                Loader {
                                    anchors.fill: parent
                                    active: historySlot.inWindow
                                    sourceComponent: Component {
                                        QueueTrackRow {
                                            itemObj: historySlot.modelData
                                            queueIndex: -1
                                            isHistory: true
                                            showDivider: historySlot.index + 1 < root.historyEntries.length
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Column {
                        id: continueSection
                        width: parent.width
                        visible: root.showContinueSection
                        spacing: 0

                        Item {
                            width: parent.width
                            height: root.continueTopGap
                            visible: root.continueTopGap > 0
                        }

                        Item {
                            id: continueHeaderItem
                            width: parent.width
                            height: root.continueHeaderHeight
                            opacity: queueViewport.activeStickySection === "continue" ? 0.0 : 1.0

                            RowLayout {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 8

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        Layout.fillWidth: true
                                        text: Strings.t("Amuseic.UpNext.ContinuePlaying")
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: root.compact ? 15 : 17
                                        font.weight: Font.Bold
                                        color: root.fgPrimary
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        visible: root.continueSubtitle.length > 0
                                        text: root.continueSubtitle
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: root.compact ? 12 : 13
                                        color: root.fgSecondary
                                    }
                                }

                                Text {
                                    visible: root.continueEntries.length > 0
                                    text: Strings.t("ASE.Web.Music.UpNext.Clear")
                                    font.family: Typography.fontFamily
                                    font.pixelSize: root.compact ? 12 : 13
                                    font.weight: Font.Medium
                                    color: root.clearColor
                                    opacity: contClearMouse.containsMouse ? 0.78 : 1.0

                                    MouseArea {
                                        id: contClearMouse
                                        anchors.fill: parent
                                        anchors.margins: -4
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: if (root.playerBridge) root.playerBridge.clear_queue()
                                    }
                                }
                            }
                        }

                        Repeater {
                            model: root.panelOpen ? root.continueEntries : []
                            delegate: Item {
                                id: continueSlot
                                required property var modelData
                                required property int index
                                width: parent ? parent.width : 0
                                height: root.trackRowHeight
                                readonly property bool inWindow: {
                                    if (!flick || flick.height <= 0) return true
                                    const top = continueSection.y + continueSlot.y
                                    return top + height >= flick.contentY - height * 3
                                        && top <= flick.contentY + flick.height + height * 3
                                }
                                Loader {
                                    anchors.fill: parent
                                    active: continueSlot.inWindow
                                    sourceComponent: Component {
                                        QueueTrackRow {
                                            itemObj: continueSlot.modelData.item || ({})
                                            queueIndex: continueSlot.modelData.queueIndex
                                            isHistory: false
                                            showDivider: continueSlot.index + 1 < root.continueEntries.length
                                        }
                                    }
                                }
                            }
                        }

                        Item {
                            width: parent.width
                            height: 48
                            visible: root.continueEntries.length === 0

                            Text {
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                text: Strings.t("ASE.Web.Music.UpNext.Empty")
                                font.family: Typography.fontFamily
                                font.pixelSize: 13
                                color: root.fgSecondary
                            }
                        }
                    }

                    Column {
                        id: autoplaySection
                        width: parent.width
                        visible: root.showAutoplaySection
                        spacing: 0

                        Item {
                            width: parent.width
                            height: root.autoplayTopGap
                            visible: root.autoplayTopGap > 0
                        }

                        Item {
                            id: autoplayHeaderItem
                            width: parent.width
                            height: root.autoplayHeaderHeight
                            opacity: queueViewport.activeStickySection === "autoplay" ? 0.0 : 1.0

                            ColumnLayout {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 2

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6

                                    SvgIcon {
                                        width: root.compact ? 16 : 18
                                        height: root.compact ? 16 : 18
                                        iconWidth: root.compact ? 16 : 18
                                        iconHeight: root.compact ? 16 : 18
                                        source: "qrc:/icons/autoplay.svg"
                                        iconColor: root.fgPrimary
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: Strings.t("ASE.Web.Music.UpNext.Autoplay.Heading")
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: root.compact ? 15 : 17
                                        font.weight: Font.Bold
                                        color: root.fgPrimary
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: Strings.t("ASE.Web.Music.UpNext.Autoplay.Description")
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: root.compact ? 12 : 13
                                    color: root.fgSecondary
                                }
                            }
                        }

                        Repeater {
                            model: root.panelOpen ? root.autoplayEntries : []
                            delegate: Item {
                                id: autoplaySlot
                                required property var modelData
                                required property int index
                                width: parent ? parent.width : 0
                                height: root.trackRowHeight
                                readonly property bool inWindow: {
                                    if (!flick || flick.height <= 0) return true
                                    const top = autoplaySection.y + autoplaySlot.y
                                    return top + height >= flick.contentY - height * 3
                                        && top <= flick.contentY + flick.height + height * 3
                                }
                                Loader {
                                    anchors.fill: parent
                                    active: autoplaySlot.inWindow
                                    sourceComponent: Component {
                                        QueueTrackRow {
                                            itemObj: autoplaySlot.modelData.item || ({})
                                            queueIndex: autoplaySlot.modelData.queueIndex
                                            isHistory: false
                                            showDivider: autoplaySlot.index + 1 < root.autoplayEntries.length
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Item {
                        width: parent.width
                        height: root.tailSpacerHeight
                    }
                }
            }

            DropArea {
                anchors.fill: flick
                keys: ["amuseic-tracks"]
                enabled: !root.dragActive

                onEntered: (drag) => {
                    root.externalDropActive = true
                    root.recomputeDropTarget(drag.y)
                }
                onPositionChanged: (drag) => root.recomputeDropTarget(drag.y)
                onExited: {
                    root.externalDropActive = false
                    root.dragTargetQueueIdx = -1
                    root.dropIndicatorContentY = -1
                }
                onDropped: (drop) => {
                    root.recomputeDropTarget(drop.y)
                    const slot = root.dragTargetQueueIdx >= 0
                        ? (root.dragInsertAfter ? root.dragTargetQueueIdx + 1 : root.dragTargetQueueIdx)
                        : Math.max(0, root.curIdx + 1)
                    const tracks = drop.source ? drop.source.tracks : []
                    if (root.playerBridge && tracks.length > 0) {
                        root.playerBridge.insert_queue_tracks_json(JSON.stringify(tracks), slot)
                    }
                    drop.accept()
                    root.externalDropActive = false
                    root.dragTargetQueueIdx = -1
                    root.dropIndicatorContentY = -1
                }
            }
            }

            Item {
                visible: (root.dragActive || root.externalDropActive) && root.dropIndicatorContentY >= 0
                z: 90
                x: 4
                width: flick.width - 8
                y: root.dropIndicatorContentY - flick.contentY - 1
                height: 2

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    width: 6
                    height: 6
                    radius: 3
                    color: Theme.systemRed
                }

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.leftMargin: 5
                    anchors.right: parent.right
                    height: 2
                    radius: 1
                    color: Theme.systemRed
                }
            }

            Rectangle {
                id: dragGhost
                visible: root.dragActive && root.dragItemData !== null
                z: 100
                x: 2
                y: root.dragVisualY
                width: flick.width - 4
                height: root.trackRowHeight
                radius: 10
                color: root.dragGhostBg
                border.width: 1
                border.color: root.dragGhostBorder
                scale: root.dragActive ? 1.02 : 1.0

                Behavior on scale {
                    enabled: !Theme.reducedMotion
                    NumberAnimation { duration: 110; easing.type: Easing.OutQuad }
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 6
                    anchors.rightMargin: 10
                    spacing: root.compact ? 10 : 12

                    ArtworkImage {
                        Layout.preferredWidth: root.artSize
                        Layout.preferredHeight: root.artSize
                        cornerRadius: 6
                        sourceUrl: (root.dragItemData && root.dragItemData.artwork_url) || ""
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Text {
                            Layout.fillWidth: true
                            text: (root.dragItemData && root.dragItemData.title) || ""
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.Medium
                            color: root.fgPrimary
                        }

                        Text {
                            Layout.fillWidth: true
                            text: root.formatSubtitle(root.dragItemData)
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: root.compact ? 11 : 12
                            color: root.fgSecondary
                        }
                    }
                }
            }
        }
    }
}
