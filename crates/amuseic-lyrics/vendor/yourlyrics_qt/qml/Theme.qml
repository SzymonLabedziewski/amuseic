import QtQuick

QtObject {
    id: root

    // Typography
    property string fontFamily: "SF Pro Display"
    property string arabicFontFamily: "SF Arabic"
    property color primaryText: "#ffffff"
    property color secondaryText: "#66ffffff"
    property color tertiaryText: "#26ffffff"
    property color mutedText: "#2dffffff"

    // Window
    readonly property real windowRadius: 22
    readonly property real titlebarHeight: 38
    readonly property real minWindowWidth: 800
    readonly property real minWindowHeight: 600

    // Player column metrics, expressed as ratios of the window height.
    readonly property real artworkRatio: 0.42
    readonly property real artworkTopRatio: 0.16955
    readonly property real artworkCenterXRatio: 0.25
    readonly property real artifactRadiusRatio: 0.00861

    readonly property real titleSizeRatio: 0.020863
    readonly property real artistSizeRatio: 0.020721
    readonly property real timeSizeRatio: 0.011496

    readonly property real titleBaselineRatio: 0.6557
    readonly property real artistBaselineRatio: 0.6779
    readonly property real timeBaselineRatio: 0.7204
    readonly property real progressTopRatio: 0.69574
    readonly property real progressHeightRatio: 0.00677

    readonly property real playerSizeRatio: 0.074
    readonly property real playerMinSize: 44
    readonly property real auxSizeRatio: 0.034
    readonly property real auxMinSize: 24

    // Lyrics column
    readonly property real lyricsLeftInset: 20
    readonly property real lyricsWidthRatio: 0.46
    readonly property real lyricsFontHeightRatio: 0.05
    readonly property real lyricsFontWidthRatio: 0.03843
    readonly property real lyricsWidthCoefficient: 0.85
    readonly property real lyricsLineHeight: 1.207

    // Pills
    function lyricsPillSize(windowHeight) {
        return clamp(28, 0.042 * windowHeight, 44)
    }

    // Motion
    readonly property int toggleDuration: 500
    readonly property int toggleDisableDuration: 200
    readonly property int toggleDelay: 100

    // Apple's dark glass used for the pills and progress track. Qt Quick has no
    // backdrop-filter, so these layers approximate the frosted surface.
    readonly property color glassFill: "#24ffffff"
    readonly property color glassFillStrong: "#2effffff"
    readonly property color glassStroke: "#1affffff"
    readonly property color controlTint: "#22ffffff"
    readonly property color progressTrack: "#3effffff"
    readonly property color progressFill: "#54ffffff"

    function clamp(minimum, value, maximum) {
        return Math.max(minimum, Math.min(maximum, value))
    }

    function formatTime(seconds) {
        const n = Number(seconds)
        const whole = Number.isFinite(n) ? Math.max(0, Math.floor(n)) : 0
        const hours = Math.floor(whole / 3600)
        const minutes = Math.floor((whole % 3600) / 60)
        const rest = whole % 60
        const secStr = rest < 10 ? ("0" + rest) : String(rest)
        if (hours > 0) {
            const minStr = minutes < 10 ? ("0" + minutes) : String(minutes)
            return hours + ":" + minStr + ":" + secStr
        }
        return minutes + ":" + secStr
    }
}
