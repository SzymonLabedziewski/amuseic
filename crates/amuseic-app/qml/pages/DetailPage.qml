import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import com.amuseic.rhi 1.0
import "../singletons"
import "../components"

// @slot DetailPage routeKind=root.routeKind title=root.title tracks=root.tracks
ColumnLayout {
    id: root
    property string routeKind: "album"
    property string title: ""
    property string subtitle: ""
    property string artistId: ""
    property string artistsJson: "[]"

    readonly property var artistSegments: {
        const raw = (root.subtitle || "").trim()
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
    property string artworkUrl: ""
    property string heroArtworkUrl: ""
    property string logoArtworkUrl: ""
    property string videoUrl: ""
    property string videoUrlMobile: ""
    property string bgColor: ""
    property string keyColor: ""
    property bool isDarkAmbient: false
    property string editorialNotes: ""
    property string genre: ""
    property string releaseDate: ""
    property string audioTraitsJson: "[]"
    readonly property var parsedAudioTraits: {
        try {
            const arr = JSON.parse(audioTraitsJson || "[]")
            return Array.isArray(arr) ? arr : []
        } catch (e) {
            return []
        }
    }
    property string copyright: ""
    property string resourceId: ""
    property string resourceKind: ""
    property string catalogId: ""
    property string shareUrl: ""
    property bool inLibrary: false
    property bool isFavorited: false
    property bool canEdit: false
    property bool isPublic: false
    property string followState: ""
    property bool isOwnProfile: false
    property bool isPrivateProfile: false
    property bool isVerifiedProfile: false
    property int pendingFollowersCount: 0
    property string concertStartIso: ""
    property string concertTimezone: ""
    property string concertVenueName: ""
    property string concertVenueAddress: ""
    property string concertTicketUrl: ""
    property string concertTicketProvider: ""
    property string concertTicketsJson: "[]"
    property bool friendsPopoverOpen: false
    property bool ticketVendorsOpen: false
    onConcertTicketsJsonChanged: ticketVendorsOpen = false
    readonly property var parsedConcertTickets: {
        try {
            const arr = JSON.parse(concertTicketsJson || "[]")
            return Array.isArray(arr) ? arr : []
        } catch (e) {
            return []
        }
    }
    readonly property var detailSocialBadges: root.isProfile ? [] : Theme.socialBadgesFor(root.resourceId, root.catalogId, 12)
    property var shelves: []
    property var tracks: []
    property int gutter: 40
    property bool pageActive: true
    property real scrollY: 0
    property real viewportHeight: 0
    property int heroHeight: 480
    property bool externalHeroBackdrop: false
    property Item heroBackdropSource: null
    property string activeTrackId: ""
    property string highlightedTrackId: ""
    property bool isPlaying: false
    property bool isArtist: routeKind === "artist"
    readonly property bool isPlaylist: routeKind === "playlist"
    readonly property bool isStation: routeKind === "station"
    readonly property bool isMusicVideo: routeKind === "music-video"
    readonly property bool isCurator: routeKind === "curator"
    readonly property bool isProfile: routeKind === "profile"
    readonly property bool isLyricsSnippet: routeKind === "lyrics-snippet"
    readonly property bool isCredits: routeKind === "credits"
    readonly property bool isConcert: routeKind === "concert"
    readonly property bool isArtistConcerts: routeKind === "artist-concerts"
    readonly property bool hasUpcomingConcerts: {
        if (!shelves) return false
        for (let i = 0; i < shelves.length; i++) {
            if (shelves[i] && shelves[i].id === "artist-upcoming-concerts" && shelves[i].items && shelves[i].items.length > 0) {
                return true
            }
        }
        return false
    }
    readonly property bool hasArtistHeroVisual: root.heroArtworkUrl.length > 0 || root.videoUrl.length > 0
    readonly property bool hasAmbientBg: root.bgColor.length > 0
    readonly property color adaptedBg: Theme.adaptedPageBg(root.bgColor)
    readonly property bool effectiveDark: root.hasAmbientBg ? root.isDarkAmbient : Theme.isDark
    readonly property color fgPrimary: root.hasAmbientBg ? (root.isDarkAmbient ? "#ebffffff" : "#e0000000") : Theme.systemPrimary
    readonly property color fgSecondary: root.hasAmbientBg ? (root.isDarkAmbient ? "#a3ffffff" : "#8f000000") : Theme.systemSecondary
    readonly property color subtleBg: root.effectiveDark ? "#1affffff" : "#0d000000"
    readonly property color subtleHoverBg: root.effectiveDark ? "#33ffffff" : "#1a000000"
    signal itemActivated(string routePath)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal playRequested(var payload, bool shuffled)
    signal playTrackListRequested(var tracks, int startIndex)
    signal toggleFavoriteRequested(var payload)
    signal addToLibraryRequested(var payload)
    signal removeFromLibraryRequested(var payload)
    signal downloadTracksRequested(var tracks)
    signal removeTracksDownloadRequested(var trackIds)
    readonly property bool allTracksDownloaded: {
        const arr = root.tracks || []
        if (arr.length === 0) return false
        let downloadable = 0
        for (let i = 0; i < arr.length; i++) {
            const t = arr[i]
            if (t && t.is_unavailable) continue
            const k = (t.kind || "songs").toLowerCase()
            if (k.indexOf("video") !== -1 || k === "stations") continue
            downloadable += 1
            if (!Theme.isTrackDownloaded(t.id || "", t.catalog_id || "")) return false
        }
        return downloadable > 0
    }
    readonly property bool anyTrackDownloading: {
        const arr = root.tracks || []
        for (let i = 0; i < arr.length; i++) {
            const t = arr[i]
            if (Theme.isTrackDownloading(t.id || "", t.catalog_id || "")) return true
        }
        return false
    }
    signal seeAllRequested(var shelfPayload)
    signal artistBioRequested(string title, string notes, string artworkUrl)
    signal artistClicked(string artistId, string artistName)
    signal albumClicked(string albumId, string albumName, string trackId, string trackKind)
    signal followProfileRequested(string profileId, bool follow)
    signal cancelFollowRequestRequested(string profileId)
    signal blockProfileRequested(string profileId, bool block)
    signal acceptFollowRequestRequested(string profileId)
    signal rejectFollowRequestRequested(string profileId)
    signal removeFollowerRequested(string profileId)
    signal editProfileRequested()
    signal findFriendsRequested()
    signal acceptAllFollowRequestsRequested(var profileIds)
    signal editPlaylistRequested()
    signal addSuggestedTrackRequested(string playlistId, var trackData)
    signal refreshSuggestionsRequested(string playlistId)
    signal reorderPlaylistTrackRequested(string playlistId, int fromIndex, int toIndex)

    property string playlistSortKey: "default"
    property bool playlistSortAsc: true
    onResourceIdChanged: {
        friendsPopoverOpen = false
        playlistSortKey = "default"
        playlistSortAsc = true
    }

    readonly property var sortedTracks: {
        if (!root.isPlaylist || root.playlistSortKey === "default" || root.tracks.length <= 1) return root.tracks
        const copy = root.tracks.slice()
        const dir = root.playlistSortAsc ? 1 : -1
        copy.sort((a, b) => {
            if (root.playlistSortKey === "time") {
                return (Number(a.duration_ms || 0) - Number(b.duration_ms || 0)) * dir
            }
            let va = ""
            let vb = ""
            if (root.playlistSortKey === "artist") {
                va = String(a.artist_name || "").toLowerCase()
                vb = String(b.artist_name || "").toLowerCase()
            } else if (root.playlistSortKey === "album") {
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

    function togglePlaylistSort(key) {
        if (playlistSortKey === key) {
            if (playlistSortAsc) {
                playlistSortAsc = false
            } else {
                playlistSortKey = "default"
                playlistSortAsc = true
            }
        } else {
            playlistSortKey = key
            playlistSortAsc = true
        }
    }

    readonly property bool hasMultipleDiscs: {
        if (root.isPlaylist || !root.tracks || root.tracks.length < 2) return false
        let firstDisc = 0
        let multi = false
        for (let i = 0; i < root.tracks.length; i++) {
            const dn = Number(root.tracks[i].disc_number || 0)
            if (dn <= 0) return false
            if (firstDisc === 0) firstDisc = dn
            else if (dn !== firstDisc) multi = true
        }
        return multi
    }

    readonly property var suggestedSongsShelf: {
        for (let i = 0; i < shelves.length; i++) {
            if ((shelves[i].kind || "") === "suggested_songs") return shelves[i]
        }
        return null
    }

    function headerPayload() {
        const effKind = root.resourceKind.length > 0
            ? root.resourceKind
            : (root.isArtist ? "artists" : (root.isStation ? "stations" : (root.isPlaylist ? "playlists" : "albums")))
        let routePath = "/" + root.routeKind + "/" + root.resourceId
        if (effKind === "library-albums") routePath = "/library/albums/" + root.resourceId
        else if (effKind === "library-playlists") routePath = "/library/playlist/" + root.resourceId
        else if (effKind === "library-artists") routePath = "/library/artist/" + root.resourceId
        return {
            id: root.resourceId,
            kind: effKind,
            catalog_id: root.catalogId,
            title: root.title,
            subtitle: root.subtitle,
            share_url: root.shareUrl,
            route_path: routePath,
            in_library: root.inLibrary,
            is_favorited: root.isFavorited,
            can_edit: root.canEdit,
            is_public: root.isPublic,
            description: root.editorialNotes,
            follow_state: root.followState,
            is_own_profile: root.isOwnProfile
        }
    }

    readonly property var latestReleaseShelf: {
        for (let i = 0; i < shelves.length; i++) {
            if ((shelves[i].kind || "") === "latest_release") return shelves[i]
        }
        return null
    }
    readonly property var topSongsShelf: {
        for (let i = 0; i < shelves.length; i++) {
            if ((shelves[i].kind || "") === "song_grid") return shelves[i]
        }
        return null
    }
    readonly property var remainingShelves: {
        const out = []
        for (let i = 0; i < shelves.length; i++) {
            const k = shelves[i].kind || ""
            if (k === "latest_release" || k === "credit_category" || k === "suggested_songs") continue
            if (isArtist && k === "song_grid") continue
            if (isCredits && k === "circle_lockup") continue
            out.push(shelves[i])
        }
        return out
    }

    readonly property string durationSummary: {
        if (!tracks || tracks.length === 0) return ""
        let totalMs = 0
        for (let i = 0; i < tracks.length; i++) {
            totalMs += (tracks[i].duration_ms || 0)
        }
        const mins = Math.round(totalMs / 60000)
        const hrs = Math.floor(mins / 60)
        const remMins = mins % 60
        const hrsStr = Strings.plural("Amuseic.Detail.Duration.Hour", hrs, { hours: String(hrs) })
        const minsStr = Strings.plural("Amuseic.Detail.Duration.Minute", remMins, { mins: String(remMins) })
        const durStr = hrs > 0
            ? (hrsStr + " " + minsStr)
            : Strings.plural("Amuseic.Detail.Duration.Minute", mins, { mins: String(mins) })
        return Strings.plural("Amuseic.Detail.Duration.Song", tracks.length) + ", " + durStr
    }

    spacing: 24

    Item {
        visible: root.isArtist
        Layout.fillWidth: true
        readonly property bool isCircularArtist: !root.hasArtistHeroVisual && root.artworkUrl.length > 0
        Layout.preferredHeight: root.hasArtistHeroVisual
            ? root.heroHeight
            : (isCircularArtist ? (root.width >= 1000 ? 486 : 400) : 192)
        clip: true

        ArtworkImage {
            id: artistHeroArt
            anchors.fill: parent
            visible: !root.externalHeroBackdrop && root.hasArtistHeroVisual
            cornerRadius: 0
            artistPictures: true
            verticalAlign: 0.0
            videoCover: true
            sourceUrl: (!root.externalHeroBackdrop && root.hasArtistHeroVisual) ? root.heroArtworkUrl : ""
            videoUrl: (!root.externalHeroBackdrop && root.hasArtistHeroVisual) ? root.videoUrl : ""
            videoUrlMobile: (!root.externalHeroBackdrop && root.hasArtistHeroVisual) ? root.videoUrlMobile : ""
        }

        Image {
            id: noArtAmbientSource
            width: 256
            height: 256
            visible: !root.externalHeroBackdrop && !root.hasArtistHeroVisual && status === Image.Ready
            opacity: 0.001
            source: (!root.externalHeroBackdrop && !root.hasArtistHeroVisual && root.artworkUrl.length > 0) ? root.artworkUrl : ""
            sourceSize: Qt.size(256, 256)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            layer.enabled: visible
            layer.smooth: true
        }
        Item {
            id: detailAmbientBlurWrap
            anchors.fill: parent
            clip: true
            visible: !root.externalHeroBackdrop && !root.hasArtistHeroVisual && noArtAmbientSource.status === Image.Ready
            opacity: root.effectiveDark ? 0.48 : 0.28

            DualKawaseRhiBackdrop {
                id: detailAmbientBlurPass
                anchors.fill: parent
                textureSource: noArtAmbientSource
                sourceRect: {
                    if (width <= 0 || height <= 0 || noArtAmbientSource.width <= 0 || noArtAmbientSource.height <= 0) {
                        return Qt.rect(0, 0, 0, 0)
                    }
                    const srcW = noArtAmbientSource.width
                    const srcH = noArtAmbientSource.height
                    const targetAspect = width / height
                    const srcAspect = srcW / srcH
                    if (targetAspect > srcAspect) {
                        const cropH = srcW / targetAspect
                        return Qt.rect(0, (srcH - cropH) * 0.5, srcW, cropH)
                    } else {
                        const cropW = srcH * targetAspect
                        return Qt.rect((srcW - cropW) * 0.5, 0, cropW, srcH)
                    }
                }
                blurStrength: 0.95
                saturation: 1.15
                iterations: 4
                cornerRadius: 0.0
            }
        }

        Rectangle {
            anchors.fill: parent
            visible: !root.externalHeroBackdrop
            gradient: Gradient {
                GradientStop {
                    position: 0.0
                    color: root.hasArtistHeroVisual ? "#18000000" : "transparent"
                }
                GradientStop {
                    position: 0.62
                    color: root.hasArtistHeroVisual
                        ? Qt.rgba(root.adaptedBg.r, root.adaptedBg.g, root.adaptedBg.b, 0.42)
                        : "transparent"
                }
                GradientStop {
                    position: 1.0
                    color: Qt.rgba(root.adaptedBg.r, root.adaptedBg.g, root.adaptedBg.b, 1.0)
                }
            }
        }

        Rectangle {
            id: artistTopMoreBtn
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: 14
            anchors.rightMargin: root.gutter
            width: 34
            height: 30
            radius: 15
            color: artistTopMoreMouse.containsMouse
                ? (root.effectiveDark ? "#44ffffff" : "#26000000")
                : (root.effectiveDark ? "#26ffffff" : "#14000000")
            border.width: 1
            border.color: root.effectiveDark ? "#24ffffff" : "#18000000"

            SvgIcon {
                anchors.centerIn: parent
                width: 15
                height: 15
                iconWidth: 15
                iconHeight: 15
                source: "qrc:/icons/more.svg"
                iconColor: root.hasArtistHeroVisual ? "#ffffff" : root.fgPrimary
            }

            MouseArea {
                id: artistTopMoreMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: {
                    const pt = artistTopMoreBtn.mapToGlobal(artistTopMoreBtn.width / 2, artistTopMoreBtn.height)
                    root.contextMenuRequested(root.headerPayload(), pt.x, pt.y)
                }
            }
        }

        ColumnLayout {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 22
            spacing: 14

            Item {
                visible: !root.hasArtistHeroVisual && root.artworkUrl.length > 0
                Layout.alignment: Qt.AlignHCenter
                Layout.bottomMargin: 4
                readonly property int circleDim: root.width >= 1000 ? 190 : 174
                Layout.preferredWidth: circleDim
                Layout.preferredHeight: circleDim

                RectShadow {
                    radius: parent.circleDim * 0.5
                    offsetY: 10
                    blur: 25
                    color: "#33000000"
                }

                ArtworkImage {
                    anchors.fill: parent
                    cornerRadius: parent.circleDim * 0.5
                    artistPictures: true
                    sourceUrl: (!root.hasArtistHeroVisual && root.artworkUrl.length > 0) ? root.artworkUrl : ""
                }
            }

            Item {
                id: heroConcertPill
                visible: root.isArtist && root.hasUpcomingConcerts
                Layout.alignment: Qt.AlignHCenter
                implicitWidth: heroConcertRow.implicitWidth + 24
                implicitHeight: 32
                scale: heroConcertM.pressed ? 0.96 : 1.0
                Behavior on scale {
                    enabled: !Theme.reducedMotion
                    SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
                }

                Item {
                    anchors.fill: parent
                    readonly property Item capSrc: root.externalHeroBackdrop ? root.heroBackdropSource : artistHeroArt
                    readonly property rect capRect: {
                        const _deps = root.scrollY + root.width + root.height + heroConcertPill.x + heroConcertPill.y + heroConcertPill.width + heroConcertPill.height
                        if (!capSrc || heroConcertPill.width <= 0 || heroConcertPill.height <= 0) {
                            return Qt.rect(0, 0, 1, 1)
                        }
                        const pt = heroConcertPill.mapToItem(capSrc, 0, 0)
                        return Qt.rect(pt.x, pt.y, heroConcertPill.width, heroConcertPill.height)
                    }

                    GlassBackdrop {
                        anchors.fill: parent
                        visible: !Theme.increasedContrast && parent.capSrc !== null
                        sourceItem: parent.capSrc
                        sourceRect: parent.capRect
                        live: heroConcertPill.visible && !Theme.increasedContrast && parent.capSrc !== null && root.scrollY < root.heroHeight
                        blurStrength: 0.35
                        iterations: 2
                        downscale: 1.5
                        saturation: 1.35
                        cornerRadius: 8
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 8
                        color: Theme.increasedContrast
                            ? (heroConcertM.containsMouse ? "#28282c" : "#18181c")
                            : (heroConcertM.containsMouse ? "#52000000" : "#38000000")
                        border.width: 1
                        border.color: "#38ffffff"
                        Behavior on color { ColorAnimation { duration: 100 } }
                    }
                }

                Row {
                    id: heroConcertRow
                    anchors.centerIn: parent
                    spacing: 7

                    SvgIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 14
                        height: 14
                        iconWidth: 14
                        iconHeight: 14
                        source: "qrc:/icons/pin.svg"
                        iconColor: "#ffffff"
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: Strings.t("MusicUI.ArtistPage.ConcertsBadge.Title")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        font.weight: Font.Medium
                        color: "#ffffff"
                    }
                }

                MouseArea {
                    id: heroConcertM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.itemActivated("/concerts/artist/" + root.resourceId)
                }
            }

            Image {
                id: artistLogoImg
                visible: root.logoArtworkUrl.length > 0 && status === Image.Ready
                Layout.alignment: Qt.AlignHCenter
                Layout.maximumWidth: Math.min(340, root.width - root.gutter * 2)
                Layout.preferredHeight: 74
                source: root.logoArtworkUrl
                readonly property real logoDpr: (Window.window && Window.window.devicePixelRatio > 0) ? Window.window.devicePixelRatio : 1.0
                sourceSize: Qt.size(Math.round(340 * logoDpr), Math.round(74 * logoDpr))
                fillMode: Image.PreserveAspectFit
                asynchronous: true
            }

            Text {
                visible: root.logoArtworkUrl.length === 0 || artistLogoImg.status !== Image.Ready
                Layout.alignment: Qt.AlignHCenter
                Layout.maximumWidth: root.width - root.gutter * 2
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: root.title
                font.family: Typography.fontFamily
                font.pixelSize: 42
                font.weight: Font.Bold
                color: root.hasArtistHeroVisual ? "#ffffff" : root.fgPrimary
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 16

                Rectangle {
                    visible: root.editorialNotes.length > 0 && !root.isCredits
                    width: 36
                    height: 36
                    radius: 18
                    color: artistInfoMouse.containsMouse
                        ? (root.hasArtistHeroVisual || root.effectiveDark ? "#4dffffff" : "#22000000")
                        : (root.hasArtistHeroVisual || root.effectiveDark ? "#26ffffff" : "#12000000")

                    SvgIcon {
                        anchors.centerIn: parent
                        width: 17
                        height: 17
                        iconWidth: 17
                        iconHeight: 17
                        source: "qrc:/icons/info.svg"
                        iconColor: root.hasArtistHeroVisual ? "#ffffff" : root.fgPrimary
                    }

                    MouseArea {
                        id: artistInfoMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: root.artistBioRequested(root.title, root.editorialNotes, root.heroArtworkUrl || root.artworkUrl)
                    }
                }

                // @style Button.primary hover=artistPlayMouse.containsMouse pressed=artistPlayMouse.pressed morph
                Rectangle {
                    id: artistPlayBtn
                    width: 56
                    height: 56
                    radius: 28
                    readonly property bool hasKeyColor: root.keyColor.length > 0
                    readonly property color basePlayBg: hasKeyColor
                        ? Qt.color(root.keyColor)
                        : (root.hasArtistHeroVisual || root.effectiveDark ? "#ebffffff" : "#1f1f1f")
                    readonly property bool lightPlayBg: (0.2126 * basePlayBg.r + 0.7152 * basePlayBg.g + 0.0722 * basePlayBg.b) > 0.52
                    color: artistPlayMouse.containsMouse
                        ? (hasKeyColor ? Qt.lighter(basePlayBg, 1.1) : (root.hasArtistHeroVisual || root.effectiveDark ? "#ffffff" : "#333333"))
                        : basePlayBg

                    // @style Button.primary kind=icon
                    SvgIcon {
                        anchors.centerIn: parent
                        anchors.horizontalCenterOffset: 2
                        width: 20
                        height: 20
                        iconWidth: 20
                        iconHeight: 20
                        source: "qrc:/icons/play.svg"
                        iconColor: artistPlayBtn.lightPlayBg ? "#1f1f1f" : "#ffffff"
                    }

                    MouseArea {
                        id: artistPlayMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onPressed: root.playRequested(root.headerPayload(), false)
                    }
                }

                Rectangle {
                    visible: !root.isStation && root.tracks.length > 0
                    width: 36
                    height: 36
                    radius: 18
                    opacity: root.anyTrackDownloading ? 0.55 : 1.0
                    color: root.allTracksDownloaded
                        ? (detailDlMouse.containsMouse ? "#38fa233b" : "#24fa233b")
                        : (detailDlMouse.containsMouse ? (root.isDarkAmbient ? "#33ffffff" : Theme.systemQuaternary) : (root.isDarkAmbient ? "#1affffff" : Theme.systemQuinary))

                    SvgIcon {
                        anchors.centerIn: parent
                        width: 15
                        height: 15
                        iconWidth: 15
                        iconHeight: 15
                        source: "qrc:/icons/download.svg"
                        iconColor: root.allTracksDownloaded ? Theme.systemRed : root.fgPrimary
                    }

                    MouseArea {
                        id: detailDlMouse
                        anchors.fill: parent
                        enabled: !root.anyTrackDownloading
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            if (root.allTracksDownloaded) {
                                const ids = []
                                for (let i = 0; i < root.tracks.length; i++) {
                                    const t = root.tracks[i]
                                    const tid = t.catalog_id || t.id || ""
                                    if (tid) ids.push(tid)
                                }
                                root.removeTracksDownloadRequested(ids)
                            } else {
                                root.downloadTracksRequested(root.tracks)
                            }
                        }
                    }
                }

                Rectangle {
                    width: 36
                    height: 36
                    radius: 18
                    color: root.isFavorited
                        ? (artistFavMouse.containsMouse ? "#42fa233b" : "#2bfa233b")
                        : (artistFavMouse.containsMouse
                            ? (root.hasArtistHeroVisual || root.effectiveDark ? "#4dffffff" : "#22000000")
                            : (root.hasArtistHeroVisual || root.effectiveDark ? "#26ffffff" : "#12000000"))

                    SvgIcon {
                        anchors.centerIn: parent
                        width: 16
                        height: 16
                        iconWidth: 16
                        iconHeight: 16
                        source: root.isFavorited ? "qrc:/icons/favorite-filled.svg" : "qrc:/icons/favorite.svg"
                        iconColor: root.isFavorited ? Theme.favoriteColor : (root.hasArtistHeroVisual ? "#ffffff" : root.fgPrimary)
                    }

                    MouseArea {
                        id: artistFavMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: root.toggleFavoriteRequested(root.headerPayload())
                    }
                }
            }
        }
    }

    RowLayout {
        visible: !root.isArtist && !(root.isCurator && root.subtitle === "Genre")
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 28

        Item {
            Layout.preferredWidth: root.isMusicVideo ? 320 : 240
            Layout.preferredHeight: root.isMusicVideo ? 180 : 240
            // @style-prop Card borderRadius
            readonly property int artRadius: 10

            // @style Card kind=shadow keep-radius
            RectShadow {
                radius: root.isProfile ? 120 : parent.artRadius
                offsetY: 10
                blur: 22
                color: root.effectiveDark ? "#66000000" : "#30000000"
            }

            ArtworkImage {
                anchors.fill: parent
                cornerRadius: root.isProfile ? 120 : parent.artRadius
                circular: root.isProfile
                verticalAlign: root.isMusicVideo ? 0.5 : 0.0
                bgColor: root.bgColor || ""
                sourceUrl: root.artworkUrl
                videoUrl: root.videoUrl
            }

            Rectangle {
                visible: root.isMusicVideo
                anchors.centerIn: parent
                width: 48
                height: 48
                radius: 24
                color: mvPosterMouse.containsMouse ? Theme.systemRed : "#99000000"

                SvgIcon {
                    anchors.centerIn: parent
                    anchors.horizontalCenterOffset: 2
                    width: 18
                    height: 18
                    iconWidth: 18
                    iconHeight: 18
                    source: "qrc:/icons/play.svg"
                    iconColor: "#ffffff"
                }

                MouseArea {
                    id: mvPosterMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: root.playRequested(root.headerPayload(), false)
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignVCenter
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                // @style "DetailPage > .title"
                Text {
                    Layout.fillWidth: !(root.isProfile && root.isVerifiedProfile)
                    text: root.title
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title1Size
                    font.weight: Font.Bold
                    color: root.fgPrimary
                }

                // @style "DetailPage > .badge"
                Rectangle {
                    visible: root.isProfile && root.isVerifiedProfile
                    Layout.alignment: Qt.AlignVCenter
                    width: 20
                    height: 20
                    radius: 10
                    color: Theme.accentColor

                    SvgIcon {
                        anchors.centerIn: parent
                        width: 11
                        height: 11
                        iconWidth: 11
                        iconHeight: 11
                        source: "qrc:/icons/checkmark.svg"
                        iconColor: "#ffffff"
                    }
                }

                Item {
                    visible: root.isProfile && root.isVerifiedProfile
                    Layout.fillWidth: true
                }
            }

            RowLayout {
                id: detailSubRow
                Layout.fillWidth: true
                spacing: 8
                readonly property bool isArtistLink: !root.isPlaylist && !root.isStation && !root.isCurator && !root.isProfile && root.subtitle.length > 0

                Flow {
                    Layout.fillWidth: !root.isProfile
                    visible: detailSubRow.isArtistLink && root.artistSegments.length > 0
                    spacing: 0

                    Repeater {
                        model: root.artistSegments
                        delegate: Text {
                            required property var modelData
                            text: modelData.text
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.title2Size
                            font.underline: modelData.isArtist && detailSegMouse.containsMouse
                            color: Theme.systemRed

                            MouseArea {
                                id: detailSegMouse
                                anchors.fill: parent
                                enabled: modelData.isArtist
                                hoverEnabled: enabled
                                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                onClicked: root.artistClicked(modelData.artistId || "", modelData.artistName || "")
                            }
                        }
                    }
                }

                Text {
                    Layout.fillWidth: !root.isProfile
                    visible: !detailSubRow.isArtistLink || root.artistSegments.length === 0
                    text: root.subtitle
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title2Size
                    color: root.fgSecondary
                }

                Rectangle {
                    visible: root.isProfile && root.isPrivateProfile
                    Layout.alignment: Qt.AlignVCenter
                    implicitWidth: privBadgeTxt.implicitWidth + 14
                    implicitHeight: 22
                    radius: 11
                    color: root.subtleBg

                    Text {
                        id: privBadgeTxt
                        anchors.centerIn: parent
                        text: Strings.t("FUSE.Social.Onboarding.FindandFollow.Explanation.Private")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.caption1Size
                        font.weight: Font.DemiBold
                        color: root.fgSecondary
                    }
                }

                Item {
                    visible: root.isProfile
                    Layout.fillWidth: true
                }
            }

            ColumnLayout {
                visible: !root.isProfile && root.detailSocialBadges.length > 0
                Layout.fillWidth: true
                Layout.topMargin: 2
                spacing: 8

                Rectangle {
                    implicitWidth: friendsPillRow.implicitWidth + 16
                    implicitHeight: 32
                    radius: 16
                    color: friendsPillMouse.containsMouse ? root.subtleHoverBg : root.subtleBg

                    RowLayout {
                        id: friendsPillRow
                        anchors.centerIn: parent
                        spacing: 8

                        Row {
                            spacing: -7
                            Repeater {
                                model: root.detailSocialBadges.slice(0, 4)
                                delegate: Rectangle {
                                    required property var modelData
                                    required property int index
                                    width: 24
                                    height: 24
                                    radius: 12
                                    z: 4 - index
                                    color: "#3a3a40"
                                    border.width: 1.5
                                    border.color: root.effectiveDark ? "#2c2c30" : "#ffffff"

                                    ArtworkImage {
                                        visible: (modelData.artwork_url || "").length > 0
                                        anchors.fill: parent
                                        anchors.margins: 1.5
                                        circular: true
                                        sourceUrl: modelData.artwork_url || ""
                                    }

                                    Text {
                                        visible: (modelData.artwork_url || "").length === 0
                                        anchors.centerIn: parent
                                        text: ((modelData.name || modelData.handle || "?").replace(/^@/, "").slice(0, 1)).toUpperCase()
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 10
                                        font.weight: Font.Bold
                                        color: "#ffffff"
                                    }
                                }
                            }
                        }

                        Text {
                            text: Strings.plural("ASE.Web.Music.Social.Friends.Listening", root.detailSocialBadges.length)
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.calloutSize
                            font.weight: Font.Medium
                            color: root.fgPrimary
                        }
                    }

                    MouseArea {
                        id: friendsPillMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (root.detailSocialBadges.length === 1 && root.detailSocialBadges[0].route_path) {
                                root.itemActivated(root.detailSocialBadges[0].route_path)
                            } else {
                                root.friendsPopoverOpen = !root.friendsPopoverOpen
                            }
                        }
                    }
                }

                Rectangle {
                    visible: root.friendsPopoverOpen && root.detailSocialBadges.length > 1
                    Layout.maximumWidth: 320
                    implicitWidth: Math.min(320, friendsListCol.implicitWidth + 20)
                    implicitHeight: friendsListCol.implicitHeight + 16
                    radius: 12
                    color: root.effectiveDark ? "#e6242428" : "#f5ffffff"
                    border.width: 1
                    border.color: Theme.glassMaterialInnerStroke

                    ColumnLayout {
                        id: friendsListCol
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 4

                        Repeater {
                            model: root.detailSocialBadges
                            delegate: Rectangle {
                                required property var modelData
                                Layout.fillWidth: true
                                implicitWidth: 260
                                height: 42
                                radius: 8
                                color: frRowMouse.containsMouse ? root.subtleHoverBg : "transparent"

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    spacing: 10

                                    ArtworkImage {
                                        Layout.preferredWidth: 28
                                        Layout.preferredHeight: 28
                                        circular: true
                                        sourceUrl: modelData.artwork_url || ""
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 1

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.name || ""
                                            elide: Text.ElideRight
                                            font.family: Typography.fontFamily
                                            font.pixelSize: Typography.calloutSize
                                            font.weight: Font.DemiBold
                                            color: root.fgPrimary
                                        }

                                        Text {
                                            visible: (modelData.handle || "").length > 0
                                            Layout.fillWidth: true
                                            text: "@" + (modelData.handle || "")
                                            elide: Text.ElideRight
                                            font.family: Typography.fontFamily
                                            font.pixelSize: Typography.caption1Size
                                            color: root.fgSecondary
                                        }
                                    }
                                }

                                MouseArea {
                                    id: frRowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        root.friendsPopoverOpen = false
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

            Flow {
                id: detailMetaFlow
                Layout.fillWidth: true
                readonly property string metaPrefix: root.isPlaylist
                    ? (root.releaseDate.length > 0 ? Strings.t("Amuseic.Detail.UpdatedDate", { date: root.releaseDate.slice(0, 10) }) : "")
                    : [root.genre.toUpperCase(), root.releaseDate.slice(0, 4)].filter(s => s.length > 0).join(" · ")
                readonly property var visibleTraits: root.isPlaylist ? [] : root.parsedAudioTraits
                visible: metaPrefix.length > 0 || visibleTraits.length > 0
                spacing: 0

                Text {
                    visible: detailMetaFlow.metaPrefix.length > 0
                    text: detailMetaFlow.metaPrefix
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    font.weight: Font.DemiBold
                    color: root.fgSecondary
                }

                Repeater {
                    model: detailMetaFlow.visibleTraits
                    delegate: Row {
                        required property string modelData
                        required property int index
                        readonly property bool isLossless: modelData.toLowerCase().indexOf("lossless") !== -1
                        readonly property bool isDolby: modelData.toLowerCase().indexOf("dolby") !== -1
                        spacing: 0

                        Text {
                            visible: detailMetaFlow.metaPrefix.length > 0 || index > 0
                            anchors.verticalCenter: parent.verticalCenter
                            text: " · "
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.calloutSize
                            font.weight: Font.DemiBold
                            color: root.fgSecondary
                        }

                        Row {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4

                            SvgIcon {
                                visible: isLossless || isDolby
                                anchors.verticalCenter: parent.verticalCenter
                                width: isDolby ? 15 : 16
                                height: 11
                                iconWidth: width
                                iconHeight: height
                                source: isDolby ? "qrc:/icons/dolby.svg" : "qrc:/icons/lossless.svg"
                                iconColor: root.fgSecondary
                            }

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                font.weight: Font.DemiBold
                                color: root.fgSecondary
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                visible: root.isConcert && (root.concertVenueName.length > 0 || root.releaseDate.length > 0)
                Layout.fillWidth: true
                Layout.topMargin: 2
                spacing: 4

                Text {
                    visible: root.releaseDate.length > 0
                    Layout.fillWidth: true
                    text: root.concertTimezone.length > 0 ? (root.releaseDate + " (" + root.concertTimezone + ")") : root.releaseDate
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    font.weight: Font.DemiBold
                    color: root.fgPrimary
                }

                Text {
                    visible: root.concertVenueName.length > 0
                    Layout.fillWidth: true
                    text: root.concertVenueAddress.length > 0 ? (root.concertVenueName + " · " + root.concertVenueAddress) : root.concertVenueName
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: root.fgSecondary
                }

                Text {
                    visible: root.concertTicketProvider.length > 0
                    Layout.fillWidth: true
                    text: Strings.t("MusicUI.ConcertDetail.TicketProviderText", { ticketProvider: root.concertTicketProvider })
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.caption1Size
                    color: root.fgSecondary
                }

                Flow {
                    visible: root.ticketVendorsOpen && root.parsedConcertTickets.length > 1
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    spacing: 8

                    Repeater {
                        model: root.parsedConcertTickets
                        delegate: Rectangle {
                            required property var modelData
                            width: tvTxt.implicitWidth + 24
                            height: 30
                            radius: 15
                            color: tvM.containsMouse ? root.subtleHoverBg : root.subtleBg

                            Text {
                                id: tvTxt
                                anchors.centerIn: parent
                                text: modelData.name || "Tickets"
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.subheadSize
                                font.weight: Font.DemiBold
                                color: root.fgPrimary
                            }

                            MouseArea {
                                id: tvM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: if (modelData.url) Qt.openUrlExternally(modelData.url)
                            }
                        }
                    }
                }
            }

            Text {
                id: notesText
                Layout.fillWidth: true
                Layout.maximumWidth: 640
                Layout.topMargin: 4
                visible: root.editorialNotes.length > 0 && !root.isCredits
                text: root.editorialNotes
                wrapMode: Text.WordWrap
                maximumLineCount: (root.isLyricsSnippet || notesExpanded) ? 100 : 3
                elide: Text.ElideRight
                font.family: Typography.fontFamily
                font.pixelSize: root.isLyricsSnippet ? Typography.title3Size : Typography.bodySize
                font.weight: root.isLyricsSnippet ? Font.Medium : Font.Normal
                color: root.isLyricsSnippet ? root.fgPrimary : root.fgSecondary
                property bool notesExpanded: false
            }

            Text {
                visible: notesText.visible && (notesText.truncated || notesText.notesExpanded)
                text: notesText.notesExpanded ? Strings.t("Amuseic.Detail.TruncateLess") : Strings.t("ASE.Web.Music.Shared.Truncate.More")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.caption2Size
                font.weight: Font.Bold
                color: root.fgPrimary

                MouseArea {
                    anchors.fill: parent
                    onClicked: notesText.notesExpanded = !notesText.notesExpanded
                }
            }

            RowLayout {
                Layout.topMargin: 12
                spacing: 12

                // @style Button.primary hover=detailPlayMouse.containsMouse pressed=detailPlayMouse.pressed radius-fallback=Button morph
                Rectangle {
                    visible: !root.isProfile && !root.isCurator && !root.isLyricsSnippet && !root.isConcert && !root.isArtistConcerts
                    width: 130
                    height: 36
                    radius: 18
                    color: detailPlayMouse.containsMouse
                        ? (root.effectiveDark ? "#e6ffffff" : "#333333")
                        : (root.effectiveDark ? "#ffffff" : "#1f1f1f")

                    RowLayout {
                        anchors.centerIn: parent
                        spacing: 6

                        // @style Button.primary kind=icon
                        SvgIcon {
                            width: 12
                            height: 12
                            iconWidth: 12
                            iconHeight: 12
                            source: "qrc:/icons/play.svg"
                            iconColor: root.effectiveDark ? "#000000" : "#ffffff"
                        }

                        // @style Button.primary kind=text
                        Text {
                            text: Strings.t("ASE.Web.Music.Play")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.title3Size
                            font.weight: Font.DemiBold
                            color: root.effectiveDark ? "#000000" : "#ffffff"
                        }
                    }

                    MouseArea {
                        id: detailPlayMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onPressed: root.playRequested(root.headerPayload(), false)
                    }
                }

                Rectangle {
                    visible: root.isConcert && (root.concertTicketUrl.length > 0 || root.parsedConcertTickets.length > 0)
                    width: 146
                    height: 36
                    radius: 18
                    color: Theme.systemRed

                    RowLayout {
                        anchors.centerIn: parent
                        spacing: 6

                        Text {
                            text: Strings.t("MusicUI.ConcertDetail.GetTickets.Title")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.title3Size
                            font.weight: Font.DemiBold
                            color: "#ffffff"
                        }

                        SvgIcon {
                            width: 12
                            height: 12
                            iconWidth: 12
                            iconHeight: 12
                            source: "qrc:/icons/external-arrow.svg"
                            iconColor: "#ffffff"
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (root.parsedConcertTickets.length > 1) {
                                root.ticketVendorsOpen = !root.ticketVendorsOpen
                            } else if (root.concertTicketUrl.length > 0) {
                                Qt.openUrlExternally(root.concertTicketUrl)
                            }
                        }
                    }
                }

                Rectangle {
                    visible: root.isConcert && root.concertVenueName.length > 0
                    width: Math.min(200, mapsBtnTxt.implicitWidth + 32)
                    height: 36
                    radius: 18
                    color: mapsBtnM.containsMouse ? root.subtleHoverBg : root.subtleBg

                    Text {
                        id: mapsBtnTxt
                        anchors.centerIn: parent
                        text: Strings.t("MusicUI.ConcertDetail.OpenMaps.AccessibilityLabel")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: Font.DemiBold
                        color: root.fgPrimary
                    }

                    MouseArea {
                        id: mapsBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const q = [root.concertVenueName, root.concertVenueAddress].filter(s => s.length > 0).join(", ")
                            if (q.length > 0) {
                                Qt.openUrlExternally("https://maps.apple.com/?q=" + encodeURIComponent(q))
                            }
                        }
                    }
                }

                Rectangle {
                    visible: root.isConcert && root.artistId.length > 0
                    width: 148
                    height: 36
                    radius: 18
                    color: tourBtnM.containsMouse ? root.subtleHoverBg : root.subtleBg

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Detail.AllTourDates")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: Font.DemiBold
                        color: root.fgPrimary
                    }

                    MouseArea {
                        id: tourBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.itemActivated("/concerts/artist/" + root.artistId)
                    }
                }

                Rectangle {
                    visible: root.isPlaylist && root.canEdit
                    width: Math.max(88, detailEditPlTxt.implicitWidth + 32)
                    height: 36
                    radius: 18
                    color: detailEditPlaylistMouse.containsMouse ? root.subtleHoverBg : root.subtleBg

                    Text {
                        id: detailEditPlTxt
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.ContextualMenu.Edit")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title3Size
                        font.weight: Font.DemiBold
                        color: root.fgPrimary
                    }

                    MouseArea {
                        id: detailEditPlaylistMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.editPlaylistRequested()
                    }
                }

                Rectangle {
                    visible: root.isProfile && root.isOwnProfile
                    width: 136
                    height: 36
                    radius: 18
                    color: detailEditProfileMouse.containsMouse ? root.subtleHoverBg : root.subtleBg

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Platform.Shared.AccountMenu.ProfileSettings")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title3Size
                        font.weight: Font.DemiBold
                        color: root.fgPrimary
                    }

                    MouseArea {
                        id: detailEditProfileMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.editProfileRequested()
                    }
                }

                Rectangle {
                    visible: root.isProfile && root.isOwnProfile
                    width: Math.max(120, detailFindFriendsTxt.implicitWidth + 32)
                    height: 36
                    radius: 18
                    color: detailFindFriendsMouse.containsMouse ? root.subtleHoverBg : root.subtleBg

                    Text {
                        id: detailFindFriendsTxt
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Social.FindFriends")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title3Size
                        font.weight: Font.DemiBold
                        color: root.fgPrimary
                    }

                    MouseArea {
                        id: detailFindFriendsMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.findFriendsRequested()
                    }
                }

                Rectangle {
                    visible: root.isProfile && !root.isOwnProfile && root.followState !== "blockedBy"
                    width: 136
                    height: 36
                    radius: 18
                    readonly property bool isPassiveState: root.followState === "following" || root.followState === "requested" || root.followState === "blocked"
                    color: detailFollowMouse.containsMouse
                        ? (isPassiveState ? root.subtleHoverBg : Theme.systemRed)
                        : (isPassiveState ? root.subtleBg : Theme.systemRed)

                    Text {
                        anchors.centerIn: parent
                        text: root.followState === "following"
                            ? Strings.t("FUSE.Social.Following")
                            : (root.followState === "requested"
                                ? Strings.t("Amuseic.Detail.Requested")
                                : (root.followState === "blocked"
                                    ? Strings.t("Amuseic.Detail.Unblock")
                                    : Strings.t("ASE.Web.Music.Library.PlaylistCollaborators.Follow")))
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title3Size
                        font.weight: Font.DemiBold
                        color: parent.isPassiveState ? root.fgPrimary : "#ffffff"
                    }

                    MouseArea {
                        id: detailFollowMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (root.followState === "following") {
                                root.followProfileRequested(root.resourceId, false)
                            } else if (root.followState === "requested") {
                                root.cancelFollowRequestRequested(root.resourceId)
                            } else if (root.followState === "blocked") {
                                root.blockProfileRequested(root.resourceId, false)
                            } else {
                                root.followProfileRequested(root.resourceId, true)
                            }
                        }
                    }
                }

                Rectangle {
                    visible: root.isProfile && !root.isOwnProfile && root.followState !== "blocked" && root.followState !== "blockedBy"
                    width: 96
                    height: 36
                    radius: 18
                    color: detailBlockMouse.containsMouse ? root.subtleHoverBg : root.subtleBg

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Detail.Block")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title3Size
                        font.weight: Font.Medium
                        color: root.fgSecondary
                    }

                    MouseArea {
                        id: detailBlockMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.blockProfileRequested(root.resourceId, true)
                    }
                }

                // @style Button hover=detailShuffleMouse.containsMouse pressed=detailShuffleMouse.pressed morph
                Rectangle {
                    visible: !root.isMusicVideo && !root.isStation && !root.isProfile && !root.isCurator && !root.isLyricsSnippet && !root.isCredits && !root.isConcert && !root.isArtistConcerts
                    width: 130
                    height: 36
                    radius: 18
                    color: detailShuffleMouse.containsMouse
                        ? root.subtleHoverBg
                        : root.subtleBg

                    RowLayout {
                        anchors.centerIn: parent
                        spacing: 6

                        // @style Button kind=icon
                        SvgIcon {
                            width: 14
                            height: 14
                            iconWidth: 14
                            iconHeight: 14
                            source: "qrc:/icons/shuffle.svg"
                            iconColor: root.fgPrimary
                        }

                        // @style Button kind=text
                        Text {
                            text: Strings.t("ASE.Web.Music.Shuffle")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.title3Size
                            font.weight: Font.DemiBold
                            color: root.fgPrimary
                        }
                    }

                    MouseArea {
                        id: detailShuffleMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onPressed: root.playRequested(root.headerPayload(), true)
                    }
                }

                // @style Button.icon hover=detailAddMouse.containsMouse pressed=detailAddMouse.pressed morph
                Rectangle {
                    visible: !root.resourceKind.startsWith("library-") && !root.isStation && !root.isProfile
                    width: 36
                    height: 36
                    radius: 18
                    color: root.inLibrary
                        ? (detailAddMouse.containsMouse ? (root.isDarkAmbient ? "#38ffffff" : Theme.systemQuaternary) : (root.isDarkAmbient ? "#26ffffff" : Theme.systemQuinary))
                        : (detailAddMouse.containsMouse ? (root.isDarkAmbient ? "#33ffffff" : Theme.systemQuaternary) : (root.isDarkAmbient ? "#1affffff" : Theme.systemQuinary))

                    // @style Button.icon kind=icon
                    SvgIcon {
                        anchors.centerIn: parent
                        width: 15
                        height: 15
                        iconWidth: 15
                        iconHeight: 15
                        source: root.inLibrary ? "qrc:/icons/checkmark.svg" : "qrc:/icons/add-to-library.svg"
                        iconColor: root.inLibrary ? Theme.systemRed : root.fgPrimary
                    }

                    MouseArea {
                        id: detailAddMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            if (root.inLibrary) {
                                root.removeFromLibraryRequested(root.headerPayload())
                            } else {
                                root.addToLibraryRequested(root.headerPayload())
                            }
                        }
                    }
                }

                // @style Button.icon hover=detailFavMouse.containsMouse pressed=detailFavMouse.pressed morph
                Rectangle {
                    visible: !root.isProfile
                    width: 36
                    height: 36
                    radius: 18
                    color: root.isFavorited
                        ? (detailFavMouse.containsMouse ? "#38fa233b" : "#24fa233b")
                        : (detailFavMouse.containsMouse ? (root.isDarkAmbient ? "#33ffffff" : Theme.systemQuaternary) : (root.isDarkAmbient ? "#1affffff" : Theme.systemQuinary))

                    SvgIcon {
                        anchors.centerIn: parent
                        width: 16
                        height: 16
                        iconWidth: 16
                        iconHeight: 16
                        source: root.isFavorited ? "qrc:/icons/favorite-filled.svg" : "qrc:/icons/favorite.svg"
                        iconColor: root.isFavorited ? Theme.favoriteColor : root.fgPrimary
                    }

                    MouseArea {
                        id: detailFavMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: root.toggleFavoriteRequested(root.headerPayload())
                    }
                }

                // @style Button.icon hover=detailMoreMouse.containsMouse pressed=detailMoreMouse.pressed morph
                Rectangle {
                    id: detailHeaderMoreBtn
                    width: 36
                    height: 36
                    radius: 18
                    color: detailMoreMouse.containsMouse
                        ? (root.isDarkAmbient ? "#33ffffff" : Theme.systemQuaternary)
                        : (root.isDarkAmbient ? "#1affffff" : Theme.systemQuinary)

                    // @style Button.icon kind=icon
                    SvgIcon {
                        anchors.centerIn: parent
                        width: 15
                        height: 15
                        iconWidth: 15
                        iconHeight: 15
                        source: "qrc:/icons/more.svg"
                        iconColor: root.fgPrimary
                    }

                    MouseArea {
                        id: detailMoreMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            const pt = detailHeaderMoreBtn.mapToGlobal(detailHeaderMoreBtn.width / 2, detailHeaderMoreBtn.height)
                            root.contextMenuRequested(root.headerPayload(), pt.x, pt.y)
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        id: artistFeatured
        visible: root.isArtist && (root.latestReleaseShelf !== null || root.topSongsShelf !== null)
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 20

        ColumnLayout {
            id: latestReleaseCol
            visible: root.latestReleaseShelf !== null
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.alignment: Qt.AlignTop
            spacing: 10
            readonly property var firstItem: (root.latestReleaseShelf && root.latestReleaseShelf.items && root.latestReleaseShelf.items.length > 0)
                ? root.latestReleaseShelf.items[0] : ({})

            Text {
                text: (root.latestReleaseShelf && root.latestReleaseShelf.title) ? root.latestReleaseShelf.title : Strings.t("Amuseic.Detail.LatestRelease")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title2Size
                font.weight: Font.Bold
                color: root.fgPrimary
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 130
                radius: 8
                color: latestMouse.containsMouse ? (root.effectiveDark ? "#12ffffff" : "#0c000000") : "transparent"

                RowLayout {
                    id: latestReleaseRow
                    anchors.fill: parent
                    anchors.margins: 4
                    spacing: 14

                    Item {
                        width: 122
                        height: 122

                        ArtworkImage {
                            anchors.fill: parent
                            cornerRadius: 8
                            sourceUrl: latestReleaseCol.firstItem.artwork_url || ""
                            bgColor: latestReleaseCol.firstItem.bg_color || ""
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 8
                            visible: latestMouse.containsMouse
                            color: "#44000000"

                            SvgIcon {
                                anchors.centerIn: parent
                                width: 22
                                height: 22
                                iconWidth: 22
                                iconHeight: 22
                                source: "qrc:/icons/play.svg"
                                iconColor: "#ffffff"
                            }
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignVCenter
                        spacing: 3

                        Text {
                            Layout.fillWidth: true
                            visible: (latestReleaseCol.firstItem.eyebrow || "").length > 0
                            text: latestReleaseCol.firstItem.eyebrow || ""
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: 11
                            font.weight: Font.Medium
                            color: root.fgSecondary
                        }

                        Text {
                            Layout.fillWidth: true
                            text: latestReleaseCol.firstItem.title || ""
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: root.fgPrimary
                        }

                        Text {
                            Layout.fillWidth: true
                            text: latestReleaseCol.firstItem.description || latestReleaseCol.firstItem.subtitle || ""
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.calloutSize
                            color: root.fgSecondary
                        }

                        Rectangle {
                            Layout.topMargin: 6
                            width: 30
                            height: 30
                            radius: 15
                            color: latestAddMouse.containsMouse ? root.subtleHoverBg : root.subtleBg

                            SvgIcon {
                                anchors.centerIn: parent
                                width: 14
                                height: 14
                                iconWidth: 14
                                iconHeight: 14
                                source: latestReleaseCol.firstItem.in_library ? "qrc:/icons/checkmark.svg" : "qrc:/icons/add-to-library.svg"
                                iconColor: latestReleaseCol.firstItem.in_library ? Theme.systemRed : root.fgPrimary
                            }

                            MouseArea {
                                id: latestAddMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: {
                                    if (latestReleaseCol.firstItem.in_library) {
                                        root.removeFromLibraryRequested(latestReleaseCol.firstItem)
                                    } else {
                                        root.addToLibraryRequested(latestReleaseCol.firstItem)
                                    }
                                }
                            }
                        }
                    }
                }

                MouseArea {
                    id: latestMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: (mouse) => {
                        if (mouse.button === Qt.RightButton) {
                            const pt = latestMouse.mapToGlobal(mouse.x, mouse.y)
                            root.contextMenuRequested(latestReleaseCol.firstItem, pt.x, pt.y)
                            return
                        }
                        const rp = latestReleaseCol.firstItem.route_path || ""
                        if (rp.length > 0) root.itemActivated(rp)
                    }
                }
            }
        }

        ColumnLayout {
            visible: root.topSongsShelf !== null
            Layout.fillWidth: true
            Layout.preferredWidth: 2
            Layout.alignment: Qt.AlignTop
            spacing: 6

            Item {
                implicitWidth: topSongsRow.implicitWidth
                implicitHeight: topSongsRow.implicitHeight

                RowLayout {
                    id: topSongsRow
                    spacing: 6

                    Text {
                        text: Strings.t("Amuseic.Detail.TopSongs")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title2Size
                        font.weight: Font.Bold
                        font.underline: topSongsHeaderMouse.containsMouse
                        color: root.fgPrimary
                    }

                    SvgIcon {
                        width: 10
                        height: 10
                        iconWidth: 12
                        iconHeight: 7
                        rotation: -90
                        source: "qrc:/icons/chevron.svg"
                        iconColor: topSongsHeaderMouse.containsMouse ? root.fgPrimary : root.fgSecondary
                    }
                }

                MouseArea {
                    id: topSongsHeaderMouse
                    anchors.fill: parent
                    enabled: root.topSongsShelf !== null && (root.topSongsShelf.tracks || []).length > 0
                    hoverEnabled: true
                    onClicked: root.seeAllRequested({
                        title: Strings.t("Amuseic.Detail.TopSongs"),
                        kind: "song_grid",
                        items: [],
                        tracks: root.topSongsShelf ? (root.topSongsShelf.tracks || []) : [],
                        see_all_route: root.topSongsShelf ? (root.topSongsShelf.see_all_route || "") : ""
                    })
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                rows: 3
                flow: GridLayout.TopToBottom
                columnSpacing: 20
                rowSpacing: 0

                Repeater {
                    model: root.topSongsShelf ? (root.topSongsShelf.tracks || []).slice(0, 6) : []
                    delegate: TrackRow {
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        trackData: modelData
                        rowIndex: index
                        showNumber: false
                        showArtwork: true
                        hasAmbientBg: root.hasAmbientBg
                        isDarkAmbient: root.effectiveDark
                        activeTrackId: root.activeTrackId
                        isPlaying: root.isPlaying
                        onPlayRequested: (td, idx) => root.playTrackListRequested(root.topSongsShelf ? (root.topSongsShelf.tracks || []).slice(0, 6) : [td], idx)
                        onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                        onToggleFavoriteRequested: (payload) => root.toggleFavoriteRequested(payload)
                        onArtistClicked: (aid, aname) => root.artistClicked(aid, aname)
                        onAlbumClicked: (albid, albname, tid, tkind) => root.albumClicked(albid, albname, tid, tkind)
                    }
                }
            }
        }
    }

    ColumnLayout {
        id: detailTrackList
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        visible: root.tracks.length > 0 && !root.isMusicVideo
        spacing: 2

        property int dragFromIndex: -1
        property int dragTargetIndex: -1
        property real dragY: 0
        readonly property bool canReorderPlaylist: root.isPlaylist && root.canEdit && root.resourceId.startsWith("p.") && root.playlistSortKey === "default"

        Item {
            id: detailPlaylistHeader
            visible: root.isPlaylist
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
                    Layout.preferredWidth: detailPlaylistHeader.titleW
                    Layout.minimumWidth: 0
                    Layout.maximumWidth: detailPlaylistHeader.titleW
                    elide: Text.ElideRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.song") + (root.playlistSortKey === "title" ? (root.playlistSortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.playlistSortKey === "title" ? Font.DemiBold : Font.Normal
                    color: root.playlistSortKey === "title" ? root.fgPrimary : root.fgSecondary
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.togglePlaylistSort("title")
                    }
                }

                Text {
                    Layout.preferredWidth: detailPlaylistHeader.artistW
                    Layout.minimumWidth: 0
                    Layout.maximumWidth: detailPlaylistHeader.artistW
                    elide: Text.ElideRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.artist") + (root.playlistSortKey === "artist" ? (root.playlistSortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.playlistSortKey === "artist" ? Font.DemiBold : Font.Normal
                    color: root.playlistSortKey === "artist" ? root.fgPrimary : root.fgSecondary
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.togglePlaylistSort("artist")
                    }
                }

                Text {
                    Layout.preferredWidth: detailPlaylistHeader.albumW
                    Layout.minimumWidth: 0
                    Layout.maximumWidth: detailPlaylistHeader.albumW
                    elide: Text.ElideRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.album") + (root.playlistSortKey === "album" ? (root.playlistSortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.playlistSortKey === "album" ? Font.DemiBold : Font.Normal
                    color: root.playlistSortKey === "album" ? root.fgPrimary : root.fgSecondary
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.togglePlaylistSort("album")
                    }
                }

                Text {
                    Layout.preferredWidth: 40
                    Layout.minimumWidth: 40
                    Layout.maximumWidth: 40
                    horizontalAlignment: Text.AlignRight
                    text: Strings.t("ASE.Web.Music.SongsListHeaders.time") + (root.playlistSortKey === "time" ? (root.playlistSortAsc ? " ↑" : " ↓") : "")
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    font.weight: root.playlistSortKey === "time" ? Font.DemiBold : Font.Normal
                    color: root.playlistSortKey === "time" ? root.fgPrimary : root.fgSecondary
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.togglePlaylistSort("time")
                    }
                }

                Item { Layout.preferredWidth: 66; Layout.preferredHeight: 18 }
            }
        }

        TrackSelection {
            id: detailTrackSelection
            tracks: root.sortedTracks
            dragEnabled: !detailTrackList.canReorderPlaylist
        }

        Repeater {
            model: root.sortedTracks
            delegate: Item {
                id: detailTrackSlot
                required property var modelData
                required property int index
                readonly property bool showDiscHeader: root.hasMultipleDiscs && (
                    index === 0 || Number(modelData.disc_number || 0) !== Number(root.sortedTracks[index - 1].disc_number || 0)
                )
                readonly property int discHeaderH: showDiscHeader ? (index === 0 ? 30 : 44) : 0
                property real measuredHeight: 0
                property bool measured: false
                Layout.fillWidth: true
                Layout.preferredHeight: discHeaderH + (detailTrackLoader.item
                    ? Math.max(44, detailTrackLoader.item.implicitHeight)
                    : (measuredHeight > 0 ? measuredHeight : 44))
                readonly property bool inRenderWindow: {
                    if (root.viewportHeight <= 0 || height <= 0) return true
                    const baseY = parent ? parent.y : 0
                    const top = baseY + y
                    const bot = top + height
                    const pad = Math.max(360, root.viewportHeight * 0.5)
                    return bot >= (root.scrollY - pad) && top <= (root.scrollY + root.viewportHeight + pad)
                }

                Item {
                    visible: detailTrackSlot.showDiscHeader && detailTrackSlot.inRenderWindow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    height: detailTrackSlot.discHeaderH

                    Text {
                        anchors.left: parent.left
                        anchors.leftMargin: 8
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 6
                        text: Strings.t("FUSE.Disc", { discNumber: Number(detailTrackSlot.modelData.disc_number || 1) })
                        font.family: Typography.fontFamily
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        color: root.fgSecondary
                    }
                }

                Loader {
                    id: detailTrackLoader
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.topMargin: detailTrackSlot.discHeaderH
                    active: root.pageActive && (detailTrackSlot.inRenderWindow || !detailTrackSlot.measured)
                    visible: detailTrackSlot.inRenderWindow
                    opacity: detailTrackList.dragFromIndex === detailTrackSlot.index ? 0.35 : 1.0
                    onItemChanged: {
                        if (!item) return
                        detailTrackSlot.measuredHeight = Math.max(44, item.implicitHeight)
                        detailTrackSlot.measured = true
                    }
                    sourceComponent: Component {
                        TrackRow {
                            trackData: detailTrackSlot.modelData
                            rowIndex: detailTrackSlot.index
                            selection: detailTrackSelection
                            isPlaylist: root.isPlaylist
                            hasAmbientBg: root.hasAmbientBg
                            isDarkAmbient: root.effectiveDark
                            showNumber: !root.isPlaylist
                            showArtwork: root.isPlaylist || root.isArtist
                            activeTrackId: root.activeTrackId
                            highlightedTrackId: root.highlightedTrackId
                            isPlaying: root.isPlaying
                            onPlayRequested: (td, idx) => root.playTrackListRequested(root.sortedTracks, idx)
                            onContextMenuRequested: (payload, gx, gy) => {
                                if (root.isPlaylist && root.canEdit && root.resourceId.startsWith("p.") && root.playlistSortKey === "default") {
                                    const enriched = Object.assign({}, payload, {
                                        playlist_id: root.resourceId,
                                        can_edit: true,
                                        track_index: detailTrackSlot.index,
                                        track_count: root.tracks.length
                                    })
                                    root.contextMenuRequested(enriched, gx, gy)
                                } else {
                                    root.contextMenuRequested(payload, gx, gy)
                                }
                            }
                            onToggleFavoriteRequested: (payload) => root.toggleFavoriteRequested(payload)
                            onArtistClicked: (aid, aname) => root.artistClicked(aid, aname)
                            onAlbumClicked: (albid, albname, tid, tkind) => root.albumClicked(albid, albname, tid, tkind)
                        }
                    }
                }

                Rectangle {
                    visible: detailTrackList.dragFromIndex >= 0 && detailTrackList.dragTargetIndex === detailTrackSlot.index && detailTrackList.dragFromIndex !== detailTrackList.dragTargetIndex
                    anchors.left: parent.left
                    anchors.right: parent.right
                    y: detailTrackList.dragTargetIndex < detailTrackList.dragFromIndex ? detailTrackSlot.discHeaderH : (parent.height - 1)
                    height: 2
                    radius: 1
                    color: Theme.accentColor
                    z: 20
                }

                DragHandler {
                    id: trackDragHandler
                    enabled: detailTrackList.canReorderPlaylist && detailTrackSlot.inRenderWindow && !Theme.fullScreenModalOpen
                    target: null
                    xAxis.enabled: false
                    yAxis.enabled: true
                    dragThreshold: 8
                    cursorShape: active ? Qt.ClosedHandCursor : Qt.ArrowCursor
                    onActiveChanged: {
                        if (active) {
                            detailTrackList.dragFromIndex = detailTrackSlot.index
                            detailTrackList.dragTargetIndex = detailTrackSlot.index
                            detailTrackList.dragY = detailTrackSlot.y + detailTrackSlot.discHeaderH
                        } else if (detailTrackList.dragFromIndex === detailTrackSlot.index) {
                            const fromIdx = detailTrackList.dragFromIndex
                            const toIdx = detailTrackList.dragTargetIndex
                            detailTrackList.dragFromIndex = -1
                            detailTrackList.dragTargetIndex = -1
                            if (fromIdx >= 0 && toIdx >= 0 && fromIdx !== toIdx) {
                                root.reorderPlaylistTrackRequested(root.resourceId, fromIdx, toIdx)
                            }
                        }
                    }
                    onCentroidChanged: {
                        if (!active || detailTrackList.dragFromIndex !== detailTrackSlot.index) return
                        const curY = detailTrackSlot.y + detailTrackSlot.discHeaderH + centroid.position.y
                        detailTrackList.dragY = curY - (detailTrackSlot.height - detailTrackSlot.discHeaderH) / 2
                        let bestIdx = detailTrackList.dragFromIndex
                        let bestDist = 1e9
                        for (let i = 0; i < detailTrackList.children.length; i++) {
                            const c = detailTrackList.children[i]
                            if (!c || typeof c.index !== "number" || typeof c.modelData === "undefined") continue
                            const mid = c.y + c.height / 2
                            const d = Math.abs(curY - mid)
                            if (d < bestDist) {
                                bestDist = d
                                bestIdx = c.index
                            }
                        }
                        detailTrackList.dragTargetIndex = bestIdx
                    }
                }

                Rectangle {
                    visible: detailTrackList.dragFromIndex === detailTrackSlot.index
                    anchors.left: parent.left
                    anchors.right: parent.right
                    y: detailTrackList.dragY - detailTrackSlot.y
                    height: detailTrackSlot.height - detailTrackSlot.discHeaderH
                    radius: 8
                    z: 100
                    color: root.hasAmbientBg ? (root.effectiveDark ? "#eb26262a" : "#ebffffff") : (Theme.isDark ? "#eb26262a" : "#ebf5f5f7")
                    border.width: 1
                    border.color: Theme.accentColor

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 10

                        ArtworkImage {
                            Layout.preferredWidth: 38
                            Layout.preferredHeight: 38
                            sourceUrl: detailTrackSlot.modelData.artwork_url || ""
                            cornerRadius: 6
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1

                            Text {
                                Layout.fillWidth: true
                                text: detailTrackSlot.modelData.title || ""
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.bodySize
                                font.weight: Font.Medium
                                color: root.fgPrimary
                            }

                            Text {
                                Layout.fillWidth: true
                                text: detailTrackSlot.modelData.artist_name || ""
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                color: root.fgSecondary
                            }
                        }
                    }
                }
            }
        }
    }

    Item {
        visible: root.resourceKind === "library-albums" && root.catalogId.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.topMargin: -10
        implicitHeight: showCompleteAlbumTxt.implicitHeight + 8

        Text {
            id: showCompleteAlbumTxt
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: Strings.t("ASE.Web.Music.Library.Album.ShowCompleteAlbum")
            font.family: Typography.fontFamily
            font.pixelSize: Typography.bodySize
            font.weight: Font.Medium
            font.underline: showCompleteAlbumMouse.containsMouse
            color: Theme.systemRed
        }

        MouseArea {
            id: showCompleteAlbumMouse
            width: showCompleteAlbumTxt.implicitWidth
            height: parent.height
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.itemActivated("/album/" + root.catalogId)
        }
    }

    Item {
        visible: root.resourceKind === "library-playlists" && root.catalogId.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.topMargin: -10
        implicitHeight: showInAppleMusicTxt.implicitHeight + 8

        Text {
            id: showInAppleMusicTxt
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: Strings.t("Amuseic.Detail.ShowInAppleMusic")
            font.family: Typography.fontFamily
            font.pixelSize: Typography.bodySize
            font.weight: Font.Medium
            font.underline: showInAppleMusicMouse.containsMouse
            color: Theme.systemRed
        }

        MouseArea {
            id: showInAppleMusicMouse
            width: showInAppleMusicTxt.implicitWidth
            height: parent.height
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.itemActivated("/playlist/" + root.catalogId)
        }
    }

    ColumnLayout {
        visible: root.durationSummary.length > 0 || root.copyright.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 4

        Text {
            visible: root.durationSummary.length > 0
            text: [root.releaseDate.slice(0, 10), root.durationSummary].filter(s => s.length > 0).join("\n")
            font.family: Typography.fontFamily
            font.pixelSize: Typography.calloutSize
            color: root.fgSecondary
        }

        Text {
            visible: root.copyright.length > 0
            Layout.fillWidth: true
            text: root.copyright
            wrapMode: Text.WordWrap
            font.family: Typography.fontFamily
            font.pixelSize: Typography.calloutSize
            color: root.fgSecondary
        }
    }

    // @style "DetailPage > .card" morph
    Rectangle {
        id: suggestedCard
        visible: root.isPlaylist && root.canEdit && root.suggestedSongsShelf !== null && (root.suggestedSongsShelf.tracks || []).length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.topMargin: 12
        Layout.preferredHeight: sugCardCol.implicitHeight + 36
        radius: 12
        color: root.hasAmbientBg ? (root.effectiveDark ? "#12ffffff" : "#0a000000") : Theme.shelfBg
        border.width: 1
        border.color: root.hasAmbientBg ? (root.effectiveDark ? "#18ffffff" : "#10000000") : Theme.navigationBorderColor

        ColumnLayout {
            id: sugCardCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 18
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    // @style "DetailPage > .title"
                    Text {
                        text: Strings.t("ASE.Web.Music.Library.Playlists.Suggested")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.title3Size
                        font.weight: Font.Bold
                        color: root.fgPrimary
                    }

                    // @style "DetailPage > .subtitle"
                    Text {
                        text: Strings.t("ASE.Web.Music.Library.Playlists.Suggested.Subtitle")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        color: root.fgSecondary
                    }
                }

                Item {
                    Layout.preferredWidth: sugRefreshRow.implicitWidth + 12
                    Layout.preferredHeight: 28
                    Layout.alignment: Qt.AlignTop
                    opacity: sugRefreshMouse.pressed ? 0.65 : (sugRefreshMouse.containsMouse ? 1.0 : 0.85)

                    RowLayout {
                        id: sugRefreshRow
                        anchors.centerIn: parent
                        spacing: 6

                        Canvas {
                            id: sugRefreshIcon
                            Layout.preferredWidth: 14
                            Layout.preferredHeight: 14
                            property color strokeCol: root.fgPrimary
                            onStrokeColChanged: requestPaint()
                            onPaint: {
                                const ctx = getContext("2d")
                                ctx.clearRect(0, 0, width, height)
                                ctx.strokeStyle = strokeCol
                                ctx.lineWidth = 1.5
                                ctx.lineCap = "round"
                                ctx.lineJoin = "round"
                                ctx.beginPath()
                                ctx.arc(7, 7.5, 4.6, -Math.PI * 0.25, Math.PI * 1.45, false)
                                ctx.stroke()
                                ctx.beginPath()
                                ctx.moveTo(10.8, 3.0)
                                ctx.lineTo(11.3, 5.6)
                                ctx.lineTo(8.7, 5.4)
                                ctx.stroke()
                            }
                        }

                        Text {
                            text: Strings.t("ASE.Web.Music.Library.Playlists.Suggested.Refresh")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.calloutSize
                            font.weight: Font.Medium
                            color: root.fgPrimary
                        }
                    }

                    MouseArea {
                        id: sugRefreshMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.refreshSuggestionsRequested(root.resourceId)
                    }
                }
            }

            GridLayout {
                id: sugGrid
                Layout.fillWidth: true
                columns: root.width >= 700 ? 2 : 1
                columnSpacing: 28
                rowSpacing: 0

                Repeater {
                    model: root.suggestedSongsShelf ? (root.suggestedSongsShelf.tracks || []) : []
                    delegate: Item {
                        id: sugItem
                        required property var modelData
                        required property int index
                        readonly property bool isUnavailable: !!(modelData && modelData.is_unavailable)
                        readonly property string trackIdVal: (modelData && (modelData.id || "")) || ""
                        readonly property string trackCatIdVal: (modelData && (modelData.catalog_id || "")) || ""
                        readonly property bool isActiveSug: root.activeTrackId.length > 0 && (trackIdVal === root.activeTrackId || (trackCatIdVal.length > 0 && trackCatIdVal === root.activeTrackId))

                        Layout.fillWidth: true
                        Layout.preferredHeight: 54

                        Rectangle {
                            visible: sugGrid.columns === 2 ? sugItem.index >= 2 : sugItem.index >= 1
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            height: 1
                            color: root.hasAmbientBg ? (root.effectiveDark ? "#14ffffff" : "#0e000000") : Theme.navigationBorderColor
                        }

                        Rectangle {
                            anchors.fill: parent
                            anchors.topMargin: 2
                            anchors.bottomMargin: 2
                            anchors.leftMargin: -6
                            anchors.rightMargin: -6
                            radius: 8
                            color: (!sugItem.isUnavailable && sugRowMouse.containsMouse) ? root.subtleHoverBg : "transparent"
                        }

                        MouseArea {
                            id: sugRowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            cursorShape: sugItem.isUnavailable ? Qt.ArrowCursor : Qt.PointingHandCursor
                            onClicked: (mouse) => {
                                if (mouse.button === Qt.RightButton) {
                                    const pt = sugItem.mapToGlobal(mouse.x, mouse.y)
                                    root.contextMenuRequested(sugItem.modelData, pt.x, pt.y)
                                    return
                                }
                                if (sugItem.isUnavailable) return
                                root.playTrackListRequested(root.suggestedSongsShelf ? (root.suggestedSongsShelf.tracks || []) : [sugItem.modelData], sugItem.index)
                            }
                        }

                        RowLayout {
                            anchors.fill: parent
                            spacing: 12

                            Rectangle {
                                Layout.preferredWidth: 40
                                Layout.preferredHeight: 40
                                radius: 6
                                clip: true
                                opacity: sugItem.isUnavailable ? 0.42 : 1.0
                                color: root.subtleBg

                                ArtworkImage {
                                    anchors.fill: parent
                                    sourceUrl: sugItem.modelData.artwork_url || ""
                                    cornerRadius: 6
                                }

                                Rectangle {
                                    anchors.fill: parent
                                    radius: 6
                                    color: "#66000000"
                                    visible: !sugItem.isUnavailable && (sugRowMouse.containsMouse || sugItem.isActiveSug)

                                    SvgIcon {
                                        anchors.centerIn: parent
                                        width: 14
                                        height: 14
                                        iconWidth: 14
                                        iconHeight: 14
                                        source: (sugItem.isActiveSug && root.isPlaying) ? "qrc:/icons/pause.svg" : "qrc:/icons/play.svg"
                                        iconColor: "#ffffff"
                                    }
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                opacity: sugItem.isUnavailable ? 0.42 : 1.0
                                spacing: 1

                                Text {
                                    Layout.fillWidth: true
                                    text: sugItem.modelData.title || ""
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.bodySize
                                    font.weight: Font.Medium
                                    color: sugItem.isActiveSug ? Theme.accentColor : root.fgPrimary
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: sugItem.modelData.artist_name || ""
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.calloutSize
                                    color: root.fgSecondary
                                }
                            }

                            Item {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28

                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 20
                                    height: 20
                                    radius: 10
                                    color: addSugMouse.containsMouse ? Theme.systemRed : "transparent"
                                    border.width: 1.5
                                    border.color: addSugMouse.containsMouse ? Theme.systemRed : root.fgSecondary

                                    SvgIcon {
                                        anchors.centerIn: parent
                                        width: 10
                                        height: 10
                                        iconWidth: 10
                                        iconHeight: 10
                                        source: "qrc:/icons/add-to-library.svg"
                                        iconColor: addSugMouse.containsMouse ? "#ffffff" : root.fgSecondary
                                    }
                                }

                                MouseArea {
                                    id: addSugMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.addSuggestedTrackRequested(root.resourceId, sugItem.modelData)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    ColumnLayout {
        id: creditsSectionCol
        visible: root.isCredits
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.topMargin: 12
        spacing: 0

        readonly property var creditCategoryShelves: {
            if (!root.isCredits || !Array.isArray(root.shelves)) return []
            return root.shelves.filter(s => (s.kind || "") === "credit_category" && Array.isArray(s.items) && s.items.length > 0)
        }

        readonly property var parsedCreditSections: {
            if (!root.isCredits || !root.editorialNotes) return []
            const catTitles = new Set(creditCategoryShelves.map(s => s.title))
            const blocks = root.editorialNotes.split(/\n\s*\n/)
            const out = []
            for (let i = 0; i < blocks.length; ++i) {
                const lines = blocks[i].split("\n").map(s => s.trim()).filter(s => s.length > 0)
                if (lines.length >= 2 && !catTitles.has(lines[0])) {
                    out.push({ label: lines[0], value: lines.slice(1).join("\n") })
                }
            }
            return out
        }

        readonly property var performingArtistItems: {
            if (!root.isCredits || !Array.isArray(root.shelves)) return []
            for (let i = 0; i < root.shelves.length; ++i) {
                if (root.shelves[i].title === "Performing Artists" && Array.isArray(root.shelves[i].items)) {
                    return root.shelves[i].items
                }
            }
            return []
        }

        Repeater {
            model: creditsSectionCol.creditCategoryShelves

            ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 0

                Rectangle {
                    Layout.fillWidth: true
                    height: 1
                    color: root.effectiveDark ? "#1fffffff" : "#1a000000"
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 22
                    Layout.bottomMargin: 26
                    spacing: 24

                    Text {
                        Layout.preferredWidth: root.width < 720 ? 140 : 240
                        Layout.alignment: Qt.AlignTop
                        text: modelData.title || ""
                        font.family: Typography.fontFamily
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: root.fgSecondary
                        wrapMode: Text.WordWrap
                    }

                    Grid {
                        id: catArtistGrid
                        Layout.fillWidth: true
                        columns: Math.max(1, Math.min(3, Math.floor(width / 220)))
                        columnSpacing: 20
                        rowSpacing: 18

                        Repeater {
                            model: modelData.items || []

                            RowLayout {
                                required property var modelData
                                width: Math.floor((catArtistGrid.width - (catArtistGrid.columns - 1) * 20) / catArtistGrid.columns)
                                spacing: 12

                                ArtworkImage {
                                    Layout.preferredWidth: 44
                                    Layout.preferredHeight: 44
                                    circular: true
                                    cornerRadius: 22
                                    artistPictures: true
                                    sourceUrl: modelData.artwork_url || ""
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        Layout.fillWidth: true
                                        text: modelData.title || ""
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 14
                                        font.weight: Font.Medium
                                        color: root.fgPrimary
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        visible: (modelData.subtitle || "").length > 0
                                        text: modelData.subtitle || ""
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 12
                                        color: root.fgSecondary
                                        wrapMode: Text.WordWrap
                                    }
                                }

                                TapHandler {
                                    onTapped: if (modelData.route_path) root.itemActivated(modelData.route_path)
                                }
                            }
                        }
                    }
                }
            }
        }

        Repeater {
            model: creditsSectionCol.parsedCreditSections

            ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 0

                Rectangle {
                    Layout.fillWidth: true
                    height: 1
                    color: root.effectiveDark ? "#1fffffff" : "#1a000000"
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 22
                    Layout.bottomMargin: 26
                    spacing: 24

                    Text {
                        Layout.preferredWidth: root.width < 720 ? 140 : 240
                        Layout.alignment: Qt.AlignTop
                        text: modelData.label
                        font.family: Typography.fontFamily
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: root.fgSecondary
                        wrapMode: Text.WordWrap
                    }

                    Item {
                        id: creditValHost
                        readonly property bool isPerformingArtists: modelData.label === "Performing Artists" && creditsSectionCol.performingArtistItems.length > 0
                        readonly property bool isAudioQuality: (modelData.label || "").toLowerCase().indexOf("audio quality") !== -1
                        readonly property var qualityBadges: {
                            if (!isAudioQuality || !modelData.value) return []
                            return modelData.value
                                .split(/[·•,\n]/)
                                .map(x => x.trim())
                                .filter(x => x.length > 0)
                        }
                        Layout.fillWidth: true
                        implicitHeight: isPerformingArtists
                            ? artistsCreditGrid.implicitHeight
                            : (isAudioQuality ? qualityChipsFlow.implicitHeight : plainCreditVal.implicitHeight)

                        Grid {
                            id: artistsCreditGrid
                            visible: creditValHost.isPerformingArtists
                            width: parent.width
                            columns: Math.max(1, Math.min(3, Math.floor(width / 220)))
                            columnSpacing: 20
                            rowSpacing: 18

                            Repeater {
                                model: creditsSectionCol.performingArtistItems

                                RowLayout {
                                    required property var modelData
                                    width: Math.floor((artistsCreditGrid.width - (artistsCreditGrid.columns - 1) * 20) / artistsCreditGrid.columns)
                                    spacing: 12

                                    ArtworkImage {
                                        Layout.preferredWidth: 44
                                        Layout.preferredHeight: 44
                                        circular: true
                                        cornerRadius: 22
                                        artistPictures: true
                                        sourceUrl: modelData.artwork_url || ""
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.title || ""
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 14
                                            font.weight: Font.Medium
                                            color: root.fgPrimary
                                            elide: Text.ElideRight
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: (modelData.subtitle && modelData.subtitle.length > 0) ? modelData.subtitle : Strings.t("Amuseic.Detail.Vocals")
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 12
                                            color: root.fgSecondary
                                            wrapMode: Text.WordWrap
                                        }
                                    }

                                    TapHandler {
                                        onTapped: if (modelData.route_path) root.itemActivated(modelData.route_path)
                                    }
                                }
                            }
                        }

                        Flow {
                            id: qualityChipsFlow
                            visible: creditValHost.isAudioQuality
                            width: parent.width
                            spacing: 8

                            Repeater {
                                model: creditValHost.qualityBadges

                                Rectangle {
                                    required property string modelData
                                    readonly property bool isLosslessChip: modelData.toLowerCase().indexOf("lossless") !== -1
                                    readonly property bool isDolbyChip: modelData.toLowerCase().indexOf("dolby") !== -1
                                    width: chipRow.implicitWidth + 20
                                    height: 28
                                    radius: 8
                                    color: root.subtleBg
                                    border.width: 1
                                    border.color: root.effectiveDark ? "#26ffffff" : "#18000000"

                                    RowLayout {
                                        id: chipRow
                                        anchors.centerIn: parent
                                        spacing: 6

                                        SvgIcon {
                                            visible: parent.parent.isLosslessChip || parent.parent.isDolbyChip
                                            Layout.alignment: Qt.AlignVCenter
                                            width: parent.parent.isDolbyChip ? 15 : 16
                                            height: 11
                                            iconWidth: width
                                            iconHeight: height
                                            source: parent.parent.isDolbyChip ? "qrc:/icons/dolby.svg" : "qrc:/icons/lossless.svg"
                                            iconColor: root.fgPrimary
                                        }

                                        Text {
                                            text: parent.parent.modelData
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 12
                                            font.weight: Font.DemiBold
                                            color: root.fgPrimary
                                        }
                                    }
                                }
                            }
                        }

                        Text {
                            id: plainCreditVal
                            visible: !creditValHost.isPerformingArtists && !creditValHost.isAudioQuality
                            width: parent.width
                            text: modelData.value
                            font.family: Typography.fontFamily
                            font.pixelSize: 15
                            font.weight: Font.Medium
                            color: root.fgPrimary
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }
        }
    }


    Repeater {
        model: root.remainingShelves
        delegate: Item {
            id: detailShelfSlot
            required property var modelData
            property real measuredHeight: 0
            property bool measured: false
            Layout.fillWidth: true
            Layout.preferredHeight: detailShelfLoader.item
                ? Math.max(1, detailShelfLoader.item.implicitHeight)
                : (measuredHeight > 0 ? measuredHeight : 260)
            readonly property bool inRenderWindow: {
                if (root.viewportHeight <= 0 || height <= 0) return true
                const top = y
                const bot = top + height
                const pad = Math.max(360, root.viewportHeight * 0.5)
                return bot >= (root.scrollY - pad) && top <= (root.scrollY + root.viewportHeight + pad)
            }

            Loader {
                id: detailShelfLoader
                anchors.left: parent.left
                anchors.right: parent.right
                active: root.pageActive && (detailShelfSlot.inRenderWindow || !detailShelfSlot.measured)
                visible: detailShelfSlot.inRenderWindow
                onItemChanged: {
                    if (!item) return
                    detailShelfSlot.measuredHeight = Math.max(1, item.implicitHeight)
                    detailShelfSlot.measured = true
                }
                sourceComponent: {
                const k = modelData.kind || "lockup"
                if (k === "hero") return detailHeroComp
                if (k === "song_grid") return artistSongGridComp
                if (k === "circle_lockup") return detailCircleComp
                if (k === "two_row_lockup") return detailTwoRowComp
                if (k === "link_list") return detailLinkListComp
                if (k === "brick") return detailBrickComp
                if (k === "pending_followers") return detailPendingFollowersComp
                if (k === "concert_list") return detailConcertListComp
                return artistLockupComp
            }

            Component {
                id: detailHeroComp
                HeroShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload, false)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                }
            }

            Component {
                id: detailConcertListComp
                ColumnLayout {
                    width: detailShelfLoader.width
                    spacing: 12

                    Item {
                        Layout.fillWidth: true
                        Layout.leftMargin: root.gutter
                        Layout.rightMargin: root.gutter
                        implicitHeight: concHdrRow.implicitHeight

                        Row {
                            id: concHdrRow
                            spacing: 6

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.title || Strings.t("MusicUI.ArtistConcertsPage.Eyebrow")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.title2Size
                                font.weight: Font.Bold
                                color: root.fgPrimary
                            }

                            SvgIcon {
                                visible: (modelData.see_all_route || "").length > 0
                                anchors.verticalCenter: parent.verticalCenter
                                width: 11
                                height: 11
                                iconWidth: 11
                                iconHeight: 11
                                rotation: -90
                                source: "qrc:/icons/chevron.svg"
                                iconColor: root.fgSecondary
                            }
                        }

                        MouseArea {
                            anchors.fill: concHdrRow
                            enabled: (modelData.see_all_route || "").length > 0
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: root.itemActivated(modelData.see_all_route)
                        }
                    }

                    Grid {
                        Layout.fillWidth: true
                        Layout.leftMargin: root.gutter
                        Layout.rightMargin: root.gutter
                        readonly property int colCount: width >= 620 ? 2 : 1
                        columns: colCount
                        columnSpacing: 24
                        rowSpacing: 8

                        Repeater {
                            model: modelData.items || []
                            delegate: Rectangle {
                                required property var modelData
                                readonly property var dateParts: (modelData.eyebrow || "").split("|")
                                width: Math.floor((parent.width - parent.columnSpacing * (parent.colCount - 1)) / parent.colCount)
                                height: 56
                                radius: 10
                                color: dpConcRowM.containsMouse ? root.subtleBg : "transparent"

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 4
                                    anchors.rightMargin: 8
                                    spacing: 12

                                    Rectangle {
                                        Layout.preferredWidth: 44
                                        Layout.preferredHeight: 44
                                        radius: 10
                                        color: "#ffffff"

                                        Column {
                                            anchors.centerIn: parent
                                            spacing: -2

                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: dateParts.length > 0 && dateParts[0] ? dateParts[0] : ""
                                                font.family: Typography.fontFamily
                                                font.pixelSize: 10
                                                font.weight: Font.DemiBold
                                                color: Theme.systemRed
                                            }

                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: dateParts.length > 1 && dateParts[1] ? dateParts[1] : ""
                                                font.family: Typography.fontFamily
                                                font.pixelSize: 18
                                                font.weight: Font.Bold
                                                color: "#1c1c1e"
                                            }
                                        }
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2

                                        Text {
                                            Layout.fillWidth: true
                                            text: (modelData.description && modelData.description.length > 0) ? modelData.description : (modelData.title || "")
                                            elide: Text.ElideRight
                                            font.family: Typography.fontFamily
                                            font.pixelSize: Typography.bodySize
                                            font.weight: Font.Medium
                                            color: root.fgPrimary
                                        }

                                        Text {
                                            visible: (modelData.subtitle || "").length > 0
                                            Layout.fillWidth: true
                                            text: modelData.subtitle || ""
                                            elide: Text.ElideRight
                                            font.family: Typography.fontFamily
                                            font.pixelSize: Typography.subheadSize
                                            color: root.fgSecondary
                                        }
                                    }

                                    SvgIcon {
                                        width: 9
                                        height: 9
                                        iconWidth: 9
                                        iconHeight: 9
                                        rotation: -90
                                        source: "qrc:/icons/chevron.svg"
                                        iconColor: root.fgSecondary
                                    }
                                }

                                MouseArea {
                                    id: dpConcRowM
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
                id: detailPendingFollowersComp
                ColumnLayout {
                    width: detailShelfLoader.width
                    spacing: 12

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: root.gutter
                        Layout.rightMargin: root.gutter
                        spacing: 12

                        Text {
                            Layout.fillWidth: true
                            text: (modelData.title || Strings.t("Amuseic.Detail.FollowRequests")) + " (" + ((modelData.items || []).length) + ")"
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.title2Size
                            font.weight: Font.Bold
                            color: root.fgPrimary
                        }

                        Rectangle {
                            visible: (modelData.items || []).length > 1
                            width: approveAllTxt.implicitWidth + 24
                            height: 30
                            radius: 15
                            color: approveAllMouse.containsMouse ? Theme.systemRed : Theme.accentColor

                            Text {
                                id: approveAllTxt
                                anchors.centerIn: parent
                                text: Strings.t("Amuseic.Social.ApproveAll")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.subheadSize
                                font.weight: Font.DemiBold
                                color: "#ffffff"
                            }

                            MouseArea {
                                id: approveAllMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    const items = modelData.items || []
                                    const ids = []
                                    for (let i = 0; i < items.length; ++i) {
                                        if (items[i] && items[i].id) ids.push(items[i].id)
                                    }
                                    if (ids.length > 0) root.acceptAllFollowRequestsRequested(ids)
                                }
                            }
                        }
                    }

                    Repeater {
                        model: modelData.items || []
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            Layout.leftMargin: root.gutter
                            Layout.rightMargin: root.gutter
                            implicitHeight: 60
                            radius: 12
                            color: pendingRowMouse.containsMouse ? root.subtleHoverBg : root.subtleBg

                            MouseArea {
                                id: pendingRowMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    const rp = modelData.route_path || (modelData.id ? ("/profile/" + modelData.id) : "")
                                    if (rp.length > 0) root.itemActivated(rp)
                                }
                            }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 12

                                ArtworkImage {
                                    Layout.preferredWidth: 40
                                    Layout.preferredHeight: 40
                                    circular: true
                                    sourceUrl: modelData.artwork_url || ""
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
                                        font.weight: Font.DemiBold
                                        color: root.fgPrimary
                                    }

                                    Text {
                                        visible: (modelData.subtitle || "").length > 0
                                        Layout.fillWidth: true
                                        text: modelData.subtitle || ""
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.subheadSize
                                        color: root.fgSecondary
                                    }
                                }

                                Rectangle {
                                    width: 78
                                    height: 30
                                    radius: 15
                                    color: acceptReqMouse.containsMouse ? Theme.systemRed : Theme.accentColor

                                    Text {
                                        anchors.centerIn: parent
                                        text: Strings.t("ASE.Web.Music.SharePlay.Accept")
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.subheadSize
                                        font.weight: Font.DemiBold
                                        color: "#ffffff"
                                    }

                                    MouseArea {
                                        id: acceptReqMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.acceptFollowRequestRequested(modelData.id || "")
                                    }
                                }

                                Rectangle {
                                    width: 78
                                    height: 30
                                    radius: 15
                                    color: rejectReqMouse.containsMouse ? root.subtleHoverBg : "transparent"
                                    border.width: 1
                                    border.color: root.subtleHoverBg

                                    Text {
                                        anchors.centerIn: parent
                                        text: Strings.t("Amuseic.Detail.Decline")
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.subheadSize
                                        font.weight: Font.Medium
                                        color: root.fgSecondary
                                    }

                                    MouseArea {
                                        id: rejectReqMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.rejectFollowRequestRequested(modelData.id || "")
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Component {
                id: detailCircleComp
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
                id: detailTwoRowComp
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
                id: detailLinkListComp
                MoreToExploreShelf {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    onItemActivated: (path) => root.itemActivated(path)
                }
            }

            Component {
                id: detailBrickComp
                ShelfGrid {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    wideCards: true
                    showChevron: false
                    hasAmbientBg: root.hasAmbientBg
                    isDarkAmbient: root.effectiveDark
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload, false)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                }
            }

            Component {
                id: artistSongGridComp
                SongGridShelf {
                    title: modelData.title || ""
                    tracks: modelData.tracks || []
                    gutter: root.gutter
                    seeAllRoute: modelData.see_all_route || ""
                    hasAmbientBg: root.hasAmbientBg
                    isDarkAmbient: root.effectiveDark
                    onPlayTrackListRequested: (tracks, startIndex) => root.playTrackListRequested(tracks, startIndex)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }

            Component {
                id: artistLockupComp
                ShelfGrid {
                    title: modelData.title || ""
                    items: modelData.items || []
                    gutter: root.gutter
                    showChevron: !(modelData.hide_chevron === true)
                    seeAllRoute: modelData.see_all_route || ""
                    hasAmbientBg: root.hasAmbientBg
                    isDarkAmbient: root.effectiveDark
                    onItemActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload, false)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                    onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
                }
            }
            }
        }
    }

    Item {
        visible: root.resourceKind === "library-artists" && root.catalogId.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        implicitHeight: showCompleteArtistTxt.implicitHeight + 8

        Text {
            id: showCompleteArtistTxt
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: Strings.t("Amuseic.Detail.ShowCompleteArtist")
            font.family: Typography.fontFamily
            font.pixelSize: Typography.bodySize
            font.weight: Font.Medium
            font.underline: showCompleteArtistMouse.containsMouse
            color: Theme.systemRed
        }

        MouseArea {
            id: showCompleteArtistMouse
            width: showCompleteArtistTxt.implicitWidth
            height: parent.height
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.itemActivated("/artist/" + root.catalogId)
        }
    }

    Rectangle {
        visible: root.isProfile && root.isOwnProfile
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.topMargin: 8
        implicitHeight: followMoreRow.implicitHeight + 32
        radius: 14
        color: root.subtleBg

        RowLayout {
            id: followMoreRow
            anchors.fill: parent
            anchors.margins: 16
            spacing: 16

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Social.FollowMoreFriends")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title3Size
                    font.weight: Font.Bold
                    color: root.fgPrimary
                }

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Social.FollowMoreFriendsDesc")
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    color: root.fgSecondary
                }
            }

            Rectangle {
                Layout.preferredWidth: Math.max(116, followMoreBtnTxt.implicitWidth + 28)
                Layout.preferredHeight: 34
                radius: 17
                color: followMoreBtnMouse.containsMouse ? Theme.systemRed : Theme.accentColor

                Text {
                    id: followMoreBtnTxt
                    anchors.centerIn: parent
                    text: Strings.t("Amuseic.Social.FindFriends")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    font.weight: Font.DemiBold
                    color: "#ffffff"
                }

                MouseArea {
                    id: followMoreBtnMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.findFriendsRequested()
                }
            }
        }
    }
}
