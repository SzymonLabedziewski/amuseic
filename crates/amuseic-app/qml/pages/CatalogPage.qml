import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot CatalogPage routeKind=root.routeKind shelves=root.shelves tracks=root.tracks
ColumnLayout {
    id: root
    property string routeKind: ""
    property string concertGeoHash: ""
    property string concertDatePreset: "all"
    property string concertGenreId: ""
    property string chartKind: ""
    property string chartGenreId: ""
    property string shareUrl: ""
    property string subtitle: ""
    property var shelves: []
    property var tracks: []
    property bool pageActive: true
    property int gutter: 25
    property real scrollY: 0
    property real viewportHeight: 0
    property real yOffset: 0
    signal itemActivated(string routePath)
    signal playRequested(var payload)
    signal playTrackListRequested(var tracks, int startIndex)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal seeAllRequested(var shelfPayload)
    signal concertFilterChanged(string geoHash, string datePreset, string genreId)
    signal chartFilterChanged(string chartKind, string genreId)

    TrackSelection {
        id: tracksSelection
        tracks: root.tracks
    }

    readonly property var concertCities: [
        { hash: "", label: Strings.t("MusicUI.ConcertsHub.FacetItem.Location") },
        { hash: "dr5r", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.NewYork") },
        { hash: "9q5c", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.LosAngeles") },
        { hash: "gcpv", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.London") },
        { hash: "xn76", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.Tokyo") },
        { hash: "u09t", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.Paris") },
        { hash: "u33d", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.Berlin") },
        { hash: "r3gx", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.Sydney") },
        { hash: "dpz8", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.Toronto") },
        { hash: "wydm", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.Seoul") },
        { hash: "dn6m", label: Strings.t("MusicUI.ConcertsHub.GlobalHub.CityName.Nashville") },
        { hash: "qqgu", label: "Jakarta" },
        { hash: "w21z", label: "Singapore" }
    ]

    readonly property var concertDatePresets: [
        { key: "all", label: Strings.t("MusicUI.ConcertsHub.FacetItem.Date") },
        { key: "this-week", label: Strings.t("ASE.Web.Music.DatePicker.Preset.Today") },
        { key: "this-weekend", label: Strings.t("ASE.Web.Music.DatePicker.Preset.ThisWeekend") },
        { key: "this-month", label: Strings.t("ASE.Web.Music.DatePicker.Preset.ThisMonth") }
    ]

    readonly property var musicGenres: [
        { id: "", label: "All Genres" },
        { id: "14", label: "Pop" },
        { id: "18", label: "Hip-Hop/Rap" },
        { id: "15", label: "R&B/Soul" },
        { id: "21", label: "Rock" },
        { id: "7", label: "Electronic" },
        { id: "20", label: "Alternative" },
        { id: "6", label: "Country" },
        { id: "12", label: "Latin" },
        { id: "51", label: "K-Pop" },
        { id: "27", label: "J-Pop" },
        { id: "11", label: "Jazz" },
        { id: "5", label: "Classical" },
        { id: "17", label: "Dance" },
        { id: "100020", label: "Indie" }
    ]

    readonly property var chartKinds: [
        { key: "", label: "All Charts" },
        { key: "top-songs", label: "Top Songs" },
        { key: "top-albums", label: "Top Albums" },
        { key: "top-playlists", label: "Top Playlists" },
        { key: "top-music-videos", label: "Music Videos" },
        { key: "city-charts", label: "City Charts" },
        { key: "daily-top-100", label: "Daily Top 100" }
    ]

    spacing: 20

    property bool cityMenuOpen: false
    property bool dateMenuOpen: false
    property bool genreMenuOpen: false
    property bool chartGenreMenuOpen: false

    function activeCityLabel() {
        for (let i = 0; i < concertCities.length; i++) {
            if (concertCities[i].hash === (root.concertGeoHash || "")) return concertCities[i].label
        }
        return Strings.t("MusicUI.ConcertsHub.FacetItem.Location")
    }

    function activeDateLabel() {
        for (let i = 0; i < concertDatePresets.length; i++) {
            if (concertDatePresets[i].key === (root.concertDatePreset || "all")) {
                return concertDatePresets[i].key === "all" ? Strings.t("MusicUI.ConcertsHub.FacetItem.Date") : concertDatePresets[i].label
            }
        }
        return Strings.t("MusicUI.ConcertsHub.FacetItem.Date")
    }

    function genreLabelFor(gid, fallback) {
        for (let i = 0; i < musicGenres.length; i++) {
            if (musicGenres[i].id === (gid || "")) {
                return musicGenres[i].id === "" ? fallback : musicGenres[i].label
            }
        }
        return fallback
    }

    Rectangle {
        visible: root.routeKind === "replay"
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        implicitHeight: replayHeroRow.implicitHeight + 40
        radius: 14
        color: Theme.shelfBg
        border.width: 1
        border.color: Theme.navigationBorderColor

        RowLayout {
            id: replayHeroRow
            anchors.fill: parent
            anchors.margins: 20
            spacing: 16

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Text {
                    Layout.fillWidth: true
                    text: "Apple Music Replay"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title2Size
                    font.weight: Font.Bold
                    color: Theme.systemPrimary
                }

                Text {
                    Layout.fillWidth: true
                    text: (root.subtitle && root.subtitle.length > 0) ? root.subtitle : "Your year in music, highlights, and top songs all in one place."
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemSecondary
                }
            }

            Rectangle {
                Layout.preferredWidth: replayBtnTxt.implicitWidth + 28
                Layout.preferredHeight: 36
                radius: 18
                color: replayBtnM.containsMouse ? Qt.darker(Theme.systemRed, 1.08) : Theme.systemRed

                Text {
                    id: replayBtnTxt
                    anchors.centerIn: parent
                    text: "Open Apple Music Replay"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    font.weight: Font.DemiBold
                    color: "#ffffff"
                }

                MouseArea {
                    id: replayBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Qt.openUrlExternally((root.shareUrl && root.shareUrl.length > 0) ? root.shareUrl : "https://replay.music.apple.com")
                }
            }
        }
    }

    ColumnLayout {
        visible: root.routeKind === "charts"
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 8

        Flow {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: root.chartKinds
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool active: (root.chartKind || "") === modelData.key
                    width: ckTxt.implicitWidth + 22
                    height: 30
                    radius: 15
                    color: active ? Theme.systemRed : (ckM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                    Text {
                        id: ckTxt
                        anchors.centerIn: parent
                        text: modelData.label
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: active ? Font.DemiBold : Font.Medium
                        color: active ? "#ffffff" : Theme.systemPrimary
                    }

                    MouseArea {
                        id: ckM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.chartGenreMenuOpen = false
                            root.chartFilterChanged(modelData.key, root.chartGenreId)
                        }
                    }
                }
            }

            Rectangle {
                readonly property bool isFiltered: (root.chartGenreId || "").length > 0
                width: chartGenreRow.implicitWidth + 22
                height: 30
                radius: 15
                color: isFiltered ? Theme.systemRed : (chartGenreM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                Row {
                    id: chartGenreRow
                    anchors.centerIn: parent
                    spacing: 6

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.genreLabelFor(root.chartGenreId, "All Genres")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: Font.Medium
                        color: parent.parent.isFiltered ? "#ffffff" : Theme.systemPrimary
                    }

                    SvgIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 9
                        height: 9
                        iconWidth: 9
                        iconHeight: 9
                        rotation: root.chartGenreMenuOpen ? 180 : 0
                        source: "qrc:/icons/chevron.svg"
                        iconColor: parent.parent.isFiltered ? "#ffffff" : Theme.systemSecondary
                    }
                }

                MouseArea {
                    id: chartGenreM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.chartGenreMenuOpen = !root.chartGenreMenuOpen
                }
            }
        }

        Rectangle {
            visible: root.chartGenreMenuOpen
            Layout.maximumWidth: 560
            Layout.fillWidth: true
            implicitHeight: chartGenreFlow.implicitHeight + 16
            radius: 12
            color: Theme.isDark ? "#f2242428" : "#f7ffffff"
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke

            Flow {
                id: chartGenreFlow
                anchors.fill: parent
                anchors.margins: 8
                spacing: 6

                Repeater {
                    model: root.musicGenres
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool active: (root.chartGenreId || "") === modelData.id
                        width: cgfTxt.implicitWidth + 20
                        height: 28
                        radius: 14
                        color: active ? Theme.systemRed : (cgfM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                        Text {
                            id: cgfTxt
                            anchors.centerIn: parent
                            text: modelData.label
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            font.weight: active ? Font.DemiBold : Font.Medium
                            color: active ? "#ffffff" : Theme.systemPrimary
                        }

                        MouseArea {
                            id: cgfM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.chartGenreMenuOpen = false
                                root.chartFilterChanged(root.chartKind, modelData.id)
                            }
                        }
                    }
                }
            }
        }
    }

    ColumnLayout {
        visible: root.routeKind === "concerts"
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 8

        Row {
            spacing: 8

            Rectangle {
                readonly property bool isFiltered: (root.concertGeoHash || "").length > 0
                width: locChipRow.implicitWidth + 24
                height: 32
                radius: 16
                color: isFiltered ? Theme.systemRed : (locChipM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                Row {
                    id: locChipRow
                    anchors.centerIn: parent
                    spacing: 6

                    SvgIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 12
                        height: 12
                        iconWidth: 12
                        iconHeight: 12
                        source: "qrc:/icons/pin.svg"
                        iconColor: parent.parent.isFiltered ? "#ffffff" : Theme.systemPrimary
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.activeCityLabel()
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: Font.Medium
                        color: parent.parent.isFiltered ? "#ffffff" : Theme.systemPrimary
                    }

                    SvgIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 9
                        height: 9
                        iconWidth: 9
                        iconHeight: 9
                        rotation: root.cityMenuOpen ? 180 : 0
                        source: "qrc:/icons/chevron.svg"
                        iconColor: parent.parent.isFiltered ? "#ffffff" : Theme.systemSecondary
                    }
                }

                MouseArea {
                    id: locChipM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.dateMenuOpen = false
                        root.genreMenuOpen = false
                        root.cityMenuOpen = !root.cityMenuOpen
                    }
                }
            }

            Rectangle {
                readonly property bool isFiltered: (root.concertDatePreset || "all") !== "all"
                width: dateChipRow.implicitWidth + 24
                height: 32
                radius: 16
                color: isFiltered ? Theme.systemRed : (dateChipM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                Row {
                    id: dateChipRow
                    anchors.centerIn: parent
                    spacing: 6

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.activeDateLabel()
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: Font.Medium
                        color: parent.parent.isFiltered ? "#ffffff" : Theme.systemPrimary
                    }

                    SvgIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 9
                        height: 9
                        iconWidth: 9
                        iconHeight: 9
                        rotation: root.dateMenuOpen ? 180 : 0
                        source: "qrc:/icons/chevron.svg"
                        iconColor: parent.parent.isFiltered ? "#ffffff" : Theme.systemSecondary
                    }
                }

                MouseArea {
                    id: dateChipM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.cityMenuOpen = false
                        root.genreMenuOpen = false
                        root.dateMenuOpen = !root.dateMenuOpen
                    }
                }
            }

            Rectangle {
                readonly property bool isFiltered: (root.concertGenreId || "").length > 0
                width: genreChipRow.implicitWidth + 24
                height: 32
                radius: 16
                color: isFiltered ? Theme.systemRed : (genreChipM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                Row {
                    id: genreChipRow
                    anchors.centerIn: parent
                    spacing: 6

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.genreLabelFor(root.concertGenreId, "Genre")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: Font.Medium
                        color: parent.parent.isFiltered ? "#ffffff" : Theme.systemPrimary
                    }

                    SvgIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 9
                        height: 9
                        iconWidth: 9
                        iconHeight: 9
                        rotation: root.genreMenuOpen ? 180 : 0
                        source: "qrc:/icons/chevron.svg"
                        iconColor: parent.parent.isFiltered ? "#ffffff" : Theme.systemSecondary
                    }
                }

                MouseArea {
                    id: genreChipM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.cityMenuOpen = false
                        root.dateMenuOpen = false
                        root.genreMenuOpen = !root.genreMenuOpen
                    }
                }
            }
        }

        Rectangle {
            visible: root.cityMenuOpen
            Layout.maximumWidth: 520
            Layout.fillWidth: true
            implicitHeight: cityFlow.implicitHeight + 16
            radius: 12
            color: Theme.isDark ? "#f2242428" : "#f7ffffff"
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke

            Flow {
                id: cityFlow
                anchors.fill: parent
                anchors.margins: 8
                spacing: 6

                Repeater {
                    model: root.concertCities
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool active: (root.concertGeoHash || "") === modelData.hash
                        width: cfTxt.implicitWidth + 20
                        height: 28
                        radius: 14
                        color: active ? Theme.systemRed : (cfM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                        Text {
                            id: cfTxt
                            anchors.centerIn: parent
                            text: modelData.label
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            font.weight: active ? Font.DemiBold : Font.Medium
                            color: active ? "#ffffff" : Theme.systemPrimary
                        }

                        MouseArea {
                            id: cfM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.cityMenuOpen = false
                                root.concertFilterChanged(modelData.hash, root.concertDatePreset, root.concertGenreId)
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            visible: root.dateMenuOpen
            implicitWidth: dateFlow.implicitWidth + 16
            implicitHeight: dateFlow.implicitHeight + 16
            radius: 12
            color: Theme.isDark ? "#f2242428" : "#f7ffffff"
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke

            Row {
                id: dateFlow
                anchors.centerIn: parent
                spacing: 6

                Repeater {
                    model: root.concertDatePresets
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool active: (root.concertDatePreset || "all") === modelData.key
                        width: dfTxt.implicitWidth + 20
                        height: 28
                        radius: 14
                        color: active ? Theme.systemRed : (dfM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                        Text {
                            id: dfTxt
                            anchors.centerIn: parent
                            text: modelData.label
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            font.weight: active ? Font.DemiBold : Font.Medium
                            color: active ? "#ffffff" : Theme.systemPrimary
                        }

                        MouseArea {
                            id: dfM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.dateMenuOpen = false
                                root.concertFilterChanged(root.concertGeoHash, modelData.key, root.concertGenreId)
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            visible: root.genreMenuOpen
            Layout.maximumWidth: 560
            Layout.fillWidth: true
            implicitHeight: concertGenreFlow.implicitHeight + 16
            radius: 12
            color: Theme.isDark ? "#f2242428" : "#f7ffffff"
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke

            Flow {
                id: concertGenreFlow
                anchors.fill: parent
                anchors.margins: 8
                spacing: 6

                Repeater {
                    model: root.musicGenres
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool active: (root.concertGenreId || "") === modelData.id
                        width: gfTxt.implicitWidth + 20
                        height: 28
                        radius: 14
                        color: active ? Theme.systemRed : (gfM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)

                        Text {
                            id: gfTxt
                            anchors.centerIn: parent
                            text: modelData.label
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            font.weight: active ? Font.DemiBold : Font.Medium
                            color: active ? "#ffffff" : Theme.systemPrimary
                        }

                        MouseArea {
                            id: gfM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.genreMenuOpen = false
                                root.concertFilterChanged(root.concertGeoHash, root.concertDatePreset, modelData.id)
                            }
                        }
                    }
                }
            }
        }
    }

    Text {
        visible: root.routeKind === "concerts" && root.shelves.length === 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.topMargin: 24
        text: Strings.t("MusicUI.ConcertsHub.NoConcerts.Description")
        font.family: Typography.fontFamily
        font.pixelSize: Typography.bodySize
        color: Theme.systemSecondary
    }

    Repeater {
        model: root.shelves
        delegate: Item {
            id: shelfSlot
            required property var modelData
            required property int index
            property real measuredHeight: 0
            property bool everLoaded: false
            Layout.fillWidth: true
            Layout.preferredHeight: shelfLoader.item
                ? Math.max(1, shelfLoader.item.implicitHeight)
                : (measuredHeight > 0 ? measuredHeight : 260)
            readonly property bool inRenderWindow: {
                if (root.viewportHeight <= 0 || height <= 0) return true
                const top = root.yOffset + y
                const bot = top + height
                const pad = Math.max(480, root.viewportHeight * 0.75)
                return bot >= (root.scrollY - pad) && top <= (root.scrollY + root.viewportHeight + pad)
            }
            onInRenderWindowChanged: if (root.pageActive && inRenderWindow && !everLoaded) everLoaded = true
            Component.onCompleted: if (root.pageActive && inRenderWindow) everLoaded = true
            Connections {
                target: root
                function onPageActiveChanged() {
                    if (root.pageActive && shelfSlot.inRenderWindow && !shelfSlot.everLoaded) {
                        shelfSlot.everLoaded = true
                    }
                }
            }

            Loader {
                id: shelfLoader
                anchors.left: parent.left
                anchors.right: parent.right
                asynchronous: shelfSlot.index > 1
                active: shelfSlot.everLoaded
                visible: root.pageActive && shelfSlot.inRenderWindow
                onItemChanged: {
                    if (!item) return
                    shelfSlot.measuredHeight = Math.max(1, item.implicitHeight)
                }
                sourceComponent: {
                const k = modelData.kind || "lockup"
                if (k === "hero") return heroComp
                if (k === "powerswoosh") return powerswooshComp
                if (k === "circle_lockup") return circleLockupComp
                if (k === "brick") return brickComp
                if (k === "two_row_lockup") return twoRowComp
                if (k === "top_search_lockup") return topSearchComp
                if (k === "song_grid") return songGridComp
                if (k === "link_list") return linkListComp
                if (k === "grid") return gridComp
                if (k === "concert_list") return concertListComp
                return lockupComp
            }

            Component {
                id: powerswooshComp
                PowerSwooshShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    showChevron: !(modelData.hide_chevron === true)
                    seeAllRoute: modelData.see_all_route || ""
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }

            Component {
                id: concertListComp
                ColumnLayout {
                    width: shelfLoader.width
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: root.gutter
                        Layout.rightMargin: root.gutter

                        Text {
                            Layout.fillWidth: true
                            text: modelData.title || Strings.t("MusicUI.ConcertsHub.Page.Title")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.title2Size
                            font.weight: Font.Bold
                            color: Theme.systemPrimary
                        }
                    }

                    Grid {
                        id: concertGrid
                        Layout.fillWidth: true
                        Layout.leftMargin: root.gutter
                        Layout.rightMargin: root.gutter
                        readonly property int colCount: width >= 960 ? 3 : (width >= 600 ? 2 : 1)
                        columns: colCount
                        columnSpacing: 16
                        rowSpacing: 4

                        Repeater {
                            model: modelData.items || []
                            delegate: Rectangle {
                                required property var modelData
                                readonly property var dateParts: (modelData.eyebrow || "").split("|")
                                readonly property bool hasArt: (modelData.artwork_url || "").length > 0
                                width: Math.floor((concertGrid.width - concertGrid.columnSpacing * (concertGrid.colCount - 1)) / concertGrid.colCount)
                                height: 60
                                radius: 10
                                color: concRowM.containsMouse ? Theme.systemQuinary : "transparent"

                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    height: 1
                                    color: Theme.systemQuinary
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 6
                                    anchors.rightMargin: 8
                                    spacing: 12

                                    ArtworkImage {
                                        visible: hasArt
                                        Layout.preferredWidth: 44
                                        Layout.preferredHeight: 44
                                        circular: true
                                        artistPictures: true
                                        sourceUrl: modelData.artwork_url || ""
                                    }

                                    Rectangle {
                                        visible: !hasArt
                                        Layout.preferredWidth: 44
                                        Layout.preferredHeight: 44
                                        radius: 8
                                        color: Theme.systemQuinary

                                        Column {
                                            anchors.centerIn: parent
                                            spacing: 0

                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: dateParts.length > 0 && dateParts[0] ? dateParts[0] : ""
                                                font.family: Typography.fontFamily
                                                font.pixelSize: 9
                                                font.weight: Font.Bold
                                                color: Theme.systemRed
                                            }

                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: dateParts.length > 1 && dateParts[1] ? dateParts[1] : ""
                                                font.family: Typography.fontFamily
                                                font.pixelSize: 16
                                                font.weight: Font.Bold
                                                color: Theme.systemPrimary
                                            }
                                        }
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.title || ""
                                            elide: Text.ElideRight
                                            font.family: Typography.fontFamily
                                            font.pixelSize: Typography.bodySize
                                            font.weight: Font.Medium
                                            color: Theme.systemPrimary
                                        }

                                        Text {
                                            visible: (modelData.subtitle || "").length > 0
                                            Layout.fillWidth: true
                                            text: modelData.subtitle || ""
                                            elide: Text.ElideRight
                                            font.family: Typography.fontFamily
                                            font.pixelSize: Typography.subheadSize
                                            color: Theme.systemSecondary
                                        }
                                    }

                                    SvgIcon {
                                        width: 9
                                        height: 9
                                        iconWidth: 9
                                        iconHeight: 9
                                        rotation: -90
                                        source: "qrc:/icons/chevron.svg"
                                        iconColor: Theme.systemTertiary
                                    }
                                }

                                MouseArea {
                                    id: concRowM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (modelData.route_path) {
                                            root.itemActivated(modelData.route_path)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Component {
                id: circleLockupComp
                CircleLockupShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    seeAllRoute: modelData.see_all_route || ""
                    onItemActivated: (path) => root.itemActivated(path)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }

            Component {
                id: twoRowComp
                TwoRowLockupShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    seeAllRoute: modelData.see_all_route || ""
                    onItemActivated: (path) => root.itemActivated(path)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }

            Component {
                id: topSearchComp
                TopSearchLockupShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    showChevron: !(modelData.hide_chevron === true)
                    seeAllRoute: modelData.see_all_route || ""
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }

            Component {
                id: heroComp
                HeroShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                }
            }

            Component {
                id: brickComp
                ShelfGrid {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    wideCards: true
                    showChevron: false
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                }
            }

            Component {
                id: linkListComp
                MoreToExploreShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    onItemActivated: (path) => root.itemActivated(path)
                }
            }

            Component {
                id: songGridComp
                SongGridShelf {
                    title: modelData.title || ""
                    tracks: modelData.tracks || []
                    gutter: root.gutter
                    seeAllRoute: modelData.see_all_route || ""
                    onPlayTrackListRequested: (tracks, startIndex) => root.playTrackListRequested(tracks, startIndex)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }

            Component {
                id: lockupComp
                ShelfGrid {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    wideCards: (modelData.kind || "") === "category_grid"
                    showChevron: !(modelData.hide_chevron === true)
                    seeAllRoute: modelData.see_all_route || ""
                    headerEyebrow: modelData.header_eyebrow || ""
                    headerArtworkUrl: modelData.header_artwork_url || ""
                    headerArtworkKind: modelData.header_artwork_kind || ""
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }

            Component {
                id: gridComp
                ColumnLayout {
                    readonly property var gridItems: modelData.items || []
                    readonly property bool isWideGrid: gridItems.length > 0 && ((gridItems[0].aspect_ratio || "") === "wide")
                    width: shelfLoader.width
                    spacing: 14

                    Flow {
                        id: shelfFlow
                        Layout.fillWidth: true
                        Layout.leftMargin: root.gutter
                        Layout.rightMargin: root.gutter
                        spacing: 16
                        readonly property int cols: {
                            const w = Math.max(width, 320)
                            if (isWideGrid) return w >= 900 ? 4 : (w >= 560 ? 3 : 2)
                            return w >= 1200 ? 6 : (w >= 960 ? 5 : (w >= 720 ? 4 : (w >= 480 ? 3 : 2)))
                        }
                        readonly property real cardW: Math.max(120, Math.floor((width - spacing * (cols - 1)) / cols))

                        Repeater {
                            model: gridItems
                            delegate: LockupCard {
                                required property var modelData
                                itemData: modelData
                                cardWidth: shelfFlow.cardW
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

    ColumnLayout {
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        visible: root.tracks.length > 0
        spacing: 8

        Text {
            text: Strings.t("ASE.Web.Music.SideBar.Songs")
            font.family: Typography.fontFamily
            font.pixelSize: Typography.title2Size
            font.weight: Font.Bold
            color: Theme.systemPrimary
        }

        Repeater {
            model: root.tracks
            delegate: Item {
                id: catalogTrackSlot
                required property var modelData
                required property int index
                property real measuredHeight: 0
                property bool everLoaded: false
                Layout.fillWidth: true
                Layout.preferredHeight: catalogTrackLoader.item
                    ? Math.max(44, catalogTrackLoader.item.implicitHeight)
                    : (measuredHeight > 0 ? measuredHeight : 44)
                readonly property bool inRenderWindow: {
                    if (root.viewportHeight <= 0 || height <= 0) return true
                    const top = root.yOffset + y
                    const bot = top + height
                    const pad = Math.max(480, root.viewportHeight * 0.75)
                    return bot >= (root.scrollY - pad) && top <= (root.scrollY + root.viewportHeight + pad)
                }
                onInRenderWindowChanged: if (root.pageActive && inRenderWindow && !everLoaded) everLoaded = true
                Component.onCompleted: if (root.pageActive && inRenderWindow) everLoaded = true
                Connections {
                    target: root
                    function onPageActiveChanged() {
                        if (root.pageActive && catalogTrackSlot.inRenderWindow && !catalogTrackSlot.everLoaded) {
                            catalogTrackSlot.everLoaded = true
                        }
                    }
                }

                Loader {
                    id: catalogTrackLoader
                    anchors.left: parent.left
                    anchors.right: parent.right
                    asynchronous: true
                    active: catalogTrackSlot.everLoaded
                    visible: root.pageActive && catalogTrackSlot.inRenderWindow
                    onItemChanged: {
                        if (!item) return
                        catalogTrackSlot.measuredHeight = Math.max(44, item.implicitHeight)
                    }
                    sourceComponent: Component {
                        TrackRow {
                            trackData: catalogTrackSlot.modelData
                            rowIndex: catalogTrackSlot.index
                            selection: tracksSelection
                            showArtwork: true
                            onPlayRequested: (trackData, rowIndex) => root.playTrackListRequested(root.tracks, rowIndex)
                            onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                        }
                    }
                }
            }
        }
    }
}
