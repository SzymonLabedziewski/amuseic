import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "../singletons"

// Owner sets tracks and passes this object to each TrackRow's selection.
Item {
    id: root
    visible: false
    width: 0
    height: 0

    property var tracks: []
    property bool dragEnabled: true
    property var indices: []
    property int anchor: -1

    onTracksChanged: clear()

    function isSelected(i) {
        return root.indices.indexOf(i) >= 0
    }

    function clear() {
        root.indices = []
        root.anchor = -1
    }

    function select(i, modifiers) {
        if ((modifiers & (Qt.ControlModifier | Qt.MetaModifier)) !== 0) {
            const out = root.indices.slice()
            const at = out.indexOf(i)
            if (at >= 0) out.splice(at, 1)
            else out.push(i)
            root.indices = out
            root.anchor = i
            return
        }
        if ((modifiers & Qt.ShiftModifier) && root.anchor >= 0) {
            const lo = Math.min(root.anchor, i)
            const hi = Math.max(root.anchor, i)
            const out = []
            for (let k = lo; k <= hi; k++) out.push(k)
            root.indices = out
            return
        }
        root.anchor = i
        root.indices = [i]
    }

    function selectedTracks() {
        const sorted = root.indices.slice().sort((a, b) => a - b)
        const out = []
        for (let k = 0; k < sorted.length; k++) {
            const t = root.tracks[sorted[k]]
            if (typeof t !== "undefined") out.push(t)
        }
        return out
    }

    function contextPayload(rowIndex, trackData) {
        if (!isSelected(rowIndex)) select(rowIndex, 0)
        if (root.indices.length > 1) {
            return Object.assign({}, trackData, { selected_tracks: selectedTracks() })
        }
        return trackData
    }

    function beginDrag(rowIndex, sceneX, sceneY) {
        if (!isSelected(rowIndex)) select(rowIndex, 0)
        ghost.tracks = selectedTracks()
        ghost.x = sceneX - ghost.Drag.hotSpot.x
        ghost.y = sceneY - ghost.Drag.hotSpot.y
        ghost.visible = true
        ghost.Drag.active = true
    }

    function moveDrag(sceneX, sceneY) {
        ghost.x = sceneX - ghost.Drag.hotSpot.x
        ghost.y = sceneY - ghost.Drag.hotSpot.y
    }

    function endDrag() {
        if (ghost.Drag.active) {
            ghost.Drag.drop()
            ghost.Drag.active = false
        }
        ghost.visible = false
        ghost.tracks = []
    }

    Rectangle {
        id: ghost
        parent: root.Window.contentItem
        z: 100000
        visible: false
        width: 260
        height: 52
        radius: 8
        color: Theme.isDark ? "#eb26262a" : "#ebf5f5f7"
        border.width: 1
        border.color: Theme.accentColor
        property var tracks: []
        Drag.keys: ["amuseic-tracks"]
        Drag.hotSpot.x: 20
        Drag.hotSpot.y: height / 2

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 8
            anchors.rightMargin: 8
            spacing: 10

            ArtworkImage {
                Layout.preferredWidth: 38
                Layout.preferredHeight: 38
                Layout.alignment: Qt.AlignVCenter
                cornerRadius: 6
                sourceUrl: (ghost.tracks.length > 0 && ghost.tracks[0].artwork_url) || ""
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignVCenter
                spacing: 1

                Text {
                    Layout.fillWidth: true
                    text: (ghost.tracks.length > 0 && ghost.tracks[0].title) || ""
                    elide: Text.ElideRight
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    font.weight: Font.Medium
                    color: Theme.systemPrimary
                }

                Text {
                    Layout.fillWidth: true
                    text: (ghost.tracks.length > 0 && ghost.tracks[0].artist_name) || ""
                    elide: Text.ElideRight
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemSecondary
                }
            }
        }

        Rectangle {
            id: countBadge
            visible: ghost.tracks.length > 1
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.rightMargin: -5
            anchors.topMargin: -5
            width: Math.max(18, countText.implicitWidth + 8)
            height: 18
            radius: 9
            color: Theme.systemRed

            Text {
                id: countText
                anchors.centerIn: parent
                text: String(ghost.tracks.length)
                font.family: Typography.fontFamily
                font.pixelSize: 11
                font.weight: Font.DemiBold
                color: "#ffffff"
            }
        }
    }
}
