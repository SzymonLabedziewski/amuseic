pragma Singleton
import QtQuick

QtObject {
    id: theme

    property string colorMode: "auto"
    property string accentPreset: "blue"
    property bool increasedContrast: false
    property bool fullScreenModalOpen: false
    property bool reducedMotion: false
    property bool reducePlayerMotion: false
    property bool animatedArt: true
    property bool miniPlayerOnTop: false
    property string searchScope: "apple_music"
    property string startupRoute: "/home"
    property bool useListeningHistory: true
    property bool libraryAddPlaylistSongs: true
    property bool libraryAddFavoriteSongs: true
    property bool downloadPinsEnabled: false
    property bool allowExplicitContent: true
    property bool notifyArtistsAndShows: true
    property bool notifyFriends: true
    property bool ambientPageTint: true

    property string activeThemeId: "default"
    property bool allowCustomQmlSlots: false
    property bool themeDebugEnabled: false
    property bool themeDebugShowBounds: false
    property bool themeDebugPickerActive: false
    property var themeConfigs: ({})
    property var installedThemes: []
    property var activeThemeData: ({})
    property var dynamicTokenOverrides: ({})
    property var dynamicStyleOverrides: ({})
    property var _dynamicStyleRules: []
    property var _parsedPathCache: ({})
    property int baseThemeRevision: 0
    property int activeThemeRevision: 0
    property string customSlotError: ""

    property bool sidebarBlurBleed: true
    property real glassTintOpacity: 0.42
    property real glassBlurStrength: 0.90
    property real glassSaturation: 1.85
    property int rightPanelWidth: 320

    property int lyricsFontSize: 28
    property int fullscreenLyricsFontSize: 38
    property string lyricsRenderer: "youly"
    property bool lyricsBlurInactive: true
    property bool lyricsRelaxScroll: false
    property string lyricsLargerTextMode: "lyrics"
    property bool lyricsOfflineRomanization: false
    property bool lyricsCompactPronunciation: true
    property bool lyricsPronounceLatinWords: true
    property bool lyricsExternalEnabled: true
    property bool lyricsPreferExternal: false
    property string lyricsPreferredProvider: "auto"
    property string lyricsCustomKpoeUrl: ""
    property string lyricsProviderOrder: "kpoe,lrcred,unison,lrclib"
    property string lyricsSourceOrder: "lyricsplus,qq"
    property bool lyricsPreferUnisonVideo: false
    property string lyricsCacheStrategy: "aggressive"
    property string lyricsTranslationProvider: "google"
    property string lyricsRomanizationProvider: "offline"
    property string lyricsTransliterationTargetScript: "latin"
    property bool lyricsOverrideTranslateTarget: false
    property string lyricsCustomTranslateTarget: ""
    property string lyricsGeminiApiKey: ""
    property string lyricsGeminiModel: "gemini-2.5-flash"
    property string lyricsGeminiRomanizationModel: "gemini-2.5-flash"
    property string lyricsOpenRouterApiKey: ""
    property string lyricsOpenRouterModel: "google/gemini-2.0-flash-001"
    property string lyricsDeepLApiKey: ""
    property bool lyricsOverrideGeminiPrompt: false
    property string lyricsCustomGeminiPrompt: ""
    property bool lyricsOverrideGeminiRomanizePrompt: false
    property string lyricsCustomGeminiRomanizePrompt: ""

    property bool gaplessPlayback: true
    property bool soundCheck: false
    property bool dolbyPassthrough: false
    property bool castTvVisuals: false
    property string castTvPreset: "1080p60"
    property int castTvBitrateKbps: 8000
    readonly property int castTvWidth: castTvPreset.indexOf("1080p") === 0 ? 1920 : 1280
    readonly property int castTvHeight: castTvPreset.indexOf("1080p") === 0 ? 1080 : 720
    readonly property int castTvFps: castTvPreset.indexOf("60") >= 0 ? 60 : 30
    property var recentSearches: []
    property bool castLocalScreen: false
    property string crossfadeMode: "automatic"
    property int crossfadeDurationSec: 5

    property bool eqEnabled: false
    property string eqPreset: "Flat"
    property var eqBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    property real eqPreampDb: 0.0
    property real eqSpatializer: 0.0
    property real eqBassBoost: 0.0
    property real eqClarity: 0.0
    property bool eqAutoPreamp: true
    property bool eqLimiterEnabled: true
    property real eqLimiterCeilingDb: -0.5
    property real eqBandQ: 1.41
    property real eqBalance: 0.0
    property bool eqMonoDownmix: false
    property real eqSubsonicHpfHz: 0.0
    property real eqCrossfeed: 0.0
    property real eqBassFreqHz: 85.0
    property real eqClarityFreqHz: 3500.0
    property string audioQuality: "aac"
    property bool songCacheEnabled: true
    property bool captureMediaKeys: false
    property int songCacheMaxMb: 512
    property var downloadedIds: []
    property var downloadingIds: []

    function isTrackDownloaded(id, catalogId) {
        if (!id && !catalogId) return false
        const arr = downloadedIds || []
        for (let i = 0; i < arr.length; i++) {
            const v = arr[i]
            if ((id && v === id) || (catalogId && v === catalogId)) return true
        }
        return false
    }

    function isTrackDownloading(id, catalogId) {
        if (!id && !catalogId) return false
        const arr = downloadingIds || []
        for (let i = 0; i < arr.length; i++) {
            const v = arr[i]
            if ((id && v === id) || (catalogId && v === catalogId)) return true
        }
        return false
    }
    property bool singFeatureEnabled: false
    property string singBackend: "onnx_gpu"
    property string singModel: "htdemucs"

    property bool discordRpcEnabled: false
    property string discordClientId: ""
    property string discordDetailsFormat: "{title}"
    property string discordStateFormat: "{artist}"
    property string discordLargeTextFormat: "{album}"
    property bool discordShowTimestamps: true
    property bool discordShowArtwork: true
    property bool discordShowWhenPaused: false
    property bool discordShowButton: true
    property int discordActivityType: 2

    property bool lastfmEnabled: false
    property string lastfmApiKey: ""
    property string lastfmApiSecret: ""
    property string lastfmSessionKey: ""
    property string lastfmUsername: ""
    property int lastfmScrobblePercent: 50
    property bool listenbrainzEnabled: false
    property string listenbrainzToken: ""
    property string listenbrainzUsername: ""
    property int listenbrainzScrobblePercent: 50
    property bool wrapperEnabled: false
    property string wrapperUrl: ""
    property string appLanguage: "auto"
    property string authStorefront: ""

    property int windowWidth: 1280
    property int windowHeight: 800
    property int windowX: -1
    property int windowY: -1
    property bool windowHasPosition: false
    property bool windowMaximized: false
    property real uiScale: 1.0
    property string albumsSortKey: "title"
    property bool albumsSortAsc: true
    property string songsSortKey: "title"
    property bool songsSortAsc: true
    property string fullscreenRightPaneMode: "lyrics"
    property bool lyricsDrawerOpen: false
    property bool queueDrawerOpen: false
    property bool lyricsShowTranslation: false
    property bool lyricsShowTransliteration: false

    function integrationsConfigJson() {
        return JSON.stringify({
            discordRpcEnabled: discordRpcEnabled,
            discordClientId: discordClientId,
            discordDetailsFormat: discordDetailsFormat,
            discordStateFormat: discordStateFormat,
            discordLargeTextFormat: discordLargeTextFormat,
            discordShowTimestamps: discordShowTimestamps,
            discordShowArtwork: discordShowArtwork,
            discordShowWhenPaused: discordShowWhenPaused,
            discordShowButton: discordShowButton,
            discordActivityType: discordActivityType,
            lastfmEnabled: lastfmEnabled,
            lastfmApiKey: lastfmApiKey,
            lastfmApiSecret: lastfmApiSecret,
            lastfmSessionKey: lastfmSessionKey,
            lastfmUsername: lastfmUsername,
            lastfmScrobblePercent: lastfmScrobblePercent,
            listenbrainzEnabled: listenbrainzEnabled,
            listenbrainzToken: listenbrainzToken,
            listenbrainzUsername: listenbrainzUsername,
            listenbrainzScrobblePercent: listenbrainzScrobblePercent,
            wrapperUrl: wrapperEnabled ? wrapperUrl : ""
        })
    }

    function lyricsConfigJson() {
        return JSON.stringify({
            lyricsProviderOrder: lyricsProviderOrder,
            lyricsSourceOrder: lyricsSourceOrder,
            customKpoeUrl: lyricsCustomKpoeUrl,
            preferUnisonVideo: lyricsPreferUnisonVideo,
            cacheStrategy: lyricsCacheStrategy,
            translationProvider: lyricsTranslationProvider,
            romanizationProvider: lyricsRomanizationProvider,
            transliterationTargetScript: lyricsTransliterationTargetScript,
            overrideTranslateTarget: lyricsOverrideTranslateTarget,
            customTranslateTarget: lyricsCustomTranslateTarget,
            geminiApiKey: lyricsGeminiApiKey,
            geminiModel: lyricsGeminiModel,
            geminiRomanizationModel: lyricsGeminiRomanizationModel,
            openRouterApiKey: lyricsOpenRouterApiKey,
            openRouterModel: lyricsOpenRouterModel,
            deeplApiKey: lyricsDeepLApiKey,
            overrideGeminiPrompt: lyricsOverrideGeminiPrompt,
            customGeminiPrompt: lyricsCustomGeminiPrompt,
            overrideGeminiRomanizePrompt: lyricsOverrideGeminiRomanizePrompt,
            customGeminiRomanizePrompt: lyricsCustomGeminiRomanizePrompt
        })
    }

    function eqConfigJson() {
        return JSON.stringify({
            enabled: eqEnabled,
            preset: eqPreset,
            bands_db: eqBands,
            preamp_db: eqPreampDb,
            spatializer: eqSpatializer,
            bass_boost: eqBassBoost,
            clarity: eqClarity,
            auto_preamp: eqAutoPreamp,
            limiter_enabled: eqLimiterEnabled,
            limiter_ceiling_db: eqLimiterCeilingDb,
            band_q: eqBandQ,
            balance: eqBalance,
            mono_downmix: eqMonoDownmix,
            subsonic_hpf_hz: eqSubsonicHpfHz,
            crossfeed: eqCrossfeed,
            bass_freq_hz: eqBassFreqHz,
            clarity_freq_hz: eqClarityFreqHz
        })
    }

    property real dockedLeftInset: 0
    property real dockedRightInset: 0

    property var socialBadgingMap: ({})
    property int socialBadgingRevision: 0

    function setSocialBadgingJson(rawJson) {
        try {
            const parsed = JSON.parse(rawJson || "{}")
            socialBadgingMap = (parsed && typeof parsed === "object") ? parsed : ({})
        } catch (e) {
            socialBadgingMap = ({})
        }
        socialBadgingRevision += 1
    }

    function socialBadgesFor(itemId, catalogId, maxCount) {
        const _rev = socialBadgingRevision
        const m = socialBadgingMap
        if (!m) return []
        const key1 = itemId || ""
        const key2 = catalogId || ""
        let list = (key1.length > 0 && Array.isArray(m[key1])) ? m[key1] : null
        if (!list && key2.length > 0 && Array.isArray(m[key2])) {
            list = m[key2]
        }
        if (!list || list.length === 0) return []
        const lim = (typeof maxCount === "number" && maxCount > 0) ? maxCount : 3
        return list.slice(0, lim)
    }

    property var _appBridge: null
    property bool settingsLoaded: false

    function cachedVideoUrl(url) {
        if (!url || url.length === 0) return ""
        if (_appBridge && typeof _appBridge.cached_video_url === "function") {
            return _appBridge.cached_video_url(url)
        }
        return url
    }
    property bool _loadingSettings: false
    property bool _savePending: false

    function themeConfigFor(id) {
        const key = id || "default"
        if (themeConfigs && typeof themeConfigs === "object" && themeConfigs[key] && typeof themeConfigs[key] === "object") {
            return themeConfigs[key]
        }
        return ({})
    }

    function refreshThemes() {
        if (!_appBridge || typeof _appBridge.list_themes_json !== "function") return
        try {
            const list = JSON.parse(_appBridge.list_themes_json() || "[]")
            installedThemes = Array.isArray(list) ? list : []
        } catch (e) {
            installedThemes = []
        }
        applyActiveTheme()
    }

    function _compileDynamicStyleRules(stylesObj) {
        if (!stylesObj || typeof stylesObj !== "object") return []
        const keys = Object.keys(stylesObj)
        const rules = []
        for (let i = 0; i < keys.length; i++) {
            const sel = keys[i]
            const props = stylesObj[sel]
            if (!props || typeof props !== "object") continue
            const chain = _parseSelectorChain(sel)
            if (!chain || chain.length === 0) continue
            let spec = 0
            for (let j = 0; j < chain.length; j++) {
                const seg = chain[j]
                if (seg.tag && seg.tag !== "*") spec += 1
                spec += seg.classes.length * 10 + seg.pseudos.length * 10 + (seg.pe ? 1 : 0)
            }
            rules.push({ chain: chain, specificity: spec, order: i, props: props })
        }
        rules.sort(function(a, b) {
            if (b.specificity !== a.specificity) return b.specificity - a.specificity
            return b.order - a.order
        })
        return rules
    }

    function setDynamicPalette(tokens, styles) {
        dynamicTokenOverrides = (tokens && typeof tokens === "object") ? tokens : ({})
        dynamicStyleOverrides = (styles && typeof styles === "object") ? styles : ({})
        _dynamicStyleRules = _compileDynamicStyleRules(dynamicStyleOverrides)
        activeThemeRevision += 1
    }

    function clearDynamicPalette() {
        const hadTokens = dynamicTokenOverrides && Object.keys(dynamicTokenOverrides).length > 0
        const hadStyles = dynamicStyleOverrides && Object.keys(dynamicStyleOverrides).length > 0
        if (!hadTokens && !hadStyles) return
        dynamicTokenOverrides = ({})
        dynamicStyleOverrides = ({})
        _dynamicStyleRules = []
        activeThemeRevision += 1
    }

    function applyActiveTheme() {
        if (!_appBridge || typeof _appBridge.load_theme_json !== "function") return
        const id = activeThemeId || "default"
        let fallbackErr = ""
        try {
            const raw = _appBridge.load_theme_json(id, JSON.stringify(themeConfigFor(id)))
            const parsed = JSON.parse(raw || "{}")
            activeThemeData = (parsed && typeof parsed === "object") ? parsed : ({})
            if (activeThemeData.fallbackToDefault === true) {
                fallbackErr = String(activeThemeData.fallbackReason || "Theme failed to load; reverted to Default.")
                if (activeThemeId !== "default") {
                    activeThemeId = "default"
                }
            }
        } catch (e) {
            activeThemeData = ({})
        }
        dynamicTokenOverrides = ({})
        dynamicStyleOverrides = ({})
        _dynamicStyleRules = []
        customSlotError = fallbackErr
        baseThemeRevision += 1
        activeThemeRevision += 1
    }

    function selectTheme(id) {
        const nextId = (id && String(id).length > 0) ? String(id) : "default"
        activeThemeId = nextId
        applyActiveTheme()
        saveSettings()
    }

    function setThemeConfigValue(themeId, key, val) {
        const tid = themeId || activeThemeId || "default"
        const next = Object.assign({}, themeConfigs || {})
        const bucket = Object.assign({}, next[tid] || {})
        bucket[key] = val
        next[tid] = bucket
        themeConfigs = next
        if (tid === activeThemeId) {
            applyActiveTheme()
        }
        saveSettings()
    }

    function resetThemeConfig(themeId) {
        const tid = themeId || activeThemeId || "default"
        const next = Object.assign({}, themeConfigs || {})
        delete next[tid]
        themeConfigs = next
        if (tid === activeThemeId) {
            applyActiveTheme()
        }
        saveSettings()
    }

    function _rawToken(key) {
        const _rev = activeThemeRevision
        const dyn = dynamicTokenOverrides
        if (dyn && dyn[key] !== undefined && dyn[key] !== null) return dyn[key]
        const data = activeThemeData
        if (!data || typeof data !== "object") return undefined
        const modeBucket = isDark ? data.dark : data.light
        if (modeBucket && modeBucket[key] !== undefined && modeBucket[key] !== null) return modeBucket[key]
        if (data.common && data.common[key] !== undefined && data.common[key] !== null) return data.common[key]
        return undefined
    }

    function _colorToken(key, fallback) {
        const v = _rawToken(key)
        if (typeof v === "string" && v.length > 0) return Qt.color(v)
        return fallback
    }

    function _numToken(key, fallback) {
        const v = _rawToken(key)
        const n = Number(v)
        return (v !== undefined && isFinite(n)) ? n : fallback
    }

    function _intToken(key, fallback) {
        const v = _rawToken(key)
        const n = Number(v)
        return (v !== undefined && isFinite(n)) ? Math.round(n) : fallback
    }

    function _layoutVal(key, fallback) {
        const _rev = activeThemeRevision
        const data = activeThemeData
        if (data && data.layout && data.layout[key] !== undefined && data.layout[key] !== null) {
            return data.layout[key]
        }
        return fallback
    }

    function _parseSelectorChain(selStr) {
        const key = String(selStr || "").trim()
        if (key.length === 0) return []
        const cached = _parsedPathCache[key]
        if (cached) return cached

        const parts = []
        let cur = ""
        let pendingComb = null
        let sawSpace = false
        for (let i = 0; i < key.length; i++) {
            const ch = key.charAt(i)
            if (ch === ">") {
                if (cur.length > 0) {
                    parts.push({ comb: pendingComb, raw: cur })
                    cur = ""
                }
                pendingComb = ">"
                sawSpace = false
            } else if (ch === " " || ch === "\t") {
                if (cur.length > 0) {
                    parts.push({ comb: pendingComb, raw: cur })
                    cur = ""
                    sawSpace = true
                } else if (pendingComb === null && parts.length > 0) {
                    sawSpace = true
                }
            } else {
                if (pendingComb === null && sawSpace && parts.length > 0) {
                    pendingComb = " "
                }
                sawSpace = false
                cur += ch
            }
        }
        if (cur.length > 0) parts.push({ comb: pendingComb, raw: cur })

        const chain = []
        for (let p = 0; p < parts.length; p++) {
            const raw = parts[p].raw
            let idx = 0
            let tag = null
            const classes = []
            const pseudos = []
            let pe = null

            let tStart = idx
            while (idx < raw.length && raw.charAt(idx) !== "." && raw.charAt(idx) !== ":") idx++
            if (idx > tStart) {
                const t = raw.slice(tStart, idx)
                tag = (t === "Modal" ? "SettingsModal" : t)
            }
            while (idx < raw.length) {
                if (raw.charAt(idx) === ".") {
                    idx++
                    const s = idx
                    while (idx < raw.length && raw.charAt(idx) !== "." && raw.charAt(idx) !== ":") idx++
                    const c = raw.slice(s, idx).toLowerCase()
                    if (c.length > 0) classes.push(c)
                } else if (raw.charAt(idx) === ":") {
                    const isElem = (idx + 1 < raw.length && raw.charAt(idx + 1) === ":")
                    idx += isElem ? 2 : 1
                    const s = idx
                    while (idx < raw.length && raw.charAt(idx) !== "." && raw.charAt(idx) !== ":") idx++
                    let tok = raw.slice(s, idx).toLowerCase()
                    if (tok.length === 0) continue
                    if (isElem) {
                        pe = tok
                    } else {
                        if (tok === "pressed") tok = "active"
                        else if (tok === "checked") tok = "selected"
                        pseudos.push(tok)
                    }
                } else {
                    idx++
                }
            }
            chain.push({
                comb: p === 0 ? null : (parts[p].comb || " "),
                tag: tag,
                classes: classes,
                pseudos: pseudos,
                pe: pe
            })
        }
        _parsedPathCache[key] = chain
        return chain
    }

    function _tagMatches(qTag, rTag) {
        if (!rTag || rTag === "*") return true
        if (qTag === rTag) return true
        if (rTag === "SidePanel" && (qTag === "UpNextDrawer" || qTag === "LyricsDrawer")) return true
        if ((rTag === "Modal" || rTag === "SettingsModal") && (qTag === "Modal" || qTag === "SettingsModal")) return true
        return false
    }

    function _segmentMatches(qSeg, rSeg) {
        if (rSeg.tag && !_tagMatches(qSeg.tag, rSeg.tag)) return false
        if ((rSeg.pe || null) !== (qSeg.pe || null)) return false
        const rCls = rSeg.classes || []
        const qCls = qSeg.classes || []
        for (let i = 0; i < rCls.length; i++) {
            if (qCls.indexOf(rCls[i]) === -1) return false
        }
        const rPs = rSeg.pseudos || []
        const qPs = qSeg.pseudos || []
        for (let i = 0; i < rPs.length; i++) {
            if (qPs.indexOf(rPs[i]) === -1) return false
        }
        return true
    }

    function _matchChainFrom(qChain, qi, rChain, ri) {
        if (ri === 0) return true
        const comb = rChain[ri].comb
        if (comb === ">") {
            if (qi === 0) return false
            return _segmentMatches(qChain[qi - 1], rChain[ri - 1]) && _matchChainFrom(qChain, qi - 1, rChain, ri - 1)
        }
        for (let k = qi - 1; k >= 0; k--) {
            if (_segmentMatches(qChain[k], rChain[ri - 1]) && _matchChainFrom(qChain, k, rChain, ri - 1)) {
                return true
            }
        }
        return false
    }

    function _chainMatches(qChain, rChain) {
        if (!qChain || !rChain || qChain.length === 0 || rChain.length === 0) return false
        const qLast = qChain.length - 1
        const rLast = rChain.length - 1
        if (!_segmentMatches(qChain[qLast], rChain[rLast])) return false
        return _matchChainFrom(qChain, qLast, rChain, rLast)
    }

    function _styleRaw(comp, prop) {
        const _rev = activeThemeRevision
        const qChain = _parseSelectorChain(comp)
        if (qChain.length === 0) return undefined
        const dynRules = _dynamicStyleRules
        if (Array.isArray(dynRules) && dynRules.length > 0) {
            for (let i = 0; i < dynRules.length; i++) {
                const r = dynRules[i]
                if (r.props && r.props[prop] !== undefined && r.props[prop] !== null && _chainMatches(qChain, r.chain)) {
                    return r.props[prop]
                }
            }
        }
        const data = activeThemeData
        if (!data || !data.styles) return undefined
        const rules = isDark ? data.styles.dark : data.styles.light
        if (!Array.isArray(rules)) return undefined
        for (let i = 0; i < rules.length; i++) {
            const r = rules[i]
            if (r.props && r.props[prop] !== undefined && r.props[prop] !== null && _chainMatches(qChain, r.chain)) {
                return r.props[prop]
            }
        }
        return undefined
    }

    function hasStyle(comp, prop) {
        return _styleRaw(comp, prop) !== undefined
    }

    function styleStr(comp, prop, fallback) {
        const v = _styleRaw(comp, prop)
        return (typeof v === "string" && v.length > 0) ? v : fallback
    }

    function styleColor(comp, prop, fallback) {
        const v = _styleRaw(comp, prop)
        return (typeof v === "string" && v.length > 0) ? Qt.color(v) : fallback
    }

    function fadeFrom(baseColor, targetColor) {
        const b = Qt.color(baseColor)
        if (b.a < 0.004) {
            const t = Qt.color(targetColor)
            return Qt.rgba(t.r, t.g, t.b, 0.0)
        }
        return b
    }

    function styleNum(comp, prop, fallback) {
        const v = _styleRaw(comp, prop)
        const n = Number(v)
        return (v !== undefined && isFinite(n)) ? n : fallback
    }

    function styleInt(comp, prop, fallback) {
        const v = _styleRaw(comp, prop)
        const n = Number(v)
        return (v !== undefined && isFinite(n)) ? Math.round(n) : fallback
    }

    function styleBool(comp, prop, fallback) {
        const v = _styleRaw(comp, prop)
        return typeof v === "boolean" ? v : fallback
    }

    function styleObj(comp, prop) {
        const v = _styleRaw(comp, prop)
        return (v && typeof v === "object") ? v : null
    }

    function styleTransitionMs(comp, fallback) {
        if (reducedMotion) return 0
        const v = _styleRaw(comp, "transitionDuration")
        if (v !== undefined && isFinite(Number(v))) return Math.max(0, Math.round(Number(v)))
        const g = _styleRaw("*", "transitionDuration")
        if (g !== undefined && isFinite(Number(g))) return Math.max(0, Math.round(Number(g)))
        return fallback
    }

    function styleFontWeight(comp, fallback) {
        const v = _styleRaw(comp, "fontWeight")
        if (v === undefined || !isFinite(Number(v))) return fallback
        const w = Math.round(Number(v))
        if (w <= 150) return Font.Thin
        if (w <= 250) return Font.ExtraLight
        if (w <= 350) return Font.Light
        if (w <= 450) return Font.Normal
        if (w <= 550) return Font.Medium
        if (w <= 650) return Font.DemiBold
        if (w <= 750) return Font.Bold
        if (w <= 850) return Font.ExtraBold
        return Font.Black
    }

    function applyTextTransform(comp, text) {
        const s = String(text || "")
        const tf = styleStr(comp, "textTransform", styleStr("Typography", "textTransform", "none"))
        if (tf === "uppercase") return s.toUpperCase()
        if (tf === "lowercase") return s.toLowerCase()
        if (tf === "capitalize") return s.replace(/\b\w/g, function(ch) { return ch.toUpperCase() })
        return s
    }

    // Loads settings once. Both AppBridge and PlayerBridge call it on completion,
    // since QML runs sibling onCompleted handlers in no fixed order.
    function loadFromBridge(appBridge) {
        if (_appBridge && _appBridge === appBridge) return
        _appBridge = appBridge
        if (!appBridge || typeof appBridge.load_settings_json !== "function") {
            refreshThemes()
            settingsLoaded = true
            return
        }
        const raw = appBridge.load_settings_json()
        if (!raw || raw.length === 0) {
            refreshThemes()
            settingsLoaded = true
            return
        }
        _loadingSettings = true
        try {
            const s = JSON.parse(raw)
            if (typeof s.colorMode === "string") colorMode = s.colorMode
            if (typeof s.activeThemeId === "string" && s.activeThemeId.length > 0) activeThemeId = s.activeThemeId
            if (typeof s.allowCustomQmlSlots === "boolean") allowCustomQmlSlots = s.allowCustomQmlSlots
            if (typeof s.themeDebugEnabled === "boolean") themeDebugEnabled = s.themeDebugEnabled
            if (s.themeConfigs && typeof s.themeConfigs === "object" && !Array.isArray(s.themeConfigs)) themeConfigs = s.themeConfigs
            if (typeof s.accentPreset === "string") accentPreset = s.accentPreset
            if (typeof s.increasedContrast === "boolean") increasedContrast = s.increasedContrast
            if (typeof s.reducedMotion === "boolean") reducedMotion = s.reducedMotion
            if (typeof s.reducePlayerMotion === "boolean") reducePlayerMotion = s.reducePlayerMotion
            if (typeof s.animatedArt === "boolean") animatedArt = s.animatedArt
            if (typeof s.miniPlayerOnTop === "boolean") miniPlayerOnTop = s.miniPlayerOnTop
            if (s.searchScope === "apple_music" || s.searchScope === "library") searchScope = s.searchScope
            if (s.startupRoute === "/home" || s.startupRoute === "/new" || s.startupRoute === "/radio" || s.startupRoute === "/search"
                || s.startupRoute === "/library/recently-added" || s.startupRoute === "/library/songs"
                || s.startupRoute === "/library/albums" || s.startupRoute === "/library/artist/all"
                || s.startupRoute === "/library/made-for-you" || s.startupRoute === "/library/downloaded") {
                startupRoute = s.startupRoute
            }
            if (typeof s.useListeningHistory === "boolean") useListeningHistory = s.useListeningHistory
            if (typeof s.libraryAddPlaylistSongs === "boolean") libraryAddPlaylistSongs = s.libraryAddPlaylistSongs
            if (typeof s.libraryAddFavoriteSongs === "boolean") libraryAddFavoriteSongs = s.libraryAddFavoriteSongs
            if (typeof s.downloadPinsEnabled === "boolean") downloadPinsEnabled = s.downloadPinsEnabled
            if (typeof s.allowExplicitContent === "boolean") allowExplicitContent = s.allowExplicitContent
            if (typeof s.notifyArtistsAndShows === "boolean") notifyArtistsAndShows = s.notifyArtistsAndShows
            if (typeof s.notifyFriends === "boolean") notifyFriends = s.notifyFriends
            if (typeof s.ambientPageTint === "boolean") ambientPageTint = s.ambientPageTint
            if (typeof s.sidebarBlurBleed === "boolean") sidebarBlurBleed = s.sidebarBlurBleed
            if (typeof s.glassTintOpacity === "number") glassTintOpacity = Math.max(0.15, Math.min(0.85, s.glassTintOpacity))
            if (typeof s.glassBlurStrength === "number") glassBlurStrength = Math.max(0.20, Math.min(1.0, s.glassBlurStrength))
            if (typeof s.glassSaturation === "number") glassSaturation = Math.max(0.60, Math.min(2.4, s.glassSaturation))
            if (typeof s.rightPanelWidth === "number") rightPanelWidth = Math.max(280, Math.min(440, Math.round(s.rightPanelWidth)))
            if (typeof s.lyricsFontSize === "number") lyricsFontSize = Math.max(18, Math.min(36, Math.round(s.lyricsFontSize)))
            if (typeof s.fullscreenLyricsFontSize === "number") fullscreenLyricsFontSize = Math.max(28, Math.min(56, Math.round(s.fullscreenLyricsFontSize)))
            if (s.lyricsRenderer === "youly" || s.lyricsRenderer === "yourLyrics") lyricsRenderer = s.lyricsRenderer
            if (typeof s.lyricsBlurInactive === "boolean") lyricsBlurInactive = s.lyricsBlurInactive
            if (typeof s.lyricsRelaxScroll === "boolean") lyricsRelaxScroll = s.lyricsRelaxScroll
            if (s.lyricsLargerTextMode === "lyrics" || s.lyricsLargerTextMode === "romanization") lyricsLargerTextMode = s.lyricsLargerTextMode
            if (typeof s.lyricsOfflineRomanization === "boolean") lyricsOfflineRomanization = s.lyricsOfflineRomanization
            if (typeof s.lyricsCompactPronunciation === "boolean") lyricsCompactPronunciation = s.lyricsCompactPronunciation
            if (typeof s.lyricsPronounceLatinWords === "boolean") lyricsPronounceLatinWords = s.lyricsPronounceLatinWords
            if (typeof s.lyricsExternalEnabled === "boolean") lyricsExternalEnabled = s.lyricsExternalEnabled
            if (typeof s.lyricsPreferExternal === "boolean") lyricsPreferExternal = s.lyricsPreferExternal
            if (typeof s.lyricsPreferredProvider === "string") lyricsPreferredProvider = s.lyricsPreferredProvider
            if (typeof s.lyricsCustomKpoeUrl === "string") lyricsCustomKpoeUrl = s.lyricsCustomKpoeUrl
            if (typeof s.lyricsProviderOrder === "string") lyricsProviderOrder = s.lyricsProviderOrder
            if (typeof s.lyricsSourceOrder === "string") { const ksrc = s.lyricsSourceOrder.split(",").map(x => x.trim().toLowerCase()).filter(x => x === "lyricsplus" || x === "qq"); lyricsSourceOrder = ksrc.length > 0 ? ksrc.join(",") : "lyricsplus,qq" }
            if (typeof s.lyricsPreferUnisonVideo === "boolean") lyricsPreferUnisonVideo = s.lyricsPreferUnisonVideo
            if (typeof s.lyricsCacheStrategy === "string") lyricsCacheStrategy = s.lyricsCacheStrategy
            if (typeof s.lyricsTranslationProvider === "string") lyricsTranslationProvider = s.lyricsTranslationProvider
            if (typeof s.lyricsRomanizationProvider === "string") lyricsRomanizationProvider = s.lyricsRomanizationProvider
            if (typeof s.lyricsTransliterationTargetScript === "string") lyricsTransliterationTargetScript = s.lyricsTransliterationTargetScript
            if (typeof s.lyricsOverrideTranslateTarget === "boolean") lyricsOverrideTranslateTarget = s.lyricsOverrideTranslateTarget
            if (typeof s.lyricsCustomTranslateTarget === "string") lyricsCustomTranslateTarget = s.lyricsCustomTranslateTarget
            if (typeof s.lyricsGeminiApiKey === "string") lyricsGeminiApiKey = s.lyricsGeminiApiKey
            if (typeof s.lyricsGeminiModel === "string") lyricsGeminiModel = s.lyricsGeminiModel
            if (typeof s.lyricsGeminiRomanizationModel === "string") lyricsGeminiRomanizationModel = s.lyricsGeminiRomanizationModel
            if (typeof s.lyricsOpenRouterApiKey === "string") lyricsOpenRouterApiKey = s.lyricsOpenRouterApiKey
            if (typeof s.lyricsOpenRouterModel === "string") lyricsOpenRouterModel = s.lyricsOpenRouterModel
            if (typeof s.lyricsDeepLApiKey === "string") lyricsDeepLApiKey = s.lyricsDeepLApiKey
            if (typeof s.lyricsOverrideGeminiPrompt === "boolean") lyricsOverrideGeminiPrompt = s.lyricsOverrideGeminiPrompt
            if (typeof s.lyricsCustomGeminiPrompt === "string") lyricsCustomGeminiPrompt = s.lyricsCustomGeminiPrompt
            if (typeof s.lyricsOverrideGeminiRomanizePrompt === "boolean") lyricsOverrideGeminiRomanizePrompt = s.lyricsOverrideGeminiRomanizePrompt
            if (typeof s.lyricsCustomGeminiRomanizePrompt === "string") lyricsCustomGeminiRomanizePrompt = s.lyricsCustomGeminiRomanizePrompt
            if (typeof s.gaplessPlayback === "boolean") gaplessPlayback = s.gaplessPlayback
            if (typeof s.soundCheck === "boolean") soundCheck = s.soundCheck
            if (typeof s.dolbyPassthrough === "boolean") dolbyPassthrough = s.dolbyPassthrough
            if (typeof s.castTvVisuals === "boolean") castTvVisuals = s.castTvVisuals
            if (typeof s.castTvPreset === "string" && (s.castTvPreset === "720p30" || s.castTvPreset === "720p60" || s.castTvPreset === "1080p30" || s.castTvPreset === "1080p60")) castTvPreset = s.castTvPreset
            if (typeof s.castTvBitrateKbps === "number") castTvBitrateKbps = Math.max(2500, Math.min(16000, Math.round(s.castTvBitrateKbps / 500) * 500))
            if (Array.isArray(s.recentSearches)) recentSearches = s.recentSearches.filter(v => typeof v === "string" && v.trim().length > 0).slice(0, 8)
            if (typeof s.castLocalScreen === "boolean") castLocalScreen = s.castLocalScreen
            if (typeof s.crossfadeMode === "string") crossfadeMode = s.crossfadeMode
            if (typeof s.crossfadeDurationSec === "number") crossfadeDurationSec = Math.max(1, Math.min(12, Math.round(s.crossfadeDurationSec)))
            if (typeof s.eqEnabled === "boolean") eqEnabled = s.eqEnabled
            if (typeof s.eqPreset === "string") eqPreset = s.eqPreset
            if (Array.isArray(s.eqBands) && s.eqBands.length === 10) eqBands = s.eqBands.map(v => Math.max(-12, Math.min(12, Number(v) || 0)))
            if (typeof s.eqPreampDb === "number") eqPreampDb = Math.max(-12, Math.min(6, s.eqPreampDb))
            if (typeof s.eqSpatializer === "number") eqSpatializer = Math.max(0, Math.min(1, s.eqSpatializer))
            if (typeof s.eqBassBoost === "number") eqBassBoost = Math.max(0, Math.min(1, s.eqBassBoost))
            if (typeof s.eqClarity === "number") eqClarity = Math.max(0, Math.min(1, s.eqClarity))
            if (typeof s.eqAutoPreamp === "boolean") eqAutoPreamp = s.eqAutoPreamp
            if (typeof s.eqLimiterEnabled === "boolean") eqLimiterEnabled = s.eqLimiterEnabled
            if (typeof s.eqLimiterCeilingDb === "number") eqLimiterCeilingDb = Math.max(-6.0, Math.min(-0.1, s.eqLimiterCeilingDb))
            if (typeof s.eqBandQ === "number") eqBandQ = Math.max(0.4, Math.min(4.0, s.eqBandQ))
            if (typeof s.eqBalance === "number") eqBalance = Math.max(-1.0, Math.min(1.0, s.eqBalance))
            if (typeof s.eqMonoDownmix === "boolean") eqMonoDownmix = s.eqMonoDownmix
            if (typeof s.eqSubsonicHpfHz === "number") eqSubsonicHpfHz = Math.max(0.0, Math.min(80.0, s.eqSubsonicHpfHz))
            if (typeof s.eqCrossfeed === "number") eqCrossfeed = Math.max(0.0, Math.min(1.0, s.eqCrossfeed))
            if (typeof s.eqBassFreqHz === "number") eqBassFreqHz = Math.max(45.0, Math.min(180.0, s.eqBassFreqHz))
            if (typeof s.eqClarityFreqHz === "number") eqClarityFreqHz = Math.max(2000.0, Math.min(8000.0, s.eqClarityFreqHz))
            if (typeof s.audioQuality === "string") audioQuality = s.audioQuality
            if (typeof s.songCacheEnabled === "boolean") songCacheEnabled = s.songCacheEnabled
            if (typeof s.captureMediaKeys === "boolean") captureMediaKeys = s.captureMediaKeys
            if (typeof s.songCacheMaxMb === "number") songCacheMaxMb = Math.max(64, Math.min(8192, Math.round(s.songCacheMaxMb)))
            if (typeof s.singFeatureEnabled === "boolean") singFeatureEnabled = s.singFeatureEnabled
            if (typeof s.singBackend === "string") singBackend = s.singBackend
            if (typeof s.singModel === "string") singModel = s.singModel
            if (typeof s.discordRpcEnabled === "boolean") discordRpcEnabled = s.discordRpcEnabled
            if (typeof s.discordClientId === "string") discordClientId = s.discordClientId
            if (typeof s.discordDetailsFormat === "string") discordDetailsFormat = s.discordDetailsFormat
            if (typeof s.discordStateFormat === "string")
                discordStateFormat = s.discordStateFormat === "{artist} — {album}" ? "{artist}" : s.discordStateFormat
            if (typeof s.discordLargeTextFormat === "string") discordLargeTextFormat = s.discordLargeTextFormat
            if (typeof s.discordShowTimestamps === "boolean") discordShowTimestamps = s.discordShowTimestamps
            if (typeof s.discordShowArtwork === "boolean") discordShowArtwork = s.discordShowArtwork
            if (typeof s.discordShowWhenPaused === "boolean") discordShowWhenPaused = s.discordShowWhenPaused
            if (typeof s.discordShowButton === "boolean") discordShowButton = s.discordShowButton
            if (typeof s.discordActivityType === "number") discordActivityType = (s.discordActivityType === 0 ? 0 : 2)
            if (typeof s.lastfmEnabled === "boolean") lastfmEnabled = s.lastfmEnabled
            if (typeof s.lastfmApiKey === "string") lastfmApiKey = s.lastfmApiKey
            if (typeof s.lastfmApiSecret === "string") lastfmApiSecret = s.lastfmApiSecret
            if (typeof s.lastfmSessionKey === "string") lastfmSessionKey = s.lastfmSessionKey
            if (typeof s.lastfmUsername === "string") lastfmUsername = s.lastfmUsername
            if (typeof s.lastfmScrobblePercent === "number") lastfmScrobblePercent = Math.max(25, Math.min(95, Math.round(s.lastfmScrobblePercent)))
            if (typeof s.listenbrainzEnabled === "boolean") listenbrainzEnabled = s.listenbrainzEnabled
            if (typeof s.listenbrainzToken === "string") listenbrainzToken = s.listenbrainzToken
            if (typeof s.listenbrainzUsername === "string") listenbrainzUsername = s.listenbrainzUsername
            if (typeof s.listenbrainzScrobblePercent === "number") listenbrainzScrobblePercent = Math.max(25, Math.min(95, Math.round(s.listenbrainzScrobblePercent)))
            if (typeof s.wrapperUrl === "string") wrapperUrl = s.wrapperUrl
            else if (typeof s.temariServerUrl === "string") wrapperUrl = s.temariServerUrl
            if (typeof s.wrapperEnabled === "boolean") wrapperEnabled = s.wrapperEnabled
            else wrapperEnabled = wrapperUrl.trim().length > 0
            if (typeof s.appLanguage === "string") appLanguage = s.appLanguage
            if (typeof s.authStorefront === "string") authStorefront = s.authStorefront
            if (typeof s.windowWidth === "number" && s.windowWidth >= 320) windowWidth = Math.round(s.windowWidth)
            if (typeof s.windowHeight === "number" && s.windowHeight >= 480) windowHeight = Math.round(s.windowHeight)
            if (typeof s.windowX === "number") windowX = Math.round(s.windowX)
            if (typeof s.windowY === "number") windowY = Math.round(s.windowY)
            if (typeof s.windowHasPosition === "boolean") windowHasPosition = s.windowHasPosition
            if (typeof s.windowMaximized === "boolean") windowMaximized = s.windowMaximized
            if (typeof s.uiScale === "number" && s.uiScale >= 0.75 && s.uiScale <= 1.50) {
                uiScale = Math.round(s.uiScale * 20) / 20
            }
            if (typeof s.albumsSortKey === "string" && s.albumsSortKey !== "default") albumsSortKey = s.albumsSortKey
            if (typeof s.albumsSortAsc === "boolean") albumsSortAsc = s.albumsSortAsc
            if (typeof s.songsSortKey === "string" && s.songsSortKey !== "default") songsSortKey = s.songsSortKey
            if (typeof s.songsSortAsc === "boolean") songsSortAsc = s.songsSortAsc
            if (s.fullscreenRightPaneMode === "lyrics" || s.fullscreenRightPaneMode === "queue" || s.fullscreenRightPaneMode === "clean") fullscreenRightPaneMode = s.fullscreenRightPaneMode
            if (typeof s.lyricsDrawerOpen === "boolean") lyricsDrawerOpen = s.lyricsDrawerOpen
            if (typeof s.queueDrawerOpen === "boolean") queueDrawerOpen = s.queueDrawerOpen
            if (typeof s.lyricsShowTranslation === "boolean") lyricsShowTranslation = s.lyricsShowTranslation
            if (typeof s.lyricsShowTransliteration === "boolean") lyricsShowTransliteration = s.lyricsShowTransliteration
        } catch (e) {
            console.warn("Failed to parse saved settings:", e)
        }
        _loadingSettings = false
        refreshThemes()
        settingsLoaded = true
    }

    function saveSettings() {
        if (_loadingSettings || !_appBridge || typeof _appBridge.save_settings_json !== "function") return
        if (!_savePending) {
            _savePending = true
            Qt.callLater(_flushSaveSettings)
        }
    }

    function _flushSaveSettings() {
        _savePending = false
        if (_loadingSettings || !_appBridge || typeof _appBridge.save_settings_json !== "function") return
        const payload = {
            colorMode: colorMode,
            activeThemeId: activeThemeId,
            allowCustomQmlSlots: allowCustomQmlSlots,
            themeDebugEnabled: themeDebugEnabled,
            themeConfigs: themeConfigs,
            accentPreset: accentPreset,
            increasedContrast: increasedContrast,
            reducedMotion: reducedMotion,
            reducePlayerMotion: reducePlayerMotion,
            animatedArt: animatedArt,
            miniPlayerOnTop: miniPlayerOnTop,
            searchScope: searchScope,
            startupRoute: startupRoute,
            useListeningHistory: useListeningHistory,
            libraryAddPlaylistSongs: libraryAddPlaylistSongs,
            libraryAddFavoriteSongs: libraryAddFavoriteSongs,
            downloadPinsEnabled: downloadPinsEnabled,
            allowExplicitContent: allowExplicitContent,
            notifyArtistsAndShows: notifyArtistsAndShows,
            notifyFriends: notifyFriends,
            ambientPageTint: ambientPageTint,
            sidebarBlurBleed: sidebarBlurBleed,
            glassTintOpacity: glassTintOpacity,
            glassBlurStrength: glassBlurStrength,
            glassSaturation: glassSaturation,
            rightPanelWidth: rightPanelWidth,
            lyricsFontSize: lyricsFontSize,
            fullscreenLyricsFontSize: fullscreenLyricsFontSize,
            lyricsRenderer: lyricsRenderer,
            lyricsBlurInactive: lyricsBlurInactive,
            lyricsRelaxScroll: lyricsRelaxScroll,
            lyricsLargerTextMode: lyricsLargerTextMode,
            lyricsOfflineRomanization: lyricsOfflineRomanization,
            lyricsCompactPronunciation: lyricsCompactPronunciation,
            lyricsPronounceLatinWords: lyricsPronounceLatinWords,
            lyricsExternalEnabled: lyricsExternalEnabled,
            lyricsPreferExternal: lyricsPreferExternal,
            lyricsPreferredProvider: lyricsPreferredProvider,
            lyricsCustomKpoeUrl: lyricsCustomKpoeUrl,
            lyricsProviderOrder: lyricsProviderOrder,
            lyricsSourceOrder: lyricsSourceOrder,
            lyricsPreferUnisonVideo: lyricsPreferUnisonVideo,
            lyricsCacheStrategy: lyricsCacheStrategy,
            lyricsTranslationProvider: lyricsTranslationProvider,
            lyricsRomanizationProvider: lyricsRomanizationProvider,
            lyricsTransliterationTargetScript: lyricsTransliterationTargetScript,
            lyricsOverrideTranslateTarget: lyricsOverrideTranslateTarget,
            lyricsCustomTranslateTarget: lyricsCustomTranslateTarget,
            lyricsGeminiApiKey: lyricsGeminiApiKey,
            lyricsGeminiModel: lyricsGeminiModel,
            lyricsGeminiRomanizationModel: lyricsGeminiRomanizationModel,
            lyricsOpenRouterApiKey: lyricsOpenRouterApiKey,
            lyricsOpenRouterModel: lyricsOpenRouterModel,
            lyricsDeepLApiKey: lyricsDeepLApiKey,
            lyricsOverrideGeminiPrompt: lyricsOverrideGeminiPrompt,
            lyricsCustomGeminiPrompt: lyricsCustomGeminiPrompt,
            lyricsOverrideGeminiRomanizePrompt: lyricsOverrideGeminiRomanizePrompt,
            lyricsCustomGeminiRomanizePrompt: lyricsCustomGeminiRomanizePrompt,
            gaplessPlayback: gaplessPlayback,
            soundCheck: soundCheck,
            dolbyPassthrough: dolbyPassthrough,
            castTvVisuals: castTvVisuals,
            castTvPreset: castTvPreset,
            castTvBitrateKbps: castTvBitrateKbps,
            recentSearches: recentSearches,
            castLocalScreen: castLocalScreen,
            crossfadeMode: crossfadeMode,
            crossfadeDurationSec: crossfadeDurationSec,
            eqEnabled: eqEnabled,
            eqPreset: eqPreset,
            eqBands: eqBands,
            eqPreampDb: eqPreampDb,
            eqSpatializer: eqSpatializer,
            eqBassBoost: eqBassBoost,
            eqClarity: eqClarity,
            eqAutoPreamp: eqAutoPreamp,
            eqLimiterEnabled: eqLimiterEnabled,
            eqLimiterCeilingDb: eqLimiterCeilingDb,
            eqBandQ: eqBandQ,
            eqBalance: eqBalance,
            eqMonoDownmix: eqMonoDownmix,
            eqSubsonicHpfHz: eqSubsonicHpfHz,
            eqCrossfeed: eqCrossfeed,
            eqBassFreqHz: eqBassFreqHz,
            eqClarityFreqHz: eqClarityFreqHz,
            audioQuality: audioQuality,
            songCacheEnabled: songCacheEnabled,
            captureMediaKeys: captureMediaKeys,
            songCacheMaxMb: songCacheMaxMb,
            singFeatureEnabled: singFeatureEnabled,
            singBackend: singBackend,
            singModel: singModel,
            discordRpcEnabled: discordRpcEnabled,
            discordClientId: discordClientId,
            discordDetailsFormat: discordDetailsFormat,
            discordStateFormat: discordStateFormat,
            discordLargeTextFormat: discordLargeTextFormat,
            discordShowTimestamps: discordShowTimestamps,
            discordShowArtwork: discordShowArtwork,
            discordShowWhenPaused: discordShowWhenPaused,
            discordShowButton: discordShowButton,
            discordActivityType: discordActivityType,
            lastfmEnabled: lastfmEnabled,
            lastfmApiKey: lastfmApiKey,
            lastfmApiSecret: lastfmApiSecret,
            lastfmSessionKey: lastfmSessionKey,
            lastfmUsername: lastfmUsername,
            lastfmScrobblePercent: lastfmScrobblePercent,
            listenbrainzEnabled: listenbrainzEnabled,
            listenbrainzToken: listenbrainzToken,
            listenbrainzUsername: listenbrainzUsername,
            listenbrainzScrobblePercent: listenbrainzScrobblePercent,
            wrapperEnabled: wrapperEnabled,
            wrapperUrl: wrapperUrl,
            appLanguage: appLanguage,
            authStorefront: authStorefront,
            windowWidth: windowWidth,
            windowHeight: windowHeight,
            windowX: windowX,
            windowY: windowY,
            windowHasPosition: windowHasPosition,
            windowMaximized: windowMaximized,
            uiScale: uiScale,
            albumsSortKey: albumsSortKey,
            albumsSortAsc: albumsSortAsc,
            songsSortKey: songsSortKey,
            songsSortAsc: songsSortAsc,
            fullscreenRightPaneMode: fullscreenRightPaneMode,
            lyricsDrawerOpen: lyricsDrawerOpen,
            queueDrawerOpen: queueDrawerOpen,
            lyricsShowTranslation: lyricsShowTranslation,
            lyricsShowTransliteration: lyricsShowTransliteration
        }
        _appBridge.save_settings_json(JSON.stringify(payload))
    }

    function flushSaveNow() {
        _savePending = false
        _flushSaveSettings()
    }

    function resetDefaults() {
        _loadingSettings = true
        colorMode = "auto"
        activeThemeId = "default"
        allowCustomQmlSlots = false
        themeDebugEnabled = false
        themeDebugShowBounds = false
        themeDebugPickerActive = false
        themeConfigs = ({})
        accentPreset = "blue"
        increasedContrast = false
        reducedMotion = false
        reducePlayerMotion = false
        animatedArt = true
        miniPlayerOnTop = false
        searchScope = "apple_music"
        startupRoute = "/home"
        useListeningHistory = true
        libraryAddPlaylistSongs = true
        libraryAddFavoriteSongs = true
        downloadPinsEnabled = false
        allowExplicitContent = true
        notifyArtistsAndShows = true
        notifyFriends = true
        ambientPageTint = true
        sidebarBlurBleed = true
        glassTintOpacity = 0.42
        glassBlurStrength = 0.90
        glassSaturation = 1.85
        rightPanelWidth = 320
        lyricsFontSize = 28
        fullscreenLyricsFontSize = 38
        lyricsRenderer = "youly"
        lyricsBlurInactive = true
        lyricsRelaxScroll = false
        lyricsLargerTextMode = "lyrics"
        lyricsOfflineRomanization = false
        lyricsCompactPronunciation = true
        lyricsPronounceLatinWords = true
        lyricsExternalEnabled = true
        lyricsPreferExternal = false
        lyricsPreferredProvider = "auto"
        lyricsCustomKpoeUrl = ""
        lyricsProviderOrder = "kpoe,lrcred,unison,lrclib"
        lyricsSourceOrder = "lyricsplus,qq"
        lyricsPreferUnisonVideo = false
        lyricsCacheStrategy = "aggressive"
        lyricsTranslationProvider = "google"
        lyricsRomanizationProvider = "offline"
        lyricsTransliterationTargetScript = "latin"
        lyricsOverrideTranslateTarget = false
        lyricsCustomTranslateTarget = ""
        lyricsGeminiApiKey = ""
        lyricsGeminiModel = "gemini-2.5-flash"
        lyricsGeminiRomanizationModel = "gemini-2.5-flash"
        lyricsOpenRouterApiKey = ""
        lyricsOpenRouterModel = "google/gemini-2.0-flash-001"
        lyricsDeepLApiKey = ""
        lyricsOverrideGeminiPrompt = false
        lyricsCustomGeminiPrompt = ""
        lyricsOverrideGeminiRomanizePrompt = false
        lyricsCustomGeminiRomanizePrompt = ""
        gaplessPlayback = true
        soundCheck = false
        dolbyPassthrough = false
        castTvVisuals = false
        castTvPreset = "1080p60"
        castTvBitrateKbps = 8000
        recentSearches = []
        castLocalScreen = false
        crossfadeMode = "automatic"
        crossfadeDurationSec = 5
        eqEnabled = false
        eqPreset = "Flat"
        eqBands = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        eqPreampDb = 0.0
        eqSpatializer = 0.0
        eqBassBoost = 0.0
        eqClarity = 0.0
        eqAutoPreamp = true
        eqLimiterEnabled = true
        eqLimiterCeilingDb = -0.5
        eqBandQ = 1.41
        eqBalance = 0.0
        eqMonoDownmix = false
        eqSubsonicHpfHz = 0.0
        eqCrossfeed = 0.0
        eqBassFreqHz = 85.0
        eqClarityFreqHz = 3500.0
        songCacheEnabled = true
        songCacheMaxMb = 512
        captureMediaKeys = false
        appLanguage = "auto"
        authStorefront = ""
        _loadingSettings = false
        applyActiveTheme()
        saveSettings()
    }

    onColorModeChanged: saveSettings()
    onActiveThemeIdChanged: saveSettings()
    onAllowCustomQmlSlotsChanged: saveSettings()
    onThemeDebugEnabledChanged: {
        if (!themeDebugEnabled) {
            themeDebugShowBounds = false
            themeDebugPickerActive = false
        }
        saveSettings()
    }
    onThemeConfigsChanged: saveSettings()
    onAccentPresetChanged: saveSettings()
    onIncreasedContrastChanged: saveSettings()
    onReducedMotionChanged: saveSettings()
    onReducePlayerMotionChanged: saveSettings()
    onAnimatedArtChanged: saveSettings()
    onMiniPlayerOnTopChanged: saveSettings()
    onSearchScopeChanged: saveSettings()
    onStartupRouteChanged: saveSettings()
    onUseListeningHistoryChanged: saveSettings()
    onLibraryAddPlaylistSongsChanged: saveSettings()
    onLibraryAddFavoriteSongsChanged: saveSettings()
    onDownloadPinsEnabledChanged: saveSettings()
    onAllowExplicitContentChanged: saveSettings()
    onAmbientPageTintChanged: saveSettings()
    onSidebarBlurBleedChanged: saveSettings()
    onGlassTintOpacityChanged: saveSettings()
    onGlassBlurStrengthChanged: saveSettings()
    onGlassSaturationChanged: saveSettings()
    onRightPanelWidthChanged: saveSettings()
    onLyricsFontSizeChanged: saveSettings()
    onFullscreenLyricsFontSizeChanged: saveSettings()
    onLyricsRendererChanged: saveSettings()
    onLyricsBlurInactiveChanged: saveSettings()
    onLyricsRelaxScrollChanged: saveSettings()
    onGaplessPlaybackChanged: saveSettings()
    onSoundCheckChanged: saveSettings()
    onCaptureMediaKeysChanged: saveSettings()
    onCrossfadeModeChanged: saveSettings()
    onCrossfadeDurationSecChanged: saveSettings()
    onEqEnabledChanged: saveSettings()
    onEqPresetChanged: saveSettings()
    onEqBandsChanged: saveSettings()
    onEqPreampDbChanged: saveSettings()
    onEqSpatializerChanged: saveSettings()
    onEqBassBoostChanged: saveSettings()
    onEqClarityChanged: saveSettings()
    onEqAutoPreampChanged: saveSettings()
    onEqLimiterEnabledChanged: saveSettings()
    onEqLimiterCeilingDbChanged: saveSettings()
    onEqBandQChanged: saveSettings()
    onEqBalanceChanged: saveSettings()
    onEqMonoDownmixChanged: saveSettings()
    onEqSubsonicHpfHzChanged: saveSettings()
    onEqCrossfeedChanged: saveSettings()
    onEqBassFreqHzChanged: saveSettings()
    onEqClarityFreqHzChanged: saveSettings()
    onAudioQualityChanged: saveSettings()
    onSongCacheEnabledChanged: saveSettings()
    onSongCacheMaxMbChanged: saveSettings()
    onAppLanguageChanged: saveSettings()
    onAuthStorefrontChanged: saveSettings()
    onSingFeatureEnabledChanged: saveSettings()
    onSingBackendChanged: saveSettings()
    onSingModelChanged: saveSettings()
    onDiscordRpcEnabledChanged: saveSettings()
    onDiscordClientIdChanged: saveSettings()
    onDiscordDetailsFormatChanged: saveSettings()
    onDiscordStateFormatChanged: saveSettings()
    onDiscordLargeTextFormatChanged: saveSettings()
    onDiscordShowTimestampsChanged: saveSettings()
    onDiscordShowArtworkChanged: saveSettings()
    onDiscordShowWhenPausedChanged: saveSettings()
    onDiscordShowButtonChanged: saveSettings()
    onDiscordActivityTypeChanged: saveSettings()
    onLastfmEnabledChanged: saveSettings()
    onLastfmApiKeyChanged: saveSettings()
    onLastfmApiSecretChanged: saveSettings()
    onLastfmSessionKeyChanged: saveSettings()
    onLastfmUsernameChanged: saveSettings()
    onLastfmScrobblePercentChanged: saveSettings()
    onListenbrainzEnabledChanged: saveSettings()
    onListenbrainzTokenChanged: saveSettings()
    onListenbrainzUsernameChanged: saveSettings()
    onListenbrainzScrobblePercentChanged: saveSettings()
    onWrapperEnabledChanged: saveSettings()
    onWrapperUrlChanged: saveSettings()
    onLyricsLargerTextModeChanged: saveSettings()
    onLyricsOfflineRomanizationChanged: saveSettings()
    onLyricsExternalEnabledChanged: saveSettings()
    onLyricsPreferExternalChanged: saveSettings()
    onLyricsPreferredProviderChanged: saveSettings()
    onLyricsCustomKpoeUrlChanged: saveSettings()
    onLyricsProviderOrderChanged: saveSettings()
    onLyricsSourceOrderChanged: saveSettings()
    onLyricsPreferUnisonVideoChanged: saveSettings()
    onLyricsCacheStrategyChanged: saveSettings()
    onLyricsTranslationProviderChanged: saveSettings()
    onLyricsRomanizationProviderChanged: saveSettings()
    onLyricsTransliterationTargetScriptChanged: saveSettings()
    onLyricsOverrideTranslateTargetChanged: saveSettings()
    onLyricsCustomTranslateTargetChanged: saveSettings()
    onLyricsGeminiApiKeyChanged: saveSettings()
    onLyricsGeminiModelChanged: saveSettings()
    onLyricsGeminiRomanizationModelChanged: saveSettings()
    onLyricsOpenRouterApiKeyChanged: saveSettings()
    onLyricsOpenRouterModelChanged: saveSettings()
    onLyricsDeepLApiKeyChanged: saveSettings()
    onLyricsOverrideGeminiPromptChanged: saveSettings()
    onLyricsCustomGeminiPromptChanged: saveSettings()
    onLyricsOverrideGeminiRomanizePromptChanged: saveSettings()
    onLyricsCustomGeminiRomanizePromptChanged: saveSettings()
    onWindowWidthChanged: saveSettings()
    onWindowHeightChanged: saveSettings()
    onWindowXChanged: saveSettings()
    onWindowYChanged: saveSettings()
    onWindowHasPositionChanged: saveSettings()
    onWindowMaximizedChanged: saveSettings()
    onUiScaleChanged: saveSettings()
    onAlbumsSortKeyChanged: saveSettings()
    onAlbumsSortAscChanged: saveSettings()
    onSongsSortKeyChanged: saveSettings()
    onSongsSortAscChanged: saveSettings()
    onFullscreenRightPaneModeChanged: saveSettings()
    onLyricsDrawerOpenChanged: saveSettings()
    onQueueDrawerOpenChanged: saveSettings()
    onLyricsShowTranslationChanged: saveSettings()
    onLyricsShowTransliterationChanged: saveSettings()

    readonly property bool systemIsDark: Qt.styleHints.colorScheme === Qt.ColorScheme.Dark
    readonly property bool isDark: colorMode === "dark" ? true : (colorMode === "light" ? false : systemIsDark)
    readonly property bool hasCustomTheme: activeThemeId !== "default" && activeThemeId.length > 0

    readonly property real effectiveGlassTintOpacity: _numToken("glassTintOpacity", glassTintOpacity)
    readonly property real effectiveGlassBlurStrength: _numToken("glassBlurStrength", glassBlurStrength)
    readonly property real effectiveGlassSaturation: _numToken("glassSaturation", glassSaturation)

    readonly property string layoutPlayerBarDock: String(_layoutVal("playerBarDock", "bottom-floating"))
    readonly property int layoutPlayerBarRadius: Number(_layoutVal("playerBarRadius", -1))
    readonly property int layoutPlayerBarMargin: Number(_layoutVal("playerBarMargin", 16))
    readonly property string layoutSidebarDock: String(_layoutVal("sidebarDock", "left"))
    readonly property int layoutSidebarWidth: Number(_layoutVal("sidebarWidth", 264))
    readonly property bool layoutSidebarFloating: Boolean(_layoutVal("sidebarFloating", false))
    readonly property int layoutSidebarRadius: Number(_layoutVal("sidebarRadius", 12))
    readonly property string layoutSidePanelDock: String(_layoutVal("sidePanelDock", "right"))
    readonly property int layoutSidePanelWidth: Number(_layoutVal("sidePanelWidth", rightPanelWidth))
    readonly property string layoutFontFamily: String(_layoutVal("fontFamily", _rawToken("fontFamily") || ""))
    readonly property real layoutFontScale: {
        const s = Number(_layoutVal("fontScale", _numToken("fontScale", 1.0)))
        return (isFinite(s) && s >= 0.7 && s <= 1.5) ? s : 1.0
    }
    readonly property string layoutWindowBgImage: String(_layoutVal("windowBgImage", ""))
    readonly property real layoutWindowBgOpacity: {
        const o = Number(_layoutVal("windowBgOpacity", 0.22))
        return isFinite(o) ? Math.max(0.0, Math.min(1.0, o)) : 0.22
    }
    readonly property var activeThemeSlots: {
        const _rev = activeThemeRevision
        return (activeThemeData && activeThemeData.slots) ? activeThemeData.slots : ({})
    }
    readonly property bool slotsEnabled: {
        const _rev = activeThemeRevision
        return allowCustomQmlSlots || Boolean(activeThemeData && activeThemeData.trustedSlots)
    }
    readonly property var disabledAppearanceFeatures: {
        const _rev = activeThemeRevision
        return (activeThemeData && Array.isArray(activeThemeData.disabledFeatures)) ? activeThemeData.disabledFeatures : []
    }
    function isAppearanceFeatureDisabled(key) {
        const list = disabledAppearanceFeatures
        for (let i = 0; i < list.length; i++) {
            if (list[i] === key) return true
        }
        return false
    }
    readonly property bool effectiveAmbientPageTint: ambientPageTint && !isAppearanceFeatureDisabled("ambient-tint")
    readonly property bool effectiveAnimatedArt: animatedArt && !isAppearanceFeatureDisabled("animated-art")
    readonly property bool effectiveIncreasedContrast: increasedContrast && !isAppearanceFeatureDisabled("increase-contrast")
    readonly property bool effectiveReducedMotion: reducedMotion && !isAppearanceFeatureDisabled("reduce-motion")
    readonly property bool effectiveReducePlayerMotion: reducePlayerMotion || effectiveReducedMotion
    readonly property var activeThemeDiagnostics: {
        const _rev = activeThemeRevision
        return (activeThemeData && Array.isArray(activeThemeData.diagnostics)) ? activeThemeData.diagnostics : []
    }
    readonly property string activeThemeDir: {
        const _rev = activeThemeRevision
        return (activeThemeData && typeof activeThemeData.themeDir === "string") ? activeThemeData.themeDir : ""
    }
    readonly property var activeThemeStats: {
        const _rev = activeThemeRevision
        return (activeThemeData && activeThemeData.stats && typeof activeThemeData.stats === "object") ? activeThemeData.stats : ({})
    }

    readonly property color pageBg: _colorToken("pageBg", isDark ? "#17171a" : "#f9f9fb")
    readonly property color shelfBg: _colorToken("shelfBg", isDark ? "#0dffffff" : "#0a000000")
    readonly property color sidebarSurface: _colorToken("sidebarSurface", increasedContrast
        ? (isDark ? "#202024" : "#f0f0f3")
        : (isDark ? "#1d1d21" : "#f2f2f5"))
    readonly property color navSidebarBg: sidebarSurface
    readonly property color navSidebarSelectedState: _colorToken("navSidebarSelectedState", increasedContrast
        ? (isDark ? "#1fffffff" : "#1817171a")
        : (isDark ? "#16ffffff" : "#0f17171a"))
    readonly property color navigationBorderColor: _colorToken("navigationBorderColor", isDark ? "#17ffffff" : "#12000000")
    readonly property color mobileNavigationBg: _colorToken("mobileNavigationBg", increasedContrast
        ? (isDark ? "#1d1d21" : "#f2f2f5")
        : (isDark ? "#f21d1d21" : "#f2f2f5"))

    readonly property color playerBackground: _colorToken("playerBackground", increasedContrast
        ? (isDark ? "#242428" : "#f4f4f6")
        : (isDark ? "#e6222226" : "#e6ffffff"))
    readonly property color glassMaterialBackground: _colorToken("glassMaterialBackground", increasedContrast
        ? (isDark ? "#121215" : "#f0f0f3")
        : (isDark ? "#cc202024" : "#d9ffffff"))
    readonly property color glassMaterialInnerStroke: _colorToken("glassMaterialInnerStroke", increasedContrast
        ? (isDark ? "#e7e7e7" : "#17171a")
        : (isDark ? "#26ffffff" : "#1a000000"))
    readonly property color glassMaterialShadowColor: _colorToken("glassMaterialShadowColor", isDark ? "#4d000000" : "#1f000000")

    readonly property color systemPrimary: _colorToken("systemPrimary", increasedContrast
        ? (isDark ? "#ffffff" : "#000000")
        : (isDark ? "#f2ffffff" : "#e8141417"))
    readonly property color systemSecondary: _colorToken("systemSecondary", increasedContrast
        ? (isDark ? "#ccffffff" : "#cc000000")
        : (isDark ? "#a8ffffff" : "#99141417"))
    readonly property color systemTertiary: _colorToken("systemTertiary", increasedContrast
        ? (isDark ? "#99ffffff" : "#99000000")
        : (isDark ? "#78ffffff" : "#78141417"))
    readonly property color systemQuaternary: _colorToken("systemQuaternary", increasedContrast
        ? (isDark ? "#4dffffff" : "#4d000000")
        : (isDark ? "#1cffffff" : "#17000000"))
    readonly property color systemQuinary: _colorToken("systemQuinary", increasedContrast
        ? (isDark ? "#22ffffff" : "#1f000000")
        : (isDark ? "#10ffffff" : "#0c000000"))

    readonly property color accentColor: {
        const tok = _rawToken("accentColor")
        if (typeof tok === "string" && tok.length > 0) return Qt.color(tok)
        if (accentPreset === "pink") {
            return increasedContrast ? (isDark ? "#ff5c72" : "#d60024") : (isDark ? "#fa2d48" : "#fa233b")
        }
        if (accentPreset === "purple") {
            return increasedContrast ? (isDark ? "#da8fff" : "#8944ab") : (isDark ? "#bf5af2" : "#af52de")
        }
        if (accentPreset === "orange") {
            return increasedContrast ? (isDark ? "#ffb340" : "#c93400") : (isDark ? "#ff9f0a" : "#ff9500")
        }
        if (accentPreset === "green") {
            return increasedContrast ? (isDark ? "#30db5b" : "#248a3d") : (isDark ? "#30d158" : "#34c759")
        }
        if (accentPreset === "teal") {
            return increasedContrast ? (isDark ? "#70d7ff" : "#0071a4") : (isDark ? "#40c8e0" : "#30b0c7")
        }
        return increasedContrast
            ? (isDark ? "#409cff" : "#0040dd")
            : (isDark ? "#0a84ff" : "#007aff")
    }
    readonly property color systemBlue: accentColor
    readonly property color keyAccentColor: accentColor
    readonly property color systemRed: accentColor
    readonly property color favoriteColor: _colorToken("favoriteColor", increasedContrast
        ? (isDark ? "#ffe033" : "#ca8a04")
        : (isDark ? "#ffd60a" : "#eab308"))
    readonly property color destructiveColor: _colorToken("destructiveColor", increasedContrast
        ? (isDark ? "#ff6961" : "#d70015")
        : (isDark ? "#ff453a" : "#ff3b30"))

    readonly property color tracklistHoverColor: _colorToken("tracklistHoverColor", increasedContrast
        ? (isDark ? "#1fffffff" : "#18000000")
        : (isDark ? "#12ffffff" : "#0d000000"))
    readonly property color playerMissingArtworkBg: _colorToken("playerMissingArtworkBg", isDark ? "#28282d" : "#e6e6eb")
    readonly property color playerMissingArtworkIcon: _colorToken("playerMissingArtworkIcon", isDark ? "#4a4a52" : "#b8b8c2")
    readonly property color modalScrimColor: _colorToken("modalScrimColor", "#7a000000")

    readonly property int zDefault: 1
    readonly property int zBubbles: 50
    readonly property int zGpu: 1001
    readonly property int zPlayerBar: 9900
    readonly property int zWebChrome: 9901
    readonly property int zContextualMenus: 9951
    readonly property int zModal: 10001

    readonly property int playerBarHeight: Math.max(48, Math.min(96, Math.round(Number(_layoutVal("playerBarHeight", _intToken("playerBarHeight", 64))))))
    readonly property int chromePlayerHeight: playerBarHeight
    readonly property int chromePlayerMaxWidth: Math.max(520, Math.min(1600, Math.round(Number(_layoutVal("playerBarMaxWidth", _intToken("chromePlayerMaxWidth", 780))))))
    readonly property int mobileHeaderHeight: 56
    readonly property int lcdHeight: 50
    readonly property int volumeWidth: 112
    readonly property int radiusSm: _intToken("radiusSm", 6)
    readonly property int radiusMd: _intToken("radiusMd", 10)
    readonly property int radiusLg: _intToken("radiusLg", 14)
    readonly property int artworkRadius: styleInt("Card", "borderRadius", _intToken("artworkRadius", 8))
    readonly property int navItemHeight: styleInt("NavigationSidebar > .item", "height", _intToken("navItemHeight", 36))
    readonly property int navItemHeightMobile: 48

    readonly property real springFast: 5.2
    readonly property real dampingFast: 0.36
    readonly property real springSnappy: 4.0
    readonly property real dampingSnappy: 0.34
    readonly property real springGentle: 2.8
    readonly property real dampingGentle: 0.38

    readonly property int animBottomSheetMs: 150
    readonly property int animFadeMs: 200
    readonly property int animSlideMs: 250
    readonly property int animSideSheetMs: 275
    readonly property var bezierEmphasized: [0.05, 0.0, 0.133333, 0.06, 0.166666, 0.4, 0.208333, 0.82, 0.25, 1.0, 1.0, 1.0]
    readonly property var bezierEmphasizedDecelerate: [0.1, 0.7, 0.1, 1.0, 1.0, 1.0]
    readonly property var bezierEmphasizedAccelerate: [0.3, 0.0, 0.8, 0.2, 1.0, 1.0]
    readonly property var bezierStandard: [0.2, 0.0, 0.0, 1.0, 1.0, 1.0]
    readonly property var bezierStandardDecelerate: [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]
    readonly property var bezierLegacy: [0.4, 0.0, 0.2, 1.0, 1.0, 1.0]

    function isXSmall(w) { return w < 484 }
    function isSmall(w) { return w >= 1000 && w < 1260 }
    function isMedium(w) { return w >= 1260 && w < 1580 }
    function isLarge(w) { return w >= 1580 && w < 1940 }
    function isXLarge(w) { return w >= 1940 }

    function sidebarWidthFor(w) {
        if (layoutSidebarDock === "hidden") return 0
        if (w < 484) return 0
        if (w < 767.32) return Math.max(180, Math.round(w * 0.33))
        return Math.max(180, Math.min(360, layoutSidebarWidth))
    }

    function bodyGutterFor(w) {
        const customPad = styleInt("Window", "padding", -1)
        if (customPad >= 8 && customPad <= 96) return customPad
        return w >= 1000 ? 40 : 24
    }

    function sidebarGlassTint(hasAmbient, ambientDark) {
        if (increasedContrast) {
            if (hasAmbient) {
                return ambientDark ? "#18181c" : "#ffffff"
            }
            return sidebarSurface
        }
        const a = effectiveGlassTintOpacity
        if (hasAmbient) {
            return ambientDark ? Qt.rgba(0.094, 0.094, 0.110, a) : Qt.rgba(1.0, 1.0, 1.0, Math.max(0.18, a - 0.06))
        }
        if (hasCustomTheme) {
            return Qt.rgba(sidebarSurface.r, sidebarSurface.g, sidebarSurface.b, a)
        }
        return isDark ? Qt.rgba(0.114, 0.114, 0.129, a) : Qt.rgba(0.957, 0.957, 0.969, a)
    }

    function _srgbToLinear(u) {
        return u <= 0.04045 ? (u / 12.92) : Math.pow((u + 0.055) / 1.055, 2.4)
    }

    function _cieLabLightness(c) {
        const rl = _srgbToLinear(c.r)
        const gl = _srgbToLinear(c.g)
        const bl = _srgbToLinear(c.b)
        const y = 0.2126390059 * rl + 0.7151686788 * gl + 0.0721923154 * bl
        const fy = y > (216.0 / 24389.0) ? Math.cbrt(y) : ((24389.0 / 27.0) * y + 16.0) / 116.0
        return (116.0 * fy - 16.0) / 100.0
    }

    function adaptedPageBg(rawBg) {
        if (!rawBg || rawBg.length === 0) return Theme.pageBg
        const c = Qt.color(rawBg)
        const labL = _cieLabLightness(c)
        if (labL > 0.50) {
            const shift = Math.min(1.0, labL * 0.65)
            return Qt.rgba(
                Math.max(0.0, c.r - shift),
                Math.max(0.0, c.g - shift),
                Math.max(0.0, c.b - shift),
                1.0
            )
        }
        if (Theme.isDark && labL > 0.32) {
            const scale = 0.26 / labL
            return Qt.rgba(c.r * scale, c.g * scale, c.b * scale, 1.0)
        }
        return c
    }

    function adaptedIsDark(rawBg, rawIsDark) {
        if (!rawBg || rawBg.length === 0) return Theme.isDark
        const c = adaptedPageBg(rawBg)
        const lum = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b
        return lum < 0.45
    }

    function addRecentSearch(term) {
        const clean = String(term || "").trim()
        if (clean.length === 0) return
        const next = [clean]
        for (let i = 0; i < recentSearches.length; i++) {
            if (recentSearches[i].toLowerCase() !== clean.toLowerCase()) {
                next.push(recentSearches[i])
            }
        }
        recentSearches = next.slice(0, 8)
    }

    function clearRecentSearches() {
        recentSearches = []
    }
}
