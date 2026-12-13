#pragma once

#include "lyrics/lyricssprings.h"

#include <QElapsedTimer>
#include <QHash>
#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QVariantList>
#include <QVector>

class LyricLineItem;

// C++ Apple Music-style lyrics engine: timeline (1s lead, focus/sung ends,
// overlapping actives), dynamic lineSpringParams + urgent compression, wave
// cascade stagger, dual bright/dim alpha springs, word-by-word karaoke sweep
// + fill acceleration tails, emphasis glyph motion, duet alignment, and
// interlude dots.
class LyricsSpringEngine : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool running READ running NOTIFY runningChanged)
    Q_PROPERTY(bool scrolling READ scrolling NOTIFY scrollingChanged)
    Q_PROPERTY(bool lineBlur READ lineBlur WRITE setLineBlur NOTIFY lineBlurChanged)
    Q_PROPERTY(bool lineScale READ lineScale WRITE setLineScale NOTIFY lineScaleChanged)
    Q_PROPERTY(bool enhancedLineContrast READ enhancedLineContrast WRITE setEnhancedLineContrast NOTIFY enhancedLineContrastChanged)
    Q_PROPERTY(bool lineFadeTransition READ lineFadeTransition WRITE setLineFadeTransition NOTIFY lineFadeTransitionChanged)
    Q_PROPERTY(bool fadeCompletedLines READ fadeCompletedLines WRITE setFadeCompletedLines NOTIFY fadeCompletedLinesChanged)
    Q_PROPERTY(bool accelerateFill READ accelerateFill WRITE setAccelerateFill NOTIFY accelerateFillChanged)
    Q_PROPERTY(double lineDelay READ lineDelay WRITE setLineDelay NOTIFY lineDelayChanged)
    Q_PROPERTY(bool interludeActive READ interludeActive NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeY READ interludeY NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeScale READ interludeScale NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeOpacity READ interludeOpacity NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeDot0 READ interludeDot0 NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeDot1 READ interludeDot1 NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeDot2 READ interludeDot2 NOTIFY interludeChanged)
    Q_PROPERTY(bool interludeRight READ interludeRight NOTIFY interludeChanged)

public:
    using SpringParams = LyricsSprings::SpringParams;

    explicit LyricsSpringEngine(QObject *parent = nullptr);

    bool running() const { return m_running; }
    bool scrolling() const { return m_scrolling; }
    bool lineBlur() const { return m_lineBlur; }
    bool lineScale() const { return m_lineScale; }
    bool enhancedLineContrast() const { return m_enhancedLineContrast; }
    bool lineFadeTransition() const { return m_lineFadeTransition; }
    bool fadeCompletedLines() const { return m_fadeCompletedLines; }
    bool accelerateFill() const { return m_accelerateFill; }
    double lineDelay() const { return m_lineDelay; }
    void setLineBlur(bool enabled);
    void setLineScale(bool enabled);
    void setEnhancedLineContrast(bool enabled);
    void setLineFadeTransition(bool enabled);
    void setFadeCompletedLines(bool enabled);
    void setAccelerateFill(bool enabled);
    void setLineDelay(double delay);

    bool interludeActive() const { return m_interludeVisible; }
    qreal interludeY() const { return m_interludeY; }
    qreal interludeScale() const { return m_interludeScale; }
    qreal interludeOpacity() const { return m_interludeOpacity; }
    qreal interludeDot0() const { return m_interludeDots[0]; }
    qreal interludeDot1() const { return m_interludeDots[1]; }
    qreal interludeDot2() const { return m_interludeDots[2]; }
    bool interludeRight() const { return m_interludeRight; }

    Q_INVOKABLE void setLines(const QVariantList &lines);
    Q_INVOKABLE void bindItem(int index, QQuickItem *rowItem, QQuickItem *lineRenderer);
    Q_INVOKABLE void bindPronunciation(int index, QQuickItem *pronRenderer);
    Q_INVOKABLE void bindBackground(int index,
                                    QQuickItem *bgContainer,
                                    QQuickItem *bgRenderer,
                                    qreal bgHeight,
                                    qreal topSpacing);
    Q_INVOKABLE void setLayout(int count,
                               const QVariantList &baseOffsets,
                               const QVariantList &heights,
                               qreal viewHeight,
                               qreal anchorCenter,
                               qreal anchorAlignment = 0.5,
                               qreal interludeHeight = -1.0,
                               qreal lineSpacing = 24.0,
                               bool snapY = false);
    Q_INVOKABLE void updatePlayback(double position, bool playing, bool forceSeek = false);
    // Parses TTML / QRC / LRC text into the line schema (used by the Hello
    // setup's lyrics preview, which runs outside this engine).
    Q_INVOKABLE QVariantList parseLyricsText(const QString &text, const QString &formatHint = QString()) const;
    Q_INVOKABLE void setContainerHovered(bool hovered);
    Q_INVOKABLE void setLineHovered(int index, bool hovered);
    Q_INVOKABLE void setLinePressed(int index, bool pressed);
    Q_INVOKABLE void wheelScroll(qreal deltaY);
    Q_INVOKABLE void endManualScroll();
    Q_INVOKABLE void step(double position, bool playing);
    Q_INVOKABLE bool isRightAligned(int index) const;
    Q_INVOKABLE bool isRtlLine(int index) const;

signals:
    void runningChanged();
    void scrollingChanged();
    void lineBlurChanged();
    void lineScaleChanged();
    void enhancedLineContrastChanged();
    void lineFadeTransitionChanged();
    void fadeCompletedLinesChanged();
    void accelerateFillChanged();
    void lineDelayChanged();
    void interludeChanged();

