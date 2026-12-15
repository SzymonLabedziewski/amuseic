import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import QtQuick.Window
import "../singletons"
import "../components"

// @slot EditPlaylistModal
Item {
    id: modal
    property bool isOpen: false
    property Item backdropSource: null
    property bool appleStoreSignedIn: false
    property bool saving: false
    property string saveError: ""
    property var prepareCropOutputPath: null

    property string playlistId: ""
    property string playlistTitle: ""
    property string playlistDescription: ""
    property bool playlistIsPublic: false
    property bool initialIsPublic: false
    property string playlistArtworkUrl: ""
    property string playlistBgColor: ""
    property string playlistKeyColor: ""
    property var playlistFirstTrackColors: []
    property string rawSelectedArtworkPath: ""
    property string pendingArtworkPath: ""
    property int selectedSlide: 0
    property int paletteRevision: 0

    property bool cropping: false
    property bool cropBusy: false
    property string cropError: ""
    property real cropZoom: 1.0
    property real cropOffsetX: 0.0
    property real cropOffsetY: 0.0
    property bool cropDragging: false

    readonly property int cropFrameSize: 280
    readonly property real dpr: (Window.window && Window.window.devicePixelRatio > 0)
        ? Window.window.devicePixelRatio
        : Screen.devicePixelRatio

    readonly property var activePalette: derivePlaylistPalette(playlistFirstTrackColors, playlistBgColor, playlistKeyColor)

    readonly property var coverSlides: [
        { id: 0, isPhoto: true,  fg: "#ffffff", textColorHex: "FFFFFF" },
        { id: 9, isPhoto: false, fg: "#ffffff", textColorHex: "FFFFFF" },
        { id: 1, isPhoto: false, fg: "#000000", textColorHex: "000000" },
        { id: 2, isPhoto: false, fg: "#ffffff", textColorHex: "FFFFFF" },
        { id: 3, isPhoto: false, fg: "#000000", textColorHex: "000000" },
        { id: 4, isPhoto: false, fg: "#ffffff", textColorHex: "FFFFFF" },
        { id: 5, isPhoto: false, fg: "#000000", textColorHex: "000000" },
        { id: 6, isPhoto: false, fg: "#ffffff", textColorHex: "FFFFFF" },
        { id: 7, isPhoto: false, fg: "#000000", textColorHex: "000000" },
        { id: 8, isPhoto: false, fg: "#ffffff", textColorHex: "FFFFFF" }
    ]

    readonly property var currentSlideData: {
        const idx = Math.max(0, Math.min(coverSlides.length - 1, selectedSlide))
        return coverSlides[idx]
    }

    readonly property string liveTitleText: {
        const t = editPlNameInput.text.trim()
        return t.length > 0 ? t : modal.playlistTitle
    }

    property string expression7MaskSvg: ""

    Component.onCompleted: {
        const xhr = new XMLHttpRequest()
        xhr.onreadystatechange = function() {
            if (xhr.readyState === XMLHttpRequest.DONE && (xhr.status === 200 || xhr.status === 0)) {
                const m = xhr.responseText.match(/ d="([^"]+)"/)
                if (m && m[1]) {
                    modal.expression7MaskSvg = m[1]
                    modal.paletteRevision += 1
                }
            }
        }
        xhr.open("GET", "qrc:/plartwork/expression7_mask.svg")
        xhr.send()
    }

    signal closed()
    signal clearErrorRequested()
    signal saveEditsRequested(
        string playlistId,
        string title,
        string description,
        bool isPublic,
        bool metadataChanged,
        string coverMode,
        string imagePath,
        int recipeId,
        string paletteJson
    )

    function parseHexRgb(hex) {
        const clean = String(hex || "").trim().replace(/^#/, "")
        if (!/^[0-9a-fA-F]{6}$/.test(clean)) return null
        return {
            r: parseInt(clean.slice(0, 2), 16),
            g: parseInt(clean.slice(2, 4), 16),
            b: parseInt(clean.slice(4, 6), 16)
        }
    }

    function rgbToHsv(r, g, b) {
        const rn = r / 255, gn = g / 255, bn = b / 255
        const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn)
        const d = max - min
        let h = 0
        if (d > 0) {
            if (max === rn) h = ((gn - bn) / d) % 6
            else if (max === gn) h = (bn - rn) / d + 2
            else h = (rn - gn) / d + 4
            h *= 60
            if (h < 0) h += 360
        }
        const s = max === 0 ? 0 : d / max
        return { h: h, s: s, v: max }
    }

    function hsvToHex(h, s, v) {
        h = ((h % 360) + 360) % 360
        s = Math.max(0, Math.min(1, s))
        v = Math.max(0, Math.min(1, v))
        const c = v * s
        const x = c * (1 - Math.abs(((h / 60) % 2) - 1))
        const m = v - c
        let r = 0, g = 0, b = 0
        if (h < 60) { r = c; g = x; b = 0 }
        else if (h < 120) { r = x; g = c; b = 0 }
        else if (h < 180) { r = 0; g = c; b = x }
        else if (h < 240) { r = 0; g = x; b = c }
        else if (h < 300) { r = x; g = 0; b = c }
        else { r = c; g = 0; b = x }
        function toHex(val) {
            const n = Math.max(0, Math.min(255, Math.round((val + m) * 255)))
            return (n < 16 ? "0" : "") + n.toString(16).toUpperCase()
        }
        return "#" + toHex(r) + toHex(g) + toHex(b)
    }

    function hexToRgba(hex, alpha) {
        const rgb = parseHexRgb(hex)
        if (!rgb) return "rgba(0,0,0," + alpha + ")"
        return "rgba(" + rgb.r + "," + rgb.g + "," + rgb.b + "," + alpha + ")"
    }

    function lerpRgba(hexA, alphaA, hexB, alphaB, t) {
        const a = parseHexRgb(hexA) || { r: 0, g: 0, b: 0 }
        const b = parseHexRgb(hexB) || { r: 0, g: 0, b: 0 }
        const f = Math.max(0, Math.min(1, t))
        const r = Math.round(a.r + (b.r - a.r) * f)
        const g = Math.round(a.g + (b.g - a.g) * f)
        const bl = Math.round(a.b + (b.b - a.b) * f)
        const al = alphaA + (alphaB - alphaA) * f
        return "rgba(" + r + "," + g + "," + bl + "," + al + ")"
    }

    function isChromaticHsv(hsv) {
        return hsv.s > 0.03 && (hsv.s > 0.1 || (hsv.v > 0.25 && hsv.v < 0.75)) && hsv.v > 0.06
    }

    function derivePlaylistPalette(firstTrackColors, bgHex, keyHex) {
        const achromatic = {
            c1: hsvToHex(0, 0, 0.93),
            c2: hsvToHex(0, 0, 0.73),
            c3: hsvToHex(0, 0, 0.23),
            c4: hsvToHex(0, 0, 0.07)
        }
        const svTable = [
            [0.35, 0.95],
            [0.75, 1.00],
            [1.00, 0.70],
            [1.00, 0.25]
        ]

        if (Array.isArray(firstTrackColors) && firstTrackColors.length >= 4) {
            const parsed = []
            for (let i = 0; i < 4; i++) {
                const rgb = parseHexRgb(firstTrackColors[i])
                if (!rgb) break
                parsed.push(rgbToHsv(rgb.r, rgb.g, rgb.b))
            }
            if (parsed.length === 4) {
                let chromatic = false
                for (let i = 0; i < 4; i++) {
                    if (isChromaticHsv(parsed[i])) {
                        chromatic = true
                        break
                    }
                }
                if (!chromatic) return achromatic
                parsed.sort((a, b) => b.v - a.v)
                return {
                    c1: hsvToHex(Math.round(parsed[0].h), svTable[0][0], svTable[0][1]),
                    c2: hsvToHex(Math.round(parsed[1].h), svTable[1][0], svTable[1][1]),
                    c3: hsvToHex(Math.round(parsed[2].h), svTable[2][0], svTable[2][1]),
                    c4: hsvToHex(Math.round(parsed[3].h), svTable[3][0], svTable[3][1])
                }
            }
        }

        const firstTrackSeed = (Array.isArray(firstTrackColors) && firstTrackColors.length > 0)
            ? parseHexRgb(firstTrackColors[0])
            : null
        const seedRgb = firstTrackSeed || parseHexRgb(keyHex) || parseHexRgb(bgHex)
        if (seedRgb) {
            const hsv = rgbToHsv(seedRgb.r, seedRgb.g, seedRgb.b)
            if (!isChromaticHsv(hsv)) return achromatic
            const h = Math.round(hsv.h)
            return {
                c1: hsvToHex(h, svTable[0][0], svTable[0][1]),
                c2: hsvToHex(h, svTable[1][0], svTable[1][1]),
                c3: hsvToHex(h, svTable[2][0], svTable[2][1]),
                c4: hsvToHex(h, svTable[3][0], svTable[3][1])
            }
        }

        return {
            c1: "#F5F5F5",
            c2: "#FF33BF",
            c3: "#FA233B",
            c4: "#990006"
        }
    }

    function activePaletteJson(textColorHex) {
        const p = modal.activePalette
        return JSON.stringify({
            color1: p.c1.replace(/^#/, ""),
            color2: p.c2.replace(/^#/, ""),
            color3: p.c3.replace(/^#/, ""),
            color4: p.c4.replace(/^#/, ""),
            textColor: textColorHex || "FFFFFF"
        })
    }

    function traceSvgPath(ctx, d) {
        const tokens = d.match(/[MLCZ]|[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?/g)
        if (!tokens) return
        let i = 0
        let cmd = ""
        ctx.beginPath()
        while (i < tokens.length) {
            const tk = tokens[i]
            if (tk === "M" || tk === "L" || tk === "C" || tk === "Z") {
                cmd = tk
                i++
                if (cmd === "Z") {
                    ctx.closePath()
                    continue
                }
            }
            if (cmd === "M") {
                const x = parseFloat(tokens[i++])
                const y = parseFloat(tokens[i++])
                ctx.moveTo(x, y)
                cmd = "L"
            } else if (cmd === "L") {
                const x = parseFloat(tokens[i++])
                const y = parseFloat(tokens[i++])
                ctx.lineTo(x, y)
            } else if (cmd === "C") {
                const x1 = parseFloat(tokens[i++])
                const y1 = parseFloat(tokens[i++])
                const x2 = parseFloat(tokens[i++])
                const y2 = parseFloat(tokens[i++])
                const x = parseFloat(tokens[i++])
                const y = parseFloat(tokens[i++])
                ctx.bezierCurveTo(x1, y1, x2, y2, x, y)
            } else {
                i++
            }
        }
    }

    function paintSweepGradient(ctx, cx, cy, radius, stops, segments) {
        const n = segments || 180
        const step = (Math.PI * 2) / n
        const overlap = step * 0.25
        function sampleColor(u) {
            for (let j = 0; j < stops.length - 1; j++) {
                if (u >= stops[j].pos && u <= stops[j + 1].pos) {
                    const span = stops[j + 1].pos - stops[j].pos
                    const t = span > 0 ? (u - stops[j].pos) / span : 0
                    const a0 = stops[j].alpha !== undefined ? stops[j].alpha : 1.0
                    const a1 = stops[j + 1].alpha !== undefined ? stops[j + 1].alpha : 1.0
                    return lerpRgba(stops[j].col, a0, stops[j + 1].col, a1, t)
                }
            }
            const last = stops[stops.length - 1]
            return hexToRgba(last.col, last.alpha !== undefined ? last.alpha : 1.0)
        }
        for (let i = 0; i < n; i++) {
            const u = i / n
            const a0 = i * step
            const a1 = a0 + step + overlap
            ctx.fillStyle = sampleColor(u)
            ctx.beginPath()
            ctx.moveTo(cx, cy)
            ctx.arc(cx, cy, radius, a0, a1)
            ctx.closePath()
            ctx.fill()
        }
    }

    function paintExpression(ctx, w, h, exprId, p) {
        if (w <= 0 || h <= 0) return
        const s = Math.min(w, h)
        const k = s / 540.0
        ctx.clearRect(0, 0, w, h)

        function androidAngledLinear(gw, gh, deg, stops) {
            const diag = Math.hypot(gw, gh)
            const rad = (deg * Math.PI) / 180.0
            const ac = Math.acos(gw / diag)
            const angle = ((deg <= 90 || deg >= 180) && (deg <= 270 || deg >= 360))
                ? (rad - ac)
                : (Math.PI - rad - ac)
            const half = Math.abs(Math.cos(angle) * diag) * 0.5
            const dx = Math.cos(rad) * half
            const dy = Math.sin(rad) * half
            const g = ctx.createLinearGradient(gw * 0.5 + dx, gh * 0.5 - dy, gw * 0.5 - dx, gh * 0.5 + dy)
            for (let i = 0; i < stops.length; i++) g.addColorStop(stops[i][0], stops[i][1])
            return g
        }

        function radialBlob(cx, cy, r, stops) {
            const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, r)
            for (let i = 0; i < stops.length; i++) g.addColorStop(stops[i][0], stops[i][1])
            ctx.fillStyle = g
            ctx.fillRect(0, 0, w, h)
        }

        function topFade(colHex, endYRatio, startAlpha) {
            const g = ctx.createLinearGradient(0, 0, 0, h * endYRatio)
            g.addColorStop(0.0, hexToRgba(colHex, startAlpha !== undefined ? startAlpha : 1.0))
            g.addColorStop(1.0, hexToRgba(colHex, 0.0))
            ctx.fillStyle = g
            ctx.fillRect(0, 0, w, h * endYRatio)
        }

        if (exprId === 9) {
            radialBlob(0, 0, Math.hypot(w, h), [
                [0.0, p.c4],
                [0.52, p.c4],
                [1.0, p.c1]
            ])

            ctx.save()
            ctx.beginPath()
            ctx.arc(w * 0.5, h * 0.5, s * 0.5, 0, Math.PI * 2)
            ctx.clip()
            radialBlob(w, h, s, [
                [0.0, p.c1],
                [0.751, p.c4],
                [1.0, p.c4]
            ])
            ctx.restore()

            radialBlob(w, h * 0.5, s * 0.5, [
                [0.0, p.c3],
                [1.0, hexToRgba(p.c3, 0.0)]
            ])

            ctx.save()
            ctx.beginPath()
            ctx.arc(0, 393 * k, 393 * k, 0, Math.PI * 2)
            ctx.clip()
            radialBlob(0, 393 * k, 393 * k, [
                [0.0, p.c2],
                [1.0, hexToRgba(p.c2, 0.0)]
            ])
            ctx.restore()

            const tf = ctx.createLinearGradient(0, 0, 0, h)
            tf.addColorStop(0.0, p.c4)
            tf.addColorStop(0.551, hexToRgba(p.c4, 0.0))
            tf.addColorStop(1.0, hexToRgba(p.c4, 0.0))
            ctx.fillStyle = tf
            ctx.fillRect(0, 0, w, h)
        } else if (exprId === 1) {
            ctx.fillStyle = p.c1
            ctx.fillRect(0, 0, w, h)
            const diag = ctx.createLinearGradient(w, w, Math.cos((135 * Math.PI) / 180.0) * w, Math.sin((135 * Math.PI) / 180.0) * w)
            diag.addColorStop(0.0, p.c4)
            diag.addColorStop(0.1, p.c4)
            diag.addColorStop(1.0, p.c1)
            ctx.fillStyle = diag
            ctx.fillRect(0, 0, w, h)
            radialBlob(w, w, w, [[0.0, p.c4], [0.1, p.c4], [1.0, hexToRgba(p.c4, 0.0)]])
            radialBlob(0, w, w, [[0.0, p.c2], [0.9, hexToRgba(p.c2, 0.0)], [1.0, hexToRgba(p.c2, 0.0)]])
            radialBlob(w, 0, w, [[0.0, p.c2], [0.9, hexToRgba(p.c2, 0.0)], [1.0, hexToRgba(p.c2, 0.0)]])
            radialBlob(0, 0, w, [[0.0, p.c1], [1.0, hexToRgba(p.c1, 0.0)]])
        } else if (exprId === 2) {
            const bg = ctx.createLinearGradient(0, 0, w, h)
            bg.addColorStop(0.0, p.c4)
            bg.addColorStop(0.25, p.c4)
            bg.addColorStop(0.75, p.c1)
            bg.addColorStop(1.0, p.c1)
            ctx.fillStyle = bg
            ctx.fillRect(0, 0, w, h)

            ctx.save()
            ctx.translate(w * 0.5, h * 0.5)
            ctx.save()
            ctx.rotate((-30 * Math.PI) / 180.0)
            ctx.scale(793.8 / 378.0, 1.0)
            ctx.beginPath()
            ctx.arc(0, 0, (378.0 * 0.5) * k, 0, Math.PI * 2)
            ctx.restore()
            ctx.clip()
            paintSweepGradient(ctx, 0, 0, s, [
                { pos: 0.00, col: p.c3 },
                { pos: 0.02, col: p.c3 },
                { pos: 0.08, col: p.c4 },
                { pos: 0.14, col: p.c4 },
                { pos: 0.31, col: p.c1 },
                { pos: 0.34, col: p.c1 },
                { pos: 0.41, col: p.c4 },
                { pos: 0.43, col: p.c4 },
                { pos: 0.48, col: p.c3 },
                { pos: 0.53, col: p.c3 },
                { pos: 0.57, col: p.c4 },
                { pos: 0.62, col: p.c4, alpha: 0.80 },
                { pos: 0.81, col: p.c4, alpha: 0.50 },
                { pos: 0.84, col: p.c4, alpha: 0.50 },
                { pos: 0.91, col: p.c4, alpha: 0.80 },
                { pos: 0.93, col: p.c4 },
                { pos: 0.98, col: p.c3 },
                { pos: 1.00, col: p.c3 }
            ], 240)
            ctx.restore()

            ctx.save()
            ctx.translate(w * 0.5, h * 0.5)
            ctx.rotate((-30 * Math.PI) / 180.0)

            ctx.save()
            ctx.scale(255.15 / 120.15, 1.0)
            const sh = ctx.createRadialGradient(0, 0, (120.15 * 0.35) * k, 0, 0, (120.15 * 0.78) * k)
            sh.addColorStop(0.0, hexToRgba(p.c4, 0.55))
            sh.addColorStop(1.0, hexToRgba(p.c4, 0.0))
            ctx.fillStyle = sh
            ctx.beginPath()
            ctx.arc(0, 0, (120.15 * 0.78) * k, 0, Math.PI * 2)
            ctx.fill()

            ctx.fillStyle = p.c1
            ctx.beginPath()
            ctx.arc(0, 0, (120.15 * 0.5) * k, 0, Math.PI * 2)
            ctx.fill()
            ctx.restore()

            const topGlow = ctx.createRadialGradient(0, -h * 0.5, 0, 0, -h * 0.5, w * 0.5)
            topGlow.addColorStop(0.0, p.c4)
            topGlow.addColorStop(1.0, hexToRgba(p.c4, 0.0))
            ctx.fillStyle = topGlow
            ctx.fillRect(-w, -h, w * 2, h * 2)
            ctx.restore()
        } else if (exprId === 3) {
            ctx.fillStyle = p.c4
            ctx.fillRect(0, 0, w, h)

            const leftG = ctx.createLinearGradient(0, 0, 0, h)
            leftG.addColorStop(0.00, p.c1)
            leftG.addColorStop(0.16, p.c1)
            leftG.addColorStop(0.31, p.c2)
            leftG.addColorStop(0.50, p.c3)
            leftG.addColorStop(0.80, p.c2)
            leftG.addColorStop(1.00, p.c2)
            ctx.fillStyle = leftG
            ctx.fillRect(0, 0, w * 0.5, h)

            const rightG = ctx.createLinearGradient(0, 0, 0, h)
            rightG.addColorStop(0.00, p.c2)
            rightG.addColorStop(0.20, p.c2)
            rightG.addColorStop(0.50, p.c3)
            rightG.addColorStop(0.69, p.c2)
            rightG.addColorStop(0.84, p.c1)
            rightG.addColorStop(1.00, p.c1)
            ctx.fillStyle = rightG
            ctx.fillRect(w * 0.5, 0, w - w * 0.5, h)

            topFade(p.c1, 0.50, 1.0)
        } else if (exprId === 4) {
            ctx.fillStyle = p.c4
            ctx.fillRect(0, 0, w, h)
            const barHeights = [368.55, 338.84, 313.20, 338.84, 368.55, 414.45, 465.75, 414.45, 368.55]
            const barStops = [
                [0.0, 0.50, 1.00],
                [0.0, 0.49, 0.99],
                [0.0, 0.45, 1.00],
                [0.0, 0.49, 0.98],
                [0.0, 0.59, 0.98],
                [0.0, 0.59, 0.98],
                [0.0, 0.64, 0.98],
                [0.0, 0.59, 0.98],
                [0.0, 0.59, 0.98]
            ]
            const barW = w / 9.0
            for (let i = 0; i < 9; i++) {
                const bh = barHeights[i] * k
                const bx = i * barW
                const by = h - bh
                const bg = ctx.createLinearGradient(bx, h, bx, by)
                bg.addColorStop(barStops[i][0], p.c1)
                bg.addColorStop(barStops[i][1], p.c2)
                bg.addColorStop(barStops[i][2], hexToRgba(p.c2, 0.0))
                ctx.fillStyle = bg
                ctx.fillRect(bx, by, barW + 0.5, bh)
            }
        } else if (exprId === 5) {
            ctx.save()
            ctx.translate(w * 0.5, h * 0.5)
            ctx.rotate((-44.44 * Math.PI) / 180.0)
            paintSweepGradient(ctx, 0, 0, (1040 * 0.72) * k, [
                { pos: 0.0000, col: p.c1 },
                { pos: 0.2450, col: p.c3 },
                { pos: 0.4987, col: p.c4 },
                { pos: 0.4989, col: p.c1 },
                { pos: 0.7499, col: p.c3 },
                { pos: 1.0000, col: p.c4 }
            ], 200)
            ctx.restore()
            topFade(p.c1, 0.50, 1.0)
        } else if (exprId === 6) {
            const bg = ctx.createLinearGradient(0, 0, 0, h)
            bg.addColorStop(0.0, p.c4)
            bg.addColorStop(0.70, p.c1)
            bg.addColorStop(1.0, p.c2)
            ctx.fillStyle = bg
            ctx.fillRect(0, 0, w, h)

            const half = 270 * k
            const gShadow = ctx.createRadialGradient(half, 490 * k, 10 * k, half, half, 255 * k)
            gShadow.addColorStop(0.0, p.c4)
            gShadow.addColorStop(0.80, p.c4)
            gShadow.addColorStop(1.0, hexToRgba(p.c4, 0.0))
            ctx.fillStyle = gShadow
            ctx.beginPath()
            ctx.arc(half, half, half, 0, Math.PI * 2)
            ctx.fill()

            const gHighlight = ctx.createRadialGradient(half, 490 * k, 10 * k, half, half, 255 * k)
            gHighlight.addColorStop(0.0, p.c1)
            gHighlight.addColorStop(0.45, p.c1)
            gHighlight.addColorStop(0.80, hexToRgba(p.c4, 0.0))
            gHighlight.addColorStop(1.0, hexToRgba(p.c4, 0.0))
            ctx.fillStyle = gHighlight
            ctx.beginPath()
            ctx.arc(half, half, half, 0, Math.PI * 2)
            ctx.fill()
        } else if (exprId === 7) {
            ctx.fillStyle = androidAngledLinear(w, h, 111, [
                [0.0, p.c1],
                [0.19, p.c1],
                [0.69, p.c2],
                [1.0, p.c4]
            ])
            ctx.fillRect(0, 0, w, h)

            if (modal.expression7MaskSvg.length > 0) {
                ctx.save()
                ctx.scale(k, k)
                traceSvgPath(ctx, modal.expression7MaskSvg)
                ctx.clip()
                ctx.fillStyle = androidAngledLinear(540, 540, 135, [
                    [0.0, p.c1],
                    [0.15, p.c1],
                    [0.39, p.c2],
                    [1.0, p.c4]
                ])
                ctx.fillRect(0, 0, 540, 540)
                ctx.restore()
            }

            const tf = ctx.createLinearGradient(0, 0, 0, h * 0.5)
            tf.addColorStop(0.0, p.c1)
            tf.addColorStop(1.0, hexToRgba(p.c2, 0.0))
            ctx.fillStyle = tf
            ctx.fillRect(0, 0, w, h * 0.5)
        } else if (exprId === 8) {
            const bg = ctx.createLinearGradient(w, h, 0, 0)
            bg.addColorStop(0.0, p.c1)
            bg.addColorStop(0.20, p.c1)
            bg.addColorStop(0.50, p.c3)
            bg.addColorStop(0.75, hexToRgba(p.c4, 166 / 255))
            bg.addColorStop(1.0, p.c4)
            ctx.fillStyle = bg
            ctx.fillRect(0, 0, w, h)

            const tf = ctx.createLinearGradient(0, 0, 0, h)
            tf.addColorStop(0.0, p.c4)
            tf.addColorStop(0.04, p.c4)
            tf.addColorStop(0.50, hexToRgba(p.c4, 0.0))
            tf.addColorStop(1.0, hexToRgba(p.c4, 0.0))
            ctx.fillStyle = tf
            ctx.fillRect(0, 0, w, h)

            ctx.save()
            ctx.fillStyle = p.c4
            ctx.beginPath()
            ctx.rect(0, 0, w, h)
            const rad = s / 6.0
            for (let row = 0; row < 3; row++) {
                for (let col = 0; col < 3; col++) {
                    const cx = (col * 2 + 1) * rad
                    const cy = (row * 2 + 1) * rad
                    ctx.moveTo(cx + rad, cy)
                    ctx.arc(cx, cy, rad, 0, Math.PI * 2, true)
                }
            }
            ctx.fill()
            ctx.restore()
        }
    }

    function cropBaseScale() {
        const iw = cropImage.implicitWidth
        const ih = cropImage.implicitHeight
        if (iw <= 0 || ih <= 0) return 1.0
        return Math.max(modal.cropFrameSize / iw, modal.cropFrameSize / ih)
    }

    function cropDisplayedWidth() {
        const iw = cropImage.implicitWidth
        if (iw <= 0) return modal.cropFrameSize
        return iw * cropBaseScale() * modal.cropZoom
    }

    function cropDisplayedHeight() {
        const ih = cropImage.implicitHeight
        if (ih <= 0) return modal.cropFrameSize
        return ih * cropBaseScale() * modal.cropZoom
    }

    function clampCropOffsets() {
        const maxX = Math.max(0, (cropDisplayedWidth() - modal.cropFrameSize) * 0.5)
        const maxY = Math.max(0, (cropDisplayedHeight() - modal.cropFrameSize) * 0.5)
        modal.cropOffsetX = Math.max(-maxX, Math.min(maxX, modal.cropOffsetX))
        modal.cropOffsetY = Math.max(-maxY, Math.min(maxY, modal.cropOffsetY))
    }

    function setCropZoom(nextZoom) {
        const clamped = Math.max(1.0, Math.min(3.0, nextZoom))
        const ratio = modal.cropZoom > 0 ? (clamped / modal.cropZoom) : 1.0
        modal.cropZoom = clamped
        modal.cropOffsetX = modal.cropOffsetX * ratio
        modal.cropOffsetY = modal.cropOffsetY * ratio
        clampCropOffsets()
    }

    function openCropper(sourceUrl, resetTransform) {
        if (!sourceUrl || sourceUrl.length === 0) return
        modal.rawSelectedArtworkPath = sourceUrl
        modal.cropError = ""
        modal.cropBusy = false
        if (resetTransform) {
            modal.cropZoom = 1.0
            modal.cropOffsetX = 0.0
            modal.cropOffsetY = 0.0
        }
        modal.cropping = true
        Qt.callLater(modal.clampCropOffsets)
    }

    function applyCrop() {
        if (modal.cropBusy || cropImage.status !== Image.Ready) return
        if (typeof modal.prepareCropOutputPath !== "function") {
            modal.cropError = "Cropping is unavailable"
            return
        }
        const outPath = String(modal.prepareCropOutputPath() || "")
        if (outPath.length === 0) {
            modal.cropError = "Could not allocate output path for cropped artwork"
            return
        }
        modal.cropBusy = true
        modal.cropError = ""
        const ok = cropGrabTarget.grabToImage(function(res) {
            const saved = res && res.saveToFile(outPath)
            modal.cropBusy = false
            if (!saved) {
                modal.cropError = "Failed to save cropped artwork"
                return
            }
            const fileUrl = outPath.startsWith("/") ? ("file://" + outPath) : ("file:///" + outPath)
            modal.pendingArtworkPath = fileUrl
            modal.cropping = false
            modal.selectSlide(0)
        }, Qt.size(1080, 1080))
        if (!ok) {
            modal.cropBusy = false
            modal.cropError = "Failed to capture cropped artwork"
        }
    }

    function openItem(it) {
        if (!it || !it.id) return
        modal.clearErrorRequested()
        playlistId = String(it.id || "")
        playlistTitle = String(it.title || "")
        playlistDescription = String(it.description || "")
        playlistIsPublic = !!it.is_public
        initialIsPublic = playlistIsPublic
        playlistArtworkUrl = String(it.artwork_url || "")
        playlistBgColor = String(it.bg_color || "")
        playlistKeyColor = String(it.key_color || "")
        playlistFirstTrackColors = Array.isArray(it.first_track_colors) ? it.first_track_colors : []
        rawSelectedArtworkPath = ""
        pendingArtworkPath = ""
        cropping = false
        cropBusy = false
        cropError = ""
        cropZoom = 1.0
        cropOffsetX = 0.0
        cropOffsetY = 0.0
        selectedSlide = 0
        editPlNameInput.text = playlistTitle
        editPlDescInput.text = playlistDescription
        coverList.positionViewAtIndex(0, ListView.Center)
        coverList.currentIndex = 0
        isOpen = true
        paletteRevision += 1
        Qt.callLater(() => {
            modal.paletteRevision += 1
            if (modal.isOpen && !modal.cropping) {
                editPlNameInput.forceActiveFocus()
            }
        })
    }

    function clearInputFocus() {
        editPlNameInput.focus = false
        editPlDescInput.focus = false
    }

    onVisibleChanged: {
        if (!visible) clearInputFocus()
    }

    onCroppingChanged: {
        if (cropping) clearInputFocus()
    }

    function requestClose() {
        if (modal.saving || modal.cropBusy) return
        if (modal.cropping) {
            modal.cropping = false
            modal.cropError = ""
            return
        }
        modal.clearInputFocus()
        modal.rawSelectedArtworkPath = ""
        modal.pendingArtworkPath = ""
        modal.selectedSlide = 0
        modal.clearErrorRequested()
        modal.closed()
    }

    function finishSavedClose() {
        modal.clearInputFocus()
        modal.cropping = false
        modal.cropBusy = false
        modal.cropError = ""
        modal.rawSelectedArtworkPath = ""
        modal.pendingArtworkPath = ""
        modal.selectedSlide = 0
        modal.closed()
    }

    function openArtworkPicker() {
        if (!modal.appleStoreSignedIn || modal.saving || modal.cropBusy) return
        if (artworkFileDialogLoader.active && artworkFileDialogLoader.item) {
            artworkFileDialogLoader.item.open()
        } else {
            artworkFileDialogLoader.active = true
        }
    }

    function selectSlide(idx) {
        if (modal.saving) return
        const clamped = Math.max(0, Math.min(coverSlides.length - 1, idx))
        modal.selectedSlide = clamped
        coverList.currentIndex = clamped
    }

    function commitSave() {
        if (modal.saving || modal.cropping || modal.cropBusy) return
        const newTitle = editPlNameInput.text.trim()
        const newDesc = editPlDescInput.text.trim()
        if (newTitle.length === 0 || modal.playlistId.length === 0) return

        const pid = modal.playlistId
        const metadataChanged = newTitle !== modal.playlistTitle.trim()
            || newDesc !== modal.playlistDescription.trim()
            || modal.playlistIsPublic !== modal.initialIsPublic

        let coverMode = "none"
        let imagePath = ""
        let recipeId = 0
        let paletteJson = ""

        if (modal.appleStoreSignedIn) {
            const slide = modal.currentSlideData
            if (slide.isPhoto) {
                if (modal.pendingArtworkPath.length > 0) {
                    coverMode = "custom"
                    imagePath = modal.pendingArtworkPath
                }
            } else {
                coverMode = "preset"
                recipeId = slide.id
                paletteJson = modal.activePaletteJson(slide.textColorHex)
            }
        }

        if (!metadataChanged && coverMode === "none") {
            modal.finishSavedClose()
            return
        }

        modal.saveEditsRequested(
            pid,
            newTitle,
            newDesc,
            modal.playlistIsPublic,
            metadataChanged,
            coverMode,
            imagePath,
            recipeId,
            paletteJson
        )
    }

    Loader {
        id: artworkFileDialogLoader
        active: false
        sourceComponent: FileDialog {
            title: Strings.t("ASE.Web.Music.Library.PlaylistEdition.Header")
            nameFilters: ["Images (*.png *.jpg *.jpeg *.webp)"]
            onAccepted: {
                if (selectedFile && String(selectedFile).length > 0) {
                    modal.openCropper(String(selectedFile), true)
                }
                artworkFileDialogLoader.active = false
            }
            onRejected: {
                artworkFileDialogLoader.active = false
            }
        }
        onLoaded: if (item) item.open()
    }

    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen
    anchors.fill: parent
    clip: true
    z: Theme.zModal + 3

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        acceptedButtons: Qt.AllButtons
        onClicked: modal.requestClose()
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.modalScrimColor
    }

    Item {
        id: dialogCard
        anchors.centerIn: parent
        width: Math.min(436, parent.width - 40)
        height: (modal.cropping ? cropCol.implicitHeight : editPlCol.implicitHeight) + 40
        scale: modal.isOpen ? 1.0 : 0.96

        Behavior on scale {
            enabled: !Theme.reducedMotion
            SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
        }

        RectShadow {
            radius: Theme.radiusLg
            offsetY: 16
            blur: 44
            color: "#66000000"
            hollow: true
        }

        GlassBackdrop {
            anchors.fill: parent
            visible: modal.visible && !Theme.increasedContrast && modal.backdropSource !== null
            sourceItem: modal.backdropSource
            live: modal.visible && !Theme.increasedContrast && modal.backdropSource !== null
            blurStrength: Theme.glassBlurStrength
            saturation: Theme.glassSaturation
            cornerRadius: Theme.radiusLg
            sourceRect: {
                const _deps = dialogCard.x + dialogCard.y + dialogCard.width + dialogCard.height + modal.width + modal.height
                if (!modal.backdropSource || modal.backdropSource.width <= 0 || modal.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                const pt = dialogCard.mapToItem(modal.backdropSource, 0, 0)
                return Qt.rect(pt.x, pt.y, Math.max(1, dialogCard.width), Math.max(1, dialogCard.height))
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusLg
            color: Theme.increasedContrast
                ? Theme.playerBackground
                : (Theme.isDark ? "#c41e1e23" : "#d8f8f8fa")
            border.width: 1
            border.color: Theme.glassMaterialInnerStroke
        }

        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            preventStealing: true
        }

        ColumnLayout {
            id: editPlCol
            visible: !modal.cropping
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: 20
            anchors.bottomMargin: 20
            spacing: 14

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: 20
                Layout.rightMargin: 20
                text: Strings.t("ASE.Web.Music.Library.PlaylistEdition.Header")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title2Size
                font.weight: Font.Bold
                color: Theme.systemPrimary
            }

            ColumnLayout {
                visible: modal.appleStoreSignedIn
                enabled: !modal.saving
                opacity: modal.saving ? 0.6 : 1.0
                Layout.fillWidth: true
                spacing: 10

                Item {
                    id: carouselWrap
                    Layout.fillWidth: true
                    Layout.preferredHeight: 184

                    ListView {
                        id: coverList
                        anchors.fill: parent
                        orientation: ListView.Horizontal
                        spacing: 14
                        clip: true
                        interactive: !modal.saving
                        model: modal.coverSlides
                        highlightRangeMode: ListView.StrictlyEnforceRange
                        preferredHighlightBegin: Math.round((width - 172) / 2)
                        preferredHighlightEnd: Math.round((width + 172) / 2)
                        highlightMoveDuration: 260
                        snapMode: ListView.SnapToItem
                        boundsBehavior: Flickable.DragOverBounds

                        onCurrentIndexChanged: {
                            if (currentIndex >= 0 && currentIndex !== modal.selectedSlide) {
                                modal.selectedSlide = currentIndex
                            }
                        }

                        WheelHandler {
                            enabled: !modal.saving
                            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                            onWheel: (event) => {
                                const delta = Math.abs(event.angleDelta.x) > Math.abs(event.angleDelta.y)
                                    ? event.angleDelta.x
                                    : event.angleDelta.y
                                if (delta < -20) modal.selectSlide(modal.selectedSlide + 1)
                                else if (delta > 20) modal.selectSlide(modal.selectedSlide - 1)
                                event.accepted = true
                            }
                        }

                        delegate: Item {
                            id: slideRoot
                            required property var modelData
                            required property int index
                            readonly property bool isCurrent: index === coverList.currentIndex
                            readonly property string photoSrc: modal.pendingArtworkPath.length > 0
                                ? modal.pendingArtworkPath
                                : modal.playlistArtworkUrl

                            width: 172
                            height: 184

                            Item {
                                id: cardSurface
                                anchors.centerIn: parent
                                width: 172
                                height: 172
                                scale: slideRoot.isCurrent ? 1.0 : 0.91
                                opacity: slideRoot.isCurrent ? 1.0 : 0.62

                                Behavior on scale {
                                    NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
                                }
                                Behavior on opacity {
                                    NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
                                }

                                Item {
                                    id: maskedContent
                                    anchors.fill: parent
                                    layer.enabled: true
                                    layer.smooth: true
                                    layer.textureSize: Qt.size(Math.round(width * modal.dpr), Math.round(height * modal.dpr))
                                    layer.effect: ShaderEffect {
                                        readonly property vector2d uSize: Qt.vector2d(maskedContent.width, maskedContent.height)
                                        readonly property real uRadius: Theme.radiusLg
                                        fragmentShader: "qrc:/shaders/rounded_mask.frag.qsb"
                                    }

                                    Rectangle {
                                        anchors.fill: parent
                                        visible: slideRoot.modelData.isPhoto
                                        color: Theme.playerMissingArtworkBg

                                        Image {
                                            anchors.fill: parent
                                            visible: slideRoot.photoSrc.length > 0
                                            source: slideRoot.photoSrc
                                            fillMode: Image.PreserveAspectCrop
                                            asynchronous: true
                                            cache: modal.pendingArtworkPath.length === 0
                                        }

                                        Rectangle {
                                            anchors.centerIn: parent
                                            width: 52
                                            height: 52
                                            radius: 26
                                            color: Theme.modalScrimColor
                                            opacity: photoHoverArea.containsMouse ? 1.0 : 0.82
                                            border.width: 1
                                            border.color: Theme.glassMaterialInnerStroke

                                            Behavior on opacity {
                                                NumberAnimation { duration: 140 }
                                            }

                                            SvgIcon {
                                                anchors.centerIn: parent
                                                width: 24
                                                height: 24
                                                iconWidth: 24
                                                iconHeight: 24
                                                source: "qrc:/icons/camera.svg"
                                                iconColor: "#ffffff"
                                            }
                                        }
                                    }

                                    Canvas {
                                        id: presetCanvas
                                        anchors.fill: parent
                                        visible: !slideRoot.modelData.isPhoto
                                        renderStrategy: Canvas.Cooperative

                                        Connections {
                                            target: modal
                                            function onPaletteRevisionChanged() {
                                                presetCanvas.requestPaint()
                                            }
                                        }

                                        onVisibleChanged: if (visible) requestPaint()

                                        onPaint: {
                                            if (slideRoot.modelData.isPhoto) return
                                            modal.paintExpression(getContext("2d"), width, height, slideRoot.modelData.id, modal.activePalette)
                                        }

                                        Component.onCompleted: requestPaint()
                                    }

                                    Text {
                                        visible: !slideRoot.modelData.isPhoto
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.topMargin: 11
                                        anchors.leftMargin: 13
                                        anchors.rightMargin: 13
                                        text: modal.liveTitleText
                                        font.family: Typography.fontFamily
                                        font.pixelSize: modal.liveTitleText.length > 30 ? 15 : 21
                                        font.weight: Font.DemiBold
                                        color: slideRoot.modelData.fg
                                        wrapMode: Text.Wrap
                                        maximumLineCount: 3
                                        elide: Text.ElideRight
                                    }
                                }

                                Rectangle {
                                    anchors.fill: parent
                                    radius: Theme.radiusLg
                                    color: "transparent"
                                    border.width: 1
                                    border.color: slideRoot.isCurrent
                                        ? Theme.glassMaterialInnerStroke
                                        : Theme.navigationBorderColor
                                }

                                MouseArea {
                                    id: photoHoverArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: !modal.saving
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (!slideRoot.isCurrent) {
                                            modal.selectSlide(slideRoot.index)
                                        } else if (slideRoot.modelData.isPhoto) {
                                            modal.openArtworkPicker()
                                        }
                                    }
                                }

                                Rectangle {
                                    visible: slideRoot.modelData.isPhoto && slideRoot.isCurrent && modal.rawSelectedArtworkPath.length > 0
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    anchors.bottom: parent.bottom
                                    anchors.bottomMargin: 10
                                    width: adjustCropLbl.implicitWidth + 18
                                    height: 24
                                    radius: 12
                                    color: adjustCropArea.containsMouse ? Theme.playerBackground : Theme.modalScrimColor
                                    border.width: 1
                                    border.color: Theme.glassMaterialInnerStroke

                                    Text {
                                        id: adjustCropLbl
                                        anchors.centerIn: parent
                                        text: "Adjust Crop"
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.caption1Size
                                        font.weight: Font.DemiBold
                                        color: "#ffffff"
                                    }

                                    MouseArea {
                                        id: adjustCropArea
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        enabled: !modal.saving
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: modal.openCropper(modal.rawSelectedArtworkPath, false)
                                    }
                                }
                            }
                        }
                    }

                    Item {
                        id: leftPaddle
                        anchors.left: parent.left
                        anchors.leftMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        width: 28
                        height: 52
                        opacity: modal.selectedSlide > 0 ? 1.0 : 0.0
                        visible: opacity > 0.01
                        Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

                        FrostedPillBackdrop {
                            anchors.fill: parent
                            sourceItem: coverList
                            radius: 14
                            variant: "thinMaterial"
                            pressed: leftChevArea.pressed
                            active: leftPaddle.visible && modal.visible && !modal.cropping
                        }

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 12
                            height: 12
                            iconWidth: 14
                            iconHeight: 8
                            rotation: 90
                            source: "qrc:/icons/chevron.svg"
                            iconColor: Theme.systemPrimary
                        }

                        MouseArea {
                            id: leftChevArea
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: !modal.saving && modal.selectedSlide > 0
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.selectSlide(modal.selectedSlide - 1)
                        }
                    }

                    Item {
                        id: rightPaddle
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        width: 28
                        height: 52
                        opacity: modal.selectedSlide < modal.coverSlides.length - 1 ? 1.0 : 0.0
                        visible: opacity > 0.01
                        Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

                        FrostedPillBackdrop {
                            anchors.fill: parent
                            sourceItem: coverList
                            radius: 14
                            variant: "thinMaterial"
                            pressed: rightChevArea.pressed
                            active: rightPaddle.visible && modal.visible && !modal.cropping
                        }

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 12
                            height: 12
                            iconWidth: 14
                            iconHeight: 8
                            rotation: -90
                            source: "qrc:/icons/chevron.svg"
                            iconColor: Theme.systemPrimary
                        }

                        MouseArea {
                            id: rightChevArea
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: !modal.saving && modal.selectedSlide < modal.coverSlides.length - 1
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.selectSlide(modal.selectedSlide + 1)
                        }
                    }
                }

                Row {
                    Layout.alignment: Qt.AlignHCenter
                    spacing: 8

                    Repeater {
                        model: modal.coverSlides.length

                        Item {
                            required property int index
                            readonly property bool active: index === modal.selectedSlide
                            width: index === 0 ? 15 : 8
                            height: 14

                            SvgIcon {
                                visible: index === 0
                                anchors.centerIn: parent
                                width: 13
                                height: 13
                                iconWidth: 13
                                iconHeight: 13
                                source: "qrc:/icons/camera.svg"
                                iconColor: active ? Theme.systemPrimary : Theme.systemTertiary
                            }

                            Rectangle {
                                visible: index > 0
                                anchors.centerIn: parent
                                width: active ? 7 : 6
                                height: active ? 7 : 6
                                radius: width / 2
                                color: active ? Theme.systemPrimary : Theme.systemQuaternary
                            }

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -3
                                enabled: !modal.saving
                                cursorShape: Qt.PointingHandCursor
                                onClicked: modal.selectSlide(index)
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 20
                Layout.rightMargin: 20
                spacing: 10

                Text {
                    Layout.fillWidth: true
                    text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.TitleLabel")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.caption1Size
                    font.weight: Font.DemiBold
                    color: Theme.systemSecondary
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 38
                    radius: 9
                    color: Theme.systemQuinary
                    opacity: modal.saving ? 0.6 : 1.0
                    border.width: 1
                    border.color: editPlNameInput.activeFocus ? Theme.systemRed : Theme.navigationBorderColor

                    TextInput {
                        id: editPlNameInput
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        verticalAlignment: TextInput.AlignVCenter
                        enabled: !modal.saving
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary
                        clip: true
                        onAccepted: modal.commitSave()
                    }

                    Text {
                        visible: editPlNameInput.text.length === 0
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.leftMargin: 12
                        text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.TitlePlaceholder")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemTertiary
                    }
                }

                Text {
                    Layout.fillWidth: true
                    Layout.topMargin: 2
                    text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.DescriptionLabel")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.caption1Size
                    font.weight: Font.DemiBold
                    color: Theme.systemSecondary
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 68
                    radius: 9
                    color: Theme.systemQuinary
                    opacity: modal.saving ? 0.6 : 1.0
                    border.width: 1
                    border.color: editPlDescInput.activeFocus ? Theme.systemRed : Theme.navigationBorderColor

                    TextEdit {
                        id: editPlDescInput
                        anchors.fill: parent
                        anchors.margins: 10
                        enabled: !modal.saving
                        wrapMode: TextEdit.Wrap
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary
                        clip: true
                    }

                    Text {
                        visible: editPlDescInput.text.length === 0
                        anchors.top: parent.top
                        anchors.left: parent.left
                        anchors.margins: 10
                        text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.DescriptionPlaceholder")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemTertiary
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 2
                    spacing: 10
                    opacity: modal.saving ? 0.6 : 1.0

                    Rectangle {
                        Layout.preferredWidth: 18
                        Layout.preferredHeight: 18
                        radius: 5
                        color: modal.playlistIsPublic ? Theme.systemRed : Theme.systemQuinary
                        border.width: 1
                        border.color: modal.playlistIsPublic ? Theme.systemRed : Theme.navigationBorderColor

                        SvgIcon {
                            visible: modal.playlistIsPublic
                            anchors.centerIn: parent
                            width: 11
                            height: 11
                            iconWidth: 11
                            iconHeight: 11
                            source: "qrc:/icons/checkmark.svg"
                            iconColor: "#ffffff"
                        }

                        MouseArea {
                            anchors.fill: parent
                            enabled: !modal.saving
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.playlistIsPublic = !modal.playlistIsPublic
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: Strings.t("ASE.Web.Music.Library.PlaylistCreation.MakePublic")
                        wrapMode: Text.WordWrap
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary

                        MouseArea {
                            anchors.fill: parent
                            enabled: !modal.saving
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.playlistIsPublic = !modal.playlistIsPublic
                        }
                    }
                }

                Text {
                    visible: modal.saveError.length > 0
                    Layout.fillWidth: true
                    text: modal.saveError
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.caption1Size
                    color: Theme.destructiveColor
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    spacing: 10
                    Item { Layout.fillWidth: true }

                    Rectangle {
                        Layout.preferredWidth: 84
                        Layout.preferredHeight: 32
                        radius: 8
                        color: Theme.systemQuinary
                        opacity: modal.saving ? 0.5 : 1.0
                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("ASE.Web.Music.Cancel")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            color: Theme.systemPrimary
                        }
                        MouseArea {
                            anchors.fill: parent
                            enabled: !modal.saving
                            cursorShape: Qt.PointingHandCursor
                            onClicked: modal.requestClose()
                        }
                    }

                    Rectangle {
                        Layout.preferredWidth: modal.saving ? 104 : 84
                        Layout.preferredHeight: 32
                        radius: 8
                        color: editPlNameInput.text.trim().length > 0 ? Theme.systemRed : Theme.systemQuaternary
                        opacity: modal.saving ? 0.85 : 1.0

                        Row {
                            anchors.centerIn: parent
                            spacing: 6

                            Spinner {
                                visible: modal.saving
                                running: modal.saving
                                width: 14
                                height: 14
                                color: "#ffffff"
                                anchors.verticalCenter: parent.verticalCenter
                            }

                            Text {
                                text: modal.saving
                                    ? "Saving..."
                                    : Strings.t("ASE.Web.Music.Library.PlaylistEdition.Submit")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.bodySize
                                font.weight: Font.DemiBold
                                color: "#ffffff"
                                anchors.verticalCenter: parent.verticalCenter
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            enabled: !modal.saving && editPlNameInput.text.trim().length > 0
                            onClicked: modal.commitSave()
                        }
                    }
                }
            }
        }

        ColumnLayout {
            id: cropCol
            visible: modal.cropping
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: 20
            anchors.bottomMargin: 20
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            spacing: 14

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: "Crop Artwork"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title2Size
                    font.weight: Font.Bold
                    color: Theme.systemPrimary
                }

                Rectangle {
                    Layout.preferredHeight: 26
                    Layout.preferredWidth: pickAnotherLbl.implicitWidth + 16
                    radius: 7
                    color: pickAnotherArea.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary
                    opacity: modal.cropBusy ? 0.5 : 1.0

                    Text {
                        id: pickAnotherLbl
                        anchors.centerIn: parent
                        text: "Choose Another"
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.caption1Size
                        font.weight: Font.Medium
                        color: Theme.systemPrimary
                    }

                    MouseArea {
                        id: pickAnotherArea
                        anchors.fill: parent
                        hoverEnabled: true
                        enabled: !modal.cropBusy
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.openArtworkPicker()
                    }
                }
            }

            Item {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: modal.cropFrameSize
                Layout.preferredHeight: modal.cropFrameSize

                Item {
                    id: cropRoundedFrame
                    anchors.fill: parent
                    layer.enabled: true
                    layer.smooth: true
                    layer.textureSize: Qt.size(Math.round(width * modal.dpr), Math.round(height * modal.dpr))
                    layer.effect: ShaderEffect {
                        readonly property vector2d uSize: Qt.vector2d(cropRoundedFrame.width, cropRoundedFrame.height)
                        readonly property real uRadius: Theme.radiusLg
                        fragmentShader: "qrc:/shaders/rounded_mask.frag.qsb"
                    }

                    Item {
                        id: cropGrabTarget
                        anchors.fill: parent
                        clip: true

                        Rectangle {
                            anchors.fill: parent
                            color: Theme.playerMissingArtworkBg
                        }

                        Image {
                            id: cropImage
                            source: modal.cropping ? modal.rawSelectedArtworkPath : ""
                            autoTransform: true
                            asynchronous: true
                            smooth: true
                            mipmap: true
                            cache: false
                            width: modal.cropDisplayedWidth()
                            height: modal.cropDisplayedHeight()
                            x: (modal.cropFrameSize - width) * 0.5 + modal.cropOffsetX
                            y: (modal.cropFrameSize - height) * 0.5 + modal.cropOffsetY
                            onStatusChanged: {
                                if (status === Image.Ready) {
                                    modal.clampCropOffsets()
                                }
                            }
                        }
                    }

                    Item {
                        anchors.fill: parent
                        opacity: modal.cropDragging ? 0.65 : 0.22
                        Behavior on opacity { NumberAnimation { duration: 150 } }

                        Rectangle {
                            x: Math.round(parent.width / 3)
                            y: 0
                            width: 1
                            height: parent.height
                            color: "#ffffff"
                        }
                        Rectangle {
                            x: Math.round((parent.width * 2) / 3)
                            y: 0
                            width: 1
                            height: parent.height
                            color: "#ffffff"
                        }
                        Rectangle {
                            x: 0
                            y: Math.round(parent.height / 3)
                            width: parent.width
                            height: 1
                            color: "#ffffff"
                        }
                        Rectangle {
                            x: 0
                            y: Math.round((parent.height * 2) / 3)
                            width: parent.width
                            height: 1
                            color: "#ffffff"
                        }
                    }

                    Spinner {
                        anchors.centerIn: parent
                        visible: cropImage.status === Image.Loading
                        running: visible
                        width: 24
                        height: 24
                        color: Theme.systemSecondary
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radiusLg
                    color: "transparent"
                    border.width: 1
                    border.color: Theme.glassMaterialInnerStroke
                }

                MouseArea {
                    id: cropDragArea
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton
                    preventStealing: true
                    enabled: !modal.cropBusy && cropImage.status === Image.Ready
                    cursorShape: modal.cropDragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    property real startX: 0
                    property real startY: 0
                    property real origOffX: 0
                    property real origOffY: 0

                    onPressed: (mouse) => {
                        startX = mouse.x
                        startY = mouse.y
                        origOffX = modal.cropOffsetX
                        origOffY = modal.cropOffsetY
                        modal.cropDragging = true
                    }
                    onPositionChanged: (mouse) => {
                        if (!modal.cropDragging) return
                        modal.cropOffsetX = origOffX + (mouse.x - startX)
                        modal.cropOffsetY = origOffY + (mouse.y - startY)
                        modal.clampCropOffsets()
                    }
                    onReleased: modal.cropDragging = false
                    onCanceled: modal.cropDragging = false
                }

                WheelHandler {
                    enabled: !modal.cropBusy && cropImage.status === Image.Ready
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    onWheel: (event) => {
                        const dy = event.angleDelta.y
                        if (Math.abs(dy) > 0) {
                            modal.setCropZoom(modal.cropZoom + dy * 0.0015)
                        }
                        event.accepted = true
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Text {
                    text: "Zoom"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.caption1Size
                    font.weight: Font.DemiBold
                    color: Theme.systemSecondary
                }

                Item {
                    id: zoomTrackWrap
                    Layout.fillWidth: true
                    Layout.preferredHeight: 24

                    readonly property real fraction: Math.max(0, Math.min(1, (modal.cropZoom - 1.0) / 2.0))

                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 4
                        radius: 2
                        color: Theme.systemQuaternary

                        Rectangle {
                            width: parent.width * zoomTrackWrap.fraction
                            height: parent.height
                            radius: 2
                            color: Theme.systemRed
                        }
                    }

                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        x: Math.round(zoomTrackWrap.fraction * Math.max(0, zoomTrackWrap.width - width))
                        width: 16
                        height: 16
                        radius: 8
                        color: "#ffffff"
                        border.width: 1
                        border.color: Theme.navigationBorderColor
                    }

                    MouseArea {
                        anchors.fill: parent
                        preventStealing: true
                        enabled: !modal.cropBusy && cropImage.status === Image.Ready
                        cursorShape: Qt.PointingHandCursor
                        function updateZoom(mx) {
                            const w = Math.max(1, zoomTrackWrap.width)
                            const frac = Math.max(0, Math.min(1, mx / w))
                            modal.setCropZoom(1.0 + frac * 2.0)
                        }
                        onPressed: (mouse) => updateZoom(mouse.x)
                        onPositionChanged: (mouse) => { if (pressed) updateZoom(mouse.x) }
                    }
                }

                Text {
                    Layout.preferredWidth: 34
                    horizontalAlignment: Text.AlignRight
                    text: modal.cropZoom.toFixed(1) + "×"
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.caption1Size
                    color: Theme.systemSecondary
                }

                Rectangle {
                    Layout.preferredWidth: 48
                    Layout.preferredHeight: 24
                    radius: 6
                    color: resetCropArea.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary
                    opacity: (modal.cropZoom > 1.001 || Math.abs(modal.cropOffsetX) > 0.5 || Math.abs(modal.cropOffsetY) > 0.5) ? 1.0 : 0.45

                    Text {
                        anchors.centerIn: parent
                        text: "Reset"
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.caption1Size
                        color: Theme.systemPrimary
                    }

                    MouseArea {
                        id: resetCropArea
                        anchors.fill: parent
                        hoverEnabled: true
                        enabled: !modal.cropBusy
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            modal.cropZoom = 1.0
                            modal.cropOffsetX = 0.0
                            modal.cropOffsetY = 0.0
                        }
                    }
                }
            }

            Text {
                visible: modal.cropError.length > 0
                Layout.fillWidth: true
                text: modal.cropError
                wrapMode: Text.WordWrap
                font.family: Typography.fontFamily
                font.pixelSize: Typography.caption1Size
                color: Theme.destructiveColor
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 2
                spacing: 10
                Item { Layout.fillWidth: true }

                Rectangle {
                    Layout.preferredWidth: 84
                    Layout.preferredHeight: 32
                    radius: 8
                    color: Theme.systemQuinary
                    opacity: modal.cropBusy ? 0.5 : 1.0
                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.Cancel")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.bodySize
                        color: Theme.systemPrimary
                    }
                    MouseArea {
                        anchors.fill: parent
                        enabled: !modal.cropBusy
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.requestClose()
                    }
                }

                Rectangle {
                    Layout.preferredWidth: 92
                    Layout.preferredHeight: 32
                    radius: 8
                    color: cropImage.status === Image.Ready ? Theme.systemRed : Theme.systemQuaternary
                    opacity: modal.cropBusy ? 0.85 : 1.0

                    Row {
                        anchors.centerIn: parent
                        spacing: 6

                        Spinner {
                            visible: modal.cropBusy
                            running: modal.cropBusy
                            width: 14
                            height: 14
                            color: "#ffffff"
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        Text {
                            text: modal.cropBusy ? "Cropping..." : "Apply"
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: "#ffffff"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: !modal.cropBusy && cropImage.status === Image.Ready
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modal.applyCrop()
                    }
                }
            }
        }
    }
}
