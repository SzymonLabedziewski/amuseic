#include "macos_window.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QDebug>
#include <QtCore/QEvent>
#include <QtCore/QLibrary>
#include <QtCore/QLocale>
#include <QtCore/QMetaObject>
#include <QtCore/QTimer>
#include <QtCore/QVariant>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QStyleHints>
#include <QtGui/QWheelEvent>
#include <QtGui/QWindow>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <algorithm>
#include <cmath>

#ifdef _WIN32
#include <windows.h>
#elif defined(__linux__)
#include <QtDBus/QDBusConnection>
#include <QtDBus/QDBusInterface>
#include <QtDBus/QDBusMessage>
#include <QtDBus/QDBusUnixFileDescriptor>
#endif

using AmuseicMenuActionCallback = void (*)(const char *);

extern "C" void amuseic_set_menu_action_callback(AmuseicMenuActionCallback cb) {
    (void)cb;
}

static QIcon amuseic_app_icon() {
#ifdef _WIN32
    QIcon ico(QStringLiteral(":/icons/app-icon.ico"));
    if (!ico.isNull()) {
        return ico;
    }
#endif
    return QIcon(QStringLiteral(":/icons/app-icon.png"));
}

static void amuseic_apply_app_metadata() {
    static bool applied = false;
    if (applied) {
        return;
    }
    applied = true;

    QCoreApplication::setApplicationName(QStringLiteral("AMuseic"));
    QCoreApplication::setOrganizationName(QStringLiteral("AMuseic"));
    QCoreApplication::setOrganizationDomain(QStringLiteral("com.amuseic.app"));
    QCoreApplication::setApplicationVersion(QStringLiteral("0.1.0"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("AMuseic"));
    QGuiApplication::setDesktopFileName(QStringLiteral("com.amuseic.app"));

    const QIcon icon = amuseic_app_icon();
    if (!icon.isNull()) {
        QGuiApplication::setWindowIcon(icon);
    }
}

#ifdef _WIN32
static void amuseic_apply_windows_dwm() {
    using DwmSetWindowAttributeFn = HRESULT(WINAPI *)(HWND, DWORD, LPCVOID, DWORD);
    static DwmSetWindowAttributeFn setAttr = []() -> DwmSetWindowAttributeFn {
        QLibrary dwm(QStringLiteral("dwmapi"));
        return reinterpret_cast<DwmSetWindowAttributeFn>(dwm.resolve("DwmSetWindowAttribute"));
    }();

    struct AmuseicWtaOptions {
        DWORD dwFlags;
        DWORD dwMask;
    };
    using SetWindowThemeAttributeFn = HRESULT(WINAPI *)(HWND, int, PVOID, DWORD);
    static SetWindowThemeAttributeFn setThemeAttr = []() -> SetWindowThemeAttributeFn {
        QLibrary uxtheme(QStringLiteral("uxtheme"));
        return reinterpret_cast<SetWindowThemeAttributeFn>(uxtheme.resolve("SetWindowThemeAttribute"));
    }();

    const BOOL darkMode = (QGuiApplication::styleHints()
        && QGuiApplication::styleHints()->colorScheme() == Qt::ColorScheme::Dark)
        ? TRUE
        : FALSE;

    constexpr DWORD kDwmwaUseImmersiveDarkMode = 20;
    constexpr DWORD kDwmwaUseImmersiveDarkModeBefore20H1 = 19;
    constexpr int kWtaNonClient = 1;
    constexpr DWORD kWtncaNoDrawCaption = 0x00000001u;
    constexpr DWORD kWtncaNoDrawIcon = 0x00000002u;
    AmuseicWtaOptions wtaOpts {
        kWtncaNoDrawCaption | kWtncaNoDrawIcon,
        kWtncaNoDrawCaption | kWtncaNoDrawIcon
    };

    HINSTANCE hInst = GetModuleHandleW(nullptr);
    static HICON bigIcon = hInst
        ? static_cast<HICON>(LoadImageW(
              hInst,
              MAKEINTRESOURCEW(1),
              IMAGE_ICON,
              GetSystemMetrics(SM_CXICON),
              GetSystemMetrics(SM_CYICON),
              LR_DEFAULTCOLOR))
        : nullptr;
    static HICON smallIcon = hInst
        ? static_cast<HICON>(LoadImageW(
              hInst,
              MAKEINTRESOURCEW(1),
              IMAGE_ICON,
              GetSystemMetrics(SM_CXSMICON),
              GetSystemMetrics(SM_CYSMICON),
              LR_DEFAULTCOLOR))
        : nullptr;
    const QIcon appIcon = amuseic_app_icon();

    for (QWindow *win : QGuiApplication::topLevelWindows()) {
        if (!win) {
            continue;
        }
        if (!appIcon.isNull() && win->icon().isNull()) {
            win->setIcon(appIcon);
        }
        const WId wid = win->winId();
        if (!wid) {
            continue;
        }
        HWND hwnd = reinterpret_cast<HWND>(wid);
        const BOOL winDarkMode = (darkMode || win->property("amuseicForceDarkChrome").toBool())
            ? TRUE
            : FALSE;
        if (setAttr && FAILED(setAttr(hwnd, kDwmwaUseImmersiveDarkMode, &winDarkMode, sizeof(winDarkMode)))) {
            setAttr(hwnd, kDwmwaUseImmersiveDarkModeBefore20H1, &winDarkMode, sizeof(winDarkMode));
        }
        if (setThemeAttr && !(win->flags() & Qt::FramelessWindowHint)) {
            setThemeAttr(hwnd, kWtaNonClient, &wtaOpts, sizeof(wtaOpts));
        }
        if (bigIcon) {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, reinterpret_cast<LPARAM>(bigIcon));
        }
        if (smallIcon) {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, reinterpret_cast<LPARAM>(smallIcon));
        }
    }
}
#endif


