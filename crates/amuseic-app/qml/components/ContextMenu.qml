import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import "../singletons"

// @slot ContextMenu
Item {
    id: root
    anchors.fill: parent
    z: Theme.zContextualMenus
    visible: menuCard.opacity > 0.01
    enabled: isOpen

    property bool isOpen: false
    property Item backdropSource: null
    property bool isAuthenticated: false
    property bool playerBarActions: false
    property var targetItem: ({})
    property var userPlaylists: []
    property var pinsList: []
    property var downloadedIds: []
    property var downloadingIds: []
    property real anchorX: 0
    property real anchorY: 0
    property real edgeMargin: 12
    property real subMenuAnchorY: 0
    property int highlightedIndex: -1
    property bool subMenuOpen: false
    property string subMenuMode: "playlist"
    readonly property real contentHeightEstimate: menuCol.implicitHeight + 12

    signal actionTriggered(string actionId, var item, var extra)
    signal closed()

    readonly property bool isPinned: {
        const id = targetItem.id || ""
        if (!id) return false
        for (let i = 0; i < pinsList.length; i++) {
            if (pinsList[i].id === id) return true
        }
        return false
    }

    readonly property bool isDownloaded: {
        const id = targetItem.id || ""
        const cid = targetItem.catalog_id || ""
        if (!id && !cid) return false
        for (let i = 0; i < downloadedIds.length; i++) {
            const v = downloadedIds[i]
            if ((id && v === id) || (cid && v === cid)) return true
        }
        return false
    }

    readonly property bool isDownloading: {
        const id = targetItem.id || ""
        const cid = targetItem.catalog_id || ""
        if (!id && !cid) return false
        for (let i = 0; i < downloadingIds.length; i++) {
            const v = downloadingIds[i]
            if ((id && v === id) || (cid && v === cid)) return true
        }
        return false
    }

    readonly property var menuItems: buildMenuItems()

    function openAt(itemPayload, gx, gy, showPlayerActions) {
        targetItem = itemPayload || ({})
        playerBarActions = !!showPlayerActions
        const mapped = root.mapFromGlobal(gx, gy)
        anchorX = mapped.x
        anchorY = mapped.y
        highlightedIndex = 0
        subMenuOpen = false
        subMenuMode = "playlist"
        isOpen = true
        menuFocusScope.forceActiveFocus()
    }

    function close() {
        if (!isOpen) return
        isOpen = false
        subMenuOpen = false
        highlightedIndex = -1
        closed()
    }

    function buildMenuItems() {
        const it = targetItem || ({})
        const selectedTracks = it.selected_tracks ? Array.from(it.selected_tracks) : []
        if (selectedTracks.length > 1) {
            return buildSelectionMenuItems(selectedTracks, it)
        }
        const kind = (it.kind || "").toLowerCase()
        const isPinContext = !!it.is_pin_context
        const inLib = !!it.in_library || kind.indexOf("library-") === 0
        const isFav = !!it.is_favorited
        const isArtist = kind === "artists" || kind === "library-artists"
        const isStation = kind === "stations"
        const isTrack = kind === "songs" || kind === "library-songs" || kind === "music-videos" || kind === "library-music-videos"
        const isUnavailable = isTrack && !!it.is_unavailable
        const isSocialProfile = kind === "social-profiles" || kind === "personal-social-profiles"
        const isContainer = kind === "albums" || kind === "library-albums" || kind === "downloaded-albums" || kind === "playlists" || kind === "library-playlists"
        const list = []

        if (isSocialProfile) {
            const fs = String(it.follow_state || "")
            const isOwn = !!it.is_own_profile || fs === "self"
            if (isOwn) {
                list.push({ id: "edit_profile", label: Strings.t("ASE.Web.Platform.Shared.AccountMenu.ProfileSettings"), icon: "qrc:/icons/settings.svg" })
            } else {
                list.push({ id: "view_profile", label: Strings.t("Amuseic.Routes.Profile"), icon: "qrc:/icons/account.svg" })
                if (fs === "following") {
                    list.push({ id: "unfollow_profile", label: Strings.t("ASE.Web.Music.Following"), icon: "qrc:/icons/close.svg" })
                } else if (fs === "requested") {
                    list.push({ id: "cancel_follow_request", label: Strings.t("Amuseic.Social.CancelRequest"), icon: "qrc:/icons/close.svg" })
                } else if (fs === "blocked") {
                    list.push({ id: "unblock_profile", label: Strings.t("Amuseic.Social.UnblockProfile"), icon: "qrc:/icons/account.svg" })
                } else if (fs !== "blockedBy") {
                    list.push({ id: "follow_profile", label: Strings.t("ASE.Web.Music.Library.PlaylistCollaborators.Follow"), icon: "qrc:/icons/add-to-library.svg" })
                }
                if (fs !== "blocked" && fs !== "blockedBy") {
                    list.push({ id: "block_profile", label: Strings.t("Amuseic.Detail.Block"), icon: "qrc:/icons/suggest-less.svg" })
                }
            }
            list.push({ id: "sep_social", separator: true })
            list.push({ id: "share", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.Share"), icon: "qrc:/icons/share.svg" })
            list.push({ id: "copy_link", label: Strings.t("ASE.Web.Music.Shared.ContextualSharing.CopyLink.Label"), icon: "qrc:/icons/link.svg" })
            return list
        }

        if (isContainer || isArtist || isStation) {
            list.push({ id: "play_item", label: Strings.t("ASE.Web.Music.Play"), icon: "qrc:/icons/play.svg" })
            if (!isStation) {
                list.push({ id: "shuffle_item", label: Strings.t("FUSE.Shuffle"), icon: "qrc:/icons/shuffle.svg" })
            }
        }
        if (!isArtist && !isUnavailable) {
            list.push({ id: "play_next", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.PlayNext"), icon: "qrc:/icons/play-next.svg" })
            list.push({ id: "play_later", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.PlayLast"), icon: "qrc:/icons/play-later.svg" })
            if (!isStation && typeof it.queue_index === "number" && it.queue_index >= 0) {
                list.push({ id: "remove_from_queue", label: Strings.t("ASE.Web.Music.UpNext.RemoveItem"), icon: "qrc:/icons/trash.svg" })
            }
        }
        if ((isTrack && !isUnavailable) || isArtist) {
            list.push({ id: "create_station", label: Strings.t("ASE.Web.Music.ContextualMenu.CreateStation"), icon: "qrc:/icons/radio.svg" })
        }
        if (list.length > 0) {
            list.push({ id: "sep1", separator: true })
        }

        if (!isArtist && !isStation) {
            if (kind === "library-playlists" && !!it.can_edit) {
                list.push({ id: "edit_playlist", label: Strings.t("ASE.Web.Music.ContextualMenu.Edit"), icon: "qrc:/icons/settings.svg" })
            }
            if (kind === "library-playlists" && root.userPlaylists.some(p => !!p.is_folder)) {
                list.push({ id: "move_to_folder_menu", label: Strings.t("Amuseic.Playlist.MoveToFolder"), icon: "qrc:/icons/folder.svg", hasSubMenu: true, subMenuMode: "folder" })
            }
            if (inLib) {
                list.push({ id: "delete_library", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.DeleteFromLibrary"), icon: "qrc:/icons/trash.svg" })
            } else if (!isUnavailable) {
                list.push({ id: "add_library", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.AddToLibrary"), icon: "qrc:/icons/add-to-library.svg" })
            }

            if (isTrack && (it.playlist_id || "").startsWith("p.")) {
                if (!!it.can_edit && typeof it.track_index === "number" && it.track_index > 0) {
                    list.push({ id: "move_track_up", label: Strings.t("Amuseic.Playlist.MoveUp"), icon: "qrc:/icons/chevron.svg" })
                }
                if (!!it.can_edit && typeof it.track_index === "number" && typeof it.track_count === "number" && it.track_index + 1 < it.track_count) {
                    list.push({ id: "move_track_down", label: Strings.t("Amuseic.Playlist.MoveDown"), icon: "qrc:/icons/chevron.svg" })
                }
                list.push({ id: "remove_from_playlist", label: Strings.t("ASE.Web.Music.ContextualMenu.RemoveFromPlaylist"), icon: "qrc:/icons/trash.svg" })
            }
            if (!isUnavailable) {
                list.push({
                    id: "add_playlist",
                    label: Strings.t("ASE.Web.Music.ContextualMenu.AddToPlaylist"),
                    icon: "qrc:/icons/add-to-playlist.svg",
                    hasSubMenu: true
                })
            }

            if (kind === "songs" || kind === "library-songs") {
                if (root.isDownloading) {
                    list.push({
                        id: "downloading_offline_noop",
                        label: Strings.t("Amuseic.Offline.Downloading"),
                        icon: "qrc:/icons/download.svg"
                    })
                } else if (root.isDownloaded) {
                    list.push({
                        id: "remove_download",
                        label: Strings.t("Amuseic.Offline.RemoveDownload"),
                        icon: "qrc:/icons/trash.svg"
                    })
                } else if (!isUnavailable) {
                    list.push({
                        id: "download_offline",
                        label: Strings.t("Amuseic.Offline.DownloadForOffline"),
                        icon: "qrc:/icons/download.svg"
                    })
                }
            }
            if (kind === "downloaded-albums") {
                list.push({
                    id: "remove_album_download",
                    label: Strings.t("Amuseic.Offline.RemoveDownload"),
                    icon: "qrc:/icons/trash.svg"
                })
            } else if (kind === "albums" || kind === "library-albums" || kind === "playlists" || kind === "library-playlists") {
                list.push({
                    id: "download_container",
                    label: Strings.t("Amuseic.Offline.DownloadForOffline"),
                    icon: "qrc:/icons/download.svg"
                })
            }
        }

        if (root.playerBarActions) {
            list.push({
                id: "cast_to_device",
                label: Strings.t("Amuseic.Player.CastToDevice"),
                icon: "qrc:/icons/cast.svg"
            })
            list.push({
                id: "sleep_timer",
                label: Strings.t("Amuseic.Player.SleepTimer"),
                icon: "qrc:/icons/sleep-timer.svg"
            })
        }

        if (list.length > 0 && !list[list.length - 1].separator) {
            list.push({ id: "sep2", separator: true })
        }

        list.push({
            id: isFav ? "unfavorite" : "favorite",
            label: isFav ? Strings.t("ASE.Web.Music.Shared.ContextualMenu.Unfavorite") : Strings.t("ASE.Web.Music.Shared.ContextualMenu.Favorite"),
            icon: isFav ? "qrc:/icons/unfavorite.svg" : "qrc:/icons/favorite.svg"
        })
        if (!isStation) {
            list.push({
                id: "suggest_less",
                label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.SuggestLess"),
                icon: "qrc:/icons/suggest-less.svg"
            })
            list.push({
                id: "undo_suggest_less",
                label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.UndoSuggestLess"),
                icon: "qrc:/icons/suggest-less.svg"
            })
        }

        if (!isStation) {
            list.push({
                id: root.isPinned ? "unpin" : "pin",
                label: pinLabelForKind(kind, root.isPinned),
                icon: "qrc:/icons/pin.svg"
            })
        }
        if (isPinContext) {
            const defAct = (it.default_action || "play").toLowerCase()
            list.push({ id: "pin_action_play", label: Strings.t("Amuseic.Pins.DefaultPlay"), icon: defAct !== "shuffle" ? "qrc:/icons/checkmark.svg" : "qrc:/icons/play.svg" })
            list.push({ id: "pin_action_shuffle", label: Strings.t("Amuseic.Pins.DefaultShuffle"), icon: defAct === "shuffle" ? "qrc:/icons/checkmark.svg" : "qrc:/icons/shuffle.svg" })
            list.push({ id: "move_pin_top", label: Strings.t("Amuseic.ContextMenu.MoveToTop"), icon: "qrc:/icons/chevron.svg" })
        }

        list.push({ id: "sep3", separator: true })

        if ((kind === "library-playlists" || kind === "library-albums") && (it.catalog_id || "").length > 0) {
            list.push({ id: "show_in_apple_music", label: "Show in Apple Music", icon: "qrc:/icons/external-arrow.svg" })
        }
        if (isTrack) {
            list.push({ id: "view_credits", label: Strings.t("ASE.Web.Music.ContextualMenu.ViewCredits"), icon: "qrc:/icons/more.svg" })
        }
        if (!isArtist && (it.album_id || "").length > 0) {
            list.push({ id: "go_album", label: Strings.t("ASE.Web.Music.ContextualMenu.ShowAlbum"), icon: "qrc:/icons/library-albums.svg" })
        }
        if (!isArtist && (it.artist_id || "").length > 0) {
            list.push({ id: "go_artist", label: Strings.t("Amuseic.ContextMenu.GoToArtist"), icon: "qrc:/icons/library-artists.svg" })
        }

        list.push({ id: "share", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.Share"), icon: "qrc:/icons/share.svg" })
        list.push({ id: "copy_link", label: Strings.t("ASE.Web.Music.Shared.ContextualSharing.CopyLink.Label"), icon: "qrc:/icons/link.svg" })
        list.push({ id: "copy_embed", label: Strings.t("ASE.Web.Music.Shared.ContextualSharing.CopyEmbedCode.Label"), icon: "qrc:/icons/link.svg" })
        return list
    }

    function buildSelectionMenuItems(tracks, contextItem) {
        const anyPlayable = tracks.some(t => !(t && t.is_unavailable))
        const anyNotInLib = tracks.some(t => {
            const k = ((t && t.kind) || "").toLowerCase()
            return !(t && t.is_unavailable) && !(t && t.in_library) && k.indexOf("library-") !== 0
        })
        const anyInLib = tracks.some(t => {
            const k = ((t && t.kind) || "").toLowerCase()
            return !!(t && t.in_library) || k.indexOf("library-") === 0
        })
        const anyDownloadable = tracks.some(t => {
            const k = ((t && t.kind) || "").toLowerCase()
            return !(t && t.is_unavailable) && (k === "songs" || k === "library-songs")
        })
        const inPlaylist = !!contextItem && (contextItem.playlist_id || "").startsWith("p.")
        const allFavorited = tracks.every(t => !!(t && t.is_favorited))
        const list = []
        if (anyPlayable) {
            list.push({ id: "play_next", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.PlayNext"), icon: "qrc:/icons/play-next.svg" })
            list.push({ id: "play_later", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.PlayLast"), icon: "qrc:/icons/play-later.svg" })
            list.push({ id: "sep1", separator: true })
        }
        if (anyNotInLib) {
            list.push({ id: "add_library", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.AddToLibrary"), icon: "qrc:/icons/add-to-library.svg" })
        }
        if (anyInLib) {
            list.push({ id: "delete_library", label: Strings.t("ASE.Web.Music.Shared.ContextualMenu.DeleteFromLibrary"), icon: "qrc:/icons/trash.svg" })
        }
        if (inPlaylist) {
            list.push({ id: "remove_from_playlist", label: Strings.t("ASE.Web.Music.ContextualMenu.RemoveFromPlaylist"), icon: "qrc:/icons/trash.svg" })
        }
        list.push({
            id: "add_playlist",
            label: Strings.t("ASE.Web.Music.ContextualMenu.AddToPlaylist"),
            icon: "qrc:/icons/add-to-playlist.svg",
            hasSubMenu: true
        })
        if (anyDownloadable) {
            list.push({
                id: "download_offline",
                label: Strings.t("Amuseic.Offline.DownloadForOffline"),
                icon: "qrc:/icons/download.svg"
            })
        }
        list.push({ id: "sep2", separator: true })
        list.push({
            id: allFavorited ? "unfavorite" : "favorite",
            label: allFavorited ? Strings.t("ASE.Web.Music.Shared.ContextualMenu.Unfavorite") : Strings.t("ASE.Web.Music.Shared.ContextualMenu.Favorite"),
            icon: allFavorited ? "qrc:/icons/unfavorite.svg" : "qrc:/icons/favorite.svg"
        })
        return list
    }

    function pinLabelForKind(kind, pinned) {
        const k = kind.toLowerCase()
        if (k.indexOf("album") !== -1) {
            return Strings.t(pinned ? "ASE.Web.Music.Pins.ContextMenu.Unpin.album" : "ASE.Web.Music.Pins.ContextMenu.Pin.album")
        }
        if (k.indexOf("playlist") !== -1) {
            return Strings.t(pinned ? "ASE.Web.Music.Pins.ContextMenu.Unpin.playlist" : "ASE.Web.Music.Pins.ContextMenu.Pin.playlist")
        }
        if (k.indexOf("artist") !== -1) {
            return Strings.t(pinned ? "ASE.Web.Music.Pins.ContextMenu.Unpin.artist" : "ASE.Web.Music.Pins.ContextMenu.Pin.artist")
        }
        if (k.indexOf("video") !== -1) {
            return Strings.t(pinned ? "ASE.Web.Music.Pins.ContextMenu.Unpin.musicVideo" : "ASE.Web.Music.Pins.ContextMenu.Pin.musicVideo")
        }
        return Strings.t(pinned ? "ASE.Web.Music.Pins.ContextMenu.Unpin.song" : "ASE.Web.Music.Pins.ContextMenu.Pin.song")
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onClicked: root.close()
    }
    WheelHandler {
        acceptedDevices: PointerDevice.AllDevices
        onWheel: (wheel) => { wheel.accepted = true }
    }

    FocusScope {
        id: menuFocusScope
        anchors.fill: parent

        Keys.onEscapePressed: {
            if (root.subMenuOpen) {
                root.subMenuOpen = false
            } else {
                root.close()
            }
        }
        Keys.onDownPressed: {
            for (let i = root.highlightedIndex + 1; i < root.menuItems.length; i++) {
                if (!root.menuItems[i].separator) {
                    root.highlightedIndex = i
                    return
                }
            }
        }
        Keys.onUpPressed: {
            for (let i = root.highlightedIndex - 1; i >= 0; i--) {
                if (!root.menuItems[i].separator) {
                    root.highlightedIndex = i
                    return
                }
            }
        }
        Keys.onRightPressed: {
            if (root.highlightedIndex >= 0 && root.menuItems[root.highlightedIndex] && root.menuItems[root.highlightedIndex].hasSubMenu) {
                root.subMenuOpen = true
            }
        }
        Keys.onLeftPressed: {
            root.subMenuOpen = false
        }
        Keys.onReturnPressed: activateCurrent()
        Keys.onEnterPressed: activateCurrent()

        function activateCurrent() {
            if (root.highlightedIndex < 0 || root.highlightedIndex >= root.menuItems.length) return
            const entry = root.menuItems[root.highlightedIndex]
            if (entry.separator) return
            if (entry.hasSubMenu) {
                root.subMenuOpen = true
                return
            }
            root.actionTriggered(entry.id, root.targetItem, null)
            root.close()
        }

        Rectangle {
            id: menuCard
            width: 244
            height: Math.min(menuCol.implicitHeight + 12, Math.max(120, root.height - root.edgeMargin * 2))
            x: Math.max(root.edgeMargin, Math.min(root.anchorX, root.width - width - root.edgeMargin))
            y: Math.max(root.edgeMargin, Math.min(root.anchorY, root.height - height - root.edgeMargin))
            // @style-prop ContextMenu borderRadius
            radius: 10
            color: "transparent"

            // @style ContextMenu kind=shadow keep-radius
            RectShadow {
                radius: menuCard.radius
                offsetY: 8
                blur: 24
                color: "#44000000"
                hollow: true
            }

            // @style ContextMenu kind=backdrop keep-radius
            GlassBackdrop {
                anchors.fill: parent
                visible: root.visible && !Theme.increasedContrast && root.backdropSource !== null
                sourceItem: root.backdropSource
                live: root.visible && !Theme.increasedContrast && root.backdropSource !== null
                blurStrength: Theme.glassBlurStrength
                saturation: Theme.glassSaturation
                cornerRadius: menuCard.radius
                sourceRect: {
                    const _deps = root.anchorX + root.anchorY + root.width + root.height + menuCard.x + menuCard.y + menuCard.width + menuCard.height
                    if (!root.backdropSource || root.backdropSource.width <= 0 || root.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                    const pt = parent.mapToItem(root.backdropSource, 0, 0)
                    return Qt.rect(pt.x, pt.y, Math.max(1, parent.width), Math.max(1, parent.height))
                }
            }

            // @style ContextMenu keep-radius
            Rectangle {
                anchors.fill: parent
                radius: menuCard.radius
                color: Theme.increasedContrast
                    ? Theme.glassMaterialBackground
                    : (Theme.isDark ? "#c428282a" : "#d8f8f8fa")
                border.width: 1
                border.color: Theme.glassMaterialInnerStroke
            }
            opacity: root.isOpen ? 1.0 : 0.0
            scale: root.isOpen ? 1.0 : 0.96
            transformOrigin: Item.TopLeft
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



            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                hoverEnabled: true
            }

            Flickable {
                id: menuFlick
                anchors.fill: parent
                anchors.margins: 6
                contentWidth: width
                contentHeight: menuCol.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                clip: true

                ColumnLayout {
                    id: menuCol
                    width: parent.width
                    spacing: 2

                    Repeater {
                        model: root.menuItems
                        delegate: Item {
                            id: menuRowItem
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            Layout.preferredHeight: modelData.separator ? 9 : 30

                            Rectangle {
                                visible: !!modelData.separator
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
                                height: 1
                                color: Theme.navigationBorderColor
                            }

                            // @style "ContextMenu > .item" hover="rowMouse.containsMouse || root.highlightedIndex === index"
                            Rectangle {
                                visible: !modelData.separator
                                anchors.fill: parent
                                radius: 6
                                color: (rowMouse.containsMouse || root.highlightedIndex === index)
                                    ? Theme.systemQuinary
                                    : "transparent"

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 10
                                    spacing: 10

                                    SvgIcon {
                                        width: 14
                                        height: 14
                                        iconWidth: 14
                                        iconHeight: 14
                                        source: modelData.icon || ""
                                        iconColor: Theme.systemPrimary
                                        visible: (modelData.icon || "").length > 0
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: modelData.label || ""
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.bodySize
                                        color: Theme.systemPrimary
                                    }

                                    SvgIcon {
                                        visible: !!modelData.hasSubMenu
                                        width: 9
                                        height: 9
                                        iconWidth: 9
                                        iconHeight: 6
                                        rotation: -90
                                        source: "qrc:/icons/chevron.svg"
                                        iconColor: Theme.systemSecondary
                                    }
                                }

                                MouseArea {
                                    id: rowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onEntered: {
                                        root.highlightedIndex = index
                                        if (modelData.hasSubMenu) {
                                            root.subMenuMode = modelData.subMenuMode || "playlist"
                                            root.subMenuAnchorY = menuRowItem.mapToItem(root, 0, 0).y
                                        }
                                        root.subMenuOpen = !!modelData.hasSubMenu
                                    }
                                    onClicked: {
                                        if (modelData.hasSubMenu) {
                                            root.subMenuMode = modelData.subMenuMode || "playlist"
                                            root.subMenuAnchorY = menuRowItem.mapToItem(root, 0, 0).y
                                            root.subMenuOpen = !root.subMenuOpen
                                        } else {
                                            root.actionTriggered(modelData.id, root.targetItem, null)
                                            root.close()
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            id: subMenuCard
            visible: opacity > 0.01
            enabled: root.isOpen && root.subMenuOpen
            opacity: (root.isOpen && root.subMenuOpen) ? 1.0 : 0.0
            scale: (root.isOpen && root.subMenuOpen) ? 1.0 : 0.96
            transformOrigin: Item.TopLeft
            width: 216
            height: Math.min(266, Math.min(subCol.implicitHeight + 12, Math.max(120, root.height - root.edgeMargin * 2)))
            x: (menuCard.x + menuCard.width + width + 6 + root.edgeMargin <= root.width)
                ? (menuCard.x + menuCard.width + 6)
                : Math.max(root.edgeMargin, menuCard.x - width - 6)
            y: Math.max(root.edgeMargin, Math.min((root.subMenuAnchorY > 0 ? root.subMenuAnchorY - 6 : menuCard.y + 88), root.height - height - root.edgeMargin))
            // @style-prop ContextMenu borderRadius
            radius: 10
            color: "transparent"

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

            // @style ContextMenu kind=shadow keep-radius
            RectShadow {
                radius: subMenuCard.radius
                offsetY: 8
                blur: 24
                color: "#44000000"
                hollow: true
            }

            // @style ContextMenu kind=backdrop keep-radius
            GlassBackdrop {
                anchors.fill: parent
                visible: subMenuCard.visible && !Theme.increasedContrast && root.backdropSource !== null
                sourceItem: root.backdropSource
                live: subMenuCard.visible && !Theme.increasedContrast && root.backdropSource !== null
                blurStrength: Theme.glassBlurStrength
                saturation: Theme.glassSaturation
                cornerRadius: subMenuCard.radius
                sourceRect: {
                    const _deps = subMenuCard.x + subMenuCard.y + subMenuCard.width + subMenuCard.height + root.width + root.height
                    if (!root.backdropSource || root.backdropSource.width <= 0 || root.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                    const pt = subMenuCard.mapToItem(root.backdropSource, 0, 0)
                    return Qt.rect(pt.x, pt.y, Math.max(1, subMenuCard.width), Math.max(1, subMenuCard.height))
                }
            }

            // @style ContextMenu keep-radius
            Rectangle {
                anchors.fill: parent
                radius: subMenuCard.radius
                color: Theme.increasedContrast
                    ? Theme.glassMaterialBackground
                    : (Theme.isDark ? "#c428282a" : "#d8f8f8fa")
                border.width: 1
                border.color: Theme.glassMaterialInnerStroke
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                hoverEnabled: true
            }

            Flickable {
                anchors.fill: parent
                anchors.margins: 6
                contentWidth: width
                contentHeight: subCol.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                clip: true

                ColumnLayout {
                    id: subCol
                    width: parent.width
                    spacing: 2

                    Rectangle {
                        visible: root.isAuthenticated && root.subMenuMode === "playlist"
                        Layout.fillWidth: true
                        height: 30
                        radius: 6
                        color: newPlMouse.containsMouse ? Theme.systemQuinary : "transparent"

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            spacing: 8

                            SvgIcon {
                                width: 14
                                height: 14
                                iconWidth: 14
                                iconHeight: 14
                                source: "qrc:/icons/add-to-playlist.svg"
                                iconColor: Theme.systemRed
                            }

                            Text {
                                Layout.fillWidth: true
                                text: Strings.t("ASE.Web.Music.ContextualMenu.NewPlaylist")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.bodySize
                                font.weight: Font.Medium
                                color: Theme.systemRed
                            }
                        }

                        MouseArea {
                            id: newPlMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                root.actionTriggered("new_playlist", root.targetItem, null)
                                root.close()
                            }
                        }
                    }

                    Rectangle {
                        visible: root.isAuthenticated && root.subMenuMode === "playlist" && root.userPlaylists.length > 0
                        Layout.fillWidth: true
                        Layout.leftMargin: 8
                        Layout.rightMargin: 8
                        height: 1
                        color: Theme.navigationBorderColor
                    }

                    Rectangle {
                        visible: root.isAuthenticated && root.subMenuMode === "folder"
                        Layout.fillWidth: true
                        height: 30
                        radius: 6
                        color: rootFolderMouse.containsMouse ? Theme.systemQuinary : "transparent"

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            spacing: 8

                            SvgIcon {
                                width: 14
                                height: 14
                                iconWidth: 14
                                iconHeight: 14
                                source: "qrc:/icons/library-all-playlists.svg"
                                iconColor: Theme.systemPrimary
                            }

                            Text {
                                Layout.fillWidth: true
                                text: Strings.t("ASE.Web.Music.AllPlaylists.Pageheader")
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.bodySize
                                color: Theme.systemPrimary
                            }
                        }

                        MouseArea {
                            id: rootFolderMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                root.actionTriggered("move_to_folder", root.targetItem, { id: "p.playlistsroot", title: Strings.t("ASE.Web.Music.AllPlaylists.Pageheader") })
                                root.close()
                            }
                        }
                    }

                    Repeater {
                        model: root.isAuthenticated && root.subMenuMode === "folder" ? root.userPlaylists.filter(p => !!p.is_folder) : []
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            height: 30
                            radius: 6
                            color: folderPickMouse.containsMouse ? Theme.systemQuinary : "transparent"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                spacing: 8

                                SvgIcon {
                                    width: 14
                                    height: 14
                                    iconWidth: 14
                                    iconHeight: 14
                                    source: "qrc:/icons/folder.svg"
                                    iconColor: Theme.systemSecondary
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: modelData.title || ""
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.bodySize
                                    color: Theme.systemPrimary
                                }
                            }

                            MouseArea {
                                id: folderPickMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: {
                                    root.actionTriggered("move_to_folder", root.targetItem, modelData)
                                    root.close()
                                }
                            }
                        }
                    }

                    Text {
                        visible: (!root.isAuthenticated || root.userPlaylists.length === 0) && root.subMenuMode === "playlist"
                        Layout.fillWidth: true
                        Layout.margins: 8
                        text: root.isAuthenticated
                            ? "No library playlists yet"
                            : "Sign in to add to playlists"
                        wrapMode: Text.WordWrap
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        color: Theme.systemSecondary
                    }

                    Repeater {
                        model: root.isAuthenticated && root.subMenuMode === "playlist" ? root.userPlaylists.filter(p => !p.is_folder) : []
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            height: 30
                            radius: 6
                            color: plMouse.containsMouse ? Theme.systemQuinary : "transparent"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                spacing: 8

                                SvgIcon {
                                    width: 14
                                    height: 14
                                    iconWidth: 14
                                    iconHeight: 14
                                    source: "qrc:/icons/library-all-playlists.svg"
                                    iconColor: Theme.systemBlue
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: modelData.title || Strings.t("ASE.Web.Music.IXDisplayableKind.playlist.one")
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.bodySize
                                    color: Theme.systemPrimary
                                }
                            }

                            MouseArea {
                                id: plMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: {
                                    root.actionTriggered("add_to_playlist", root.targetItem, modelData)
                                    root.close()
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
