#include "lyricsspringengine.h"
#include "lyriclineitem.h"

#include <QSet>
#include <QVariant>
#include <algorithm>
#include <cmath>

namespace {

constexpr double kLineDelay = 0.05;
constexpr double kMaxEndTimeOffset = 0.5;
constexpr double kAnimationHeadstart = 0.1;
constexpr double kFillAccelDuration = 0.25;
constexpr double kMinInterludeGap = 7.0;
constexpr double kInterludeTail = 0.5;
constexpr double kSnapGapMs = 200.0;
constexpr double kLongGapMs = 750.0;
constexpr double kMaxFrameDelta = 1.0 / 30.0;
constexpr double kBlurDuration = 0.12;
constexpr double kHoverTransition = 0.03;

constexpr double kActiveOpacity = 1.0;
constexpr double kUpcomingOpacity = 0.5;
constexpr double kInactiveOpacity = 0.4;
constexpr double kScrollInactiveOpacity = 0.5;
constexpr double kHoverOpacity = 0.35;
constexpr double kActiveScale = 1.0;
constexpr double kInactiveScale = 0.98;
constexpr double kMaxBlurPx = 6.0;

constexpr double kUrgentSettleThreshold = 0.8;
constexpr double kUrgentSettleOffset = 0.45;
constexpr double kUrgentSettleMin = 0.2;
constexpr double kUrgentSettleSlack = 0.05;
constexpr double kSettleLog1Pct = 4.605170185988091;

constexpr double kBackgroundInactiveScale = 0.9;
constexpr double kBackgroundVisibilityCutoff = 2.0 / 255.0;
constexpr double kBackgroundActiveOpacity = 0.3;

double backgroundHiddenOffset(bool isBefore, double bgHeight, double parentHeight)
{
    if (isBefore)
        return bgHeight > 0.0 ? bgHeight * 0.55 : 44.0;
    const double basis = parentHeight > 0.0 ? parentHeight : bgHeight;
    return basis > 0.0 ? -basis * 0.5 : -44.0;
}

double backgroundAppearOffset(bool isBefore, double bgHeight, double parentHeight)
{
    const double leadHeight = parentHeight > 0.0 ? parentHeight : bgHeight;
    const double backingHeight = bgHeight > 0.0 ? bgHeight : parentHeight;
    const double distance = leadHeight * 0.5 + backingHeight * 0.5;
    if (distance <= 0.0)
        return isBefore ? 44.0 : -44.0;
    return isBefore ? distance : -distance;
}

inline double clamp01(double v) { return std::clamp(v, 0.0, 1.0); }

double easeOutExpo(double v)
{
    const double t = clamp01(v);
    return t >= 1.0 ? 1.0 : 1.0 - std::pow(2.0, -10.0 * t);
}

double easeInOutBack(double v)
{
    const double t = clamp01(v);
    constexpr double c1 = 1.70158;
    constexpr double c2 = c1 * 1.525;
    return t < 0.5
        ? (std::pow(2.0 * t, 2.0) * ((c2 + 1.0) * 2.0 * t - c2)) / 2.0
        : (std::pow(2.0 * t - 2.0, 2.0) * ((c2 + 1.0) * (t * 2.0 - 2.0) + c2) + 2.0) / 2.0;
}

bool detectRtlText(const QString &s)
{
    int rtl = 0;
    int latin = 0;
    for (char32_t cp : s.toUcs4()) {
        if (cp >= 0x0590 && cp <= 0x08FF)
            ++rtl;
        else if ((cp >= 'A' && cp <= 'Z') || (cp >= 'a' && cp <= 'z') || (cp >= 0x00C0 && cp <= 0x024F))
            ++latin;
    }
    return rtl > 0 && rtl >= latin;
}

} // namespace

// --- SpringValue (exact port of src/renderer/lyrics/index.js lines 598-809) ---

void LyricsSpringEngine::SpringValue::resetSolver()
{
    const double d = target - value;
    const double vel = velocity;
    const double ratio = damping / (2.0 * std::sqrt(stiffness * mass));

    delta = d;
    elapsed = 0.0;

    if (ratio >= 1.0) {
        underdamped = false;
        omega = -std::sqrt(stiffness / mass);
        leftover = -omega * d - vel;
        return;
    }

    const double freq = std::sqrt(4.0 * mass * stiffness - damping * damping);
    underdamped = true;
    frequency = freq / (2.0 * mass);
    decay = -damping / (2.0 * mass);
    leftover = (damping * d - 2.0 * mass * vel) / freq;
}

void LyricsSpringEngine::SpringValue::configure(const SpringParams &params)
{
    if (params.stiffness == stiffness && params.damping == damping && params.mass == mass)
        return;
    stiffness = params.stiffness;
    damping = params.damping;
    mass = params.mass;
    resetSolver();
}

void LyricsSpringEngine::SpringValue::jump(double v)
{
    value = v;
    target = v;
    velocity = 0.0;
    hasQueued = false;
    queuedDelay = 0.0;
    resetSolver();
}

void LyricsSpringEngine::SpringValue::shiftBy(double d)
{
    value += d;
    target += d;
    if (hasQueued)
        queuedTarget += d;
    resetSolver();
}

void LyricsSpringEngine::SpringValue::moveTo(double v, double delay)
{
    if (delay > 0.0) {
        hasQueued = true;
        queuedTarget = v;
        queuedDelay = delay;
        return;
    }
    hasQueued = false;
    queuedDelay = 0.0;
    if (std::abs(target - v) < 0.001)
        return;
    target = v;
    resetSolver();
}

void LyricsSpringEngine::SpringValue::retarget(double v)
{
    if (hasQueued) {
        queuedTarget = v;
        return;
    }
    if (std::abs(target - v) < 0.001)
        return;
    target = v;
    resetSolver();
}

void LyricsSpringEngine::SpringValue::advance(double dt)
{
    elapsed += dt;
    const double t = elapsed;
    if (!underdamped) {
        const double env = std::exp(omega * t);
        value = target - (delta + t * leftover) * env;
        velocity = -env * (leftover + omega * (delta + t * leftover));
        return;
    }
    const double env = std::exp(decay * t);
    const double angle = frequency * t;
    const double c = std::cos(angle);
    const double s = std::sin(angle);
    value = target - env * (delta * c + leftover * s);
    velocity = -env * (
        (decay * delta + frequency * leftover) * c +
        (decay * leftover - frequency * delta) * s
    );
}

bool LyricsSpringEngine::SpringValue::isActive() const
{
    return hasQueued || value != target || velocity != 0.0;
}

