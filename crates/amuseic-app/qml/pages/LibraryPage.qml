import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot LibraryPage currentPath=root.currentPath shelves=root.shelves tracks=root.tracks
ColumnLayout {
    id: root
    property bool isAuthenticated: false
    property string currentPath: ""
    property string title: ""
    property string subtitle: ""
    property var shelves: []
    property var tracks: []
    property bool pageActive: true
    property int gutter: 40
    property real scrollY: 0
    property real viewportHeight: 0

    signal itemActivated(string routePath)
    signal signInRequested()
    signal playRequested(var payload)
    signal playTrackListRequested(var tracks, int startIndex)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal artistClicked(string artistId, string artistName)
    property string activeTrackId: ""
    property string highlightedTrackId: ""
    property bool isPlaying: false
    signal albumClicked(string albumId, string albumName, string trackId, string trackKind)
    signal toggleFavoriteRequested(var payload)
    signal selectLibraryArtistRequested(string artistId)
    signal playShuffledRequested(var payload)
    signal loadMoreSongsRequested()
    signal shuffleSongsRequested()

    property bool moreSongsAvailable: false
    property bool moreSongsLoading: false

    property string selectedArtistJson: ""
    property bool selectedArtistLoading: false
    property string selectedArtistId: ""
    property bool artistsSortAsc: true
    readonly property bool isArtistsSplitView: currentPath === "/library/artist/all" || currentPath === "/library/artists" || currentPath === "/library/artists/"

    readonly property var parsedSelectedArtist: {
        if (!selectedArtistJson || selectedArtistJson.length === 0) return null
        try {
            const p = JSON.parse(selectedArtistJson)
            return (p && typeof p === "object") ? p : null
        } catch (e) {
            return null
        }
    }

    readonly property var rawPrimaryItems: (Array.isArray(shelves) && shelves.length > 0 && Array.isArray(shelves[0].items)) ? shelves[0].items : []

    readonly property bool isAlbumsView: currentPath === "/library/albums" || currentPath === "/library/albums/"
    readonly property bool isSongsView: currentPath === "/library/songs" || currentPath === "/library/songs/"
    readonly property bool canShuffleLibrary: (isAlbumsView && rawPrimaryItems.length > 0) || (isSongsView && tracks.length > 0)

    readonly property var sortedArtistsList: {
        const copy = Array.isArray(rawPrimaryItems) ? rawPrimaryItems.slice() : []
        const dir = artistsSortAsc ? 1 : -1
        copy.sort((a, b) => {
            const va = String(a.title || "").toLowerCase()
            const vb = String(b.title || "").toLowerCase()
            if (va < vb) return -1 * dir
            if (va > vb) return 1 * dir
            return 0
        })
        return copy
    }

    readonly property var selectedArtistItem: {
        for (let i = 0; i < sortedArtistsList.length; i++) {
            if ((sortedArtistsList[i].id || "") === selectedArtistId) return sortedArtistsList[i]
        }
        return sortedArtistsList.length > 0 ? sortedArtistsList[0] : null
    }

    readonly property var selectedArtistAlbums: {
        if (!parsedSelectedArtist || !Array.isArray(parsedSelectedArtist.shelves) || parsedSelectedArtist.shelves.length === 0) return []
        return Array.isArray(parsedSelectedArtist.shelves[0].items) ? parsedSelectedArtist.shelves[0].items : []
    }

    function shuffleRandomAlbum() {
        const items = root.primaryItems
        if (!Array.isArray(items) || items.length === 0) return
        const pick = items[Math.floor(Math.random() * items.length)]
        root.playRequested(pick)
    }

    function selectArtist(artistObj) {
        if (!artistObj || !artistObj.id) return
        selectedArtistId = String(artistObj.id)
        selectLibraryArtistRequested(selectedArtistId)
    }

    function ensureInitialArtistSelected() {
        const items = Array.isArray(rawPrimaryItems) ? rawPrimaryItems : []
        if (isArtistsSplitView && items.length > 0) {
            const stillExists = items.some(a => (a.id || "") === selectedArtistId)
            if (!stillExists && sortedArtistsList.length > 0) {
                selectArtist(sortedArtistsList[0])
            }
        }
    }

    // Deferred: reading rawPrimaryItems inside the property-change handler runs
    // before its binding re-evaluates, so it would still see the previous shelves.
    function queueInitialArtistSelection() {
        Qt.callLater(ensureInitialArtistSelected)
    }

    onShelvesChanged: queueInitialArtistSelection()
    function applySavedSort() {
        if (isAlbumsView) {
            sortKey = (Theme.albumsSortKey && Theme.albumsSortKey !== "default") ? Theme.albumsSortKey : "title"
            sortAsc = Theme.albumsSortAsc
        } else if (isSongsView) {
            sortKey = (Theme.songsSortKey && Theme.songsSortKey !== "default") ? Theme.songsSortKey : "title"
            sortAsc = Theme.songsSortAsc
        } else {
            sortKey = "title"
            sortAsc = true
        }
    }
    Component.onCompleted: {
        applySavedSort()
        ensureInitialArtistSelected()
    }

    property string sortKey: "title"
    property bool sortAsc: true
    property string playlistTypeFilter: "all"
    readonly property bool isAllPlaylistsPage: currentPath === "/library/all-playlists" || currentPath === "/library/all-playlists/"
    onCurrentPathChanged: {
        applySavedSort()
        playlistTypeFilter = "all"
        queueInitialArtistSelection()
    }

    readonly property var primaryItems: {
        let base = Array.isArray(rawPrimaryItems) ? rawPrimaryItems : []
        if (isAllPlaylistsPage && playlistTypeFilter === "yours") {
            base = base.filter(it => !!it.can_edit || !!it.is_folder)
        } else if (isAllPlaylistsPage && playlistTypeFilter === "apple") {
            base = base.filter(it => !it.can_edit && !it.is_folder)
        }
        if (sortKey === "default" || base.length <= 1) return base
        const copy = base.slice()
        const dir = sortAsc ? 1 : -1
        copy.sort((a, b) => {
            const va = String((sortKey === "artist" ? (a.subtitle || "") : (a.title || ""))).toLowerCase()
            const vb = String((sortKey === "artist" ? (b.subtitle || "") : (b.title || ""))).toLowerCase()
            if (va < vb) return -1 * dir
            if (va > vb) return 1 * dir
            return 0
        })
        return copy
    }
    readonly property var sortedTracks: {
        const list = Array.isArray(tracks) ? tracks : []
        if (sortKey === "default" || list.length <= 1) return list
        const copy = list.slice()
        const dir = sortAsc ? 1 : -1
        copy.sort((a, b) => {
            if (sortKey === "time") {
                return (Number(a.duration_ms || 0) - Number(b.duration_ms || 0)) * dir
            }
            let va = ""
            let vb = ""
            if (sortKey === "artist") {
                va = String(a.artist_name || "").toLowerCase()
                vb = String(b.artist_name || "").toLowerCase()
            } else if (sortKey === "album") {
                va = String(a.album_name || "").toLowerCase()
                vb = String(b.album_name || "").toLowerCase()
            } else {
                va = String(a.title || "").toLowerCase()
                vb = String(b.title || "").toLowerCase()
            }
            if (va < vb) return -1 * dir
            if (va > vb) return 1 * dir
            return 0
        })
        return copy
    }

    function toggleSort(key) {
        if (sortKey === key) {
            sortAsc = !sortAsc
        } else {
            sortKey = key
            sortAsc = true
        }
        if (isAlbumsView) {
            Theme.albumsSortKey = sortKey
            Theme.albumsSortAsc = sortAsc
        } else if (isSongsView) {
            Theme.songsSortKey = sortKey
            Theme.songsSortAsc = sortAsc
        }
    }

    spacing: root.isArtistsSplitView ? 0 : 20

    Rectangle {
        visible: !root.isAuthenticated && root.currentPath !== "/library/downloaded" && root.primaryItems.length === 0 && root.tracks.length === 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.preferredHeight: 200
        radius: 12
        color: Theme.shelfBg
        border.width: 1
        border.color: Theme.navigationBorderColor

        ColumnLayout {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.margins: 24
            spacing: 10

            // @style "LibraryPage > .title"
            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: Strings.t("ASE.Web.Music.Error.EmptyLibraryState.Header")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title2Size
                font.weight: Font.DemiBold
                color: Theme.systemPrimary
            }

            // @style "LibraryPage > .subtitle"
            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: root.subtitle.length > 0
                    ? root.subtitle
                    : Strings.t("ASE.Web.Music.Error.EmptyLibraryState.Description")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.bodySize
                color: Theme.systemSecondary
            }

            Rectangle {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 4
                Layout.preferredWidth: 112
                Layout.preferredHeight: 34
                radius: 17
                color: libSignInMouse.containsMouse ? Qt.darker(Theme.systemRed, 1.08) : Theme.systemRed

                Text {
                    anchors.centerIn: parent
                    text: Strings.t("ASE.Web.Platform.Shared.AX.SignIn")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    font.weight: Font.DemiBold
                    color: "#ffffff"
                }

                MouseArea {
                    id: libSignInMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: root.signInRequested()
                }
            }
        }
    }

    Rectangle {
        visible: (root.isAuthenticated || root.currentPath === "/library/downloaded") && root.primaryItems.length === 0 && root.tracks.length === 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.preferredHeight: 170
        radius: 12
        color: Theme.shelfBg
        border.width: 1
        border.color: Theme.navigationBorderColor

        ColumnLayout {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.margins: 24
            spacing: 6

            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: root.currentPath === "/library/downloaded"
                    ? Strings.t("Amuseic.Offline.EmptyTitle")
                    : (root.currentPath.indexOf("made-for-you") !== -1
                        ? Strings.t("ASE.Web.Music.Library.MadeForYou.Empty")
                        : Strings.t("ASE.Web.Music.Error.EmptyLibraryState.Header"))
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title3Size
                font.weight: Font.DemiBold
                color: Theme.systemPrimary
            }

            // @style "LibraryPage > .subtitle"
            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: root.subtitle.length > 0
                    ? root.subtitle
                    : Strings.t("ASE.Web.Music.Error.EmptyLibraryState.Description")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.bodySize
                color: Theme.systemSecondary
            }
        }
    }

    // Wrapper Item keeps Flow.implicitWidth (single-row sum) out of ColumnLayout sizing.
    Item {
        id: artistsSplitContainer
        visible: root.isArtistsSplitView && root.rawPrimaryItems.length > 0
        Layout.fillWidth: true
        Layout.preferredHeight: Math.max(400, root.viewportHeight)
        Layout.minimumHeight: Math.max(400, root.viewportHeight)
        Layout.maximumHeight: Math.max(400, root.viewportHeight)

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 44
                Layout.minimumHeight: 44
                Layout.maximumHeight: 44
                Layout.fillHeight: false

                Text {
                    anchors.centerIn: parent
                    text: root.title.length > 0 ? root.title : Strings.t("ASE.Web.Music.SideBar.Artists")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title3Size
                    font.weight: Font.DemiBold
                    color: Theme.systemPrimary
                }

                Rectangle {
                    anchors.right: parent.right
                    anchors.rightMargin: 18
                    anchors.verticalCenter: parent.verticalCenter
                    height: 26
                    width: artistSortRow.implicitWidth + 16
                    radius: 6
                    color: artistSortM.containsMouse ? Theme.systemQuinary : "transparent"

                    RowLayout {
                        id: artistSortRow
                        anchors.centerIn: parent
                        spacing: 4

                        Text {
                            text: root.artistsSortAsc ? "↑↓" : "↓↑"
                            font.family: Typography.fontFamily
                            font.pixelSize: 13
                            font.weight: Font.Medium
                            color: Theme.systemSecondary
                        }

                        SvgIcon {
                            width: 8
                            height: 8
                            iconWidth: 8
                            iconHeight: 5
                            source: "qrc:/icons/chevron.svg"
                            iconColor: Theme.systemSecondary
                        }
                    }

                    MouseArea {
                        id: artistSortM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.artistsSortAsc = !root.artistsSortAsc
                    }
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: Theme.navigationBorderColor
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 0

                Item {
                    Layout.preferredWidth: 240
                    Layout.minimumWidth: 200
                    Layout.maximumWidth: 260
                    Layout.fillHeight: true

                    ListView {
                        anchors.fill: parent
                        bottomMargin: 96
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: root.pageActive ? root.sortedArtistsList : []
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            readonly property bool isSel: root.selectedArtistItem && (root.selectedArtistItem.id || "") === (modelData.id || "")
                            width: ListView.view.width
                            height: 54
                            color: isSel
                                ? (Theme.isDark ? "#2c2c2e" : "#dcdce0")
                                : (artistRowM.containsMouse ? Theme.systemQuinary : "transparent")

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 10

                                ArtworkImage {
                                    Layout.preferredWidth: 36
                                    Layout.preferredHeight: 36
                                    width: 36
                                    height: 36
                                    cornerRadius: 18
                                    artistPictures: true
                                    sourceUrl: modelData.artwork_url || ""
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: modelData.title || ""
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 13
                                    font.weight: isSel ? Font.DemiBold : Font.Normal
                                    color: Theme.systemPrimary
                                }
                            }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.leftMargin: 14
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 1
                                color: Theme.navigationBorderColor
                                opacity: isSel ? 0.0 : 0.65
                            }

                            MouseArea {
                                id: artistRowM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                acceptedButtons: Qt.LeftButton | Qt.RightButton
                                onClicked: (mouse) => {
                                    if (mouse.button === Qt.RightButton) {
                                        const pt = artistRowM.mapToGlobal(mouse.x, mouse.y)
                                        root.contextMenuRequested(modelData, pt.x, pt.y)
                                        return
                                    }
                                    root.selectArtist(modelData)
                                }
                            }
                        }
                    }

                    Rectangle {
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.right: parent.right
                        width: 1
                        color: Theme.navigationBorderColor
                    }
                }

                Flickable {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    contentHeight: artistDetailCol.implicitHeight + 112
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds

                    ColumnLayout {
                        id: artistDetailCol
                        width: parent.width
                        spacing: 20

                        RowLayout {
                            id: artistDetailHeaderRow
                            Layout.fillWidth: true
                            Layout.leftMargin: 28
                            Layout.rightMargin: 28
                            Layout.topMargin: 20
                            spacing: 12

                            readonly property var curArtist: root.parsedSelectedArtist || root.selectedArtistItem || ({})
                            readonly property string curTitle: curArtist.title || ""
                            readonly property string curCatalogId: (root.parsedSelectedArtist && root.parsedSelectedArtist.catalog_id)
                                ? String(root.parsedSelectedArtist.catalog_id)
                                : ((root.selectedArtistItem && root.selectedArtistItem.catalog_id) ? String(root.selectedArtistItem.catalog_id) : "")
                            readonly property string curLibId: (root.selectedArtistItem && root.selectedArtistItem.id) ? String(root.selectedArtistItem.id) : ""
                            readonly property var curPayload: ({
                                id: curCatalogId.length > 0 ? curCatalogId : curLibId,
                                kind: curCatalogId.length > 0 ? "artists" : "library-artists",
                                title: curTitle,
                                artwork_url: curArtist.artwork_url || "",
                                catalog_id: curCatalogId,
                                in_library: true,
                                is_favorited: !!(root.parsedSelectedArtist && root.parsedSelectedArtist.is_favorited)
                            })

                            Row {
                                spacing: 4
                                Layout.fillWidth: true

                                Text {
                                    text: artistDetailHeaderRow.curTitle
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 22
                                    font.weight: Font.Bold
                                    color: Theme.systemPrimary
                                    font.underline: artistNameLinkM.containsMouse

                                    MouseArea {
                                        id: artistNameLinkM
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            const cid = artistDetailHeaderRow.curCatalogId
                                            const lid = artistDetailHeaderRow.curLibId
                                            if (cid.length > 0) root.itemActivated("/artist/" + cid)
                                            else if (lid.length > 0) root.itemActivated("/library/artist/" + lid)
                                        }
                                    }
                                }

                                SvgIcon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 12
                                    height: 12
                                    iconWidth: 12
                                    iconHeight: 8
                                    rotation: -90
                                    source: "qrc:/icons/chevron.svg"
                                    iconColor: Theme.systemSecondary
                                }
                            }

                            Rectangle {
                                width: 32
                                height: 32
                                radius: 16
                                color: artPlayM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 12
                                    height: 12
                                    iconWidth: 12
                                    iconHeight: 12
                                    source: "qrc:/icons/play.svg"
                                    iconColor: Theme.systemPrimary
                                }

                                MouseArea {
                                    id: artPlayM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.playRequested(artistDetailHeaderRow.curPayload)
                                }
                            }

                            Rectangle {
                                width: 32
                                height: 32
                                radius: 16
                                color: artShufM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    iconWidth: 14
                                    iconHeight: 14
                                    source: "qrc:/icons/shuffle.svg"
                                    iconColor: Theme.systemPrimary
                                }

                                MouseArea {
                                    id: artShufM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.playShuffledRequested(artistDetailHeaderRow.curPayload)
                                }
                            }

                            Rectangle {
                                width: 32
                                height: 32
                                radius: 16
                                color: artFavM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    iconWidth: 14
                                    iconHeight: 14
                                    source: (artistDetailHeaderRow.curPayload.is_favorited) ? "qrc:/icons/favorite-filled.svg" : "qrc:/icons/favorite.svg"
                                    iconColor: (artistDetailHeaderRow.curPayload.is_favorited) ? Theme.favoriteColor : Theme.systemPrimary
                                }

                                MouseArea {
                                    id: artFavM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.toggleFavoriteRequested(artistDetailHeaderRow.curPayload)
                                }
                            }

                            Rectangle {
                                id: artMoreBtn
                                width: 32
                                height: 32
                                radius: 16
                                color: artMoreM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    iconWidth: 14
                                    iconHeight: 14
                                    source: "qrc:/icons/more.svg"
                                    iconColor: Theme.systemPrimary
                                }

                                MouseArea {
                                    id: artMoreM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        const pt = artMoreBtn.mapToGlobal(artMoreBtn.width / 2, artMoreBtn.height)
                                        root.contextMenuRequested(artistDetailHeaderRow.curPayload, pt.x, pt.y)
                                    }
                                }
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                            Layout.leftMargin: 28
                            Layout.rightMargin: 28
                            Layout.preferredHeight: artistAlbumsFlow.implicitHeight

                            Flow {
                                id: artistAlbumsFlow
                                width: parent.width
                                spacing: 20

                                readonly property int cols: {
                                    const w = Math.max(200, width)
                                    if (w >= 960) return 5
                                    if (w >= 720) return 4
                                    if (w >= 500) return 3
                                    return 2
                                }
                                readonly property int cardW: Math.min(200, Math.max(140, Math.floor((width - (cols - 1) * spacing) / cols)))

                                Repeater {
                                    model: root.pageActive ? root.selectedArtistAlbums : []
                                    delegate: LockupCard {
                                        required property var modelData
                                        itemData: modelData
                                        cardWidth: artistAlbumsFlow.cardW
                                        onActivated: (path) => root.itemActivated(path)
                                        onPlayRequested: (payload) => root.playRequested(payload)
                                        onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        visible: !root.isArtistsSplitView && (root.rawPrimaryItems.length > 1 || root.tracks.length > 1 || root.isAllPlaylistsPage || root.canShuffleLibrary)
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 8

        Repeater {
            model: root.isAllPlaylistsPage ? [
                { key: "all", label: Strings.t("Amuseic.Library.FilterAll") },
                { key: "yours", label: Strings.t("Amuseic.Library.FilterYourPlaylists") },
                { key: "apple", label: Strings.t("ASE.Web.Music.AppleMusic") }
            ] : []
            delegate: Rectangle {
                required property var modelData
                readonly property bool isSel: root.playlistTypeFilter === modelData.key
                height: 26
                width: plFilterTxt.implicitWidth + 20
                radius: 13
                color: isSel ? Theme.systemRed : (plFilterMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                Text {
                    id: plFilterTxt
                    anchors.centerIn: parent
                    text: modelData.label
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: isSel ? Font.DemiBold : Font.Normal
                    color: isSel ? "#ffffff" : Theme.systemPrimary
                }

                MouseArea {
                    id: plFilterMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.playlistTypeFilter = modelData.key
                }
            }
        }

        Rectangle {
            visible: root.canShuffleLibrary
            height: 26
            width: shuffleContent.implicitWidth + 20
            radius: 13
            color: shuffleBtnMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

            RowLayout {
                id: shuffleContent
                anchors.centerIn: parent
                spacing: 4

                SvgIcon {
                    width: 12
                    height: 12
                    iconWidth: 12
                    iconHeight: 12
                    source: "qrc:/icons/shuffle.svg"
                    iconColor: Theme.systemPrimary
                }

                Text {
                    text: Strings.t("ASE.Web.Music.Shuffle")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: Font.Normal
                    color: Theme.systemPrimary
                }
            }

            MouseArea {
                id: shuffleBtnMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (root.isAlbumsView) root.shuffleRandomAlbum()
                    else root.shuffleSongsRequested()
                }
            }
        }

        Item { Layout.fillWidth: true }

        Repeater {
            model: [
                { key: "title", label: Strings.t("ASE.Web.Music.Sorts.Title") },
                { key: "artist", label: Strings.t("ASE.Web.Music.SongsListHeaders.artist") }
            ]
            delegate: Rectangle {
                required property var modelData
                readonly property bool isSel: root.sortKey === modelData.key
                height: 26
                width: sortChipRow.implicitWidth + 18
                radius: 13
                color: isSel ? Theme.systemRed : (sortChipMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                RowLayout {
                    id: sortChipRow
                    anchors.centerIn: parent
                    spacing: 4

                    Text {
                        text: modelData.label + (isSel && modelData.key !== "default" ? (root.sortAsc ? " ↑" : " ↓") : "")
                        font.family: Typography.fontFamily
                        font.pixelSize: 12
                        font.weight: isSel ? Font.DemiBold : Font.Normal
                        color: isSel ? "#ffffff" : Theme.systemPrimary
                    }
                }

                MouseArea {
                    id: sortChipMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        if (modelData.key === "default") {
                            root.sortKey = "default"
                            root.sortAsc = true
                        } else {
                            root.toggleSort(modelData.key)
                        }
                    }
                }
            }
        }
    }

    Item {
        id: libraryGridHost
        visible: !root.isArtistsSplitView && root.primaryItems.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter

        readonly property int spacing: 20
        readonly property int cols: {
            const w = Math.max(300, width)
            if (w >= 1100) return 6
            if (w >= 860) return 5
            if (w >= 640) return 4
            if (w >= 440) return 3
            return 2
        }
        readonly property int cardWidth: Math.max(136, Math.floor((width - (cols - 1) * spacing) / cols))
        readonly property int cardHeight: {
            const items = root.primaryItems
            const wide = items.length > 0 && (items[0].aspect_ratio || "") === "wide"
            return (wide ? Math.round(cardWidth * 9 / 16) : cardWidth) + 48
        }
        readonly property int rowCount: Math.ceil(root.primaryItems.length / cols)
        Layout.preferredHeight: Math.max(0, rowCount * (cardHeight + spacing) - spacing)

        // Non-interactive: the outer page Flickable scrolls, so this window tracks root.scrollY instead.
        GridView {
            id: libraryGrid
            width: parent.width + parent.spacing
            height: Math.min(parent.height, root.viewportHeight > 0 ? root.viewportHeight : parent.height)
            y: Math.max(0, Math.min(root.scrollY - (root.y + libraryGridHost.y), libraryGridHost.height - height))
            interactive: false
            cellWidth: libraryGridHost.cardWidth + libraryGridHost.spacing
            cellHeight: libraryGridHost.cardHeight + libraryGridHost.spacing
            cacheBuffer: Math.max(400, Math.round(height * 0.5))
            reuseItems: false
            model: root.pageActive ? root.primaryItems : []
            contentY: y

            onCountChanged: Qt.callLater(() => { libraryGrid.contentY = Qt.binding(() => libraryGrid.y) })

            delegate: LockupCard {
                required property var modelData
                itemData: modelData
                cardWidth: libraryGridHost.cardWidth
                onActivated: (path) => root.itemActivated(path)
                onPlayRequested: (payload) => root.playRequested(payload)
                onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
            }
        }
    }

    readonly property bool nearTracksEnd: root.viewportHeight > 0
        && (root.scrollY + root.viewportHeight) >= (libraryTracksCol.y + libraryTracksCol.implicitHeight - 1200)

    function maybeLoadMoreSongs() {
        if (root.currentPath !== "/library/songs") return
        if (!root.nearTracksEnd || !root.moreSongsAvailable || root.moreSongsLoading) return
        root.loadMoreSongsRequested()
    }

    onNearTracksEndChanged: if (nearTracksEnd) root.maybeLoadMoreSongs()
    onMoreSongsAvailableChanged: if (moreSongsAvailable) Qt.callLater(root.maybeLoadMoreSongs)
    // Appending a page does not change nearTracksEnd, so re-check when a load finishes.
    onMoreSongsLoadingChanged: if (!moreSongsLoading) Qt.callLater(root.maybeLoadMoreSongs)

    ColumnLayout {
        id: libraryTracksCol
        visible: root.tracks.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 2

        Item {
            id: libSongsHeader
            Layout.fillWidth: true
            Layout.preferredHeight: 24
            Layout.bottomMargin: 4

            readonly property real flexW: Math.max(120, width - (8 + 12 + 12 + 40 + 40 + 66 + 6 * 12))
            readonly property real titleW: Math.floor(flexW * 0.44)
            readonly property real artistW: Math.floor(flexW * 0.28)
            readonly property real albumW: Math.max(0, flexW - titleW - artistW)

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 8
                anchors.rightMargin: 12
                spacing: 12

                Item { Layout.preferredWidth: 12; Layout.preferredHeight: 18 }
                Item { Layout.preferredWidth: 40; Layout.preferredHeight: 18 }

                Text {
                    Layout.preferredWidth: libSongsHeader.titleW
                    Layout.minimumWidth: 0
                    Layout.maximumWidth: libSongsHeader.titleW
                    elide: Text.ElideRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.song") + (root.sortKey === "title" ? (root.sortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.sortKey === "title" ? Font.DemiBold : Font.Normal
                    color: (root.sortKey === "title" || hdrTitleMouse.containsMouse) ? Theme.systemPrimary : Theme.systemSecondary
                    MouseArea {
                        id: hdrTitleMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.toggleSort("title")
                    }
                }

                Text {
                    Layout.preferredWidth: libSongsHeader.artistW
                    Layout.minimumWidth: 0
                    Layout.maximumWidth: libSongsHeader.artistW
                    elide: Text.ElideRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.artist") + (root.sortKey === "artist" ? (root.sortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.sortKey === "artist" ? Font.DemiBold : Font.Normal
                    color: (root.sortKey === "artist" || hdrArtistMouse.containsMouse) ? Theme.systemPrimary : Theme.systemSecondary
                    MouseArea {
                        id: hdrArtistMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.toggleSort("artist")
                    }
                }

                Text {
                    Layout.preferredWidth: libSongsHeader.albumW
                    Layout.minimumWidth: 0
                    Layout.maximumWidth: libSongsHeader.albumW
                    elide: Text.ElideRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.album") + (root.sortKey === "album" ? (root.sortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.sortKey === "album" ? Font.DemiBold : Font.Normal
                    color: (root.sortKey === "album" || hdrAlbumMouse.containsMouse) ? Theme.systemPrimary : Theme.systemSecondary
                    MouseArea {
                        id: hdrAlbumMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.toggleSort("album")
                    }
                }

                Text {
                    Layout.preferredWidth: 40
                    Layout.minimumWidth: 40
                    Layout.maximumWidth: 40
                    horizontalAlignment: Text.AlignRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.time") + (root.sortKey === "time" ? (root.sortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.sortKey === "time" ? Font.DemiBold : Font.Normal
                    color: (root.sortKey === "time" || hdrTimeMouse.containsMouse) ? Theme.systemPrimary : Theme.systemSecondary
                    MouseArea {
                        id: hdrTimeMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.toggleSort("time")
                    }
                }

                Item { Layout.preferredWidth: 66; Layout.preferredHeight: 18 }
            }
        }

        TrackSelection {
            id: songsSelection
            tracks: root.sortedTracks
        }

        Repeater {
            model: root.sortedTracks
            delegate: Item {
                id: trackSlot
                required property var modelData
                required property int index
                property real measuredHeight: 0
                property bool measured: false
                Layout.fillWidth: true
                Layout.preferredHeight: trackLoader.item
                    ? Math.max(44, trackLoader.item.implicitHeight)
                    : (measuredHeight > 0 ? measuredHeight : 44)
                readonly property bool inRenderWindow: {
                    if (root.viewportHeight <= 0 || height <= 0) return true
                    const top = libraryTracksCol.y + y
                    const bot = top + height
                    const pad = Math.max(360, root.viewportHeight * 0.5)
                    return bot >= (root.scrollY - pad) && top <= (root.scrollY + root.viewportHeight + pad)
                }

                Loader {
                    id: trackLoader
                    anchors.left: parent.left
                    anchors.right: parent.right
                    active: root.pageActive && (trackSlot.inRenderWindow || !trackSlot.measured)
                    visible: trackSlot.inRenderWindow
                    onItemChanged: {
                        if (!item) return
                        trackSlot.measuredHeight = Math.max(44, item.implicitHeight)
                        trackSlot.measured = true
                    }
                    sourceComponent: Component {
                        TrackRow {
                            id: trackItem
                            trackData: trackSlot.modelData
                            rowIndex: trackSlot.index
                            selection: songsSelection
                            isPlaylist: true
                            showNumber: false
                            showArtwork: true
                            activeTrackId: root.activeTrackId
                            highlightedTrackId: root.highlightedTrackId
                            isPlaying: root.isPlaying
                            onPlayRequested: (trackData, rowIndex) => root.playTrackListRequested(root.sortedTracks, rowIndex)
                            onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                            onArtistClicked: (aid, aname) => root.artistClicked(aid, aname)
                            onAlbumClicked: (albid, albname, tid, tkind) => root.albumClicked(albid, albname, tid, tkind)
                            onToggleFavoriteRequested: (payload) => root.toggleFavoriteRequested(payload)
                        }
                    }
                }
            }
        }
    }
}
