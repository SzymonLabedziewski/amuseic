import QtQuick
import QtQuick.Controls.Basic as Basic
import QtQuick.Layouts
import "../../singletons"
import "../../components"

// @slot SettingsIntegrationsSection modal=integrationsCol.modal
ColumnLayout {
    id: integrationsCol
    required property var modal
    visible: modal.activeSection === "integrations"
    Layout.fillWidth: true
    spacing: 10

    function previewLine(tpl) {
        const t = modal.currentTrackTitle.length > 0 ? modal.currentTrackTitle : "Blinding Lights"
        const a = modal.currentTrackArtist.length > 0 ? modal.currentTrackArtist : "The Weeknd"
        const alb = modal.currentTrackAlbum.length > 0 ? modal.currentTrackAlbum : "After Hours"
        return (tpl || "").replace(/\{title\}/g, t).replace(/\{artist\}/g, a).replace(/\{album\}/g, alb)
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Integrations.DiscordSection") }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Integrations.DiscordEnable")
            subtitle: Strings.t("Amuseic.Settings.Integrations.StatusLabel", { status: modal.discordRpcStatus })
            checked: Theme.discordRpcEnabled
            onToggled: (v) => {
                Theme.discordRpcEnabled = v
                modal.integrationsChanged()
            }
        }

        SettingsRowSep { visible: Theme.discordRpcEnabled }

        Item {
            visible: Theme.discordRpcEnabled
            Layout.fillWidth: true
            implicitHeight: rpcPreviewBox.implicitHeight + 20

            Rectangle {
                id: rpcPreviewBox
                anchors.fill: parent
                anchors.margins: 10
                implicitHeight: rpcPrevRow.implicitHeight + 20
                radius: 10
                color: Theme.isDark ? "#232428" : "#f2f3f5"
                border.width: 1
                border.color: Theme.glassMaterialInnerStroke

                RowLayout {
                    id: rpcPrevRow
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 12

                    ArtworkImage {
                        visible: Theme.discordShowArtwork
                        Layout.preferredWidth: 52
                        Layout.preferredHeight: 52
                        cornerRadius: 8
                        sourceUrl: modal.currentTrackArtwork
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Text {
                            text: (Theme.discordActivityType === 0 ? "PLAYING " : "LISTENING TO ") + "AMuseic"
                            font.family: Typography.fontFamily
                            font.pixelSize: 10
                            font.weight: Font.Bold
                            color: Theme.systemSecondary
                        }

                        Text {
                            Layout.fillWidth: true
                            text: integrationsCol.previewLine(Theme.discordDetailsFormat)
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: Theme.systemPrimary
                        }

                        Text {
                            Layout.fillWidth: true
                            text: integrationsCol.previewLine(Theme.discordStateFormat)
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            color: Theme.systemSecondary
                        }
                    }
                }
            }
        }

        SettingsRowSep { visible: Theme.discordRpcEnabled }

        SettingsSwitchRow {
            visible: Theme.discordRpcEnabled
            title: Strings.t("Amuseic.Settings.Integrations.DiscordShowArtwork")
            checked: Theme.discordShowArtwork
            onToggled: (v) => { Theme.discordShowArtwork = v; modal.integrationsChanged() }
        }
        SettingsRowSep { visible: Theme.discordRpcEnabled }
        SettingsSwitchRow {
            visible: Theme.discordRpcEnabled
            title: Strings.t("Amuseic.Settings.Integrations.DiscordShowTimestamps")
            checked: Theme.discordShowTimestamps
            onToggled: (v) => { Theme.discordShowTimestamps = v; modal.integrationsChanged() }
        }
        SettingsRowSep { visible: Theme.discordRpcEnabled }
        SettingsSwitchRow {
            visible: Theme.discordRpcEnabled
            title: Strings.t("Amuseic.Settings.Integrations.DiscordShowButton")
            checked: Theme.discordShowButton
            onToggled: (v) => { Theme.discordShowButton = v; modal.integrationsChanged() }
        }
        SettingsRowSep { visible: Theme.discordRpcEnabled }
        SettingsSwitchRow {
            visible: Theme.discordRpcEnabled
            title: Strings.t("Amuseic.Settings.Integrations.DiscordShowWhenPaused")
            checked: Theme.discordShowWhenPaused
            onToggled: (v) => { Theme.discordShowWhenPaused = v; modal.integrationsChanged() }
        }

        SettingsRowSep { visible: Theme.discordRpcEnabled }

        SettingsExpandRow {
            visible: Theme.discordRpcEnabled
            title: Strings.t("Amuseic.Settings.Integrations.DiscordCustomizeSection")
            expanded: modal.discordAdvancedExpanded
            onToggled: modal.discordAdvancedExpanded = !modal.discordAdvancedExpanded
        }

        SettingsRowSep { visible: Theme.discordRpcEnabled && modal.discordAdvancedExpanded }

        ColumnLayout {
            visible: Theme.discordRpcEnabled && modal.discordAdvancedExpanded
            Layout.fillWidth: true
            Layout.margins: 14
            spacing: 10

            Text {
                text: Strings.t("Amuseic.Settings.Integrations.DiscordVariablesHint")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.caption1Size
                color: Theme.systemTertiary
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: Strings.t("Amuseic.Settings.Integrations.DiscordDetailsLine")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.Medium
                    color: Theme.systemSecondary
                }
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.discordDetailsFormat
                    placeholderText: "{title}"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: {
                        Theme.discordDetailsFormat = text
                        modal.integrationsChanged()
                    }
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: Strings.t("Amuseic.Settings.Integrations.DiscordStateLine")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.Medium
                    color: Theme.systemSecondary
                }
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.discordStateFormat
                    placeholderText: "{artist}"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: {
                        Theme.discordStateFormat = text
                        modal.integrationsChanged()
                    }
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: Strings.t("Amuseic.Settings.Integrations.DiscordArtworkTooltip")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.Medium
                    color: Theme.systemSecondary
                }
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.discordLargeTextFormat
                    placeholderText: "{album}"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: {
                        Theme.discordLargeTextFormat = text
                        modal.integrationsChanged()
                    }
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Integrations.DiscordActivityType")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                }
                Repeater {
                    model: [
                        { id: 2, label: Strings.t("Amuseic.Settings.Integrations.DiscordListening") },
                        { id: 0, label: Strings.t("Amuseic.Settings.Integrations.DiscordPlaying") }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool sel: Theme.discordActivityType === modelData.id
                        width: actTxt.implicitWidth + 20
                        height: 26
                        radius: 13
                        color: sel ? Theme.accentColor : Theme.systemQuinary
                        Text {
                            id: actTxt
                            anchors.centerIn: parent
                            text: modelData.label
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            font.weight: sel ? Font.DemiBold : Font.Medium
                            color: sel ? "#ffffff" : Theme.systemPrimary
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Theme.discordActivityType = modelData.id
                                modal.integrationsChanged()
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: Strings.t("Amuseic.Settings.Integrations.DiscordCustomAppId")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.Medium
                    color: Theme.systemSecondary
                }
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.discordClientId
                    placeholderText: Strings.t("Amuseic.Settings.Integrations.DiscordCustomAppIdPlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: {
                        Theme.discordClientId = text
                        modal.integrationsChanged()
                    }
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Integrations.LastfmSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Integrations.LastfmEnable")
            subtitle: Strings.t("Amuseic.Settings.Integrations.StatusLabel", { status: modal.lastfmStatus })
            checked: Theme.lastfmEnabled
            onToggled: (v) => {
                Theme.lastfmEnabled = v
                modal.integrationsChanged()
            }
        }

        SettingsRowSep { visible: Theme.lastfmEnabled }

        ColumnLayout {
            visible: Theme.lastfmEnabled
            Layout.fillWidth: true
            Layout.margins: 14
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: Strings.t("Amuseic.Settings.Integrations.LastfmApiKey")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.Medium
                    color: Theme.systemSecondary
                }
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.lastfmApiKey
                    placeholderText: Strings.t("Amuseic.Settings.Integrations.LastfmApiKeyPlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: {
                        Theme.lastfmApiKey = text
                        modal.integrationsChanged()
                    }
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: Strings.t("Amuseic.Settings.Integrations.LastfmSharedSecret")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.Medium
                    color: Theme.systemSecondary
                }
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.lastfmApiSecret
                    echoMode: TextInput.Password
                    placeholderText: Strings.t("Amuseic.Settings.Integrations.LastfmSharedSecretPlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: {
                        Theme.lastfmApiSecret = text
                        modal.integrationsChanged()
                    }
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    visible: Theme.lastfmSessionKey.length === 0
                    width: lfmConnTxt.implicitWidth + 24
                    height: 30
                    radius: 15
                    color: Theme.systemRed
                    Text {
                        id: lfmConnTxt
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Settings.Integrations.LastfmConnect")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.subheadSize
                        font.weight: Font.DemiBold
                        color: "#ffffff"
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.startLastfmAuthRequested(Theme.lastfmApiKey, Theme.lastfmApiSecret)
                    }
                }

                Rectangle {
                    visible: modal.lastfmPendingToken.length > 0 && Theme.lastfmSessionKey.length === 0
                    width: lfmDoneTxt.implicitWidth + 24
                    height: 30
                    radius: 15
                    color: Theme.accentColor
                    Text {
                        id: lfmDoneTxt
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Settings.Integrations.LastfmCompleteAuth")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.subheadSize
                        font.weight: Font.DemiBold
                        color: "#ffffff"
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.completeLastfmAuthRequested(Theme.lastfmApiKey, Theme.lastfmApiSecret, modal.lastfmPendingToken)
                    }
                }

                Rectangle {
                    visible: Theme.lastfmSessionKey.length > 0
                    width: lfmDiscTxt.implicitWidth + 24
                    height: 30
                    radius: 15
                    color: Theme.systemQuinary
                    Text {
                        id: lfmDiscTxt
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Settings.Integrations.LastfmDisconnect") + (Theme.lastfmUsername.length > 0 ? (" (" + Theme.lastfmUsername + ")") : "")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.subheadSize
                        font.weight: Font.Medium
                        color: Theme.destructiveColor
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.disconnectLastfmRequested()
                    }
                }

                Item { Layout.fillWidth: true }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Integrations.LastfmThreshold")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                }
                Repeater {
                    model: [50, 75, 90]
                    delegate: Rectangle {
                        required property int modelData
                        readonly property bool sel: Theme.lastfmScrobblePercent === modelData
                        width: 48
                        height: 26
                        radius: 13
                        color: sel ? Theme.accentColor : Theme.systemQuinary
                        Text {
                            anchors.centerIn: parent
                            text: modelData + "%"
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            font.weight: sel ? Font.DemiBold : Font.Medium
                            color: sel ? "#ffffff" : Theme.systemPrimary
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Theme.lastfmScrobblePercent = modelData
                                modal.integrationsChanged()
                            }
                        }
                    }
                }
            }
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Integrations.ListenbrainzSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Integrations.ListenbrainzEnable")
            subtitle: Strings.t("Amuseic.Settings.Integrations.StatusLabel", { status: modal.listenbrainzStatus })
            checked: Theme.listenbrainzEnabled
            onToggled: (v) => {
                Theme.listenbrainzEnabled = v
                modal.integrationsChanged()
            }
        }

        SettingsRowSep { visible: Theme.listenbrainzEnabled }

        ColumnLayout {
            visible: Theme.listenbrainzEnabled
            Layout.fillWidth: true
            Layout.margins: 14
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    text: Strings.t("Amuseic.Settings.Integrations.ListenbrainzToken")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.subheadSize
                    font.weight: Font.Medium
                    color: Theme.systemSecondary
                }
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.listenbrainzToken
                    echoMode: TextInput.Password
                    placeholderText: Strings.t("Amuseic.Settings.Integrations.ListenbrainzTokenPlaceholder")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: {
                        Theme.listenbrainzToken = text
                        Theme.listenbrainzUsername = ""
                        modal.integrationsChanged()
                    }
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    visible: Theme.listenbrainzToken.trim().length > 0
                    width: lbVerifyTxt.implicitWidth + 24
                    height: 30
                    radius: 15
                    color: Theme.accentColor
                    Text {
                        id: lbVerifyTxt
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Settings.Integrations.ListenbrainzVerify")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.subheadSize
                        font.weight: Font.DemiBold
                        color: "#ffffff"
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.validateListenbrainzTokenRequested(Theme.listenbrainzToken)
                    }
                }

                Rectangle {
                    visible: Theme.listenbrainzToken.length > 0 || Theme.listenbrainzUsername.length > 0
                    width: lbDiscTxt.implicitWidth + 24
                    height: 30
                    radius: 15
                    color: Theme.systemQuinary
                    Text {
                        id: lbDiscTxt
                        anchors.centerIn: parent
                        text: Strings.t("Amuseic.Settings.Integrations.LastfmDisconnect") + (Theme.listenbrainzUsername.length > 0 ? (" (" + Theme.listenbrainzUsername + ")") : "")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.subheadSize
                        font.weight: Font.Medium
                        color: Theme.destructiveColor
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.disconnectListenbrainzRequested()
                    }
                }

                Item { Layout.fillWidth: true }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Integrations.LastfmThreshold")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                }
                Repeater {
                    model: [50, 75, 90]
                    delegate: Rectangle {
                        required property int modelData
                        readonly property bool sel: Theme.listenbrainzScrobblePercent === modelData
                        width: 48
                        height: 26
                        radius: 13
                        color: sel ? Theme.accentColor : Theme.systemQuinary
                        Text {
                            anchors.centerIn: parent
                            text: modelData + "%"
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.subheadSize
                            font.weight: sel ? Font.DemiBold : Font.Medium
                            color: sel ? "#ffffff" : Theme.systemPrimary
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Theme.listenbrainzScrobblePercent = modelData
                                modal.integrationsChanged()
                            }
                        }
                    }
                }
            }
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Integrations.WrapperSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Integrations.WrapperEnable")
            subtitle: Strings.t("Amuseic.Settings.Integrations.StatusLabel", {
                status: Theme.wrapperEnabled
                    ? modal.wrapperStatus
                    : Strings.t("Amuseic.Settings.Integrations.WrapperDisabled")
            })
            checked: Theme.wrapperEnabled
            onToggled: (v) => {
                Theme.wrapperEnabled = v
                modal.integrationsChanged()
            }
        }

        SettingsRowSep { visible: Theme.wrapperEnabled }

        ColumnLayout {
            visible: Theme.wrapperEnabled
            Layout.fillWidth: true
            Layout.margins: 14
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: Strings.t("Amuseic.Settings.Integrations.WrapperDescription")
                wrapMode: Text.Wrap
                font.family: Typography.fontFamily
                font.pixelSize: Typography.caption1Size
                color: Theme.systemTertiary
            }

            Text {
                text: Strings.t("Amuseic.Settings.Integrations.WrapperUrl")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.subheadSize
                font.weight: Font.Medium
                color: Theme.systemSecondary
            }

            Basic.TextField {
                Layout.fillWidth: true
                text: Theme.wrapperUrl
                placeholderText: Strings.t("Amuseic.Settings.Integrations.WrapperUrlPlaceholder")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.calloutSize
                color: Theme.systemPrimary
                onTextEdited: {
                    Theme.wrapperUrl = text
                    modal.integrationsChanged()
                }
                background: Rectangle {
                    radius: 7
                    color: Theme.systemQuinary
                    border.width: 1
                    border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                }
            }

            Text {
                Layout.fillWidth: true
                text: Strings.t("Amuseic.Settings.Integrations.WrapperUrlHint")
                wrapMode: Text.Wrap
                font.family: Typography.fontFamily
                font.pixelSize: Typography.caption1Size
                color: Theme.systemTertiary
            }

            Text {
                visible: modal.wrapperStatus.startsWith("Configuration error")
                Layout.fillWidth: true
                text: modal.wrapperStatus
                wrapMode: Text.Wrap
                font.family: Typography.fontFamily
                font.pixelSize: Typography.caption1Size
                color: Theme.destructiveColor
            }
        }
    }
}
