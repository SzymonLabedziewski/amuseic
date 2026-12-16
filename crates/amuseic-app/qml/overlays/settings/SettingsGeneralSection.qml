import QtQuick
import QtQuick.Layouts
import "../../singletons"

// @slot SettingsGeneralSection modal=modal
ColumnLayout {
    required property var modal
    visible: modal.activeSection === "general"
    Layout.fillWidth: true
    spacing: 10

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.General.AccountAndRegion") }

    SettingsInsetGroup {
        id: accountGroup
        property string pendingAction: ""

        Connections {
            target: modal
            function onIsOpenChanged() {
                if (!modal.isOpen) accountGroup.pendingAction = ""
            }
        }

        SettingsButtonRow {
            title: Strings.t("Amuseic.Settings.General.AppleAccountAndDrm")
            subtitle: {
                if (!modal.isAuthenticated) return Strings.t("Amuseic.Settings.General.NotSignedIn")
                const mode = modal.appleStoreSignedIn
                    ? Strings.t("Amuseic.Settings.General.LoggedInAndroid")
                    : Strings.t("Amuseic.Settings.General.LoggedInWeb")
                return modal.userDisplayName.length > 0 ? (modal.userDisplayName + " · " + mode) : mode
            }
            buttonText: Strings.t("Amuseic.Settings.General.Manage")
            onTriggered: {
                accountGroup.pendingAction = ""
                modal.close()
                modal.openAccountRequested()
            }
        }
        SettingsRowSep {}
        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 10
            Layout.bottomMargin: 10
            spacing: 8

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.General.DeviceAuthorization")
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    color: Theme.systemPrimary
                }

                Text {
                    Layout.fillWidth: true
                    text: {
                        if (modal.appleStoreSignedIn)
                            return Strings.t("Amuseic.Settings.General.DeviceAuthorizedDesc")
                        if (modal.appleStoreStatus.length > 0
                                && modal.appleStoreStatus !== "Not signed in"
                                && !modal.appleStoreStatus.startsWith("Signed in"))
                            return modal.appleStoreStatus
                        if (modal.appleStoreHasDevice)
                            return Strings.t("Amuseic.Settings.General.DeviceSignedOutSavedDesc")
                        return Strings.t("Amuseic.Settings.General.DeviceWebOnlyDesc")
                    }
                    wrapMode: Text.Wrap
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.systemTertiary
                }
            }

            Rectangle {
                visible: modal.appleStoreDeviceLimit
                Layout.fillWidth: true
                implicitHeight: limitTxt.implicitHeight + 14
                radius: 7
                color: Theme.isDark ? "#28ff453a" : "#1aff3b30"
                border.width: 1
                border.color: Theme.destructiveColor

                Text {
                    id: limitTxt
                    anchors.fill: parent
                    anchors.margins: 7
                    text: Strings.t("Amuseic.Settings.General.DeviceLimitBanner")
                    wrapMode: Text.Wrap
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.destructiveColor
                }
            }

            Flow {
                visible: accountGroup.pendingAction === ""
                Layout.fillWidth: true
                spacing: 8

                AccountActionPill {
                    visible: modal.appleStoreSignedIn
                    label: Strings.t("Amuseic.Settings.General.SignOutDevice")
                    onClicked: accountGroup.pendingAction = "sign_out"
                }

                AccountActionPill {
                    visible: modal.appleStoreSignedIn || modal.appleStoreHasDevice
                    label: Strings.t("Amuseic.Settings.General.DeauthorizeResetDevice")
                    destructive: true
                    onClicked: accountGroup.pendingAction = "deauthorize"
                }

                AccountActionPill {
                    label: Strings.t("Amuseic.Settings.General.ManageDevices")
                    onClicked: accountGroup.pendingAction = "manage_devices"
                }
            }

            Rectangle {
                visible: accountGroup.pendingAction !== ""
                Layout.fillWidth: true
                implicitHeight: confirmCol.implicitHeight + 16
                radius: 8
                color: accountGroup.pendingAction === "manage_devices"
                    ? (Theme.isDark ? "#14ffffff" : "#0a000000")
                    : (Theme.isDark ? "#20ff453a" : "#12ff3b30")
                border.width: 1
                border.color: accountGroup.pendingAction === "manage_devices"
                    ? (Theme.isDark ? "#22ffffff" : "#18000000")
                    : (Theme.isDark ? "#44ff453a" : "#33ff3b30")

                ColumnLayout {
                    id: confirmCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 8
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: accountGroup.pendingAction === "manage_devices"
                            ? Theme.systemSecondary
                            : Theme.destructiveColor
                        text: {
                            if (accountGroup.pendingAction === "sign_out")
                                return Strings.t("Amuseic.Settings.General.ConfirmSignOutDevicePrompt")
                            if (accountGroup.pendingAction === "deauthorize")
                                return Strings.t("Amuseic.Settings.General.ConfirmDeauthorizePrompt")
                            if (accountGroup.pendingAction === "manage_devices")
                                return Strings.t("Amuseic.Settings.General.ConfirmManageDevicesPrompt")
                            return ""
                        }
                    }

                    RowLayout {
                        spacing: 8

                        AccountActionPill {
                            label: {
                                if (accountGroup.pendingAction === "sign_out")
                                    return Strings.t("Amuseic.Settings.General.ConfirmSignOutDeviceBtn")
                                if (accountGroup.pendingAction === "deauthorize")
                                    return Strings.t("Amuseic.Settings.General.ConfirmDeauthorizeBtn")
                                return Strings.t("Amuseic.Settings.General.ConfirmManageDevicesBtn")
                            }
                            destructive: accountGroup.pendingAction !== "manage_devices"
                            onClicked: {
                                const act = accountGroup.pendingAction
                                accountGroup.pendingAction = ""
                                if (act === "sign_out") modal.appleStoreSignOutRequested()
                                else if (act === "deauthorize") modal.appleStoreDeauthorizeRequested()
                                else if (act === "manage_devices") modal.appleStoreManageDevicesRequested()
                            }
                        }

                        AccountActionPill {
                            label: Strings.t("ASE.Web.Music.Cancel")
                            onClicked: accountGroup.pendingAction = ""
                        }
                    }
                }
            }
        }
        SettingsRowSep {}
        SettingsButtonRow {
            title: Strings.t("Amuseic.Settings.General.StorefrontAndRegion")
            subtitle: modal.currentStorefront.toUpperCase() + " · " + modal.currentLanguage
            buttonText: Strings.t("Amuseic.Settings.General.Change")
            onTriggered: {
                modal.close()
                modal.openLocaleRequested()
            }
        }
        SettingsRowSep {}
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.General.Language")
            currentValue: Theme.appLanguage
            options: Strings.availableLanguages()
            onOptionSelected: (val) => Theme.appLanguage = val
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.General.Startup"); topGap: 6 }

    SettingsInsetGroup {
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.General.StartTab")
            subtitle: Strings.t("Amuseic.Settings.General.StartTabDesc")
            currentValue: Theme.startupRoute
            options: [
                { value: "/home", label: Strings.t("ASE.Web.Music.Home.Pageheader") },
                { value: "/library/recently-added", label: Strings.t("ASE.Web.Music.SideBar.RecentlyAdded") },
                { value: "/library/songs", label: Strings.t("ASE.Web.Music.SideBar.Songs") },
                { value: "/library/albums", label: Strings.t("ASE.Web.Music.SideBar.Album") },
                { value: "/library/artist/all", label: Strings.t("ASE.Web.Music.SideBar.Artists") },
                { value: "/new", label: Strings.t("ASE.Web.Music.New.Pageheader") },
                { value: "/radio", label: Strings.t("ASE.Web.Music.Radio.Pageheader") },
                { value: "/search", label: Strings.t("ASE.Web.Music.Search.Pageheader") }
            ]
            onOptionSelected: (v) => Theme.startupRoute = v
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.General.LibraryAndHistory"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.General.UseListeningHistory")
            subtitle: Strings.t("Amuseic.Settings.General.UseListeningHistoryDesc")
            checked: Theme.useListeningHistory
            onToggled: (v) => Theme.useListeningHistory = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.General.AddPlaylistSongs")
            subtitle: Strings.t("Amuseic.Settings.General.AddPlaylistSongsDesc")
            checked: Theme.libraryAddPlaylistSongs
            onToggled: (v) => Theme.libraryAddPlaylistSongs = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.General.AddFavoriteSongs")
            subtitle: Strings.t("Amuseic.Settings.General.AddFavoriteSongsDesc")
            checked: Theme.libraryAddFavoriteSongs
            onToggled: (v) => Theme.libraryAddFavoriteSongs = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.General.DownloadPins")
            subtitle: Strings.t("Amuseic.Settings.General.DownloadPinsDesc")
            checked: Theme.downloadPinsEnabled
            onToggled: (v) => Theme.downloadPinsEnabled = v
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.General.ContentRestrictions"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.General.AllowExplicitContent")
            subtitle: Strings.t("Amuseic.Settings.General.AllowExplicitContentDesc")
            checked: Theme.allowExplicitContent
            onToggled: (v) => Theme.allowExplicitContent = v
        }
    }

    SettingsSectionTitle {
        visible: modal.isAuthenticated
        text: Strings.t("Amuseic.Settings.Notifications.SectionTitle")
        topGap: 6
    }

    SettingsInsetGroup {
        visible: modal.isAuthenticated
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Notifications.ArtistsAndShows")
            subtitle: Strings.t("Amuseic.Settings.Notifications.ArtistsAndShowsDesc")
            checked: Theme.notifyArtistsAndShows
            onToggled: (v) => {
                Theme.notifyArtistsAndShows = v
                modal.notificationSettingsChanged(Theme.notifyArtistsAndShows, Theme.notifyFriends)
            }
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Notifications.Friends")
            subtitle: Strings.t("Amuseic.Settings.Notifications.FriendsDesc")
            checked: Theme.notifyFriends
            onToggled: (v) => {
                Theme.notifyFriends = v
                modal.notificationSettingsChanged(Theme.notifyArtistsAndShows, Theme.notifyFriends)
            }
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.General.WindowAndAccessibility"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.General.MiniPlayerOnTop")
            checked: Theme.miniPlayerOnTop
            onToggled: (v) => Theme.miniPlayerOnTop = v
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.General.CastingAndTv"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            enabled: modal.castFfmpegAvailable
            opacity: modal.castFfmpegAvailable ? 1.0 : 0.52
            title: Strings.t("Amuseic.Settings.General.CastTvVisuals")
            subtitle: Strings.t(modal.castFfmpegAvailable
                ? "Amuseic.Settings.General.CastTvVisualsDesc"
                : "Amuseic.Settings.General.CastTvVisualsRequiresFfmpeg")
            checked: modal.castFfmpegAvailable && Theme.castTvVisuals
            onToggled: (v) => { if (modal.castFfmpegAvailable) Theme.castTvVisuals = v }
        }
        SettingsRowSep { visible: modal.castFfmpegAvailable && Theme.castTvVisuals }
        SettingsPopupSelectRow {
            visible: modal.castFfmpegAvailable && Theme.castTvVisuals
            title: Strings.t("Amuseic.Settings.General.CastTvQuality")
            subtitle: Strings.t("Amuseic.Settings.General.CastTvQualityDesc")
            currentValue: Theme.castTvPreset
            options: [
                { value: "1080p60", label: Strings.t("Amuseic.Settings.General.CastTvQuality1080p60") },
                { value: "1080p30", label: Strings.t("Amuseic.Settings.General.CastTvQuality1080p30") },
                { value: "720p60", label: Strings.t("Amuseic.Settings.General.CastTvQuality720p60") },
                { value: "720p30", label: Strings.t("Amuseic.Settings.General.CastTvQuality720p30") }
            ]
            onOptionSelected: (val) => Theme.castTvPreset = val
        }
        SettingsRowSep { visible: modal.castFfmpegAvailable && Theme.castTvVisuals }
        SettingsInlineSliderRow {
            visible: modal.castFfmpegAvailable && Theme.castTvVisuals
            title: Strings.t("Amuseic.Settings.General.CastTvBitrate")
            value: Theme.castTvBitrateKbps
            from: 2500
            to: 16000
            stepSize: 500
            valueText: Strings.t("Amuseic.Settings.General.CastTvBitrateValue", { mbps: (Theme.castTvBitrateKbps / 1000.0).toFixed(1) })
            onMovedValue: (v) => Theme.castTvBitrateKbps = Math.max(2500, Math.min(16000, Math.round(v / 500) * 500))
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.General.CastLocalScreen")
            subtitle: Strings.t("Amuseic.Settings.General.CastLocalScreenDesc")
            checked: Theme.castLocalScreen
            onToggled: (v) => Theme.castLocalScreen = v
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.General.KeyboardShortcuts"); topGap: 6 }

    SettingsInsetGroup {
        ShortcutRow { label: Strings.t("Amuseic.Settings.General.ShortcutPlayPause"); keys: "Space" }
        SettingsRowSep {}
        ShortcutRow { label: Strings.t("Amuseic.Settings.General.ShortcutLyrics"); keys: "L" }
        SettingsRowSep {}
        ShortcutRow { label: Strings.t("Amuseic.Settings.General.ShortcutQueue"); keys: "Q" }
        SettingsRowSep {}
        ShortcutRow { label: Strings.t("Amuseic.Settings.General.ShortcutFullscreen"); keys: "F" }
        SettingsRowSep {}
        ShortcutRow { label: Strings.t("ASE.Web.Platform.Shared.AccountMenu.Settings"); keys: "⌘ ," }
    }

    component ShortcutRow: RowLayout {
        property string label: ""
        property string keys: ""
        Layout.fillWidth: true
        Layout.leftMargin: 14
        Layout.rightMargin: 14
        Layout.topMargin: 8
        Layout.bottomMargin: 8

        Text {
            Layout.fillWidth: true
            text: label
            font.family: Typography.fontFamily
            font.pixelSize: 13
            color: Theme.systemPrimary
        }

        Rectangle {
            Layout.preferredWidth: Math.max(26, keyTxt.implicitWidth + 14)
            Layout.preferredHeight: 22
            radius: 5
            color: Theme.isDark ? "#18ffffff" : "#0e000000"
            border.width: 1
            border.color: Theme.isDark ? "#16ffffff" : "#12000000"

            Text {
                id: keyTxt
                anchors.centerIn: parent
                text: keys
                font.family: Typography.fontFamily
                font.pixelSize: 11
                font.weight: Font.Medium
                color: Theme.systemSecondary
            }
        }
    }

    component AccountActionPill: Rectangle {
        property string label: ""
        property bool destructive: false
        signal clicked()

        width: pillTxt.implicitWidth + 20
        height: 26
        radius: 6
        color: destructive
            ? (pillMouse.containsMouse ? (Theme.isDark ? "#38ff453a" : "#26ff3b30") : (Theme.isDark ? "#22ff453a" : "#14ff3b30"))
            : (pillMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary)
        border.width: 1
        border.color: destructive
            ? (Theme.isDark ? "#44ff453a" : "#33ff3b30")
            : (Theme.isDark ? "#16ffffff" : "#12000000")

        Text {
            id: pillTxt
            anchors.centerIn: parent
            text: label
            font.family: Typography.fontFamily
            font.pixelSize: 12
            font.weight: Font.Medium
            color: destructive ? Theme.destructiveColor : Theme.systemPrimary
        }

        MouseArea {
            id: pillMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: parent.clicked()
        }
    }
}
