import QtQuick
import QtQuick.Layouts
import "../singletons"

// @slot SeeAllShelfView activeSeeAllShelf=seeAllCol.activeSeeAllShelf
ColumnLayout {
    id: seeAllCol
    property var activeSeeAllShelf: null
    property string effectiveBgHex: ""
    property bool effectiveDarkAmbient: Theme.isDark
    property string activeTrackId: ""
    property bool isPlaying: false

    signal closeRequested()
    signal itemActivated(string path)
    signal playPayloadRequested(var payload)
    signal playTrackListRequested(var tracks, int index)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal toggleFavoriteRequested(var payload)
    signal artistClicked(string aid, string aname)
    signal albumClicked(string albid, string albname, string tid, string tkind)

    visible: activeSeeAllShelf !== null
    spacing: 16

    TrackSelection {
        id: shelfSelection
        tracks: seeAllCol.shelfTracks
    }

    readonly property var shelfItems: (activeSeeAllShelf && activeSeeAllShelf.items) ? activeSeeAllShelf.items : []
    readonly property var shelfTracks: (activeSeeAllShelf && activeSeeAllShelf.tracks) ? activeSeeAllShelf.tracks : []
    readonly property bool isWideGrid: shelfItems.length > 0 && ((activeSeeAllShelf.kind || "") === "wide" || (shelfItems[0].aspect_ratio || "") === "wide")
    // @style-prop SeeAllShelfView color
    readonly property color seeAllFg: effectiveBgHex.length > 0 ? (effectiveDarkAmbient ? "#ebffffff" : "#e0000000") : Theme.systemPrimary

    RowLayout {
        Layout.fillWidth: true
        spacing: 12

        Rectangle {
            width: backRow.implicitWidth + 20
            height: 30
            radius: 15
            color: seeAllBackMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

            RowLayout {
                id: backRow
                anchors.centerIn: parent
                spacing: 6

                SvgIcon {
                    width: 10
                    height: 10
                    iconWidth: 9
                    iconHeight: 6
                    rotation: 90
                    source: "qrc:/icons/chevron.svg"
                    iconColor: seeAllCol.seeAllFg
                }

                Text {
                    text: Strings.t("Back")
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: seeAllCol.seeAllFg
                }
            }

            MouseArea {
                id: seeAllBackMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: seeAllCol.closeRequested()
            }
        }

        // @style "SeeAllShelfView > .title"
        Text {
            Layout.fillWidth: true
            text: seeAllCol.activeSeeAllShelf ? (seeAllCol.activeSeeAllShelf.title || "") : ""
            elide: Text.ElideRight
            font.family: Typography.fontFamily
            font.pixelSize: Typography.title1Size
            font.weight: Font.Bold
            color: seeAllCol.seeAllFg
        }
    }

    Item {
        visible: seeAllCol.shelfItems.length > 0
        Layout.fillWidth: true
        Layout.preferredHeight: seeAllFlow.implicitHeight

        Flow {
            id: seeAllFlow
            width: parent.width
            spacing: 20
            readonly property int cols: {
                const w = Math.max(300, width)
                if (seeAllCol.isWideGrid) return w >= 900 ? 4 : (w >= 560 ? 3 : 2)
                if (w >= 1100) return 5
                if (w >= 820) return 4
                if (w >= 540) return 3
                return 2
            }
            readonly property int cardW: Math.max(156, Math.floor((width - (cols - 1) * spacing) / cols))

            Repeater {
                model: seeAllCol.shelfItems
                delegate: LockupCard {
                    required property var modelData
                    itemData: modelData
                    cardWidth: seeAllFlow.cardW
                    hasAmbientBg: seeAllCol.effectiveBgHex.length > 0
                    isDarkAmbient: seeAllCol.effectiveDarkAmbient
                    onActivated: (path) => seeAllCol.itemActivated(path)
                    onPlayRequested: (payload) => seeAllCol.playPayloadRequested(payload)
                    onContextMenuRequested: (payload, gx, gy) => seeAllCol.contextMenuRequested(payload, gx, gy)
                }
            }
        }
    }

    ColumnLayout {
        visible: seeAllCol.shelfTracks.length > 0
        Layout.fillWidth: true
        spacing: 2

        Repeater {
            model: seeAllCol.shelfTracks
            delegate: TrackRow {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                trackData: modelData
                rowIndex: index
                selection: shelfSelection
                showNumber: true
                showArtwork: true
                hasAmbientBg: seeAllCol.effectiveBgHex.length > 0
                isDarkAmbient: seeAllCol.effectiveDarkAmbient
                activeTrackId: seeAllCol.activeTrackId
                isPlaying: seeAllCol.isPlaying
                onPlayRequested: (td, idx) => seeAllCol.playTrackListRequested(seeAllCol.shelfTracks, idx)
                onContextMenuRequested: (payload, gx, gy) => seeAllCol.contextMenuRequested(payload, gx, gy)
                onToggleFavoriteRequested: (payload) => seeAllCol.toggleFavoriteRequested(payload)
                onArtistClicked: (aid, aname) => seeAllCol.artistClicked(aid, aname)
                onAlbumClicked: (albid, albname, tid, tkind) => seeAllCol.albumClicked(albid, albname, tid, tkind)
            }
        }
    }
}