static bool amuseic_item_can_scroll_left(QQuickItem *item, const QPointF &scenePos) {
    if (!item || !item->isVisible() || !item->isEnabled()) {
        return false;
    }
    const QPointF local = item->mapFromScene(scenePos);
    if (item->clip() && !item->contains(local)) {
        return false;
    }
    const QList<QQuickItem *> children = item->childItems();
    for (int i = children.size() - 1; i >= 0; --i) {
        if (amuseic_item_can_scroll_left(children[i], scenePos)) {
            return true;
        }
    }
    if (item->contains(local)) {
        const QVariant cw = item->property("contentWidth");
        const QVariant cx = item->property("contentX");
        if (cw.isValid() && cx.isValid()) {
            const qreal contentW = cw.toReal();
            const qreal contentX = cx.toReal();
            if (contentW > item->width() + 2.0 && contentX > 1.0) {
                return true;
            }
        }
    }
    return false;
}

class AmuseicPlatformSwipeBackFilter : public QObject {
public:
    explicit AmuseicPlatformSwipeBackFilter(QQuickWindow *win)
        : QObject(win), m_window(win) {
        m_idleTimer.setSingleShot(true);
        m_idleTimer.setInterval(140);
        QObject::connect(&m_idleTimer, &QTimer::timeout, this, [this]() {
            finishGesture();
        });
        m_cooldownTimer.setSingleShot(true);
        m_cooldownTimer.setInterval(360);
        QObject::connect(&m_cooldownTimer, &QTimer::timeout, this, [this]() {
            m_inCooldown = false;
        });
    }

protected:
    bool eventFilter(QObject *obj, QEvent *ev) override {
        if (obj != m_window || ev->type() != QEvent::Wheel || !m_window) {
            return false;
        }
        auto *we = static_cast<QWheelEvent *>(ev);
        const Qt::ScrollPhase phase = we->phase();

        if (phase == Qt::ScrollMomentum) {
            if (m_state == State::SwipeLocked) {
                m_idleTimer.stop();
                finishGesture();
                we->accept();
                return true;
            }
            if (m_inCooldown) {
                we->accept();
                return true;
            }
            return false;
        }

        if (m_inCooldown) {
            if (phase == Qt::ScrollBegin) {
                m_inCooldown = false;
                m_cooldownTimer.stop();
            } else {
                we->accept();
                return true;
            }
        }

        const QPoint pd = we->pixelDelta();
        const QPoint ad = we->angleDelta();
        const qreal dx = !pd.isNull() ? static_cast<qreal>(pd.x()) : (static_cast<qreal>(ad.x()) * 0.5);
        const qreal dy = !pd.isNull() ? static_cast<qreal>(pd.y()) : (static_cast<qreal>(ad.y()) * 0.5);

        if (phase == Qt::ScrollBegin || (phase == Qt::NoScrollPhase && m_state == State::Idle)) {
            m_accumX = 0.0;
            m_accumY = 0.0;
            m_swipeOffset = 0.0;
            const bool enabled = m_window->property("amuseicSwipeBackEnabled").toBool();
            const qreal minX = m_window->property("amuseicSwipeMinX").toReal();
            if (!enabled || we->position().x() < minX || amuseic_item_can_scroll_left(m_window->contentItem(), we->position())) {
                m_state = State::ScrollLocked;
                if (phase == Qt::NoScrollPhase) {
                    m_idleTimer.start();
                }
                return false;
            }
            m_state = State::Pending;
            if (phase == Qt::ScrollBegin) {
                return false;
            }
        }

        if (phase == Qt::ScrollEnd) {
            m_idleTimer.stop();
            const bool wasSwipe = (m_state == State::SwipeLocked);
            finishGesture();
            if (wasSwipe) {
                we->accept();
                return true;
            }
            return false;
        }

        if (phase == Qt::NoScrollPhase) {
            m_idleTimer.start();
        }

        if (m_state == State::ScrollLocked || m_state == State::Idle) {
            return false;
        }

        if (m_state == State::Pending) {
            m_accumX += dx;
            m_accumY += dy;
            const qreal ax = std::abs(m_accumX);
            const qreal ay = std::abs(m_accumY);
            if (ay >= 6.0 || m_accumX <= -6.0) {
                m_state = State::ScrollLocked;
                return false;
            }
            if (m_accumX >= 14.0 && ax > ay * 2.0) {
                m_state = State::SwipeLocked;
                m_swipeOffset = std::max<qreal>(0.0, m_accumX - 14.0);
                invokeQml(0, m_swipeOffset);
                we->accept();
                return true;
            }
            return false;
        }

        if (m_state == State::SwipeLocked) {
            m_swipeOffset = std::max<qreal>(0.0, m_swipeOffset + dx);
            invokeQml(1, m_swipeOffset);
            we->accept();
            return true;
        }

        return false;
    }

private:
    enum class State { Idle, Pending, SwipeLocked, ScrollLocked };

