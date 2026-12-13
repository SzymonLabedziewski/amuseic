import QtQuick
import QtQuick.Layouts
import "../../singletons"

// @slot SettingsAdvancedSection modal=modal
ColumnLayout {
    required property var modal
    visible: modal.activeSection === "advanced"
    Layout.fillWidth: true
    spacing: 10

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Advanced.StorageAndCache") }

    SettingsInsetGroup {
        SettingsButtonRow {
            title: Strings.t("Amuseic.Settings.Advanced.ResetArtworkCache")
            subtitle: modal.cacheFeedback.length > 0
                ? modal.cacheFeedback
                : Strings.t("Amuseic.Settings.Advanced.ResetArtworkCacheDesc")
            buttonText: Strings.t("Amuseic.Settings.Advanced.ResetCache")
            onTriggered: {
                modal.clearCacheRequested()
                modal.cacheFeedback = Strings.t("Amuseic.Settings.Advanced.ArtworkCacheCleared")
            }
        }
        SettingsRowSep { visible: modal.singAvailable }
        SettingsButtonRow {
            visible: modal.singAvailable
            title: Strings.t("Amuseic.Settings.Advanced.SingModelCache")
            subtitle: Strings.t("Amuseic.Settings.Advanced.SingModelCacheDesc")
            buttonText: Strings.t("Amuseic.Settings.Advanced.RemoveCache")
            onTriggered: modal.disableSingRequested(true)
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Advanced.SongCacheSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Advanced.SongCacheEnable")
            subtitle: Strings.t("Amuseic.Settings.Advanced.SongCacheEnableDesc")
            checked: Theme.songCacheEnabled
            onToggled: (v) => modal.songCacheSettingsChanged(v, Theme.songCacheMaxMb)
        }
        SettingsRowSep {}
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.Advanced.SongCacheLimit")
            subtitle: Strings.t("Amuseic.Settings.Advanced.SongCacheLimitDesc")
            currentValue: String(Theme.songCacheMaxMb)
            options: [
                { value: "256", label: "256 MB" },
                { value: "512", label: "512 MB" },
                { value: "1024", label: "1 GB" },
                { value: "2048", label: "2 GB" },
                { value: "5120", label: "5 GB" }
            ]
            onOptionSelected: (v) => modal.songCacheSettingsChanged(Theme.songCacheEnabled, parseInt(v) || 512)
        }
        SettingsRowSep {}
        SettingsButtonRow {
            title: Strings.t("Amuseic.Settings.Advanced.ClearSongCache")
            subtitle: (modal.offlineStats.cache_track_count || 0) + " " + Strings.t("Amuseic.Offline.SongsUnit") + " · " + modal.formatBytes(modal.offlineStats.cache_used_bytes || 0)
            buttonText: Strings.t("Amuseic.Settings.Advanced.ClearCacheBtn")
            onTriggered: modal.clearSongCacheRequested()
        }
    }

    SettingsSectionTitle {
        visible: Qt.platform.os === "osx"
        text: Strings.t("Amuseic.Settings.Advanced.MediaKeysSection")
        topGap: 6
    }

    SettingsInsetGroup {
        visible: Qt.platform.os === "osx"
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Advanced.CaptureMediaKeys")
            subtitle: Strings.t("Amuseic.Settings.Advanced.CaptureMediaKeysDesc")
            checked: Theme.captureMediaKeys
            onToggled: (v) => Theme.captureMediaKeys = v
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Advanced.OfflineDownloadsSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsButtonRow {
            title: Strings.t("Amuseic.Settings.Advanced.OfflineStatusTitle")
            subtitle: {
                const count = modal.offlineStats.offline_track_count || 0
                const used = modal.formatBytes(modal.offlineStats.offline_used_bytes || 0)
                const days = (typeof modal.offlineStats.days_remaining === "number") ? modal.offlineStats.days_remaining : 30
                const base = count + " " + Strings.t("Amuseic.Offline.SongsUnit") + " · " + used + " · " + days + "d / 30d"
                return modal.offlineStatusMessage.length > 0 ? (base + " — " + modal.offlineStatusMessage) : base
            }
            buttonText: Strings.t("Amuseic.Settings.Advanced.VerifyOnlineBtn")
            onTriggered: modal.verifyOfflineLeaseRequested()
        }
        SettingsRowSep { visible: (modal.offlineStats.offline_track_count || 0) > 0 }
        SettingsButtonRow {
            visible: (modal.offlineStats.offline_track_count || 0) > 0
            title: Strings.t("Amuseic.Settings.Advanced.RemoveAllDownloads")
            subtitle: Strings.t("Amuseic.Settings.Advanced.RemoveAllDownloadsDesc")
            buttonText: Strings.t("Amuseic.Settings.Advanced.RemoveAllBtn")
            onTriggered: modal.clearAllOfflineDownloadsRequested()
        }
    }

    SettingsSectionTitle { text: Strings.t("Reset"); topGap: 6 }

    SettingsInsetGroup {
        SettingsButtonRow {
            title: Strings.t("Amuseic.Settings.Advanced.ResetAllPreferences")
            subtitle: Strings.t("Amuseic.Settings.Advanced.ResetAllPreferencesDesc")
            buttonText: Strings.t("Amuseic.Settings.Advanced.ResetDefaults")
            onTriggered: Theme.resetDefaults()
        }
    }
}