bool LyricsSpringEngine::SpringValue::update(double dt)
{
    if (!isActive())
        return false;

    double step = std::min(std::max(dt, 0.0), kMaxFrameDelta);
    if (step <= 0.0)
        return true;

    if (hasQueued) {
        const double waiting = std::min(step, queuedDelay);
        if (waiting > 0.0) {
            advance(waiting);
            queuedDelay -= waiting;
            step -= waiting;
        }
        if (queuedDelay <= 0.0) {
            const double nextTarget = queuedTarget;
            hasQueued = false;
            queuedDelay = 0.0;
            if (std::abs(target - nextTarget) >= 0.001) {
                target = nextTarget;
                resetSolver();
            }
            if (step > 0.0)
                advance(step);
        }
    } else {
        advance(step);
    }

    if (pointerMode) {
        const double drag = underdamped ? (damping / mass) : (-2.0 * omega);
        const double accel = (target - value) * stiffness / mass - drag * velocity;
        if (!hasQueued
            && std::abs(target - value) < 0.01
            && std::abs(velocity) < 0.01
            && std::abs(accel) < 0.01) {
            jump(target);
            return false;
        }
        return true;
    }

    if (!hasQueued
        && std::abs(target - value) < precision
        && std::abs(velocity) < precision) {
        value = target;
        velocity = 0.0;
        return false;
    }
    return true;
}

// --- BlurValue ---

void LyricsSpringEngine::BlurValue::jump(double v)
{
    value = v;
    from = v;
    target = v;
    elapsed = duration;
}

void LyricsSpringEngine::BlurValue::moveTo(double v)
{
    if (std::abs(target - v) <= 0.01)
        return;
    from = value;
    target = v;
    elapsed = 0.0;
}

bool LyricsSpringEngine::BlurValue::isActive() const
{
    return value != target;
}

bool LyricsSpringEngine::BlurValue::update(double dt)
{
    if (value == target)
        return false;
    elapsed += std::min(std::max(dt, 0.0), kMaxFrameDelta);
    if (elapsed >= duration) {
        value = target;
        return false;
    }
    const double progress = elapsed / duration;
    double lo = 0.0;
    double hi = 1.0;
    for (int i = 0; i < 24; ++i) {
        const double t = 0.5 * (lo + hi);
        const double omt = 1.0 - t;
        const double x = 3.0 * omt * omt * t * 0.33 + 3.0 * omt * t * t * 0.2 + t * t * t;
        if (x < progress)
            lo = t;
        else
            hi = t;
    }
    const double t = 0.5 * (lo + hi);
    const double omt = 1.0 - t;
    const double eased = 3.0 * omt * t * t * 0.1 + t * t * t;
    value = from + (target - from) * eased;
    return true;
}

// --- Spring parameter helpers ---

static LyricsSpringEngine::SpringParams lineSpringParams(double intervalMs)
{
    const double gapMs = std::isfinite(intervalMs) ? intervalMs : 0.0;
    const double blend = clamp01((gapMs - kSnapGapMs) / (kLongGapMs - kSnapGapMs));
    const double response = 0.48 + 0.27 * blend;
    const double omega = (2.0 * M_PI) / response;
    const double stiffness = omega * omega;
    const double damping = omega * (1.8 - 0.24 * blend);
    return {stiffness, damping, 1.0};
}

static double lineSpringSettleTime(double intervalMs)
{
    const auto p = lineSpringParams(intervalMs);
    const double omega = std::sqrt(p.stiffness / p.mass);
    const double zeta = p.damping / (2.0 * p.mass * omega);
    return std::log(1000.0 + 1000.0 * zeta / std::sqrt(std::max(1e-6, 1.0 - zeta * zeta)))
        / (zeta * omega);
}

static LyricsSpringEngine::SpringParams compressSpringParams(
    const LyricsSpringEngine::SpringParams &params, double timeLeft)
{
    if (!std::isfinite(timeLeft) || timeLeft >= kUrgentSettleThreshold)
        return params;
    const double mass = params.mass;
    const double omega = std::sqrt(params.stiffness / mass);
    const double zeta = std::clamp(params.damping / (2.0 * std::sqrt(params.stiffness * mass)), 0.1, 1.0);
    const double settleTime = kSettleLog1Pct / (zeta * omega);
    if (settleTime - timeLeft < -kUrgentSettleSlack)
        return params;
    const double duration = std::max(0.01, std::max(kUrgentSettleMin, timeLeft - kUrgentSettleOffset));
    const double compressedOmega = kSettleLog1Pct / duration;
    const double stiffness = mass * compressedOmega * compressedOmega;
    const double damping = 2.0 * std::sqrt(stiffness * mass);
    return {stiffness, damping, mass};
}

// --- LyricsSpringEngine ---

LyricsSpringEngine::LyricsSpringEngine(QObject *parent)
    : QObject(parent)
{
    m_readability.duration = kHoverTransition;
    m_readability.jump(0.0);
}

void LyricsSpringEngine::setRunning(bool r)
{
    if (m_running == r)
        return;
    m_running = r;
    if (r) {
        m_clock.start();
        m_clockValid = true;
    } else {
        m_clockValid = false;
    }
    emit runningChanged();
}

void LyricsSpringEngine::setScrolling(bool s)
{
    if (m_scrolling == s)
        return;
    m_scrolling = s;
    emit scrollingChanged();
}

bool LyricsSpringEngine::isRightAligned(int index) const
{
    if (index < 0 || index >= m_meta.size())
        return false;
    return m_meta[index].isRtl != m_meta[index].isDuet;
}