    void finishGesture() {
        const bool wasSwipe = (m_state == State::SwipeLocked);
        const qreal finalOffset = m_swipeOffset;
        m_state = State::Idle;
        m_accumX = 0.0;
        m_accumY = 0.0;
        m_swipeOffset = 0.0;
        if (wasSwipe) {
            m_inCooldown = true;
            m_cooldownTimer.start();
            invokeQml(2, finalOffset);
        }
    }

    void invokeQml(int phase, qreal offset) {
        if (!m_window) {
            return;
        }
        QMetaObject::invokeMethod(
            m_window,
            "handleNativeSwipeBack",
            Qt::DirectConnection,
            Q_ARG(QVariant, QVariant(phase)),
            Q_ARG(QVariant, QVariant(offset))
        );
    }

    QQuickWindow *m_window = nullptr;
    QTimer m_idleTimer;
    QTimer m_cooldownTimer;
    State m_state = State::Idle;
    bool m_inCooldown = false;
    qreal m_accumX = 0.0;
    qreal m_accumY = 0.0;
    qreal m_swipeOffset = 0.0;
};

static void amuseic_install_platform_swipe_filter() {
    for (QWindow *win : QGuiApplication::topLevelWindows()) {
        auto *qwin = qobject_cast<QQuickWindow *>(win);
        if (!qwin) {
            continue;
        }
        const bool isAudioMiniPlayer = (qwin->title() == QStringLiteral("AMuseic MiniPlayer") || qwin->title() == QStringLiteral("Amuseic MiniPlayer"));
        const bool isFloatingFrameless = !isAudioMiniPlayer
            && (qwin->flags() & Qt::WindowStaysOnTopHint)
            && (qwin->flags() & Qt::FramelessWindowHint);
        if (isAudioMiniPlayer || isFloatingFrameless) {
            continue;
        }
        if (!qwin->property("_amuseicSwipeFilterInstalled").toBool()) {
            qwin->setProperty("_amuseicSwipeFilterInstalled", true);
            qwin->installEventFilter(new AmuseicPlatformSwipeBackFilter(qwin));
        }
    }
}

extern "C" void amuseic_apply_early_application_icon() {
    amuseic_apply_app_metadata();
}

void amuseic_configure_macos_windows() {
    amuseic_apply_app_metadata();
#ifdef _WIN32
    amuseic_apply_windows_dwm();
#endif
    amuseic_install_platform_swipe_filter();
}

