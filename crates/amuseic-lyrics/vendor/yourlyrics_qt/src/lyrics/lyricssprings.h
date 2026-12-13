#pragma once

#include <algorithm>
#include <cmath>

// Analytic damped harmonic spring, cubic-bezier blur tween, and Apple Music
// line-switch spring parameter helpers extracted from LyricsSpringEngine.
namespace LyricsSprings {

constexpr double kSnapGapMs = 200.0;
constexpr double kLongGapMs = 750.0;
constexpr double kMaxFrameDelta = 1.0 / 30.0;
constexpr double kUrgentSettleThreshold = 0.8;
constexpr double kUrgentSettleOffset = 0.45;
constexpr double kUrgentSettleMin = 0.2;
constexpr double kUrgentSettleSlack = 0.05;
constexpr double kSettleLog1Pct = 4.605170185988091;

struct SpringParams {
    double stiffness;
    double damping;
    double mass;
};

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

inline double clamp01(double v) { return std::clamp(v, 0.0, 1.0); }

double easeOutExpo(double v);
double easeInOutBack(double v);
SpringParams lineSpringParams(double intervalMs);
double lineSpringSettleTime(double intervalMs);
SpringParams compressSpringParams(const SpringParams &params, double timeLeft);

} // namespace LyricsSprings