private:
    using SpringValue = LyricsSprings::SpringValue;
    using BlurValue = LyricsSprings::BlurValue;

    struct LineMeta {
        double time = 0.0;
        double end = -1.0;
        double vocalEnd = -1.0;
        bool hasWords = false;
        bool isBackground = false;
        bool isCredit = false;
        bool isDuet = false;
        bool isRtl = false;
        bool hasFoldedBackground = false;
        bool backgroundBefore = false;
        double bgTime = 0.0;
        double bgEnd = -1.0;
        QString voice;
        bool hasExplicitOpposite = false;
        bool explicitOpposite = false;
    };

    struct InterludeGap {
        int before = 0;
        double start = 0.0;
        double end = 0.0;
        bool active = false;
        bool hasAnchor = false;
        double anchor = 0.0;
        double lastPosition = -1.0;
        SpringValue y;
    };

    struct AccelWindow {
        bool valid = false;
        double start = 0.0;
        double end = 0.0;
    };

    struct BackgroundState {
        bool exists = false;
        bool isBefore = false;
        bool isActive = false;
        bool lastHidden = true;
        QPointer<QQuickItem> container;
        QPointer<LyricLineItem> renderer;
        double height = 0.0;        // contentHeight + topSpacing
        double topSpacing = 0.0;
        double parentHeight = 0.0;
        double hiddenTarget = 0.0;
        double travelRef = 0.0;
        double layoutHeight = 0.0;
        SpringValue slide;
        SpringValue scale;
        SpringValue opacity;
        double lastSlide = 1e9;
        double lastScale = -1.0;
        double lastOpacity = -1.0;
    };

    struct LineState {
        QPointer<QQuickItem> rowItem;
        QPointer<LyricLineItem> lineRenderer;
        QPointer<LyricLineItem> pronRenderer;
        double baseOffset = 0.0;
        double height = 0.0;
        double backgroundTargetHeight = 0.0;
        double backgroundOffset = 0.0;

        SpringValue y;
        SpringValue scale;
        SpringValue opacity;
        double opacityFrom = 0.4;
        SpringValue wordOpacity;
        double wordOpacityFrom = 0.4;
        SpringValue hover;
        SpringValue press;
        BlurValue blur;
        BlurValue hoverBlur;
        BackgroundState bg;

        bool completed = false;
        double lastY = 1e9;
        double lastPressX = 1e9;
        double lastScale = -1.0;
        double lastHover = -1.0;
        double lastLineOpacity = -1.0;
        int lastLineActive = -1;
        double lastBlurPx = -1.0;
    };

    void rebuildTimeline();
    void syncBackgroundTargets(bool seek, bool initial);
    void syncBackgroundLayout(bool retarget);
    void renderBackgroundState(int index, LineState &st, double position, double dt, bool playing, bool force);
    AccelWindow fillAccelerationWindowFor(int index) const;
    SpringParams dynamicLineSpring(int activeIndex, int interludeIndex, bool seek) const;
    QVector<int> activeIndicesAt(const QVector<double> &starts, const QVector<double> &ends, double position) const;
    int interludeAt(double position) const;
    void updateTargets(double position, bool seek, bool initial, bool preserveDelay, bool holdView, bool scrollingMode, bool allowStagger = true);
    void updateInterludeDots(double position);
    void applyLine(int index, LineState &st, double position, double dt, bool force);
    void setRunning(bool r);
    void setScrolling(bool s);
    double targetBlurForLine(int index) const;
    double targetOpacityForLine(int index) const;
    double targetWordOpacityForLine(int index) const;
    double targetScaleForLine(int index) const;
    bool isLineActive(int index) const;
    bool isLineCompleted(int index, double position) const;
    void syncCompletedLines(double position, bool animate);

    QVector<LineMeta> m_meta;
    QVector<LineState> m_lines;
    QVector<double> m_boundaryEnds;
    QVector<double> m_sungEnds;
    QVector<double> m_effectiveStarts;
    QVector<double> m_focusEnds;
    QVector<InterludeGap> m_interludes;
    QHash<int, double> m_fillTails;

    QVector<int> m_activeIndices;
    QVector<int> m_soundingIndices;
    int m_activeIndex = -1;
    int m_anchorIndex = -1;
    int m_interludeIndex = -1;
    bool m_hasWordTiming = false;

    BlurValue m_readability;
    QElapsedTimer m_clock;
    bool m_clockValid = false;
    bool m_running = false;
    bool m_scrolling = false;
    bool m_lineBlur = true;
    bool m_lineScale = false;
    bool m_enhancedLineContrast = true;
    bool m_lineFadeTransition = true;
    bool m_fadeCompletedLines = false;
    bool m_accelerateFill = true;
    double m_lineDelay = 0.05;
    bool m_containerHovered = false;
    bool m_initialized = false;
    double m_lastPosition = -1.0;
    double m_scrollOffset = 0.0;
    double m_viewHeight = 900.0;
    double m_anchorCenter = 320.0;
    double m_anchorAlignment = 0.5;
    double m_interludeHeight = -1.0;
    double m_lineSpacing = 24.0;

    // Interlude render state
    bool m_interludeVisible = false;
    qreal m_interludeY = 0.0;
    qreal m_interludeScale = 0.0;
    qreal m_interludeOpacity = 0.0;
    qreal m_interludeDots[3] = {0.0, 0.0, 0.0};
    bool m_interludeRight = false;
};
