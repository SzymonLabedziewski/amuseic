import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../../singletons"
import "../../components"

// @slot SettingsAppearanceSection modal=sectionRoot.modal
ColumnLayout {
    id: sectionRoot
    required property var modal
    visible: modal.activeSection === "appearance"
    Layout.fillWidth: true
    spacing: 10

    property string themeTab: "installed"
    property string browserQuery: ""
    property string browserSort: "stars"
    property bool browserLoadedOnce: false
    property var cachedSchema: []
    property string _cachedSchemaJson: ""

    function syncActiveSchema() {
        const schema = (Theme.activeThemeData && Array.isArray(Theme.activeThemeData.configSchema))
            ? Theme.activeThemeData.configSchema
            : []
        const sig = JSON.stringify(schema)
        if (sig !== _cachedSchemaJson) {
            _cachedSchemaJson = sig
            cachedSchema = schema
        }
    }

    Component.onCompleted: syncActiveSchema()

    Connections {
        target: Theme
        function onActiveThemeRevisionChanged() { sectionRoot.syncActiveSchema() }
        function onActiveThemeIdChanged() { sectionRoot.syncActiveSchema() }
    }

    readonly property var browserResults: {
        const raw = (modal.appBridge && modal.appBridge.theme_browser_results_json) ? modal.appBridge.theme_browser_results_json : "[]"
        try {
            const parsed = JSON.parse(raw)
            return Array.isArray(parsed) ? parsed : []
        } catch (e) {
            return []
        }
    }

    function isSlugInstalled(slug) {
        const list = Theme.installedThemes || []
        for (let i = 0; i < list.length; i++) {
            if (list[i] && list[i].id === slug) return true
        }
        return false
    }

    function runBrowserSearch() {
        if (!modal.appBridge || typeof modal.appBridge.search_github_themes !== "function") return
        browserLoadedOnce = true
        modal.appBridge.search_github_themes(browserQuery.trim(), browserSort)
    }

    onThemeTabChanged: {
        if (themeTab === "discover" && !browserLoadedOnce) {
            runBrowserSearch()
        }
    }

    function activeConfigVal(item) {
        const _r = Theme.activeThemeRevision
        const cfg = (Theme.activeThemeData && Theme.activeThemeData.activeConfig) ? Theme.activeThemeData.activeConfig : ({})
        const overrides = Theme.themeConfigFor(Theme.activeThemeId)
        if (overrides && overrides[item.key] !== undefined) return overrides[item.key]
        if (cfg && cfg[item.key] !== undefined) {
            if (item.type === "bool") return String(cfg[item.key]).toLowerCase() === "true"
            if (item.type === "range") return Number(cfg[item.key])
            return cfg[item.key]
        }
        return item.default
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Appearance.ThemeSection") }

    SettingsInsetGroup {
        RowLayout {
            readonly property bool featureDisabled: Theme.isAppearanceFeatureDisabled("theme-mode")
            enabled: !featureDisabled
            opacity: enabled ? 1.0 : 0.45
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 10
            Layout.bottomMargin: 10
            spacing: 12

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Appearance.ThemeMode")
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    color: Theme.systemPrimary
                }
                Text {
                    visible: parent.parent.featureDisabled
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Appearance.DisabledByTheme")
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.systemTertiary
                }
            }

            Rectangle {
                Layout.preferredWidth: 186
                Layout.preferredHeight: 26
                radius: 7
                color: Theme.isDark ? "#1affffff" : "#12000000"

                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 2
                    spacing: 2

                    SegmentBtn { label: Strings.t("Amuseic.Settings.Appearance.Auto"); value: "auto" }
                    SegmentBtn { label: Strings.t("Amuseic.Settings.Appearance.Light"); value: "light" }
                    SegmentBtn { label: Strings.t("Amuseic.Settings.Appearance.Dark"); value: "dark" }
                }
            }
        }

        SettingsRowSep {}

        RowLayout {
            readonly property bool featureDisabled: Theme.isAppearanceFeatureDisabled("accent-color")
            enabled: !featureDisabled
            opacity: enabled ? 1.0 : 0.45
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 10
            Layout.bottomMargin: 10
            spacing: 12

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Appearance.AccentColor")
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    color: Theme.systemPrimary
                }
                Text {
                    visible: parent.parent.featureDisabled
                    Layout.fillWidth: true
                    text: "Managed by active theme"
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.systemTertiary
                }
            }

            RowLayout {
                spacing: 8
                SwatchDot { preset: "blue"; dotColor: "#0a84ff" }
                SwatchDot { preset: "pink"; dotColor: "#fa233b" }
                SwatchDot { preset: "purple"; dotColor: "#af52de" }
                SwatchDot { preset: "orange"; dotColor: "#ff9500" }
                SwatchDot { preset: "green"; dotColor: "#34c759" }
                SwatchDot { preset: "teal"; dotColor: "#30b0c7" }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 6
        spacing: 8

        Text {
            text: Strings.t("Amuseic.Settings.Appearance.CustomThemesSection")
            font.family: Typography.fontFamily
            font.pixelSize: 12
            font.weight: Font.DemiBold
            color: Theme.systemSecondary
            Layout.leftMargin: 4
        }

        Item { Layout.fillWidth: true }

        Rectangle {
            Layout.preferredWidth: 176
            Layout.preferredHeight: 26
            radius: 7
            color: Theme.isDark ? "#1affffff" : "#12000000"

            RowLayout {
                anchors.fill: parent
                anchors.margins: 2
                spacing: 2

                TabSegmentBtn { label: Strings.t("Amuseic.Settings.Appearance.TabInstalled"); tabKey: "installed" }
                TabSegmentBtn { label: Strings.t("Amuseic.Settings.Appearance.TabDiscover"); tabKey: "discover" }
            }
        }
    }

    SettingsInsetGroup {
        visible: sectionRoot.themeTab === "installed"

        RowLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 10
            Layout.bottomMargin: 6
            spacing: 8

            ActionPillButton {
                label: Strings.t("Amuseic.Settings.Appearance.OpenThemesFolder")
                iconSource: "qrc:/icons/folder.svg"
                onClicked: if (modal.appBridge) modal.appBridge.open_themes_folder()
            }

            ActionPillButton {
                label: Strings.t("Amuseic.Settings.Appearance.ReloadThemes")
                onClicked: {
                    if (modal.appBridge) modal.appBridge.reload_themes()
                    else Theme.refreshThemes()
                }
            }

            Item { Layout.fillWidth: true }

            Text {
                text: (Theme.installedThemes ? Theme.installedThemes.length : 0) + " themes"
                font.family: Typography.fontFamily
                font.pixelSize: 11
                color: Theme.systemTertiary
            }
        }

        GridLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 4
            Layout.bottomMargin: 12
            columns: 2
            columnSpacing: 10
            rowSpacing: 10

            Repeater {
                model: Theme.installedThemes

                Rectangle {
                    id: themeCard
                    required property var modelData
                    readonly property bool selected: Theme.activeThemeId === modelData.id
                    Layout.fillWidth: true
                    Layout.preferredHeight: 112
                    radius: 9
                    color: selected
                        ? Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, Theme.isDark ? 0.14 : 0.09)
                        : (cardMouse.containsMouse ? (Theme.isDark ? "#12ffffff" : "#08000000") : (Theme.isDark ? "#0affffff" : "#05000000"))
                    border.width: selected ? 2 : 1
                    border.color: selected ? Theme.accentColor : (Theme.isDark ? "#1fffffff" : "#18000000")

                    MouseArea {
                        id: cardMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Theme.selectTheme(themeCard.modelData.id)
                    }

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 10
                        spacing: 6

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            Rectangle {
                                Layout.preferredWidth: 48
                                Layout.preferredHeight: 30
                                radius: 5
                                color: themeCard.modelData.preview_bg || "#17171a"
                                border.width: 1
                                border.color: Theme.isDark ? "#33ffffff" : "#22000000"
                                clip: true

                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.top: parent.top
                                    anchors.bottom: parent.bottom
                                    width: 14
                                    color: themeCard.modelData.preview_surface || "#1d1d21"
                                }

                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 18
                                    anchors.right: parent.right
                                    anchors.rightMargin: 4
                                    anchors.bottom: parent.bottom
                                    anchors.bottomMargin: 4
                                    height: 6
                                    radius: 3
                                    color: themeCard.modelData.preview_surface || "#28282e"
                                }

                                Rectangle {
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.margins: 4
                                    width: 7
                                    height: 7
                                    radius: 3.5
                                    color: themeCard.modelData.preview_accent || "#0a84ff"
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 5

                                    Text {
                                        Layout.fillWidth: true
                                        text: themeCard.modelData.name || themeCard.modelData.id
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 13
                                        font.weight: Font.DemiBold
                                        color: Theme.systemPrimary
                                        elide: Text.ElideRight
                                    }

                                    Rectangle {
                                        visible: Boolean(themeCard.modelData.has_qml_slots)
                                        Layout.preferredHeight: 16
                                        Layout.preferredWidth: qmlTagText.implicitWidth + 8
                                        radius: 4
                                        color: Qt.rgba(Theme.accentColor.r, Theme.accentColor.g, Theme.accentColor.b, 0.2)

                                        Text {
                                            id: qmlTagText
                                            anchors.centerIn: parent
                                            text: "QML"
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 9
                                            font.weight: Font.Bold
                                            color: Theme.accentColor
                                        }
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: (themeCard.modelData.author || "") + (themeCard.modelData.version ? (" · v" + themeCard.modelData.version) : "")
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 10
                                    color: Theme.systemTertiary
                                    elide: Text.ElideRight
                                }
                            }

                            Rectangle {
                                visible: !themeCard.modelData.builtin
                                Layout.preferredWidth: 22
                                Layout.preferredHeight: 22
                                radius: 11
                                color: delMouse.containsMouse ? Qt.rgba(Theme.destructiveColor.r, Theme.destructiveColor.g, Theme.destructiveColor.b, 0.2) : "transparent"

                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 10
                                    height: 10
                                    iconWidth: 10
                                    iconHeight: 10
                                    source: "qrc:/icons/close.svg"
                                    iconColor: delMouse.containsMouse ? Theme.destructiveColor : Theme.systemTertiary
                                }

                                MouseArea {
                                    id: delMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        const idToDel = themeCard.modelData.id
                                        if (Theme.activeThemeId === idToDel) Theme.selectTheme("default")
                                        if (modal.appBridge) modal.appBridge.delete_user_theme(idToDel)
                                    }
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            text: themeCard.modelData.description || ""
                            font.family: Typography.fontFamily
                            font.pixelSize: 11
                            color: Theme.systemSecondary
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                        }
                    }
                }
            }
        }
    }

    SettingsSectionTitle {
        visible: sectionRoot.themeTab === "installed" && sectionRoot.cachedSchema.length > 0
        text: Strings.t("Amuseic.Settings.Appearance.ThemeOptionsSection")
        topGap: 4
    }

    SettingsInsetGroup {
        visible: sectionRoot.themeTab === "installed" && sectionRoot.cachedSchema.length > 0

        Repeater {
            model: sectionRoot.cachedSchema

            ColumnLayout {
                id: cfgRowWrap
                required property var modelData
                required property int index
                Layout.fillWidth: true
                spacing: 0

                SettingsRowSep { visible: cfgRowWrap.index > 0 }

                SettingsPopupSelectRow {
                    visible: cfgRowWrap.modelData.type === "select"
                    title: cfgRowWrap.modelData.label || cfgRowWrap.modelData.key
                    subtitle: cfgRowWrap.modelData.description || ""
                    options: cfgRowWrap.modelData.options || []
                    currentValue: String(sectionRoot.activeConfigVal(cfgRowWrap.modelData) || "")
                    onOptionSelected: (val) => Theme.setThemeConfigValue(Theme.activeThemeId, cfgRowWrap.modelData.key, val)
                }

                SettingsSwitchRow {
                    visible: cfgRowWrap.modelData.type === "bool"
                    title: cfgRowWrap.modelData.label || cfgRowWrap.modelData.key
                    subtitle: cfgRowWrap.modelData.description || ""
                    checked: Boolean(sectionRoot.activeConfigVal(cfgRowWrap.modelData))
                    onToggled: (v) => Theme.setThemeConfigValue(Theme.activeThemeId, cfgRowWrap.modelData.key, v)
                }

                SettingsInlineSliderRow {
                    visible: cfgRowWrap.modelData.type === "range"
                    title: cfgRowWrap.modelData.label || cfgRowWrap.modelData.key
                    from: cfgRowWrap.modelData.min !== undefined ? Number(cfgRowWrap.modelData.min) : 0
                    to: cfgRowWrap.modelData.max !== undefined ? Number(cfgRowWrap.modelData.max) : 1
                    stepSize: cfgRowWrap.modelData.step !== undefined ? Number(cfgRowWrap.modelData.step) : 0.05
                    value: Number(sectionRoot.activeConfigVal(cfgRowWrap.modelData))
                    valueText: {
                        const s = stepSize >= 1 ? 0 : (stepSize >= 0.1 ? 1 : 2)
                        return Number(value).toFixed(s)
                    }
                    onMovedValue: (v) => Theme.setThemeConfigValue(Theme.activeThemeId, cfgRowWrap.modelData.key, Number(v.toFixed(3)))
                }

                RowLayout {
                    visible: cfgRowWrap.modelData.type === "color" || cfgRowWrap.modelData.type === "text"
                    Layout.fillWidth: true
                    Layout.leftMargin: 14
                    Layout.rightMargin: 14
                    Layout.topMargin: 9
                    Layout.bottomMargin: 9
                    spacing: 12

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Text {
                            Layout.fillWidth: true
                            text: cfgRowWrap.modelData.label || cfgRowWrap.modelData.key
                            font.family: Typography.fontFamily
                            font.pixelSize: 13
                            color: Theme.systemPrimary
                            elide: Text.ElideRight
                        }

                        Text {
                            visible: Boolean(cfgRowWrap.modelData.description && cfgRowWrap.modelData.description.length > 0)
                            Layout.fillWidth: true
                            text: cfgRowWrap.modelData.description || ""
                            font.family: Typography.fontFamily
                            font.pixelSize: 11
                            color: Theme.systemTertiary
                            wrapMode: Text.WordWrap
                        }
                    }

                    RowLayout {
                        spacing: 8

                        Rectangle {
                            visible: cfgRowWrap.modelData.type === "color"
                            Layout.preferredWidth: 22
                            Layout.preferredHeight: 22
                            radius: 6
                            color: String(sectionRoot.activeConfigVal(cfgRowWrap.modelData) || "#0a84ff")
                            border.width: 1
                            border.color: Theme.isDark ? "#33ffffff" : "#22000000"
                        }

                        Rectangle {
                            Layout.preferredWidth: 132
                            Layout.preferredHeight: 26
                            radius: 6
                            color: Theme.systemQuinary
                            border.width: 1
                            border.color: cfgTextInput.activeFocus ? Theme.accentColor : (Theme.isDark ? "#16ffffff" : "#12000000")

                            TextInput {
                                id: cfgTextInput
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
                                verticalAlignment: TextInput.AlignVCenter
                                color: Theme.systemPrimary
                                font.family: Typography.fontFamily
                                font.pixelSize: 12
                                selectByMouse: true
                                text: String(sectionRoot.activeConfigVal(cfgRowWrap.modelData) || "")
                                onEditingFinished: Theme.setThemeConfigValue(Theme.activeThemeId, cfgRowWrap.modelData.key, text.trim())
                            }
                        }
                    }
                }
            }
        }

        SettingsRowSep {}

        SettingsButtonRow {
            title: Strings.t("Amuseic.Settings.Appearance.ResetThemeOptions")
            subtitle: Strings.t("Amuseic.Settings.Appearance.ResetThemeOptionsDesc")
            buttonText: Strings.t("Reset")
            onTriggered: Theme.resetThemeConfig(Theme.activeThemeId)
        }
    }

    SettingsInsetGroup {
        visible: sectionRoot.themeTab === "discover"

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 10
            Layout.bottomMargin: 10
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 30
                    radius: 7
                    color: Theme.isDark ? "#18ffffff" : "#0d000000"
                    border.width: 1
                    border.color: browserSearchInput.activeFocus ? Theme.accentColor : (Theme.isDark ? "#22ffffff" : "#18000000")

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 9
                        anchors.rightMargin: 9
                        spacing: 6

                        SvgIcon {
                            width: 13
                            height: 13
                            iconWidth: 13
                            iconHeight: 13
                            source: "qrc:/icons/search.svg"
                            iconColor: Theme.systemTertiary
                        }

                        TextInput {
                            id: browserSearchInput
                            Layout.fillWidth: true
                            verticalAlignment: TextInput.AlignVCenter
                            color: Theme.systemPrimary
                            font.family: Typography.fontFamily
                            font.pixelSize: 12
                            selectByMouse: true
                            text: sectionRoot.browserQuery
                            onTextChanged: sectionRoot.browserQuery = text
                            Keys.onReturnPressed: sectionRoot.runBrowserSearch()

                            Text {
                                anchors.fill: parent
                                verticalAlignment: Text.AlignVCenter
                                text: "Search GitHub themes (topic: amuseictheme)..."
                                font: browserSearchInput.font
                                color: Theme.systemTertiary
                                visible: browserSearchInput.text.length === 0
                                elide: Text.ElideRight
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.preferredWidth: 112
                    Layout.preferredHeight: 30
                    radius: 7
                    color: Theme.isDark ? "#1affffff" : "#12000000"

                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 2
                        spacing: 2

                        SortBtn { label: "Stars"; sortKey: "stars" }
                        SortBtn { label: "Recent"; sortKey: "updated" }
                    }
                }

                ActionPillButton {
                    label: Strings.t("Amuseic.Settings.Appearance.ReloadThemes")
                    onClicked: sectionRoot.runBrowserSearch()
                }
            }

            Text {
                visible: Boolean(modal.appBridge && (modal.appBridge.theme_browser_error.length > 0 || modal.appBridge.theme_install_error.length > 0 || modal.appBridge.theme_install_status.length > 0))
                Layout.fillWidth: true
                text: {
                    if (!modal.appBridge) return ""
                    if (modal.appBridge.theme_install_error.length > 0) return modal.appBridge.theme_install_error
                    if (modal.appBridge.theme_browser_error.length > 0) return modal.appBridge.theme_browser_error
                    return modal.appBridge.theme_install_status
                }
                font.family: Typography.fontFamily
                font.pixelSize: 11
                color: (modal.appBridge && (modal.appBridge.theme_install_error.length > 0 || modal.appBridge.theme_browser_error.length > 0))
                    ? Theme.destructiveColor
                    : Theme.accentColor
                wrapMode: Text.WordWrap
            }

            RowLayout {
                visible: Boolean(modal.appBridge && modal.appBridge.theme_browser_busy)
                Layout.fillWidth: true
                Layout.topMargin: 10
                Layout.bottomMargin: 10
                spacing: 8

                Item { Layout.fillWidth: true }
                Spinner {
                    running: Boolean(modal.appBridge && modal.appBridge.theme_browser_busy)
                    Layout.preferredWidth: 18
                    Layout.preferredHeight: 18
                }
                Text {
                    text: "Searching GitHub repositories tagged #amuseictheme..."
                    font.family: Typography.fontFamily
                    font.pixelSize: 12
                    color: Theme.systemSecondary
                }
                Item { Layout.fillWidth: true }
            }

            ColumnLayout {
                visible: !(modal.appBridge && modal.appBridge.theme_browser_busy) && sectionRoot.browserResults.length === 0
                Layout.fillWidth: true
                Layout.topMargin: 12
                Layout.bottomMargin: 12
                spacing: 4

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: "No community themes found yet"
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: Theme.systemPrimary
                }

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: "Public GitHub repositories tagged with the \"amuseictheme\" topic appear here automatically. You can also install any repository directly below."
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.systemTertiary
                    wrapMode: Text.WordWrap
                }
            }
        }

        Repeater {
            model: sectionRoot.browserResults

            ColumnLayout {
                id: repoRow
                required property var modelData
                readonly property bool alreadyInstalled: sectionRoot.isSlugInstalled(modelData.slug)
                readonly property bool isActiveTheme: Theme.activeThemeId === modelData.slug
                Layout.fillWidth: true
                spacing: 0

                SettingsRowSep {}

                RowLayout {
                    Layout.fillWidth: true
                    Layout.leftMargin: 14
                    Layout.rightMargin: 14
                    Layout.topMargin: 10
                    Layout.bottomMargin: 10
                    spacing: 10

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Text {
                                text: repoRow.modelData.name || repoRow.modelData.full_name
                                font.family: Typography.fontFamily
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                                color: Theme.systemPrimary
                                elide: Text.ElideRight
                            }

                            Text {
                                text: "by " + (repoRow.modelData.owner || "")
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                color: Theme.systemTertiary
                                elide: Text.ElideRight
                            }

                            Rectangle {
                                Layout.preferredHeight: 18
                                Layout.preferredWidth: starLbl.implicitWidth + 10
                                radius: 4
                                color: Theme.isDark ? "#14ffffff" : "#0c000000"

                                Text {
                                    id: starLbl
                                    anchors.centerIn: parent
                                    text: "★ " + (repoRow.modelData.stars || 0)
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 10
                                    font.weight: Font.Medium
                                    color: Theme.systemSecondary
                                }
                            }

                            Item { Layout.fillWidth: true }
                        }

                        Text {
                            visible: Boolean(repoRow.modelData.description && repoRow.modelData.description.length > 0)
                            Layout.fillWidth: true
                            text: repoRow.modelData.description || ""
                            font.family: Typography.fontFamily
                            font.pixelSize: 11
                            color: Theme.systemSecondary
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                        }
                    }

                    RowLayout {
                        spacing: 6

                        ActionPillButton {
                            label: "GitHub"
                            onClicked: if (repoRow.modelData.html_url) Qt.openUrlExternally(repoRow.modelData.html_url)
                        }

                        Rectangle {
                            readonly property bool busy: Boolean(modal.appBridge && modal.appBridge.theme_install_busy)
                            Layout.preferredHeight: 28
                            Layout.preferredWidth: repoActLbl.implicitWidth + 20
                            radius: 7
                            color: repoRow.isActiveTheme
                                ? (Theme.isDark ? "#1effffff" : "#14000000")
                                : (repoRow.alreadyInstalled ? Theme.systemQuinary : Theme.accentColor)
                            opacity: busy ? 0.6 : 1.0

                            Text {
                                id: repoActLbl
                                anchors.centerIn: parent
                                text: repoRow.isActiveTheme ? "Active" : (repoRow.alreadyInstalled ? "Apply" : Strings.t("Amuseic.Settings.Appearance.InstallTheme"))
                                font.family: Typography.fontFamily
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                                color: (repoRow.isActiveTheme || repoRow.alreadyInstalled) ? Theme.systemPrimary : "#ffffff"
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: !parent.busy && !repoRow.isActiveTheme
                                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                onClicked: {
                                    if (repoRow.alreadyInstalled) {
                                        Theme.selectTheme(repoRow.modelData.slug)
                                    } else if (modal.appBridge) {
                                        modal.appBridge.install_github_theme(repoRow.modelData.full_name)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    SettingsSectionTitle {
        visible: sectionRoot.themeTab === "discover"
        text: Strings.t("Amuseic.Settings.Appearance.CommunityThemesSection")
        topGap: 4
    }

    SettingsInsetGroup {
        visible: sectionRoot.themeTab === "discover"

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 10
            Layout.bottomMargin: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: Strings.t("Amuseic.Settings.Appearance.GitHubInstallDesc")
                font.family: Typography.fontFamily
                font.pixelSize: 12
                color: Theme.systemSecondary
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 30
                    radius: 7
                    color: Theme.isDark ? "#18ffffff" : "#0d000000"
                    border.width: 1
                    border.color: githubInput.activeFocus ? Theme.accentColor : (Theme.isDark ? "#22ffffff" : "#18000000")

                    TextInput {
                        id: githubInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.systemPrimary
                        font.family: Typography.fontFamily
                        font.pixelSize: 12
                        selectByMouse: true
                        enabled: !(modal.appBridge && modal.appBridge.theme_install_busy)
                        Keys.onReturnPressed: {
                            if (modal.appBridge && text.trim().length > 0 && !modal.appBridge.theme_install_busy) {
                                modal.appBridge.install_github_theme(text.trim())
                            }
                        }

                        Text {
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            text: Strings.t("Amuseic.Settings.Appearance.GitHubPlaceholder")
                            font: githubInput.font
                            color: Theme.systemTertiary
                            visible: githubInput.text.length === 0
                            elide: Text.ElideRight
                        }
                    }
                }

                Rectangle {
                    readonly property bool busy: Boolean(modal.appBridge && modal.appBridge.theme_install_busy)
                    readonly property bool canClick: !busy && githubInput.text.trim().length > 0
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: installBtnLabel.implicitWidth + 24
                    radius: 7
                    color: canClick ? Theme.accentColor : (Theme.isDark ? "#22ffffff" : "#16000000")
                    opacity: canClick ? 1.0 : 0.6

                    Text {
                        id: installBtnLabel
                        anchors.centerIn: parent
                        text: parent.busy ? Strings.t("Amuseic.Settings.Appearance.InstallingTheme") : Strings.t("Amuseic.Settings.Appearance.InstallTheme")
                        font.family: Typography.fontFamily
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        color: parent.canClick ? "#ffffff" : Theme.systemSecondary
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: parent.canClick
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: if (modal.appBridge) modal.appBridge.install_github_theme(githubInput.text.trim())
                    }
                }
            }
        }
    }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Appearance.AllowCustomQmlSlots")
            subtitle: Strings.t("Amuseic.Settings.Appearance.AllowCustomQmlSlotsDesc")
            checked: Theme.allowCustomQmlSlots
            onToggled: (v) => Theme.allowCustomQmlSlots = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: "Theme Maker Debugger"
            subtitle: "Show the floating Theme Inspector with live CSS diagnostics, resolved tokens, selector styles, and component bounds."
            checked: Theme.themeDebugEnabled
            onToggled: (v) => {
                Theme.themeDebugEnabled = v
                if (!v) Theme.themeDebugShowBounds = false
            }
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Appearance.VisualEffectsSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            readonly property bool featureDisabled: Theme.isAppearanceFeatureDisabled("ambient-tint")
            enabled: !featureDisabled
            title: Strings.t("Amuseic.Settings.Appearance.AmbientTint")
            subtitle: featureDisabled ? "Disabled by active theme" : Strings.t("Amuseic.Settings.Appearance.AmbientTintDesc")
            checked: Theme.effectiveAmbientPageTint
            onToggled: (v) => Theme.ambientPageTint = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            readonly property bool featureDisabled: Theme.isAppearanceFeatureDisabled("animated-art")
            enabled: !featureDisabled
            title: Strings.t("Amuseic.Settings.General.AnimatedArt")
            subtitle: featureDisabled ? "Disabled by active theme" : Strings.t("Amuseic.Settings.General.AnimatedArtDesc")
            checked: Theme.effectiveAnimatedArt
            onToggled: (v) => Theme.animatedArt = v
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Appearance.AccessibilitySection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            readonly property bool featureDisabled: Theme.isAppearanceFeatureDisabled("increase-contrast")
            enabled: !featureDisabled
            title: Strings.t("Amuseic.Settings.Appearance.IncreaseContrast")
            subtitle: featureDisabled ? "Disabled by active theme" : Strings.t("Amuseic.Settings.Appearance.IncreaseContrastDesc")
            checked: Theme.effectiveIncreasedContrast
            onToggled: (v) => Theme.increasedContrast = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            readonly property bool featureDisabled: Theme.isAppearanceFeatureDisabled("reduce-motion")
            enabled: !featureDisabled
            title: Strings.t("Amuseic.Settings.Appearance.ReduceMotion")
            subtitle: featureDisabled ? "Disabled by active theme" : Strings.t("Amuseic.Settings.Appearance.ReduceMotionDesc")
            checked: Theme.effectiveReducedMotion
            onToggled: (v) => Theme.reducedMotion = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Appearance.ReducePlayerMotion")
            subtitle: Strings.t("Amuseic.Settings.Appearance.ReducePlayerMotionDesc")
            checked: Theme.reducePlayerMotion
            onToggled: (v) => Theme.reducePlayerMotion = v
        }
        SettingsRowSep {}
        RowLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 16
            Layout.rightMargin: 16
            Layout.topMargin: 10
            Layout.bottomMargin: 10
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                spacing: 2
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: Strings.t("Amuseic.Settings.Appearance.UiScale")
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    color: Theme.systemPrimary
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: Strings.t("Amuseic.Settings.Appearance.UiScaleDesc")
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.systemSecondary
                }
            }

            ActionPillButton {
                label: "−"
                enabled: Theme.uiScale > 0.751
                onClicked: Theme.uiScale = Math.max(0.75, Math.round((Theme.uiScale - 0.05) * 20) / 20)
            }
            Text {
                text: Math.round(Theme.uiScale * 100) + "%"
                Layout.minimumWidth: 42
                horizontalAlignment: Text.AlignHCenter
                font.family: Typography.fontFamily
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: Theme.systemPrimary
            }
            ActionPillButton {
                label: "+"
                enabled: Theme.uiScale < 1.499
                onClicked: Theme.uiScale = Math.min(1.50, Math.round((Theme.uiScale + 0.05) * 20) / 20)
            }
            ActionPillButton {
                label: "100%"
                enabled: Math.abs(Theme.uiScale - 1.0) > 0.001
                onClicked: Theme.uiScale = 1.0
            }
        }
    }

    component ActionPillButton: Rectangle {
        property string label: ""
        property url iconSource: ""
        signal clicked()
        Layout.preferredHeight: 28
        Layout.preferredWidth: pillRow.implicitWidth + 18
        radius: 7
        color: pillMouse.pressed
            ? (Theme.isDark ? "#2affffff" : "#1f000000")
            : (pillMouse.containsMouse ? (Theme.isDark ? "#1effffff" : "#14000000") : (Theme.isDark ? "#14ffffff" : "#0c000000"))
        border.width: 0
        border.color: "transparent"

        RowLayout {
            id: pillRow
            anchors.centerIn: parent
            spacing: 6

            SvgIcon {
                visible: iconSource.toString().length > 0
                width: 13
                height: 13
                iconWidth: 13
                iconHeight: 13
                source: iconSource
                iconColor: Theme.systemSecondary
            }

            Text {
                text: label
                font.family: Typography.fontFamily
                font.pixelSize: 12
                font.weight: Font.Medium
                color: Theme.systemPrimary
            }
        }

        MouseArea {
            id: pillMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: parent.clicked()
        }
    }

    component TabSegmentBtn: Rectangle {
        property string label: ""
        property string tabKey: ""
        readonly property bool selected: sectionRoot.themeTab === tabKey
        Layout.fillWidth: true
        Layout.fillHeight: true
        radius: 5
        color: selected ? (Theme.isDark ? "#3c3c42" : "#ffffff") : "transparent"
        border.width: selected ? 1 : 0
        border.color: Theme.isDark ? "#22ffffff" : "#14000000"

        Text {
            anchors.centerIn: parent
            text: label
            font.family: Typography.fontFamily
            font.pixelSize: 12
            font.weight: selected ? Font.DemiBold : Font.Normal
            color: selected ? Theme.systemPrimary : Theme.systemSecondary
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: sectionRoot.themeTab = tabKey
        }
    }

    component SortBtn: Rectangle {
        property string label: ""
        property string sortKey: ""
        readonly property bool selected: sectionRoot.browserSort === sortKey
        Layout.fillWidth: true
        Layout.fillHeight: true
        radius: 5
        color: selected ? (Theme.isDark ? "#3c3c42" : "#ffffff") : "transparent"
        border.width: selected ? 1 : 0
        border.color: Theme.isDark ? "#22ffffff" : "#14000000"

        Text {
            anchors.centerIn: parent
            text: label
            font.family: Typography.fontFamily
            font.pixelSize: 11
            font.weight: selected ? Font.DemiBold : Font.Normal
            color: selected ? Theme.systemPrimary : Theme.systemSecondary
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                if (sectionRoot.browserSort !== sortKey) {
                    sectionRoot.browserSort = sortKey
                    sectionRoot.runBrowserSearch()
                }
            }
        }
    }

    component SegmentBtn: Rectangle {
        property string label: ""
        property string value: ""
        readonly property bool selected: Theme.colorMode === value
        Layout.fillWidth: true
        Layout.fillHeight: true
        radius: 5
        color: selected ? (Theme.isDark ? "#3c3c42" : "#ffffff") : "transparent"
        border.width: selected ? 1 : 0
        border.color: Theme.isDark ? "#22ffffff" : "#14000000"

        Text {
            anchors.centerIn: parent
            text: label
            font.family: Typography.fontFamily
            font.pixelSize: 12
            font.weight: selected ? Font.DemiBold : Font.Normal
            color: selected ? Theme.systemPrimary : Theme.systemSecondary
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: Theme.colorMode = value
        }
    }

    component SwatchDot: Item {
        property string preset: ""
        property color dotColor: "#0a84ff"
        readonly property bool selected: Theme.accentPreset === preset
        Layout.preferredWidth: 20
        Layout.preferredHeight: 20

        Rectangle {
            anchors.centerIn: parent
            width: 20
            height: 20
            radius: 10
            color: "transparent"
            border.width: selected ? 2 : 0
            border.color: dotColor
        }

        Rectangle {
            anchors.centerIn: parent
            width: selected ? 14 : 16
            height: selected ? 14 : 16
            radius: 8
            color: dotColor
            border.width: 1
            border.color: "#22000000"
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: Theme.accentPreset = preset
        }
    }
}