void LyricsSpringEngine::setLines(const QVariantList &lines)
{
    m_meta.clear();
    m_meta.reserve(lines.size());
    m_hasWordTiming = false;

    for (const QVariant &v : lines) {
        const QVariantMap map = v.toMap();
        LineMeta meta;
        meta.time = map.value(QStringLiteral("time")).toDouble();
        meta.end = map.contains(QStringLiteral("end")) ? map.value(QStringLiteral("end")).toDouble() : -1.0;
        meta.isBackground = map.value(QStringLiteral("isBackground")).toBool();
        meta.isCredit = map.value(QStringLiteral("isCredit")).toBool();
        meta.voice = map.value(QStringLiteral("voice")).toString();
        if (map.contains(QStringLiteral("oppositeAligned"))) {
            meta.hasExplicitOpposite = true;
            meta.explicitOpposite = map.value(QStringLiteral("oppositeAligned")).toBool();
        }
        const QVariantList words = map.value(QStringLiteral("words")).toList();
        meta.hasWords = !words.isEmpty();
        if (meta.hasWords) {
            m_hasWordTiming = true;
            double vEnd = meta.time;
            for (const QVariant &wv : words) {
                const QVariantMap wm = wv.toMap();
                vEnd = std::max(vEnd, wm.value(QStringLiteral("end")).toDouble());
            }
            meta.vocalEnd = vEnd;
            if (meta.end <= meta.time)
                meta.end = vEnd;
        }
        const QString bgText = map.value(QStringLiteral("backgroundText")).toString();
        const QVariantList bgWords = map.value(QStringLiteral("backgroundWords")).toList();
        meta.hasFoldedBackground = !meta.isBackground && (!bgText.isEmpty() || !bgWords.isEmpty());
        meta.backgroundBefore = map.value(QStringLiteral("backgroundBefore")).toBool();
        if (meta.hasFoldedBackground && !bgWords.isEmpty()) {
            double bStart = 1e9;
            double bEnd = -1.0;
            for (const QVariant &wv : bgWords) {
                const QVariantMap wm = wv.toMap();
                bStart = std::min(bStart, wm.value(QStringLiteral("time")).toDouble());
                bEnd = std::max(bEnd, wm.value(QStringLiteral("end")).toDouble());
            }
            meta.bgTime = bStart < 1e8 ? bStart : meta.time;
            meta.bgEnd = bEnd;
        }
        meta.isRtl = detectRtlText(map.value(QStringLiteral("text")).toString());
        m_meta.append(meta);
    }

    // Duet alignment (exact port of applyDuetAlignment lines 4200-4227)
    rebuildTimeline();
    QHash<QString, int> voiceSides;
    for (const auto &meta : m_meta) {
        if (!meta.voice.isEmpty() && !voiceSides.contains(meta.voice))
            voiceSides.insert(meta.voice, voiceSides.size());
    }
    for (int i = 0; i < m_meta.size(); ++i) {
        int side = 0;
        if (m_meta[i].hasExplicitOpposite) {
            side = m_meta[i].explicitOpposite ? 1 : 0;
        } else if (!m_meta[i].voice.isEmpty() && voiceSides.contains(m_meta[i].voice)) {
            side = voiceSides.value(m_meta[i].voice);
        } else if (voiceSides.isEmpty() && i > 0 && m_meta[i].time < m_boundaryEnds[i - 1]) {
            side = 1;
        }
        m_meta[i].isDuet = !m_meta[i].isCredit && (side % 2 == 1);
    }

    // Reset line spring states
    m_lines.clear();
    m_lines.resize(m_meta.size());
    const SpringParams seekP{100.0, 18.0, 1.0};
    const SpringParams opacityP{100.0, 10.0, 1.0};
    const SpringParams hoverP{100.0, 10.0, 1.0};

    for (int i = 0; i < m_lines.size(); ++i) {
        auto &st = m_lines[i];
        st.y.precision = 0.01;
        st.y.configure(seekP);
        st.y.jump(0.0);

        st.scale.precision = 0.0001;
        st.scale.configure(seekP);
        st.scale.jump(kInactiveScale);

        st.opacity.precision = 0.0005;
        st.opacity.configure(opacityP);
        st.opacity.jump(kInactiveOpacity);
        st.opacityFrom = kInactiveOpacity;

        st.wordOpacity.precision = 0.0005;
        st.wordOpacity.configure(opacityP);
        st.wordOpacity.jump(kInactiveOpacity);
        st.wordOpacityFrom = kInactiveOpacity;

        st.hover.pointerMode = true;
        st.hover.configure(hoverP);
        st.hover.jump(0.0);

        st.press.pointerMode = true;
        st.press.configure(hoverP);
        st.press.jump(1.0);

        st.blur.duration = kBlurDuration;
        st.blur.jump(0.0);

        st.hoverBlur.duration = kHoverTransition;
        st.hoverBlur.jump(m_containerHovered ? 1.0 : 0.0);

        st.bg.exists = m_meta[i].hasFoldedBackground;
        st.bg.isBefore = m_meta[i].backgroundBefore;
        st.bg.isActive = false;
        st.bg.lastHidden = true;
        st.bg.slide.precision = 0.01;
        st.bg.slide.configure(seekP);
        st.bg.slide.jump(0.0);
        st.bg.scale.precision = 0.0001;
        st.bg.scale.jump(kBackgroundInactiveScale);
        st.bg.opacity.precision = 0.0001;
        st.bg.opacity.jump(0.0);
    }

    m_fillTails.clear();
    m_activeIndices.clear();
    m_soundingIndices.clear();
    m_activeIndex = -1;
    m_anchorIndex = -1;
    m_interludeIndex = -1;
    m_initialized = false;
    m_lastPosition = -1.0;
    m_scrollOffset = 0.0;
    m_interludeVisible = false;
    m_interludeScale = 0.0;
    m_interludeOpacity = 0.0;
    emit interludeChanged();
    setScrolling(false);
    setRunning(false);
}

void LyricsSpringEngine::rebuildTimeline()
{
    const int n = m_meta.size();
    m_boundaryEnds.resize(n);
    m_sungEnds.resize(n);
    m_effectiveStarts.resize(n);
    m_focusEnds.resize(n);
    m_interludes.clear();

    // boundaryEndsFor
    for (int i = 0; i < n; ++i) {
        if (m_meta[i].end > m_meta[i].time) {
            m_boundaryEnds[i] = m_meta[i].end;
        } else if (i + 1 < n) {
            m_boundaryEnds[i] = std::max(m_meta[i + 1].time, m_meta[i].time);
        } else {
            m_boundaryEnds[i] = 1e9;
        }
    }

    // sungEndsFor
    for (int i = 0; i < n; ++i) {
        if (m_meta[i].end > m_meta[i].time)
            m_sungEnds[i] = m_meta[i].end;
        else if (m_meta[i].hasWords)
            m_sungEnds[i] = m_boundaryEnds[i];
        else
            m_sungEnds[i] = std::min(m_boundaryEnds[i], m_meta[i].time + kMaxEndTimeOffset);
    }

    // effectiveStartsFor
    for (int i = 0; i < n; ++i) {
        if (m_meta[i].isCredit || i == 0) {
            m_effectiveStarts[i] = m_meta[i].time;
            continue;
        }
        const LineMeta &prev = m_meta[i - 1];
        if (!(prev.end > prev.time)) {
            m_effectiveStarts[i] = m_meta[i].time;
            continue;
        }
        const double gap = m_meta[i].time - prev.end;
        if (gap >= 1.0) {
            m_effectiveStarts[i] = m_meta[i].time - 1.0;
        } else if (gap > 0.0) {
            const double lead = std::min(kMaxEndTimeOffset, (prev.end - prev.time) * 0.5);
            const double fillDone = prev.hasWords ? std::max(prev.vocalEnd, prev.time) : prev.end;
            m_effectiveStarts[i] = std::max(m_meta[i].time - 1.0, std::min(prev.end - lead, fillDone));
        } else {
            m_effectiveStarts[i] = m_meta[i].time;
        }
    }

    // Adjust effectiveStarts when finishLine acceleration window finishes early
    for (int i = 0; i + 1 < n; ++i) {
        const AccelWindow w = fillAccelerationWindowFor(i);
        if (w.valid)
            m_effectiveStarts[i + 1] = w.end;
    }

    // focusEndsFor
    for (int i = 0; i < n; ++i) {
        if (i + 1 < n && m_effectiveStarts[i + 1] < m_meta[i + 1].time)
            m_focusEnds[i] = std::min(m_boundaryEnds[i], m_effectiveStarts[i + 1]);
        else
            m_focusEnds[i] = m_boundaryEnds[i];
    }

    // findInterludeGaps (gaps >= 7s)
    double maxEnd = 0.0;
    for (int i = 0; i < n; ++i) {
        if (m_meta[i].isCredit)
            continue;
        if ((i == 0 || maxEnd > 0.0) && (m_meta[i].time - maxEnd >= kMinInterludeGap)) {
            InterludeGap gap;
            gap.before = i;
            gap.start = maxEnd;
            gap.end = m_meta[i].time - kInterludeTail;
            gap.y.precision = 0.01;
            gap.y.configure({100.0, 18.0, 1.0});
            m_interludes.append(gap);
        }
        if (m_meta[i].end > m_meta[i].time)
            maxEnd = std::max(maxEnd, m_meta[i].end);
    }
}

