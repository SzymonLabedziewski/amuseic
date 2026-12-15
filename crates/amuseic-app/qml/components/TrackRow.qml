import QtQuick
import QtQuick.Layouts
import "../singletons"

// @style TrackRow hover=root.rowHovered selected=root.isCurrentTrack morph
Rectangle {
    id: root
    property var trackData: ({})
    property bool showArtwork: true
    property bool showNumber: true
    property bool isPlaylist: false
    property bool hasAmbientBg: false
    property bool isDarkAmbient: false
    property int rowIndex: 0
    property string activeTrackId: ""
    property string highlightedTrackId: ""
    property bool isPlaying: false
    property var selection: null
    signal playRequested(var trackData, int rowIndex)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal toggleFavoriteRequested(var payload)
    signal artistClicked(string artistId, string artistName)
    signal albumClicked(string albumId, string albumName, string trackId, string trackKind)

    readonly property string trackIdVal: (trackData && (trackData.id || "")) || ""
    readonly property string trackCatalogIdVal: (trackData && (trackData.catalog_id || "")) || ""
    readonly property bool isCurrentTrack: activeTrackId.length > 0 && (trackIdVal === activeTrackId || (trackCatalogIdVal.length > 0 && trackCatalogIdVal === activeTrackId))
    readonly property bool isHighlightedTrack: highlightedTrackId.length > 0 && (trackIdVal === highlightedTrackId || (trackCatalogIdVal.length > 0 && trackCatalogIdVal === highlightedTrackId))
    readonly property bool showPointerDot: isHighlightedTrack
    readonly property bool isDownloaded: Theme.isTrackDownloaded(trackIdVal, trackCatalogIdVal)
    readonly property bool isDownloading: Theme.isTrackDownloading(trackIdVal, trackCatalogIdVal)
    readonly property bool isUnavailable: !!(trackData && trackData.is_unavailable)

    readonly property bool rowHovered: rowHoverHandler.hovered
    readonly property bool isSelected: selection !== null && selection.indices.indexOf(rowIndex) >= 0
    readonly property color rowSelected: effDark ? "#2bffffff" : "#17000000"

    readonly property var artistSegments: {
        const raw = (root.trackData && root.trackData.artist_name) ? String(root.trackData.artist_name).trim() : ""
        const rawCredits = root.trackData ? root.trackData.artists : null
        const creditsLen = (rawCredits && typeof rawCredits !== "string" && typeof rawCredits.length === "number") ? rawCredits.length : 0
        const fallbackId = (root.trackData && root.trackData.artist_id) ? String(root.trackData.artist_id) : ""

        const namedCredits = []
        for (let i = 0; i < creditsLen; i++) {
            const cr = rawCredits[i]
            if (!cr) continue
            const nm = cr.name ? String(cr.name).trim() : ""
            const id = cr.id ? String(cr.id).trim() : ""
            if (nm.length > 0) {
                namedCredits.push({ id: id, name: nm })
            }
        }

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
                    const out = []
                    if (matched[0].start > 0) {
                        out.push({ text: raw.slice(0, matched[0].start), isArtist: false, artistId: "", artistName: "" })
                    }
                    for (let i = 0; i < matched.length; i++) {
                        const m = matched[i]
                        out.push({
                            text: raw.slice(m.start, m.end),
                            isArtist: true,
                            artistId: m.cr.id || (namedCredits.length === 1 ? fallbackId : ""),
                            artistName: m.cr.name
                        })
                        if (i + 1 < matched.length) {
                            const sep = raw.slice(m.end, matched[i + 1].start)
                            out.push({ text: sep.length > 0 ? sep : ", ", isArtist: false, artistId: "", artistName: "" })
                        }
                    }
                    const tail = raw.slice(matched[matched.length - 1].end)
                    if (tail.length > 0) {
                        out.push({ text: tail, isArtist: false, artistId: "", artistName: "" })
                    }
                    return out
                }
            }
            const out = []
            for (let i = 0; i < namedCredits.length; i++) {
                const cr = namedCredits[i]
                out.push({ text: cr.name, isArtist: true, artistId: cr.id || (namedCredits.length === 1 ? fallbackId : ""), artistName: cr.name })
                if (i + 1 < namedCredits.length) {
                    out.push({ text: ", ", isArtist: false, artistId: "", artistName: "" })
                }
            }
            return out
        }

        if (!raw) return []
        const singleId = (creditsLen === 1 && rawCredits[0] && rawCredits[0].id) ? String(rawCredits[0].id) : fallbackId
        return [{ text: raw, isArtist: true, artistId: singleId, artistName: raw }]
    }
    readonly property bool effDark: hasAmbientBg ? isDarkAmbient : Theme.isDark
    readonly property color fgPrimary: hasAmbientBg ? (isDarkAmbient ? "#ebffffff" : "#e0000000") : Theme.systemPrimary
    readonly property color fgSecondary: hasAmbientBg ? (isDarkAmbient ? "#a3ffffff" : "#8f000000") : Theme.systemSecondary
    readonly property color rowHairline: effDark ? "#14ffffff" : "#0f000000"
    readonly property color rowHover: effDark ? "#14ffffff" : "#0f000000"
    readonly property color rowHighlight: effDark ? "#1cffffff" : "#12000000"

    // Fixed column metrics so every row (and header) aligns to the exact same pixel columns
    readonly property int rowPaddingLeft: 8
    readonly property int rowPaddingRight: 12
    readonly property int colSpacing: 12
    readonly property int dotColW: (showNumber || isPlaylist) ? 12 : 0
    readonly property int numColW: showNumber ? 24 : 0
    readonly property int artColW: showArtwork ? 40 : 0
    readonly property int timeColW: 40
    readonly property int dlColW: 18
    readonly property int favColW: 22
    readonly property int moreColW: 22
    readonly property int actionsGap: 2
    readonly property int actionsGroupW: dlColW + favColW + moreColW + (2 * actionsGap)

    readonly property int playlistFixedWidth: {
        // margins + dot + (number?) + (artwork?) + time + actionsGroup + spacing between visible items
        let count = 5 // dot, title, artist, album, time, actionsGroup -> 6 items => 5 gaps
        if (showNumber) count += 1
        if (showArtwork) count += 1
        return rowPaddingLeft + rowPaddingRight
            + dotColW + numColW + artColW
            + timeColW + actionsGroupW
            + (count * colSpacing)
    }
    readonly property real playlistFlexWidth: Math.max(120, root.width - playlistFixedWidth)
    readonly property real titleColW: Math.floor(playlistFlexWidth * 0.44)
    readonly property real artistColW: Math.floor(playlistFlexWidth * 0.28)
    readonly property real albumColW: Math.max(0, playlistFlexWidth - titleColW - artistColW)

    implicitHeight: isPlaylist ? 56 : (showArtwork ? 54 : 48)
    height: implicitHeight
    radius: 6
    color: root.isSelected ? rowSelected : ((!root.isUnavailable && root.rowHovered) ? rowHover : (root.isCurrentTrack ? rowHighlight : "transparent"))

    DragHandler {
        target: null
        dragThreshold: 8
        enabled: root.selection !== null && root.selection.dragEnabled
        onActiveChanged: {
            if (!root.selection) return
            if (active) {
                root.selection.beginDrag(root.rowIndex, centroid.scenePosition.x, centroid.scenePosition.y)
            } else {
                root.selection.endDrag()
            }
        }
        onCentroidChanged: {
            if (active && root.selection) {
                root.selection.moveDrag(centroid.scenePosition.x, centroid.scenePosition.y)
            }
        }
    }

    // @slot TrackRow trackData=root.trackData isCurrentTrack=root.isCurrentTrack isPlaying=root.isPlaying
    Item {
        anchors.fill: parent

        // @style "TrackRow > .divider"
        Rectangle {
        visible: root.rowIndex > 0 && (root.isUnavailable || !root.rowHovered) && !root.isCurrentTrack && !root.isSelected
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: root.rowPaddingLeft + (root.dotColW > 0 ? (root.dotColW + root.colSpacing) : 0) + (root.showNumber ? (root.numColW + root.colSpacing) : 0) + (root.showArtwork ? (root.artColW + root.colSpacing) : 0)
        anchors.rightMargin: root.rowPaddingRight
        height: 1
        color: root.rowHairline
    }

    HoverHandler {
        id: rowHoverHandler
    }

    MouseArea {
        id: rowMouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onPressed: (mouse) => {
            if (root.selection !== null || root.isUnavailable) return
            if (mouse.button === Qt.LeftButton) {
                root.playRequested(root.trackData, root.rowIndex)
            }
        }
        onClicked: (mouse) => {
            if (mouse.button === Qt.RightButton) {
                const pt = rowMouse.mapToGlobal(mouse.x, mouse.y)
                const payload = root.selection ? root.selection.contextPayload(root.rowIndex, root.trackData) : root.trackData
                root.contextMenuRequested(payload, pt.x, pt.y)
                return
            }
            if (mouse.button === Qt.LeftButton && root.selection !== null) {
                root.selection.select(root.rowIndex, mouse.modifiers)
            }
        }
        onDoubleClicked: (mouse) => {
            if (root.selection === null || root.isUnavailable) return
            if (mouse.button !== Qt.LeftButton) return
            root.playRequested(root.trackData, root.rowIndex)
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: root.rowPaddingLeft
        anchors.rightMargin: root.rowPaddingRight
        spacing: root.colSpacing

        Item {
            visible: root.dotColW > 0
            Layout.preferredWidth: root.dotColW
            Layout.minimumWidth: root.dotColW
            Layout.maximumWidth: root.dotColW
            Layout.preferredHeight: 16
            Layout.alignment: Qt.AlignVCenter
            opacity: root.isUnavailable ? 0.42 : 1.0

            Rectangle {
                anchors.centerIn: parent
                visible: root.showPointerDot
                width: 6
                height: 6
                radius: 3
                color: root.effDark ? "#ffffff" : root.fgPrimary
            }

            Rectangle {
                anchors.centerIn: parent
                visible: !root.showPointerDot && root.showNumber && !root.isPlaylist && !!root.trackData.is_popular
                width: 5
                height: 5
                radius: 2.5
                color: root.fgSecondary
                opacity: 0.7
            }
        }

        Item {
            visible: root.showNumber
            Layout.preferredWidth: root.numColW
            Layout.minimumWidth: root.numColW
            Layout.maximumWidth: root.numColW
            Layout.preferredHeight: 24
            Layout.alignment: Qt.AlignVCenter
            opacity: root.isUnavailable ? 0.42 : 1.0

            Text {
                anchors.centerIn: parent
                visible: root.isUnavailable || (!root.rowHovered && !root.isCurrentTrack)
                text: String(root.trackData.track_number || (root.rowIndex + 1))
                font.family: Typography.fontFamily
                font.pixelSize: Typography.calloutSize
                color: root.fgSecondary
            }

            // @style TrackRow kind=icon selected=root.isCurrentTrack selected-only
            SvgIcon {
                anchors.centerIn: parent
                visible: !root.isUnavailable && (root.rowHovered || root.isCurrentTrack)
                width: 14
                height: 14
                iconWidth: 14
                iconHeight: 14
                source: (root.isCurrentTrack && root.isPlaying && !root.rowHovered) ? "qrc:/icons/volume.svg" : "qrc:/icons/play.svg"
                iconColor: Theme.systemRed
            }

            MouseArea {
                anchors.fill: parent
                enabled: !root.isUnavailable && root.selection !== null && (root.rowHovered || root.isCurrentTrack)
                cursorShape: Qt.PointingHandCursor
                onClicked: root.playRequested(root.trackData, root.rowIndex)
            }
        }

        Item {
            visible: root.showArtwork
            Layout.preferredWidth: root.artColW
            Layout.minimumWidth: root.artColW
            Layout.maximumWidth: root.artColW
            Layout.preferredHeight: 40
            Layout.alignment: Qt.AlignVCenter
            opacity: root.isUnavailable ? 0.42 : 1.0

            ArtworkImage {
                anchors.fill: parent
                cornerRadius: 4
                sourceUrl: root.trackData.artwork_url || ""
            }

            Rectangle {
                anchors.fill: parent
                radius: 4
                visible: !root.isUnavailable && (root.rowHovered || (root.isCurrentTrack && !root.showNumber))
                color: "#66000000"

                SvgIcon {
                    anchors.centerIn: parent
                    width: 15
                    height: 15
                    iconWidth: 15
                    iconHeight: 15
                    source: (root.isCurrentTrack && root.isPlaying && !root.rowHovered) ? "qrc:/icons/volume.svg" : "qrc:/icons/play.svg"
                    iconColor: "#ffffff"
                }
            }

            MouseArea {
                anchors.fill: parent
                enabled: !root.isUnavailable && root.selection !== null && root.rowHovered
                cursorShape: Qt.PointingHandCursor
                onClicked: root.playRequested(root.trackData, root.rowIndex)
            }
        }

        ColumnLayout {
            Layout.fillWidth: !root.isPlaylist
            Layout.preferredWidth: root.isPlaylist ? root.titleColW : 1
            Layout.minimumWidth: 0
            Layout.maximumWidth: root.isPlaylist ? root.titleColW : 100000
            Layout.alignment: Qt.AlignVCenter
            spacing: 2
            opacity: root.isUnavailable ? 0.42 : 1.0

            Item {
                id: titleRowBox
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.preferredHeight: Math.max(titleText.implicitHeight, 16)
                clip: true

                // @style TrackRow kind=text selected=root.isCurrentTrack
                Text {
                    id: titleText
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, Math.max(0, parent.width - (explicitBadge.visible ? 20 : 0)))
                    text: root.trackData.title || ""
                    elide: Text.ElideRight
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    font.weight: root.isCurrentTrack ? Font.DemiBold : Font.Medium
                    color: root.isCurrentTrack ? Theme.systemRed : root.fgPrimary
                }

                Rectangle {
                    id: explicitBadge
                    visible: !!root.trackData.is_explicit
                    anchors.left: titleText.right
                    anchors.leftMargin: 6
                    anchors.verticalCenter: parent.verticalCenter
                    width: 14
                    height: 14
                    radius: 3
                    color: root.effDark ? "#40ffffff" : "#26000000"

                    Text {
                        anchors.centerIn: parent
                        text: "E"
                        font.family: Typography.fontFamily
                        font.pixelSize: 9
                        font.weight: Font.Bold
                        color: root.effDark ? "#d9000000" : "#e6ffffff"
                    }
                }
            }

            Item {
                visible: !root.isPlaylist && root.artistSegments.length > 0
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.preferredHeight: Math.max(16, subArtistRow.implicitHeight)
                clip: true

                Row {
                    id: subArtistRow
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 0

                    Repeater {
                        model: root.artistSegments
                        delegate: Text {
                            required property var modelData
                            required property int index
                            readonly property bool isLast: index === root.artistSegments.length - 1
                            text: modelData.text
                            elide: Text.ElideRight
                            width: isLast ? Math.min(implicitWidth, Math.max(0, subArtistRow.parent.width - x)) : implicitWidth
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.calloutSize
                            font.underline: modelData.isArtist && segSubMouse.containsMouse
                            color: (modelData.isArtist && segSubMouse.containsMouse) ? root.fgPrimary : root.fgSecondary

                            MouseArea {
                                id: segSubMouse
                                anchors.fill: parent
                                enabled: modelData.isArtist
                                hoverEnabled: enabled
                                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                onClicked: root.artistClicked(modelData.artistId || "", modelData.artistName || "")
                            }
                        }
                    }
                }
            }
        }

        Item {
            visible: root.isPlaylist
            Layout.fillWidth: false
            Layout.preferredWidth: root.artistColW
            Layout.minimumWidth: 0
            Layout.maximumWidth: root.artistColW
            Layout.preferredHeight: Math.max(18, colArtistRow.implicitHeight)
            Layout.alignment: Qt.AlignVCenter
            clip: true
            opacity: root.isUnavailable ? 0.42 : 1.0

            Row {
                id: colArtistRow
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 0

                Repeater {
                    model: root.artistSegments
                    delegate: Text {
                        required property var modelData
                        required property int index
                        readonly property bool isLast: index === root.artistSegments.length - 1
                        text: modelData.text
                        elide: Text.ElideRight
                        width: isLast ? Math.min(implicitWidth, Math.max(0, colArtistRow.parent.width - x)) : implicitWidth
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.underline: modelData.isArtist && segColMouse.containsMouse
                        color: (modelData.isArtist && segColMouse.containsMouse) ? root.fgPrimary : root.fgSecondary

                        MouseArea {
                            id: segColMouse
                            anchors.fill: parent
                            enabled: modelData.isArtist
                            hoverEnabled: enabled
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: root.artistClicked(modelData.artistId || "", modelData.artistName || "")
                        }
                    }
                }
            }
        }

        Text {
            visible: root.isPlaylist
            Layout.fillWidth: false
            Layout.preferredWidth: root.albumColW
            Layout.minimumWidth: 0
            Layout.maximumWidth: root.albumColW
            Layout.alignment: Qt.AlignVCenter
            text: root.trackData.album_name || ""
            elide: Text.ElideRight
            font.family: Typography.fontFamily
            font.pixelSize: Typography.calloutSize
            font.underline: colAlbumMouse.containsMouse
            color: colAlbumMouse.containsMouse ? root.fgPrimary : root.fgSecondary
            opacity: root.isUnavailable ? 0.42 : 1.0

            MouseArea {
                id: colAlbumMouse
                anchors.fill: parent
                enabled: (root.trackData.album_name || "").length > 0
                hoverEnabled: enabled
                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: root.albumClicked(
                    root.trackData.album_id || "",
                    root.trackData.album_name || "",
                    root.trackData.id || "",
                    root.trackData.kind || "songs"
                )
            }
        }

        Text {
            Layout.preferredWidth: root.timeColW
            Layout.minimumWidth: root.timeColW
            Layout.maximumWidth: root.timeColW
            Layout.alignment: Qt.AlignVCenter
            horizontalAlignment: Text.AlignRight
            text: formatDuration(root.trackData.duration_ms || 0)
            font.family: Typography.fontFamily
            font.pixelSize: Typography.calloutSize
            color: root.fgSecondary
            opacity: root.isUnavailable ? 0.42 : 1.0
        }

        RowLayout {
            Layout.preferredWidth: root.actionsGroupW
            Layout.minimumWidth: root.actionsGroupW
            Layout.maximumWidth: root.actionsGroupW
            Layout.preferredHeight: 24
            Layout.alignment: Qt.AlignVCenter
            spacing: root.actionsGap

            Item {
                id: trackDlBadge
                Layout.preferredWidth: root.dlColW
                Layout.minimumWidth: root.dlColW
                Layout.maximumWidth: root.dlColW
                Layout.preferredHeight: 22
                Layout.alignment: Qt.AlignVCenter
                opacity: root.isDownloaded ? 1.0 : (root.isDownloading ? 0.55 : 0.0)
                Behavior on opacity { NumberAnimation { duration: 100 } }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 12
                    height: 12
                    iconWidth: 12
                    iconHeight: 12
                    source: "qrc:/icons/download.svg"
                    iconColor: root.isDownloaded ? Theme.systemRed : root.fgSecondary
                }
            }

            Rectangle {
                id: trackFavBtn
                Layout.preferredWidth: root.favColW
                Layout.minimumWidth: root.favColW
                Layout.maximumWidth: root.favColW
                Layout.preferredHeight: 22
                Layout.alignment: Qt.AlignVCenter
                radius: 11
                color: trackFavMouse.containsMouse ? Theme.systemQuaternary : "transparent"
                opacity: ((!root.isUnavailable && root.rowHovered) || !!root.trackData.is_favorited) ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: 100 } }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 12
                    height: 12
                    iconWidth: 12
                    iconHeight: 12
                    source: root.trackData.is_favorited ? "qrc:/icons/favorite-filled.svg" : "qrc:/icons/favorite.svg"
                    iconColor: root.trackData.is_favorited ? Theme.favoriteColor : root.fgSecondary
                }

                MouseArea {
                    id: trackFavMouse
                    anchors.fill: parent
                    enabled: trackFavBtn.opacity > 0.01
                    hoverEnabled: true
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: root.toggleFavoriteRequested(root.trackData)
                }
            }

            Rectangle {
                id: trackMoreBtn
                Layout.preferredWidth: root.moreColW
                Layout.minimumWidth: root.moreColW
                Layout.maximumWidth: root.moreColW
                Layout.preferredHeight: 22
                Layout.alignment: Qt.AlignVCenter
                radius: 11
                color: trackMoreMouse.containsMouse ? Theme.systemQuaternary : "transparent"
                opacity: root.rowHovered ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: 100 } }

                SvgIcon {
                    anchors.centerIn: parent
                    width: 13
                    height: 13
                    iconWidth: 13
                    iconHeight: 13
                    source: "qrc:/icons/more.svg"
                    iconColor: Theme.systemRed
                }

                MouseArea {
                    id: trackMoreMouse
                    anchors.fill: parent
                    enabled: trackMoreBtn.opacity > 0.01
                    hoverEnabled: true
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: {
                        const pt = trackMoreBtn.mapToGlobal(trackMoreBtn.width / 2, trackMoreBtn.height)
                        const payload = root.selection ? root.selection.contextPayload(root.rowIndex, root.trackData) : root.trackData
                        root.contextMenuRequested(payload, pt.x, pt.y)
                    }
                }
            }
        }
    }
    }

    function formatDuration(ms) {
        const totalSec = Math.floor(ms / 1000)
        const mins = Math.floor(totalSec / 60)
        const secs = totalSec % 60
        return mins + ":" + (secs < 10 ? "0" : "") + secs
    }
}
