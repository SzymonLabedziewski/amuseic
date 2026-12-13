#pragma once

#include <QElapsedTimer>
#include <QHash>
#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QVariantList>
#include <QVector>

class LyricLineItem;

// Full C++ port of Electron's Apple Music lyrics engine from
// src/renderer/lyrics/index.js: timeline (1s lead, focus/sung ends, overlapping
// actives), dynamic lineSpringParams + urgent compression, 50ms wave cascade
// stagger, dual bright/dim alpha springs, word-by-word karaoke sweep + fill
// acceleration tails, emphasis glyph motion, duet alignment, and interlude dots.
class LyricsSpringEngine : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool running READ running NOTIFY runningChanged)
    Q_PROPERTY(bool scrolling READ scrolling NOTIFY scrollingChanged)
    Q_PROPERTY(bool interludeActive READ interludeActive NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeY READ interludeY NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeScale READ interludeScale NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeOpacity READ interludeOpacity NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeDot0 READ interludeDot0 NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeDot1 READ interludeDot1 NOTIFY interludeChanged)
    Q_PROPERTY(qreal interludeDot2 READ interludeDot2 NOTIFY interludeChanged)
    Q_PROPERTY(bool interludeRight READ interludeRight NOTIFY interludeChanged)

public:
    struct SpringParams {
        double stiffness;
        double damping;
        double mass;
    };

    explicit LyricsSpringEngine(QObject *parent = nullptr);

    bool running() const { return m_running; }
    bool scrolling() const { return m_scrolling; }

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
                               qreal interludeHeight = -1.0,
                               qreal lineSpacing = 24.0);
    Q_INVOKABLE void updatePlayback(double position, bool playing, bool forceSeek = false);
    Q_INVOKABLE void setContainerHovered(bool hovered);
    Q_INVOKABLE void setLineHovered(int index, bool hovered);
    Q_INVOKABLE void setLinePressed(int index, bool pressed);
    Q_INVOKABLE void wheelScroll(qreal deltaY);
    Q_INVOKABLE void endManualScroll();
    Q_INVOKABLE void step(double position, bool playing);
    Q_INVOKABLE bool isRightAligned(int index) const;

signals:
    void runningChanged();
    void scrollingChanged();
    void interludeChanged();

private:
    struct SpringValue {
        double value = 0.0;
        double target = 0.0;
        double velocity = 0.0;
        double precision = 0.01;
        double mass = 1.0;
        double stiffness = 100.0;
        double damping = 18.0;
        bool hasQueued = false;
        double queuedTarget = 0.0;
        double queuedDelay = 0.0;
        double elapsed = 0.0;
        double delta = 0.0;
        double leftover = 0.0;
        bool underdamped = false;
        double omega = 0.0;
        double frequency = 0.0;
        double decay = 0.0;
        bool pointerMode = false;

        void resetSolver();
        void configure(const SpringParams &params);
        void jump(double v);
        void shiftBy(double d);
        void moveTo(double v, double delay = 0.0);
        void retarget(double v);
        void advance(double dt);
        bool update(double dt);
        bool isActive() const;
    };

    struct BlurValue {
        double value = 0.0;
        double from = 0.0;
        double target = 0.0;
        double duration = 0.12;
        double elapsed = 0.12;

        void jump(double v);
        void moveTo(double v);
        bool update(double dt);
        bool isActive() const;
    };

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

        double lastY = 1e9;
        double lastPressX = 1e9;
        double lastScale = -1.0;
        double lastHover = -1.0;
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
    void updateTargets(double position, bool seek, bool initial, bool preserveDelay, bool holdView, bool scrollingMode);
    void updateInterludeDots(double position);
    void applyLine(int index, LineState &st, double position, double dt, bool force);
    void setRunning(bool r);
    void setScrolling(bool s);
    double targetBlurForLine(int index) const;
    double targetOpacityForLine(int index) const;
    double targetWordOpacityForLine(int index) const;
    double targetScaleForLine(int index) const;
    bool isLineActive(int index) const;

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
    bool m_containerHovered = false;
    bool m_initialized = false;
    double m_lastPosition = -1.0;
    double m_scrollOffset = 0.0;
    double m_viewHeight = 900.0;
    double m_anchorCenter = 320.0;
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