LyricsSpringEngine::AccelWindow LyricsSpringEngine::fillAccelerationWindowFor(int index) const
{
    if (index < 0 || index + 1 >= m_meta.size())
        return {};
    const LineMeta &line = m_meta[index];
    const LineMeta &next = m_meta[index + 1];
    if (!line.hasWords || next.isCredit)
        return {};
    const double vocalEnd = line.vocalEnd;
    const double lineEnd = std::max(vocalEnd, line.end > line.time ? line.end : m_sungEnds[index]);
    const double settleTime = lineSpringSettleTime((next.time - lineEnd) * 1000.0);
    const double endAnchor = std::min(lineEnd, vocalEnd);
    const double start = std::max({
        line.time,
        next.time - settleTime - kFillAccelDuration,
        endAnchor - kMaxEndTimeOffset - kFillAccelDuration
    });
    const double finishEnd = start + kFillAccelDuration;
    if (finishEnd >= next.time)
        return {};
    return {true, start, finishEnd};
}

LyricsSpringEngine::SpringParams LyricsSpringEngine::dynamicLineSpring(
    int activeIndex, int interludeIndex, bool seek) const
{
    const SpringParams seekP{100.0, 18.0, 1.0};
    if (seek || interludeIndex >= 0 || !m_hasWordTiming || activeIndex <= 0 || activeIndex >= m_meta.size())
        return seekP;
    const LineMeta &cur = m_meta[activeIndex];
    const LineMeta &prev = m_meta[activeIndex - 1];
    const double prevEnd = prev.end > prev.time ? prev.end : m_sungEnds[activeIndex - 1];
    const double intervalMs = (cur.time - prevEnd) * 1000.0;
    return lineSpringParams(intervalMs);
}