void amuseic_set_keep_awake(bool enabled) {
#ifdef _WIN32
    const EXECUTION_STATE state = enabled
        ? (ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED)
        : ES_CONTINUOUS;
    if (SetThreadExecutionState(state) == 0) {
        qWarning() << "Unable to update Windows sleep prevention for lyrics UI";
    }
#elif defined(__linux__)
    static bool screenSaverInhibited = false;
    static uint screenSaverCookie = 0;
    static QDBusUnixFileDescriptor logindInhibitFd;

    if (enabled) {
        if (screenSaverInhibited || logindInhibitFd.isValid()) {
            return;
        }

        const auto sessionBus = QDBusConnection::sessionBus();
        if (sessionBus.isConnected()) {
            QDBusInterface screenSaver(
                QStringLiteral("org.freedesktop.ScreenSaver"),
                QStringLiteral("/org/freedesktop/ScreenSaver"),
                QStringLiteral("org.freedesktop.ScreenSaver"),
                sessionBus
            );
            const QDBusMessage reply = screenSaver.call(
                QStringLiteral("Inhibit"),
                QStringLiteral("AMuseic"),
                QStringLiteral("Lyrics are open")
            );
            if (reply.type() != QDBusMessage::ErrorMessage && reply.arguments().size() == 1) {
                screenSaverCookie = reply.arguments().first().toUInt();
                screenSaverInhibited = screenSaverCookie != 0;
            }
        }

        const auto systemBus = QDBusConnection::systemBus();
        if (systemBus.isConnected()) {
            QDBusInterface logind(
                QStringLiteral("org.freedesktop.login1"),
                QStringLiteral("/org/freedesktop/login1"),
                QStringLiteral("org.freedesktop.login1.Manager"),
                systemBus
            );
            const QDBusMessage reply = logind.call(
                QStringLiteral("Inhibit"),
                QStringLiteral("idle:sleep"),
                QStringLiteral("AMuseic"),
                QStringLiteral("Lyrics are open"),
                QStringLiteral("block")
            );
            if (reply.type() != QDBusMessage::ErrorMessage && reply.arguments().size() == 1) {
                logindInhibitFd = reply.arguments().first().value<QDBusUnixFileDescriptor>();
            }
        }

        if (!screenSaverInhibited && !logindInhibitFd.isValid()) {
            qWarning() << "Unable to prevent Linux idle or system sleep while lyrics are open";
        }
    } else {
        if (screenSaverInhibited) {
            const auto sessionBus = QDBusConnection::sessionBus();
            QDBusInterface screenSaver(
                QStringLiteral("org.freedesktop.ScreenSaver"),
                QStringLiteral("/org/freedesktop/ScreenSaver"),
                QStringLiteral("org.freedesktop.ScreenSaver"),
                sessionBus
            );
            const QDBusMessage reply = screenSaver.call(
                QStringLiteral("UnInhibit"),
                screenSaverCookie
            );
            if (reply.type() == QDBusMessage::ErrorMessage) {
                qWarning() << "Unable to release Linux lyrics idle inhibition:" << reply.errorMessage();
            } else {
                screenSaverInhibited = false;
                screenSaverCookie = 0;
            }
        }
        if (logindInhibitFd.isValid()) {
            logindInhibitFd = QDBusUnixFileDescriptor();
        }
    }
#else
    (void)enabled;
#endif
}

void amuseic_update_macos_menu_state(
    bool has_track,
    bool is_playing,
    bool is_shuffled,
    int32_t repeat_mode,
    bool autoplay_enabled,
    bool is_muted,
    bool lyrics_open,
    bool queue_open,
    bool miniplayer_open,
    bool track_is_favorited,
    bool has_album,
    bool has_artist,
    bool can_go_back,
    bool can_go_forward,
    bool is_authenticated,
    const QString &user_display_name
) {
    (void)has_track;
    (void)is_playing;
    (void)is_shuffled;
    (void)repeat_mode;
    (void)autoplay_enabled;
    (void)is_muted;
    (void)lyrics_open;
    (void)queue_open;
    (void)miniplayer_open;
    (void)track_is_favorited;
    (void)has_album;
    (void)has_artist;
    (void)can_go_back;
    (void)can_go_forward;
    (void)is_authenticated;
    (void)user_display_name;
}

QString amuseic_preferred_language() {
    const QStringList langs = QLocale::system().uiLanguages();
    if (!langs.isEmpty() && !langs.first().trimmed().isEmpty()) {
        return langs.first().trimmed();
    }
    return QLocale::system().bcp47Name();
}
