import QtQuick
import QtQuick.Controls.Basic as Basic
import QtQuick.Layouts
import "../../singletons"

// @slot SettingsLyricsSection modal=modal
ColumnLayout {
    required property var modal
    visible: modal.activeSection === "lyrics"
    Layout.fillWidth: true
    spacing: 10

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Lyrics.TextSizeSection") }

    SettingsInsetGroup {
        SettingsInlineSliderRow {
            title: Strings.t("Amuseic.Settings.Lyrics.SidebarFontSize")
            valueText: Theme.lyricsFontSize + " px"
            from: 18
            to: 36
            stepSize: 1
            value: Theme.lyricsFontSize
            onMovedValue: (v) => Theme.lyricsFontSize = Math.round(v)
        }
        SettingsRowSep {}
        SettingsInlineSliderRow {
            title: Strings.t("Amuseic.Settings.Lyrics.FullscreenFontSize")
            valueText: Theme.fullscreenLyricsFontSize + " px"
            from: 28
            to: 56
            stepSize: 1
            value: Theme.fullscreenLyricsFontSize
            onMovedValue: (v) => Theme.fullscreenLyricsFontSize = Math.round(v)
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Lyrics.ReadingSection"); topGap: 6 }

    SettingsInsetGroup {
        RowLayout {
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
                    text: Strings.t("Amuseic.Settings.Lyrics.Renderer")
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    color: Theme.systemPrimary
                }

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Lyrics.RendererDesc")
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.systemTertiary
                    wrapMode: Text.WordWrap
                }
            }

            Rectangle {
                Layout.preferredWidth: 196
                Layout.preferredHeight: 26
                radius: 7
                color: Theme.isDark ? "#1affffff" : "#12000000"

                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 2
                    spacing: 2

                    Repeater {
                        model: [
                            { label: "yourLyrics", value: "yourLyrics" },
                            { label: "YouLyPlus", value: "youly" }
                        ]
                        Rectangle {
                            required property var modelData
                            readonly property bool selected: Theme.lyricsRenderer === modelData.value
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 5
                            color: selected ? (Theme.isDark ? "#40ffffff" : "#ffffff") : "transparent"

                            Text {
                                anchors.centerIn: parent
                                text: modelData.label
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.weight: selected ? Font.DemiBold : Font.Normal
                                color: Theme.systemPrimary
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Theme.lyricsRenderer = modelData.value
                            }
                        }
                    }
                }
            }
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Lyrics.BlurInactive")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.BlurInactiveDesc")
            checked: Theme.lyricsBlurInactive
            onToggled: (v) => Theme.lyricsBlurInactive = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Lyrics.RelaxedScroll")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.RelaxedScrollDesc")
            checked: Theme.lyricsRelaxScroll
            onToggled: (v) => Theme.lyricsRelaxScroll = v
        }
        SettingsRowSep {}
        RowLayout {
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
                    text: Strings.t("Amuseic.Settings.Lyrics.LargerText")
                    font.family: Typography.fontFamily
                    font.pixelSize: 13
                    color: Theme.systemPrimary
                }

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("Amuseic.Settings.Lyrics.LargerTextDesc")
                    font.family: Typography.fontFamily
                    font.pixelSize: 11
                    color: Theme.systemTertiary
                    wrapMode: Text.WordWrap
                }
            }

            Rectangle {
                Layout.preferredWidth: 196
                Layout.preferredHeight: 26
                radius: 7
                color: Theme.isDark ? "#1affffff" : "#12000000"

                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 2
                    spacing: 2

                    Repeater {
                        model: [
                            { label: Strings.t("Amuseic.Settings.Lyrics.Original"), value: "lyrics" },
                            { label: Strings.t("Amuseic.Settings.Lyrics.Romanization"), value: "romanization" }
                        ]
                        Rectangle {
                            required property var modelData
                            readonly property bool selected: Theme.lyricsLargerTextMode === modelData.value
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 5
                            color: selected ? (Theme.isDark ? "#40ffffff" : "#ffffff") : "transparent"

                            Text {
                                anchors.centerIn: parent
                                text: modelData.label
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.weight: selected ? Font.DemiBold : Font.Normal
                                color: Theme.systemPrimary
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Theme.lyricsLargerTextMode = modelData.value
                            }
                        }
                    }
                }
            }
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Lyrics.OfflineRomanization")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.OfflineRomanizationDesc")
            checked: Theme.lyricsOfflineRomanization
            onToggled: (v) => Theme.lyricsOfflineRomanization = v
        }
        SettingsRowSep { visible: Theme.lyricsRenderer === "yourLyrics" }
        SettingsSwitchRow {
            visible: Theme.lyricsRenderer === "yourLyrics"
            title: Strings.t("Amuseic.Settings.Lyrics.CompactRomanization")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.CompactRomanizationDesc")
            checked: Theme.lyricsCompactPronunciation
            onToggled: (v) => Theme.lyricsCompactPronunciation = v
        }
        SettingsRowSep { visible: Theme.lyricsRenderer === "yourLyrics" }
        SettingsSwitchRow {
            visible: Theme.lyricsRenderer === "yourLyrics"
            title: Strings.t("Amuseic.Settings.Lyrics.RomanizeLatinWords")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.RomanizeLatinWordsDesc")
            checked: Theme.lyricsPronounceLatinWords
            onToggled: (v) => Theme.lyricsPronounceLatinWords = v
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Lyrics.SourcesSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Lyrics.ExternalLyrics")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.ExternalLyricsDesc")
            checked: Theme.lyricsExternalEnabled
            onToggled: (v) => Theme.lyricsExternalEnabled = v
        }
        SettingsRowSep { visible: Theme.lyricsExternalEnabled }
        SettingsSwitchRow {
            visible: Theme.lyricsExternalEnabled
            title: Strings.t("Amuseic.Settings.Lyrics.PreferExternal")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.PreferExternalDesc")
            checked: Theme.lyricsPreferExternal
            onToggled: (v) => Theme.lyricsPreferExternal = v
        }
        SettingsRowSep { visible: Theme.lyricsExternalEnabled }
        SettingsSortableListRow {
            visible: Theme.lyricsExternalEnabled
            title: Strings.t("Amuseic.Settings.Lyrics.ProviderOrder")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.ProviderOrderDesc")
            addButtonText: Strings.t("Amuseic.Settings.Lyrics.AddProvider")
            csvOrder: Theme.lyricsProviderOrder
            allItems: [
                { value: "kpoe", label: "Lyrics+ (KPoe)" },
                { value: "customKpoe", label: "Custom KPoe" },
                { value: "lrcred", label: "lrc.red" },
                { value: "unison", label: "Unison" },
                { value: "lrclib", label: "LRCLIB" }
            ]
            onOrderUpdated: (csv) => Theme.lyricsProviderOrder = csv
        }
        SettingsRowSep {
            visible: Theme.lyricsExternalEnabled
                && (Theme.lyricsProviderOrder.indexOf("customKpoe") !== -1 || Theme.lyricsCustomKpoeUrl.length > 0)
        }
        ColumnLayout {
            visible: Theme.lyricsExternalEnabled
                && (Theme.lyricsProviderOrder.indexOf("customKpoe") !== -1 || Theme.lyricsCustomKpoeUrl.length > 0)
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 9
            Layout.bottomMargin: 9
            spacing: 4
            Text {
                text: Strings.t("Amuseic.Settings.Lyrics.CustomKpoeUrl")
                font.family: Typography.fontFamily
                font.pixelSize: 13
                color: Theme.systemPrimary
            }
            Text {
                Layout.fillWidth: true
                text: Strings.t("Amuseic.Settings.Lyrics.CustomKpoeUrlDesc")
                font.family: Typography.fontFamily
                font.pixelSize: 11
                color: Theme.systemTertiary
                wrapMode: Text.WordWrap
            }
            Basic.TextField {
                Layout.fillWidth: true
                text: Theme.lyricsCustomKpoeUrl
                placeholderText: "https://example.com/api"
                font.family: Typography.fontFamily
                font.pixelSize: Typography.calloutSize
                color: Theme.systemPrimary
                onTextEdited: Theme.lyricsCustomKpoeUrl = text
                background: Rectangle {
                    radius: 7
                    color: Theme.systemQuinary
                    border.width: 1
                    border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                }
            }
        }
        SettingsRowSep { visible: Theme.lyricsExternalEnabled }
        SettingsSwitchRow {
            visible: Theme.lyricsExternalEnabled
            title: Strings.t("Amuseic.Settings.Lyrics.PreferUnisonVideo")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.PreferUnisonVideoDesc")
            checked: Theme.lyricsPreferUnisonVideo
            onToggled: (v) => Theme.lyricsPreferUnisonVideo = v
        }
        SettingsRowSep { visible: Theme.lyricsExternalEnabled }
        SettingsSortableListRow {
            visible: Theme.lyricsExternalEnabled
            title: Strings.t("Amuseic.Settings.Lyrics.KpoeSourceOrder")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.KpoeSourceOrderDesc")
            addButtonText: Strings.t("Amuseic.Settings.Lyrics.AddSource")
            csvOrder: Theme.lyricsSourceOrder
            allItems: [
                { value: "lyricsplus", label: "Lyrics+" },
                { value: "qq", label: "QQ Music" }
            ]
            onOrderUpdated: (csv) => Theme.lyricsSourceOrder = csv
        }
        SettingsRowSep { visible: Theme.lyricsExternalEnabled }
        SettingsPopupSelectRow {
            visible: Theme.lyricsExternalEnabled
            title: Strings.t("Amuseic.Settings.Lyrics.CacheStrategy")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.CacheStrategyDesc")
            currentValue: Theme.lyricsCacheStrategy
            options: [
                { value: "aggressive", label: Strings.t("Amuseic.Settings.Lyrics.CacheAggressive") },
                { value: "moderate", label: Strings.t("Amuseic.Settings.Lyrics.CacheModerate") },
                { value: "none", label: Strings.t("Amuseic.Settings.Lyrics.CacheNone") }
            ]
            onOptionSelected: (v) => Theme.lyricsCacheStrategy = v
        }
        SettingsRowSep { visible: Theme.lyricsExternalEnabled }
        SettingsButtonRow {
            visible: Theme.lyricsExternalEnabled
            title: Strings.t("Amuseic.Settings.Lyrics.ClearLyricsCache")
            subtitle: modal.lyricsCacheFeedback.length > 0
                ? modal.lyricsCacheFeedback
                : Strings.t("Amuseic.Settings.Lyrics.ClearLyricsCacheDesc")
            buttonText: Strings.t("Amuseic.Settings.Lyrics.Clear")
            onTriggered: {
                modal.clearLyricsCacheRequested()
                modal.lyricsCacheFeedback = Strings.t("Amuseic.Settings.Lyrics.CacheCleared")
            }
        }
    }

    SettingsSectionTitle { text: Strings.t("Amuseic.Settings.Lyrics.TranslationSection"); topGap: 6 }

    SettingsInsetGroup {
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.Lyrics.TranslationProvider")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.TranslationProviderDesc")
            currentValue: Theme.lyricsTranslationProvider
            options: [
                { value: "google", label: "Google Translate" },
                { value: "gemini", label: "Gemini AI" },
                { value: "openrouter", label: "OpenRouter (LLM)" },
                { value: "deepl", label: "DeepL" },
                { value: "deepl-keyless", label: "DeepL (Keyless)" }
            ]
            onOptionSelected: (v) => Theme.lyricsTranslationProvider = v
        }
        SettingsRowSep {}
        SettingsSwitchRow {
            title: Strings.t("Amuseic.Settings.Lyrics.OverrideTranslateTarget")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.OverrideTranslateTargetDesc")
            checked: Theme.lyricsOverrideTranslateTarget
            onToggled: (v) => Theme.lyricsOverrideTranslateTarget = v
        }
        SettingsRowSep { visible: Theme.lyricsOverrideTranslateTarget }
        SettingsPopupSelectRow {
            visible: Theme.lyricsOverrideTranslateTarget
            title: Strings.t("Amuseic.Settings.Lyrics.TargetLanguage")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.TargetLanguageDesc")
            currentValue: Theme.lyricsCustomTranslateTarget.length > 0 ? Theme.lyricsCustomTranslateTarget : "auto"
            options: [
                { value: "auto", label: Strings.t("Amuseic.Settings.Appearance.Auto") },
                { value: "en", label: "English (en)" },
                { value: "id", label: "Indonesian (id)" },
                { value: "ja", label: "Japanese (ja)" },
                { value: "ko", label: "Korean (ko)" },
                { value: "zh-CN", label: "Chinese Simplified (zh-CN)" },
                { value: "zh-TW", label: "Chinese Traditional (zh-TW)" },
                { value: "es", label: "Spanish (es)" },
                { value: "fr", label: "French (fr)" },
                { value: "de", label: "German (de)" },
                { value: "pt-BR", label: "Portuguese Brazil (pt-BR)" },
                { value: "ru", label: "Russian (ru)" },
                { value: "ar", label: "Arabic (ar)" },
                { value: "hi", label: "Hindi (hi)" },
                { value: "th", label: "Thai (th)" },
                { value: "vi", label: "Vietnamese (vi)" },
                { value: "tr", label: "Turkish (tr)" },
                { value: "it", label: "Italian (it)" },
                { value: "nl", label: "Dutch (nl)" },
                { value: "pl", label: "Polish (pl)" },
                { value: "uk", label: "Ukrainian (uk)" },
                { value: "ms", label: "Malay (ms)" }
            ]
            onOptionSelected: (v) => Theme.lyricsCustomTranslateTarget = (v === "auto" ? "" : v)
        }
        SettingsRowSep {}
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.Lyrics.RomanizationProvider")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.RomanizationProviderDesc")
            currentValue: Theme.lyricsRomanizationProvider
            options: [
                { value: "offline", label: Strings.t("Amuseic.Settings.Lyrics.OfflineRomanizer") },
                { value: "google", label: "Google Translate" },
                { value: "gemini", label: "Gemini AI" },
                { value: "openrouter", label: "OpenRouter (LLM)" }
            ]
            onOptionSelected: (v) => Theme.lyricsRomanizationProvider = v
        }
        SettingsRowSep {}
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.Lyrics.TransliterationTargetScript")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.TransliterationTargetScriptDesc")
            currentValue: Theme.lyricsTransliterationTargetScript
            options: [
                { value: "latin", label: "Latin (Romaji / Phonetic)" },
                { value: "japanese", label: "Japanese (Katakana)" },
                { value: "korean", label: "Korean (Hangul)" },
                { value: "cyrillic", label: "Cyrillic" },
                { value: "devanagari", label: "Devanagari" },
                { value: "arabic", label: "Arabic" },
                { value: "hebrew", label: "Hebrew" },
                { value: "greek", label: "Greek" },
                { value: "thai", label: "Thai" }
            ]
            onOptionSelected: (v) => Theme.lyricsTransliterationTargetScript = v
        }
    }

    SettingsSectionTitle {
        visible: Theme.lyricsTranslationProvider === "gemini"
            || Theme.lyricsRomanizationProvider === "gemini"
            || Theme.lyricsTransliterationTargetScript !== "latin"
        text: Strings.t("Amuseic.Settings.Lyrics.GeminiSection")
        topGap: 6
    }

    SettingsInsetGroup {
        visible: Theme.lyricsTranslationProvider === "gemini"
            || Theme.lyricsRomanizationProvider === "gemini"
            || Theme.lyricsTransliterationTargetScript !== "latin"

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 9
            Layout.bottomMargin: 9
            spacing: 4
            Text {
                text: Strings.t("Amuseic.Settings.Lyrics.GeminiApiKey")
                font.family: Typography.fontFamily
                font.pixelSize: 13
                color: Theme.systemPrimary
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.lyricsGeminiApiKey
                    echoMode: modal.showGeminiKey ? TextInput.Normal : TextInput.Password
                    placeholderText: "AIza..."
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: Theme.lyricsGeminiApiKey = text
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
                Rectangle {
                    Layout.preferredWidth: 54
                    Layout.preferredHeight: 28
                    radius: 6
                    color: gEyeM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary
                    border.width: 1
                    border.color: modal.groupBorder
                    Text {
                        anchors.centerIn: parent
                        text: modal.showGeminiKey ? Strings.t("Amuseic.Settings.Lyrics.Hide") : Strings.t("Amuseic.Settings.Lyrics.Show")
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: Theme.systemPrimary
                    }
                    MouseArea {
                        id: gEyeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.showGeminiKey = !modal.showGeminiKey
                    }
                }
            }
        }
        SettingsRowSep {}
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.Lyrics.GeminiModel")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.GeminiModelDesc")
            currentValue: Theme.lyricsGeminiModel
            options: [
                { value: "gemini-flash-latest", label: "Gemini Flash Latest" },
                { value: "gemini-flash-lite-latest", label: "Gemini Flash-Lite Latest" },
                { value: "gemini-3.1-pro-preview", label: "Gemini 3.1 Pro Preview" },
                { value: "gemini-3.1-flash-lite", label: "Gemini 3.1 Flash-Lite" },
                { value: "gemini-3-flash-preview", label: "Gemini 3 Flash Preview" },
                { value: "gemini-2.5-flash", label: "Gemini 2.5 Flash" },
                { value: "gemini-2.5-pro", label: "Gemini 2.5 Pro" },
                { value: "gemini-2.5-flash-lite", label: "Gemini 2.5 Flash-Lite" },
                { value: "gemini-2.0-flash", label: "Gemini 2.0 Flash" },
                { value: "gemini-2.0-flash-lite", label: "Gemini 2.0 Flash-Lite" },
                { value: "gemma-4-31b-it", label: "Gemma 4-31B" },
                { value: "gemma-4-26b-a4b-it", label: "Gemma 4-26B MoE" }
            ]
            onOptionSelected: (v) => Theme.lyricsGeminiModel = v
        }
        SettingsRowSep {}
        SettingsPopupSelectRow {
            title: Strings.t("Amuseic.Settings.Lyrics.GeminiRomanizationModel")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.GeminiRomanizationModelDesc")
            currentValue: Theme.lyricsGeminiRomanizationModel
            options: [
                { value: "gemini-flash-latest", label: "Gemini Flash Latest" },
                { value: "gemini-flash-lite-latest", label: "Gemini Flash-Lite Latest" },
                { value: "gemini-3-flash-preview", label: "Gemini 3 Flash Preview" },
                { value: "gemini-3-pro-preview", label: "Gemini 3 Pro Preview" },
                { value: "gemini-2.5-flash", label: "Gemini 2.5 Flash" },
                { value: "gemini-2.5-pro", label: "Gemini 2.5 Pro" },
                { value: "gemini-2.5-flash-lite", label: "Gemini 2.5 Flash-Lite" },
                { value: "gemini-2.0-flash", label: "Gemini 2.0 Flash" },
                { value: "gemini-2.0-flash-lite", label: "Gemini 2.0 Flash-Lite" },
                { value: "gemma-4-31b-it", label: "Gemma 4-31B" },
                { value: "gemma-4-26b-a4b-it", label: "Gemma 4-26B MoE" }
            ]
            onOptionSelected: (v) => Theme.lyricsGeminiRomanizationModel = v
        }
    }

    SettingsSectionTitle {
        visible: Theme.lyricsTranslationProvider === "openrouter"
            || Theme.lyricsRomanizationProvider === "openrouter"
            || Theme.lyricsTransliterationTargetScript !== "latin"
        text: Strings.t("Amuseic.Settings.Lyrics.OpenRouterSection")
        topGap: 6
    }

    SettingsInsetGroup {
        visible: Theme.lyricsTranslationProvider === "openrouter"
            || Theme.lyricsRomanizationProvider === "openrouter"
            || Theme.lyricsTransliterationTargetScript !== "latin"

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 9
            Layout.bottomMargin: 9
            spacing: 4
            Text {
                text: Strings.t("Amuseic.Settings.Lyrics.OpenRouterApiKey")
                font.family: Typography.fontFamily
                font.pixelSize: 13
                color: Theme.systemPrimary
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.lyricsOpenRouterApiKey
                    echoMode: modal.showOpenRouterKey ? TextInput.Normal : TextInput.Password
                    placeholderText: "sk-or-..."
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: Theme.lyricsOpenRouterApiKey = text
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
                Rectangle {
                    Layout.preferredWidth: 54
                    Layout.preferredHeight: 28
                    radius: 6
                    color: orEyeM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary
                    border.width: 1
                    border.color: modal.groupBorder
                    Text {
                        anchors.centerIn: parent
                        text: modal.showOpenRouterKey ? Strings.t("Amuseic.Settings.Lyrics.Hide") : Strings.t("Amuseic.Settings.Lyrics.Show")
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: Theme.systemPrimary
                    }
                    MouseArea {
                        id: orEyeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.showOpenRouterKey = !modal.showOpenRouterKey
                    }
                }
            }
        }
        SettingsRowSep {}
        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 9
            Layout.bottomMargin: 9
            spacing: 4
            Text {
                text: Strings.t("Amuseic.Settings.Lyrics.OpenRouterModel")
                font.family: Typography.fontFamily
                font.pixelSize: 13
                color: Theme.systemPrimary
            }
            Basic.TextField {
                Layout.fillWidth: true
                text: Theme.lyricsOpenRouterModel
                placeholderText: "google/gemini-2.0-flash-001"
                font.family: Typography.fontFamily
                font.pixelSize: Typography.calloutSize
                color: Theme.systemPrimary
                onTextEdited: Theme.lyricsOpenRouterModel = text
                background: Rectangle {
                    radius: 7
                    color: Theme.systemQuinary
                    border.width: 1
                    border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                }
            }
        }
    }

    SettingsSectionTitle {
        visible: Theme.lyricsTranslationProvider === "deepl"
        text: Strings.t("Amuseic.Settings.Lyrics.DeepLSection")
        topGap: 6
    }

    SettingsInsetGroup {
        visible: Theme.lyricsTranslationProvider === "deepl"

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.topMargin: 9
            Layout.bottomMargin: 9
            spacing: 4
            Text {
                text: Strings.t("Amuseic.Settings.Lyrics.DeepLApiKey")
                font.family: Typography.fontFamily
                font.pixelSize: 13
                color: Theme.systemPrimary
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Basic.TextField {
                    Layout.fillWidth: true
                    text: Theme.lyricsDeepLApiKey
                    echoMode: modal.showDeepLKey ? TextInput.Normal : TextInput.Password
                    placeholderText: "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx:fx"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    color: Theme.systemPrimary
                    onTextEdited: Theme.lyricsDeepLApiKey = text
                    background: Rectangle {
                        radius: 7
                        color: Theme.systemQuinary
                        border.width: 1
                        border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                    }
                }
                Rectangle {
                    Layout.preferredWidth: 54
                    Layout.preferredHeight: 28
                    radius: 6
                    color: dlEyeM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary
                    border.width: 1
                    border.color: modal.groupBorder
                    Text {
                        anchors.centerIn: parent
                        text: modal.showDeepLKey ? Strings.t("Amuseic.Settings.Lyrics.Hide") : Strings.t("Amuseic.Settings.Lyrics.Show")
                        font.family: Typography.fontFamily
                        font.pixelSize: 11
                        color: Theme.systemPrimary
                    }
                    MouseArea {
                        id: dlEyeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.showDeepLKey = !modal.showDeepLKey
                    }
                }
            }
        }
    }

    SettingsInsetGroup {
        visible: Theme.lyricsTranslationProvider === "gemini"
            || Theme.lyricsTranslationProvider === "openrouter"
            || Theme.lyricsRomanizationProvider === "gemini"
            || Theme.lyricsRomanizationProvider === "openrouter"

        SettingsExpandRow {
            title: Strings.t("Amuseic.Settings.Lyrics.AdvancedPrompts")
            expanded: modal.lyricsPromptsExpanded
            onToggled: modal.lyricsPromptsExpanded = !modal.lyricsPromptsExpanded
        }
        SettingsRowSep { visible: modal.lyricsPromptsExpanded }
        SettingsSwitchRow {
            visible: modal.lyricsPromptsExpanded
            title: Strings.t("Amuseic.Settings.Lyrics.OverrideAiPrompt")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.OverrideAiPromptDesc")
            checked: Theme.lyricsOverrideGeminiPrompt
            onToggled: (v) => Theme.lyricsOverrideGeminiPrompt = v
        }
        ColumnLayout {
            visible: modal.lyricsPromptsExpanded && Theme.lyricsOverrideGeminiPrompt
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.bottomMargin: 9
            spacing: 4
            Basic.TextField {
                Layout.fillWidth: true
                text: Theme.lyricsCustomGeminiPrompt
                placeholderText: Strings.t("Amuseic.Settings.Lyrics.CustomPromptPlaceholder")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.calloutSize
                color: Theme.systemPrimary
                onTextEdited: Theme.lyricsCustomGeminiPrompt = text
                background: Rectangle {
                    radius: 7
                    color: Theme.systemQuinary
                    border.width: 1
                    border.color: parent.activeFocus ? Theme.accentColor : Theme.glassMaterialInnerStroke
                }
            }
        }
        SettingsRowSep { visible: modal.lyricsPromptsExpanded }
        SettingsSwitchRow {
            visible: modal.lyricsPromptsExpanded
            title: Strings.t("Amuseic.Settings.Lyrics.OverrideAiRomanizePrompt")
            subtitle: Strings.t("Amuseic.Settings.Lyrics.OverrideAiRomanizePromptDesc")
            checked: Theme.lyricsOverrideGeminiRomanizePrompt
            onToggled: (v) => Theme.lyricsOverrideGeminiRomanizePrompt = v
        }
        ColumnLayout {
            visible: modal.lyricsPromptsExpanded && Theme.lyricsOverrideGeminiRomanizePrompt
            Layout.fillWidth: true
            Layout.leftMargin: 14
            Layout.rightMargin: 14
            Layout.bottomMargin: 9
            spacing: 4
            Basic.TextField {
                Layout.fillWidth: true
                text: Theme.lyricsCustomGeminiRomanizePrompt
                placeholderText: Strings.t("Amuseic.Settings.Lyrics.CustomRomanizePromptPlaceholder")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.calloutSize
                color: Theme.systemPrimary
                onTextEdited: Theme.lyricsCustomGeminiRomanizePrompt = text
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