QVector<int> LyricsSpringEngine::activeIndicesAt(
    const QVector<double> &starts, const QVector<double> &ends, double position) const
{
    int lo = 0;
    int hi = starts.size() - 1;
    int last = -1;
    while (lo <= hi) {
        const int mid = (lo + hi) >> 1;
        if (starts[mid] <= position + 0.001) {
            last = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    if (last < 0)
        return {};

    QVector<int> result;
    result.append(last);
    for (int i = last - 1; i >= 0 && result.size() < 2; --i) {
        if (ends[i] > position + 0.001)
            result.prepend(i);
    }
    return result;
}

int LyricsSpringEngine::interludeAt(double position) const
{
    for (int i = 0; i < m_interludes.size(); ++i) {
        if (position >= m_interludes[i].start && position < m_interludes[i].end)
            return i;
    }
    return -1;
}

bool LyricsSpringEngine::isLineActive(int index) const
{
    return m_activeIndices.contains(index);
}

void LyricsSpringEngine::bindItem(int index, QQuickItem *rowItem, QQuickItem *lineRenderer)
{
    if (index < 0 || index >= m_lines.size())
        return;
    m_lines[index].rowItem = rowItem;
    m_lines[index].lineRenderer = qobject_cast<LyricLineItem *>(lineRenderer);
    m_lines[index].lastY = 1e9;
    m_lines[index].lastPressX = 1e9;
    m_lines[index].lastScale = -1.0;
    m_lines[index].lastHover = -1.0;
    m_lines[index].lastBlurPx = -1.0;
    if (m_initialized)
        applyLine(index, m_lines[index], std::max(0.0, m_lastPosition), 0.0, true);
}

void LyricsSpringEngine::bindBackground(int index,
                                        QQuickItem *bgContainer,
                                        QQuickItem *bgRenderer,
                                        qreal bgHeight,
                                        qreal topSpacing)
{
    if (index < 0 || index >= m_lines.size())
        return;
    LineState &st = m_lines[index];
    st.bg.exists = (bgContainer != nullptr && bgRenderer != nullptr);
    st.bg.container = bgContainer;
    st.bg.renderer = qobject_cast<LyricLineItem *>(bgRenderer);
    st.bg.topSpacing = topSpacing;
    st.bg.height = bgHeight + topSpacing;
    st.bg.parentHeight = st.height;
    st.bg.hiddenTarget = backgroundHiddenOffset(st.bg.isBefore, st.bg.height, st.bg.parentHeight);
    if (!st.bg.isActive) {
        st.bg.travelRef = st.bg.hiddenTarget;
        st.bg.slide.jump(st.bg.hiddenTarget);
        st.bg.scale.jump(kBackgroundInactiveScale);
        st.bg.opacity.jump(0.0);
        st.bg.layoutHeight = 0.0;
    }
    st.bg.lastSlide = 1e9;
    st.bg.lastScale = -1.0;
    st.bg.lastOpacity = -1.0;
    if (m_initialized) {
        syncBackgroundLayout(false);
        renderBackgroundState(index, st, std::max(0.0, m_lastPosition), 0.0, true, true);
    }
}

void LyricsSpringEngine::syncBackgroundTargets(bool seek, bool initial)
{
    const int owner = (m_interludeIndex < 0 && m_activeIndices.contains(m_anchorIndex))
        ? m_anchorIndex
        : -1;
    const SpringParams slideParams = dynamicLineSpring(m_anchorIndex, m_interludeIndex, seek);
    const SpringParams activeScaleP{30.0, 9.0, 1.0};
    constexpr double inactiveOmega = (2.0 * M_PI) / 0.55;
    const SpringParams inactiveScaleP{inactiveOmega * inactiveOmega, 2.0 * inactiveOmega, 1.0};

    for (int i = 0; i < m_lines.size(); ++i) {
        LineState &st = m_lines[i];
        if (!st.bg.exists)
            continue;
        st.bg.parentHeight = st.height;
        st.bg.hiddenTarget = backgroundHiddenOffset(st.bg.isBefore, st.bg.height, st.bg.parentHeight);
        const bool wasActive = st.bg.isActive;
        st.bg.isActive = (i == owner);
        if (!initial && st.bg.isActive == wasActive)
            continue;

        const SpringParams scaleOpacityParams = st.bg.isActive ? activeScaleP : inactiveScaleP;
        st.bg.slide.configure(slideParams);
        st.bg.scale.configure(scaleOpacityParams);
        st.bg.opacity.configure(scaleOpacityParams);

        if (st.bg.isActive) {
            if (initial) {
                st.bg.travelRef = st.bg.hiddenTarget;
                st.bg.slide.jump(0.0);
                st.bg.scale.jump(1.0);
                st.bg.opacity.jump(kBackgroundActiveOpacity);
            } else {
                const bool justAppearing = st.bg.opacity.value < kBackgroundVisibilityCutoff;
                if (justAppearing) {
                    const double appearOff = backgroundAppearOffset(
                        st.bg.isBefore, st.bg.height, st.bg.parentHeight);
                    st.bg.slide.jump(appearOff);
                    st.bg.travelRef = appearOff;
                }
                st.bg.slide.moveTo(0.0);
                st.bg.scale.moveTo(1.0);
                st.bg.opacity.moveTo(kBackgroundActiveOpacity);
            }
        } else {
            st.bg.travelRef = st.bg.hiddenTarget;
            if (initial) {
                st.bg.slide.jump(st.bg.hiddenTarget);
                st.bg.scale.jump(kBackgroundInactiveScale);
                st.bg.opacity.jump(0.0);
            } else {
                st.bg.slide.moveTo(st.bg.hiddenTarget);
                st.bg.scale.moveTo(kBackgroundInactiveScale);
                st.bg.opacity.moveTo(0.0);
            }
        }
    }
}

void LyricsSpringEngine::syncBackgroundLayout(bool retarget)
{
    double currentSum = 0.0;
    double targetSum = 0.0;
    for (int i = 0; i < m_lines.size(); ++i) {
        LineState &st = m_lines[i];
        const double current = st.bg.exists ? st.bg.layoutHeight : 0.0;
        const double target = (st.bg.exists && st.bg.isActive) ? st.bg.height : 0.0;
        const double curBefore = currentSum + (st.bg.isBefore ? current : 0.0);
        const double tgtBefore = targetSum + (st.bg.isBefore ? target : 0.0);

        if (retarget) {
            const double shift = st.backgroundTargetHeight - tgtBefore;
            if (std::abs(shift) > 1e-4)
                st.y.shiftBy(shift);
            st.backgroundTargetHeight = tgtBefore;
        }
        st.backgroundOffset = st.backgroundTargetHeight - curBefore;
        currentSum += current;
        targetSum += target;
    }
}

void LyricsSpringEngine::renderBackgroundState(int index,
                                               LineState &st,
                                               double position,
                                               double dt,
                                               bool playing,
                                               bool force)
{
    Q_UNUSED(index);
    if (!st.bg.exists)
        return;

    const double ref = (std::abs(st.bg.travelRef) > 1e-4) ? st.bg.travelRef : st.bg.hiddenTarget;
    const double progress = (std::abs(ref) > 1e-4)
        ? clamp01(1.0 - st.bg.slide.value / ref)
        : (st.bg.isActive ? 1.0 : 0.0);
    st.bg.layoutHeight = std::round(st.bg.height * progress * 100.0) / 100.0;

    const double slide = st.bg.slide.value;
    const double scale = st.bg.scale.value;
    double opacity = clamp01(st.bg.opacity.value / kBackgroundActiveOpacity) * kBackgroundActiveOpacity;
    if (!playing && !st.bg.isActive)
        opacity = 0.0;

    const bool hidden = !st.bg.isActive
        && (opacity < kBackgroundVisibilityCutoff || scale < 0.01);

    if (QQuickItem *container = st.bg.container.data()) {
        const double slotComp = st.bg.isBefore ? (st.bg.layoutHeight - st.bg.height) : 0.0;
        const double anchorY = st.bg.isBefore
            ? (-st.bg.height + slotComp + slide)
            : (st.height + st.bg.topSpacing + slide);

        if (force || std::abs(anchorY - st.bg.lastSlide) > 1e-3) {
            st.bg.lastSlide = anchorY;
            container->setY(anchorY);
        }
        if (force || std::abs(scale - st.bg.lastScale) > 1e-4) {
            st.bg.lastScale = scale;
            container->setScale(scale);
        }
        if (force || container->isVisible() == hidden) {
            st.bg.lastHidden = hidden;
            container->setVisible(!hidden);
        }
    }

    if (LyricLineItem *renderer = st.bg.renderer.data()) {
        if (!hidden) {
            // Backing bright sweeps to opacity (up to 0.3), upcoming sits at 0.58 * opacity
            const double bgBright = opacity;
            const double bgDim = opacity * 0.58;
            renderer->updatePlayback(position, dt, bgBright, bgDim, st.bg.isActive, false, 0.0, 0.0);
        }
    }
}

void LyricsSpringEngine::setLayout(int count,
                                   const QVariantList &baseOffsets,
                                   const QVariantList &heights,
                                   qreal viewHeight,
                                   qreal anchorCenter,
                                   qreal interludeHeight,
                                   qreal lineSpacing)
{
    if (count != m_lines.size())
        return;
    m_viewHeight = viewHeight;
    m_anchorCenter = anchorCenter;
    m_interludeHeight = interludeHeight;
    m_lineSpacing = std::max<double>(0.0, lineSpacing);

    const int n = std::min<int>(m_lines.size(), std::min(baseOffsets.size(), heights.size()));
    for (int i = 0; i < n; ++i) {
        m_lines[i].baseOffset = baseOffsets.at(i).toDouble();
        m_lines[i].height = heights.at(i).toDouble();
        if (m_lines[i].bg.exists) {
            m_lines[i].bg.parentHeight = m_lines[i].height;
            m_lines[i].bg.hiddenTarget = backgroundHiddenOffset(
                m_lines[i].bg.isBefore, m_lines[i].bg.height, m_lines[i].bg.parentHeight);
        }
    }

    if (m_anchorIndex >= 0 && m_anchorIndex < m_lines.size()) {
        const double pos = std::max(0.0, m_lastPosition);
        if (!m_initialized) {
            updateTargets(pos, false, true, false, false, false);
        } else {
            updateTargets(pos, false, false, true, false, m_scrolling);
            for (int i = 0; i < m_lines.size(); ++i)
                applyLine(i, m_lines[i], pos, 0.0, true);
        }
    }
}

void LyricsSpringEngine::updatePlayback(double position, bool playing, bool forceSeek)
{
    if (m_lines.isEmpty())
        return;

    const bool seek = forceSeek || (m_lastPosition >= 0.0 && std::abs(position - m_lastPosition) > 1.0);
    if (seek && m_scrolling) {
        setScrolling(false);
        m_scrollOffset = 0.0;
    }

    const int interlude = interludeAt(position);
    const QVector<int> actives = interlude >= 0
        ? QVector<int>{}
        : activeIndicesAt(m_effectiveStarts, m_focusEnds, position);
    const QVector<int> sounding = interlude >= 0
        ? QVector<int>{}
        : activeIndicesAt(m_effectiveStarts, m_sungEnds, position);

    const int active = actives.isEmpty() ? -1 : actives.last();
    int anchor = 0;
    if (!actives.isEmpty()) {
        anchor = actives.last();
        // Keep earliest still-active non-background line as anchor when overlapping
        for (int idx : actives) {
            if (!m_meta[idx].isBackground) {
                anchor = idx;
                break;
            }
        }
    } else if (interlude >= 0) {
        anchor = std::max(0, m_interludes[interlude].before - 1);
    }

    const bool changed = !m_initialized
        || actives != m_activeIndices
        || interlude != m_interludeIndex
        || anchor != m_anchorIndex
        || forceSeek;

    m_lastPosition = position;

    if (changed) {
        const bool firstInit = !m_initialized;
        m_activeIndex = active;
        m_activeIndices = actives;
        m_soundingIndices = sounding;
        m_interludeIndex = interlude;
        m_anchorIndex = anchor;
        syncBackgroundTargets(seek, firstInit);
        updateTargets(position, seek, firstInit, false, m_scrolling && !seek, false);
    } else {
        m_soundingIndices = sounding;
    }

    // Update active & tailing lines' word fill + lift + emphasis motion directly on GPU items
    QSet<int> toPaint;
    for (int idx : m_soundingIndices)
        toPaint.insert(idx);
    for (int idx : m_activeIndices)
        toPaint.insert(idx);
    for (auto it = m_fillTails.constBegin(); it != m_fillTails.constEnd(); ++it)
        toPaint.insert(it.key());

    for (int idx : toPaint) {
        if (idx < 0 || idx >= m_lines.size())
            continue;
        if (m_lines[idx].bg.exists)
            renderBackgroundState(idx, m_lines[idx], position, 0.0, playing, false);
        applyLine(idx, m_lines[idx], position, 0.0, false);
    }

    updateInterludeDots(position);

    if (playing || !toPaint.isEmpty() || m_interludeIndex >= 0)
        setRunning(true);
}

void LyricsSpringEngine::setContainerHovered(bool hovered)
{
    if (m_containerHovered == hovered)
        return;
    m_containerHovered = hovered;
    const double target = hovered ? 1.0 : 0.0;
    m_readability.moveTo(target);
    for (auto &st : m_lines)
        st.hoverBlur.moveTo(target);
    setRunning(true);
}

void LyricsSpringEngine::setLineHovered(int index, bool hovered)
{
    if (index < 0 || index >= m_lines.size())
        return;
    const SpringParams hoverP{100.0, 10.0, 1.0};
    m_lines[index].hover.configure(hoverP);
    m_lines[index].hover.moveTo(hovered ? 1.0 : 0.0);
    setRunning(true);
}

void LyricsSpringEngine::setLinePressed(int index, bool pressed)
{
    if (index < 0 || index >= m_lines.size())
        return;
    const SpringParams pressP{322.0, 24.0, 1.0};
    const SpringParams releaseP{300.0, 50.0, 2.0};
    m_lines[index].press.configure(pressed ? pressP : releaseP);
    m_lines[index].press.moveTo(pressed ? 0.95 : 1.0);
    setRunning(true);
}

void LyricsSpringEngine::wheelScroll(qreal deltaY)
{
    if (m_lines.isEmpty() || m_anchorIndex < 0 || m_anchorIndex >= m_lines.size())
        return;
    const double anchorOff = m_lines[m_anchorIndex].baseOffset;
    const double upTo = anchorOff - m_lines.first().baseOffset;
    const double downTo = m_lines.last().baseOffset - anchorOff;
    m_scrollOffset = std::clamp(m_scrollOffset + static_cast<double>(deltaY), -downTo, upTo);
    setScrolling(true);
    updateTargets(std::max(0.0, m_lastPosition), false, false, false, false, true);
}

void LyricsSpringEngine::endManualScroll()
{
    if (!m_scrolling)
        return;
    setScrolling(false);
    m_scrollOffset = 0.0;
    if (m_anchorIndex >= 0 && m_anchorIndex < m_lines.size())
        updateTargets(std::max(0.0, m_lastPosition), true, false, false, false, false);
}

double LyricsSpringEngine::targetBlurForLine(int index) const
{
    if (m_scrolling || index < 0 || index >= m_lines.size())
        return 0.0;
    if (isLineActive(index))
        return 0.0;
    const int first = !m_activeIndices.isEmpty() ? m_activeIndices.first() : m_anchorIndex;
    const int last = !m_activeIndices.isEmpty() ? m_activeIndices.last() : first;
    if (first < 0)
        return 0.0;
    const int dist = index < first ? (first - index + 1) : std::abs(index - last);
    return std::min(kMaxBlurPx, (dist + 0.75) * 1.25);
}

double LyricsSpringEngine::targetOpacityForLine(int index) const
{
    if (index < 0 || index >= m_meta.size())
        return kInactiveOpacity;
    const bool active = isLineActive(index);
    if (m_scrolling)
        return active ? kActiveOpacity : kScrollInactiveOpacity;
    if (m_meta[index].isBackground)
        return active ? 0.3 : 0.175;
    if (m_meta[index].isCredit)
        return active ? kActiveOpacity : 0.55;
    return active ? kActiveOpacity : kInactiveOpacity;
}

double LyricsSpringEngine::targetWordOpacityForLine(int index) const
{
    const double op = targetOpacityForLine(index);
    if (index >= 0 && index < m_meta.size() && m_meta[index].hasWords && isLineActive(index))
        return std::min(op, kUpcomingOpacity);
    return op;
}

double LyricsSpringEngine::targetScaleForLine(int index) const
{
    if (index < 0 || index >= m_meta.size() || m_meta[index].isCredit)
        return 1.0;
    const bool active = isLineActive(index);
    if (m_meta[index].isBackground)
        return active ? 0.7 : 0.63;
    return active ? kActiveScale : kInactiveScale;
}

void LyricsSpringEngine::updateTargets(double position,
                                       bool seek,
                                       bool initial,
                                       bool preserveDelay,
                                       bool holdView,
                                       bool scrollingMode)
{
    const int count = m_lines.size();
    if (count == 0 || m_anchorIndex < 0 || m_anchorIndex >= count)
        return;

    syncBackgroundLayout(true);

    double anchorBase = m_lines[m_anchorIndex].baseOffset;
    double anchorHeight = m_lines[m_anchorIndex].height;
    const double interludeH = m_interludeHeight > 0.0 ? m_interludeHeight : (m_viewHeight * 0.0562 * 2.007);
    const double interludeExtraH = interludeH + m_lineSpacing;

    // During an interlude, open one row of vertical room (interludeH + lineSpacing)
    // and pin the dots row like a regular line, so the gap above and below it
    // matches the normal line spacing.
    int interludeBefore = -1;
    if (m_interludeIndex >= 0 && m_interludeIndex < m_interludes.size()) {
        interludeBefore = m_interludes[m_interludeIndex].before;
        if (interludeBefore > 0 && interludeBefore < count) {
            const double prevBottom = m_lines[interludeBefore - 1].baseOffset + m_lines[interludeBefore - 1].height;
            anchorBase = prevBottom + m_lineSpacing;
            anchorHeight = interludeH;
        } else if (interludeBefore == 0) {
            anchorBase = 0.0;
            anchorHeight = interludeH;
        }
    }

    const double base = m_anchorCenter - anchorBase - anchorHeight * 0.5
        - m_lines[m_anchorIndex].backgroundTargetHeight;

    if (holdView) {
        const double currentTarget = m_lines[0].y.hasQueued
            ? m_lines[0].y.queuedTarget
            : m_lines[0].y.target;
        m_scrollOffset = currentTarget - base;
    }

    const double target = base + m_scrollOffset;
    const double prevTarget = m_lines[0].y.hasQueued
        ? m_lines[0].y.queuedTarget
        : m_lines[0].y.target;

    const SpringParams baseParams = dynamicLineSpring(m_anchorIndex, m_interludeIndex, seek);

    double urgentTimeLeft = 1e9;
    bool urgentMovement = false;
    if (!seek && !initial && !scrollingMode && !preserveDelay && m_interludeIndex < 0) {
        const int urgentIdx = m_activeIndex >= 0 ? m_activeIndex : m_anchorIndex;
        if (urgentIdx >= 0 && urgentIdx < m_meta.size()) {
            const LineMeta &um = m_meta[urgentIdx];
            if (!um.isBackground && !um.isCredit) {
                const double urgentEnd = um.end > um.time ? um.end : m_sungEnds[urgentIdx];
                if (urgentEnd < 1e8) {
                    urgentTimeLeft = urgentEnd - 0.5 - position;
                    urgentMovement = um.hasWords && urgentTimeLeft < 0.4;
                }
            }
        }
    }

    const SpringParams dynamicParams = compressSpringParams(baseParams, urgentTimeLeft);
    const SpringParams seekP{100.0, 18.0, 1.0};
    const SpringParams scrollP{300.0, 2.0 * std::sqrt(300.0), 1.0};
    const SpringParams opacityP{100.0, 10.0, 1.0};
    constexpr double opacityOmega = kSettleLog1Pct / 0.3;
    const SpringParams urgentOpacityP{opacityOmega * opacityOmega, 2.0 * opacityOmega, 1.0};

    const SpringParams params = scrollingMode ? scrollP : dynamicParams;
    const bool hasCustomOpacity = seek || urgentTimeLeft < 0.4
        || dynamicParams.stiffness != baseParams.stiffness;
    const SpringParams opacityParams = seek ? seekP
        : (urgentTimeLeft < 0.4 ? urgentOpacityP : dynamicParams);

    const bool stagger = !initial && !scrollingMode && !preserveDelay && !holdView
        && !urgentMovement;
    const bool reverseStagger = stagger && seek && (target > prevTarget + 1.0);
    double delay = 0.0;

    for (int step = 0; step < count; ++step) {
        const int index = reverseStagger ? (count - 1 - step) : step;
        LineState &st = m_lines[index];
        const double lineTarget = target + ((interludeBefore >= 0 && index >= interludeBefore) ? interludeExtraH : 0.0);
        const double scaleTarget = targetScaleForLine(index);
        const double opacityTarget = targetOpacityForLine(index);
        const double wordOpacityTarget = targetWordOpacityForLine(index);
        const double blurTarget = targetBlurForLine(index);

        if (initial) {
            st.y.configure(params);
            st.y.jump(lineTarget);
            st.scale.configure(params);
            st.scale.jump(scaleTarget);
            st.opacity.configure(opacityP);
            st.opacity.jump(opacityTarget);
            st.opacityFrom = opacityTarget;
            st.wordOpacity.configure(opacityP);
            st.wordOpacity.jump(wordOpacityTarget);
            st.wordOpacityFrom = wordOpacityTarget;
            st.blur.jump(blurTarget);
            applyLine(index, st, position, 0.0, true);
        } else {
            if (!preserveDelay)
                st.y.configure(params);

            if (preserveDelay) {
                st.y.retarget(lineTarget);
                st.scale.retarget(scaleTarget);
            } else {
                st.y.moveTo(lineTarget, delay);
                const double pendingScale = st.scale.hasQueued
                    ? st.scale.queuedTarget
                    : st.scale.target;
                if (std::abs(pendingScale - scaleTarget) > 0.001) {
                    st.scale.configure(params);
                    st.scale.moveTo(scaleTarget, seek ? 0.0 : delay);
                }
            }

            auto updateAlpha = [&](SpringValue &alpha, double &fromVal, double aTarget) {
                if (std::abs(alpha.target - aTarget) <= 0.0001)
                    return;
                const double lo = std::min(fromVal, alpha.target);
                const double hi = std::max(fromVal, alpha.target);
                fromVal = std::clamp(alpha.value, lo, hi);
                if (!preserveDelay)
                    alpha.configure((m_meta[index].hasWords && hasCustomOpacity) ? opacityParams : (seek ? seekP : opacityP));
                alpha.moveTo(aTarget);
            };
            updateAlpha(st.opacity, st.opacityFrom, opacityTarget);
            updateAlpha(st.wordOpacity, st.wordOpacityFrom, wordOpacityTarget);

            st.blur.moveTo(blurTarget);
        }

        if (stagger) {
            const double lineTop = st.baseOffset + lineTarget + st.backgroundTargetHeight;
            if (reverseStagger) {
                if (lineTop <= m_viewHeight)
                    delay += kLineDelay;
            } else {
                const double lineBottom = lineTop + st.height;
                if (lineBottom >= 0.0)
                    delay += kLineDelay;
            }
        }
    }

    for (auto &gap : m_interludes) {
        if (initial) {
            gap.y.configure(params);
            gap.y.jump(target);
        } else if (preserveDelay) {
            gap.y.retarget(target);
        } else {
            gap.y.configure(params);
            gap.y.moveTo(target);
        }
    }

    m_initialized = true;
    if (!initial)
        setRunning(true);
}

void LyricsSpringEngine::updateInterludeDots(double position)
{
    bool nextVisible = false;
    qreal nextY = m_interludeY;
    qreal nextScale = 0.0;
    qreal nextOpacity = 0.0;
    qreal nextDots[3] = {0.0, 0.0, 0.0};
    bool nextRight = false;

    for (int i = 0; i < m_interludes.size(); ++i) {
        InterludeGap &gap = m_interludes[i];
        if (i != m_interludeIndex || position < gap.start || position >= gap.end) {
            gap.active = false;
            gap.hasAnchor = false;
            continue;
        }

        const bool wasActive = gap.active;
        gap.active = true;
        const bool seek = gap.lastPosition >= 0.0 && std::abs(position - gap.lastPosition) > 0.6;
        if (!wasActive || !gap.hasAnchor || seek) {
            gap.anchor = position;
            gap.hasAnchor = true;
        }
        gap.lastPosition = position;

        const double duration = gap.end - gap.anchor;
        const double elapsed = position - gap.anchor;
        if (elapsed > duration || duration <= 0.0)
            continue;

        const double breatheDur = duration / std::max(1.0, std::ceil(duration / 4.5));
        double scale = std::sin(1.5 * M_PI - (elapsed / breatheDur) * 2.0 * M_PI) / 20.0 + 1.0;
        double opacity = 1.0;

        if (elapsed < 2.0)
            scale *= easeOutExpo(elapsed / 2.0);
        if (elapsed < 0.5)
            opacity = 0.0;
        else if (elapsed < 1.0)
            opacity *= (elapsed - 0.5) / 0.5;

        const double remaining = duration - elapsed;
        if (remaining < 0.75)
            scale *= 1.0 - easeInOutBack((0.75 - remaining) / 0.75 / 2.0);
        if (remaining < 0.375)
            opacity *= clamp01(remaining / 0.375);

        const double dotsDuration = std::max(0.0, duration - 0.75);
        nextVisible = true;
        nextScale = std::max(0.0, scale) * 0.95;
        nextOpacity = clamp01(opacity);
        nextRight = isRightAligned(gap.before);

        const double interludeH = m_interludeHeight > 0.0 ? m_interludeHeight : (m_viewHeight * 0.0562 * 2.007);
        const double interludeExtraH = interludeH + m_lineSpacing;
        double baseMid = 0.0;
        if (gap.before > 0 && gap.before < m_lines.size()) {
            const double prevBottom = m_lines[gap.before - 1].baseOffset + m_lines[gap.before - 1].height;
            const double nextTop = m_lines[gap.before].baseOffset + interludeExtraH;
            baseMid = (prevBottom + nextTop) * 0.5;
        } else {
            baseMid = interludeH * 0.5;
        }
        nextY = baseMid + gap.y.value;

        for (int d = 0; d < 3; ++d) {
            const double frac = dotsDuration > 0.0
                ? ((elapsed - (dotsDuration / 3.0) * d) * 3.0) / dotsDuration * 0.75
                : 0.25;
            nextDots[d] = dotsDuration > 0.0 ? std::clamp(frac, 0.25, 1.0) : 0.25;
        }
    }

    if (nextVisible != m_interludeVisible
        || std::abs(nextY - m_interludeY) > 0.05
        || std::abs(nextScale - m_interludeScale) > 0.001
        || std::abs(nextOpacity - m_interludeOpacity) > 0.002
        || std::abs(nextDots[0] - m_interludeDots[0]) > 0.003
        || std::abs(nextDots[1] - m_interludeDots[1]) > 0.003
        || std::abs(nextDots[2] - m_interludeDots[2]) > 0.003
        || nextRight != m_interludeRight) {
        m_interludeVisible = nextVisible;
        m_interludeY = nextY;
        m_interludeScale = nextScale;
        m_interludeOpacity = nextOpacity;
        m_interludeDots[0] = nextDots[0];
        m_interludeDots[1] = nextDots[1];
        m_interludeDots[2] = nextDots[2];
        m_interludeRight = nextRight;
        emit interludeChanged();
    }
}

void LyricsSpringEngine::applyLine(int index, LineState &st, double position, double dt, bool force)
{
    QQuickItem *item = st.rowItem.data();
    if (!item)
        return;

    const double y = st.baseOffset + st.y.value + st.backgroundTargetHeight;
    const double focusScale = st.scale.value;
    const double press = st.press.value;
    const double totalScale = focusScale * press;
    const bool rightOrigin = isRightAligned(index);
    const double parentWidth = item->parentItem() ? item->parentItem()->width() : item->width();
    const double baseX = rightOrigin ? std::max(0.0, parentWidth - item->width()) : 0.0;
    const double pressX = (press == 1.0) ? 0.0
        : item->width() * 0.5 * focusScale * (1.0 - press) * (rightOrigin ? -1.0 : 1.0);
    const double x = baseX + pressX;

    if (force || std::abs(y - st.lastY) > 1e-4) {
        st.lastY = y;
        item->setY(y);
    }
    if (force || std::abs(x - st.lastPressX) > 1e-4) {
        st.lastPressX = x;
        item->setX(x);
    }
    if (force || std::abs(totalScale - st.lastScale) > 1e-5) {
        st.lastScale = totalScale;
        item->setScale(totalScale);
    }

    // Dual alpha channels strictly clamped within [from, target] (lines 4659-4683)
    const double loB = std::min(st.opacityFrom, st.opacity.target);
    const double hiB = std::max(st.opacityFrom, st.opacity.target);
    double bright = std::clamp(st.opacity.value, loB, hiB);

    const double loD = std::min(st.wordOpacityFrom, st.wordOpacity.target);
    const double hiD = std::max(st.wordOpacityFrom, st.wordOpacity.target);
    double dim = std::clamp(st.wordOpacity.value, loD, hiD);

    const bool active = isLineActive(index);
    if (!active && !m_meta[index].isBackground) {
        const double hover = clamp01(m_readability.value);
        bright += std::max(0.0, kHoverOpacity - bright) * hover;
        dim += std::max(0.0, kHoverOpacity - dim) * hover;
    }

    if (LyricLineItem *renderer = st.lineRenderer.data()) {
        const AccelWindow accel = fillAccelerationWindowFor(index);
        const bool soundingOrActive = active || m_soundingIndices.contains(index) || m_fillTails.contains(index);
        const double fillEnd = renderer->updatePlayback(
            position, dt, bright, dim, soundingOrActive, accel.valid, accel.start, accel.end);
        if (m_meta[index].hasWords) {
            if (position < fillEnd && position >= m_meta[index].time - kAnimationHeadstart)
                m_fillTails.insert(index, fillEnd);
            else
                m_fillTails.remove(index);
        }
    }

    const double hoverOp = clamp01(st.hover.value);
    if (force || std::abs(hoverOp - st.lastHover) > 1e-4) {
        st.lastHover = hoverOp;
        item->setProperty("hoverOpacity", hoverOp);
    }

    const double radiusPx = st.blur.value * (1.0 - clamp01(st.hoverBlur.value));
    const double blurPx = radiusPx <= 0.1 ? 0.0 : radiusPx;
    if (force || std::abs(blurPx - st.lastBlurPx) > 0.02) {
        st.lastBlurPx = blurPx;
        item->setProperty("blurPx", blurPx);
    }
}

void LyricsSpringEngine::step(double position, bool playing)
{
    if (m_lines.isEmpty())
        return;

    // First update playback state (handles line transitions, word sweep, emphasis, interlude dots)
    updatePlayback(position, playing, false);

    const double dt = m_clockValid
        ? (static_cast<double>(m_clock.restart()) / 1000.0)
        : (1.0 / 60.0);
    m_clockValid = true;

    bool anyActive = m_readability.update(dt);

    // Step background vocal springs first and cancel slot reflow before painting rows
    for (int i = 0; i < m_lines.size(); ++i) {
        LineState &st = m_lines[i];
        if (!st.bg.exists)
            continue;
        const bool mBS = st.bg.slide.update(dt);
        const bool mBSc = st.bg.scale.update(dt);
        const bool mBO = st.bg.opacity.update(dt);
        renderBackgroundState(i, st, position, dt, playing, false);
        if (mBS || mBSc || mBO || (st.bg.renderer && st.bg.renderer->hasSettlingMotion()))
            anyActive = true;
    }
    syncBackgroundLayout(false);

    for (int i = 0; i < m_lines.size(); ++i) {
        LineState &st = m_lines[i];
        const bool mY = st.y.update(dt);
        const bool mS = st.scale.update(dt);
        const bool mO = st.opacity.update(dt);
        const bool mW = st.wordOpacity.update(dt);
        const bool mH = st.hover.update(dt);
        const bool mP = st.press.update(dt);
        const bool mB = st.blur.update(dt);
        const bool mHB = st.hoverBlur.update(dt);
        applyLine(i, st, position, dt, false);
        if (mY || mS || mO || mW || mH || mP || mB || mHB
            || (st.lineRenderer && st.lineRenderer->hasSettlingMotion()))
            anyActive = true;
    }

    for (auto &gap : m_interludes) {
        if (gap.y.update(dt))
            anyActive = true;
    }
    if (m_interludeIndex >= 0)
        updateInterludeDots(position);

    if (!anyActive && !playing && m_fillTails.isEmpty())
        setRunning(false);
}
