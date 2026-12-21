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
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <QtDBus/QDBusConnection>
#include <QtDBus/QDBusInterface>
#include <QtDBus/QDBusMessage>
#include <QtDBus/QDBusUnixFileDescriptor>
#if __has_include(<qpa/qplatformnativeinterface.h>)
#include <qpa/qplatformnativeinterface.h>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QStyleHints>
#define AMUSEIC_HAS_QPA_NATIVE_INTERFACE 1
#else
#define AMUSEIC_HAS_QPA_NATIVE_INTERFACE 0
#endif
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

static bool amuseic_is_miniplayer_window(const QWindow *win) {
    if (!win) {
        return false;
    }
    return win->objectName() == QStringLiteral("amuseicMiniPlayerWindow")
        || win->title() == QStringLiteral("AMuseic MiniPlayer")
        || win->title() == QStringLiteral("Amuseic MiniPlayer");
}

#ifdef _WIN32
static void amuseic_apply_windows_miniplayer_blur(HWND hwnd, bool darkMode) {
    struct AmuseicDwmMargins {
        int cxLeftWidth;
        int cxRightWidth;
        int cyTopHeight;
        int cyBottomHeight;
    };
    using DwmSetWindowAttributeFn = HRESULT(WINAPI *)(HWND, DWORD, LPCVOID, DWORD);
    using DwmExtendFrameIntoClientAreaFn = HRESULT(WINAPI *)(HWND, const AmuseicDwmMargins *);
    static DwmSetWindowAttributeFn setAttr = []() -> DwmSetWindowAttributeFn {
        QLibrary dwm(QStringLiteral("dwmapi"));
        return reinterpret_cast<DwmSetWindowAttributeFn>(dwm.resolve("DwmSetWindowAttribute"));
    }();
    static DwmExtendFrameIntoClientAreaFn extendFrame = []() -> DwmExtendFrameIntoClientAreaFn {
        QLibrary dwm(QStringLiteral("dwmapi"));
        return reinterpret_cast<DwmExtendFrameIntoClientAreaFn>(dwm.resolve("DwmExtendFrameIntoClientArea"));
    }();

    if (extendFrame) {
        const AmuseicDwmMargins margins{-1, -1, -1, -1};
        extendFrame(hwnd, &margins);
    }

    constexpr DWORD kDwmwaWindowCornerPreference = 33;
    constexpr DWORD kDwmwcpRound = 2;
    constexpr DWORD kDwmwaSystemBackdropType = 38;
    constexpr DWORD kDwmsbtTransientWindow = 3; // Acrylic backdrop
    if (setAttr) {
        const DWORD cornerPref = kDwmwcpRound;
        setAttr(hwnd, kDwmwaWindowCornerPreference, &cornerPref, sizeof(cornerPref));
        const DWORD backdropType = kDwmsbtTransientWindow;
        if (SUCCEEDED(setAttr(hwnd, kDwmwaSystemBackdropType, &backdropType, sizeof(backdropType)))) {
            return;
        }
    }

    // Fallback for Windows 10 / Windows 11 21H2: SetWindowCompositionAttribute Acrylic/BlurBehind.
    struct AmuseicAccentPolicy {
        int AccentState;
        int AccentFlags;
        DWORD GradientColor;
        int AnimationId;
    };
    struct AmuseicWindowCompositionAttribData {
        int Attrib;
        PVOID pvData;
        SIZE_T cbData;
    };
    using SetWindowCompositionAttributeFn = BOOL(WINAPI *)(HWND, AmuseicWindowCompositionAttribData *);
    static SetWindowCompositionAttributeFn setCompAttr = []() -> SetWindowCompositionAttributeFn {
        QLibrary user32(QStringLiteral("user32"));
        return reinterpret_cast<SetWindowCompositionAttributeFn>(user32.resolve("SetWindowCompositionAttribute"));
    }();
    if (!setCompAttr) {
        return;
    }

    constexpr int kWcaAccentPolicy = 19;
    constexpr int kAccentEnableBlurBehind = 3;
    constexpr int kAccentEnableAcrylicBlurBehind = 4;
    // AABBGGRR with subtle non-zero alpha required by Win10 Acrylic.
    const DWORD tintColor = darkMode ? 0x201c1818u : 0x20faf7f7u;
    AmuseicAccentPolicy policy{kAccentEnableAcrylicBlurBehind, 2, tintColor, 0};
    AmuseicWindowCompositionAttribData data{kWcaAccentPolicy, &policy, sizeof(policy)};
    if (!setCompAttr(hwnd, &data)) {
        policy.AccentState = kAccentEnableBlurBehind;
        policy.GradientColor = 0;
        setCompAttr(hwnd, &data);
    }
}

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
        const QVariant darkProp = win->property("amuseicDarkAppearance");
        const BOOL winDarkMode = darkProp.isValid()
            ? (darkProp.toBool() ? TRUE : FALSE)
            : ((darkMode || win->property("amuseicForceDarkChrome").toBool()) ? TRUE : FALSE);
        if (setAttr && FAILED(setAttr(hwnd, kDwmwaUseImmersiveDarkMode, &winDarkMode, sizeof(winDarkMode)))) {
            setAttr(hwnd, kDwmwaUseImmersiveDarkModeBefore20H1, &winDarkMode, sizeof(winDarkMode));
        }
        if (amuseic_is_miniplayer_window(win)) {
            amuseic_apply_windows_miniplayer_blur(hwnd, winDarkMode == TRUE);
        } else if (setThemeAttr && !(win->flags() & Qt::FramelessWindowHint)) {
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
#elif defined(__linux__)
#if AMUSEIC_HAS_QPA_NATIVE_INTERFACE
struct AmuseicWlInterface;

struct AmuseicWlMessage {
    const char *name;
    const char *signature;
    const AmuseicWlInterface **types;
};

struct AmuseicWlInterface {
    const char *name;
    int version;
    int method_count;
    const AmuseicWlMessage *methods;
    int event_count;
    const AmuseicWlMessage *events;
};

struct AmuseicWlRegistryState {
    uint32_t blurManagerName = 0;
    uint32_t blurManagerVersion = 0;
};

struct AmuseicWlRegistryListener {
    void (*global)(void *data, void *registry, uint32_t name, const char *interface, uint32_t version);
    void (*global_remove)(void *data, void *registry, uint32_t name);
};

static void amuseic_wl_registry_global(
    void *data,
    void *registry,
    uint32_t name,
    const char *interface,
    uint32_t version
) {
    (void)registry;
    if (!data || !interface) {
        return;
    }
    if (std::strcmp(interface, "org_kde_kwin_blur_manager") == 0) {
        auto *state = static_cast<AmuseicWlRegistryState *>(data);
        state->blurManagerName = name;
        state->blurManagerVersion = version > 1u ? 1u : version;
    }
}

static void amuseic_wl_registry_global_remove(void *data, void *registry, uint32_t name) {
    (void)data;
    (void)registry;
    (void)name;
}

static void amuseic_apply_linux_wayland_miniplayer_blur() {
    // On Wayland (KDE Plasma / KWin), bind org_kde_kwin_blur_manager via dynamically
    // loaded libwayland-client so no build-time Wayland headers or link flags are needed.
    // Compositors like Hyprland/SwayFX/Wayfire blur transparent surfaces via compositor rules;
    // GNOME/Mutter has no blur protocol and falls back cleanly to the translucent surface.
    QPlatformNativeInterface *native = QGuiApplication::platformNativeInterface();
    if (!native) {
        return;
    }

    void *wlDisplay = native->nativeResourceForIntegration(QByteArrayLiteral("wl_display"));
    if (!wlDisplay) {
        wlDisplay = native->nativeResourceForIntegration(QByteArrayLiteral("display"));
    }
    if (!wlDisplay) {
        return;
    }

    using WlDisplayRoundtripFn = int (*)(void *);
    using WlDisplayFlushFn = int (*)(void *);
    using WlProxyAddListenerFn = int (*)(void *, void (**)(void), void *);
    using WlProxyDestroyFn = void (*)(void *);
    using WlProxyMarshalFn = void (*)(void *, uint32_t, ...);
    using WlProxyMarshalCtorFn = void *(*)(void *, uint32_t, const AmuseicWlInterface *, ...);
    using WlProxyMarshalCtorVerFn = void *(*)(void *, uint32_t, const AmuseicWlInterface *, uint32_t, ...);

    static QLibrary wlLib(QStringLiteral("wayland-client"), 0);
    static bool resolved = false;
    static WlDisplayRoundtripFn fnRoundtrip = nullptr;
    static WlDisplayFlushFn fnFlush = nullptr;
    static WlProxyAddListenerFn fnAddListener = nullptr;
    static WlProxyDestroyFn fnProxyDestroy = nullptr;
    static WlProxyMarshalFn fnMarshal = nullptr;
    static WlProxyMarshalCtorFn fnMarshalCtor = nullptr;
    static WlProxyMarshalCtorVerFn fnMarshalCtorVer = nullptr;
    static const AmuseicWlInterface *wlRegistryIface = nullptr;
    static const AmuseicWlInterface *wlSurfaceIface = nullptr;
    static const AmuseicWlInterface *wlRegionIface = nullptr;

    if (!resolved) {
        resolved = true;
        if (wlLib.load()) {
            fnRoundtrip = reinterpret_cast<WlDisplayRoundtripFn>(wlLib.resolve("wl_display_roundtrip"));
            fnFlush = reinterpret_cast<WlDisplayFlushFn>(wlLib.resolve("wl_display_flush"));
            fnAddListener = reinterpret_cast<WlProxyAddListenerFn>(wlLib.resolve("wl_proxy_add_listener"));
            fnProxyDestroy = reinterpret_cast<WlProxyDestroyFn>(wlLib.resolve("wl_proxy_destroy"));
            fnMarshal = reinterpret_cast<WlProxyMarshalFn>(wlLib.resolve("wl_proxy_marshal"));
            fnMarshalCtor = reinterpret_cast<WlProxyMarshalCtorFn>(wlLib.resolve("wl_proxy_marshal_constructor"));
            fnMarshalCtorVer = reinterpret_cast<WlProxyMarshalCtorVerFn>(wlLib.resolve("wl_proxy_marshal_constructor_versioned"));
            wlRegistryIface = reinterpret_cast<const AmuseicWlInterface *>(wlLib.resolve("wl_registry_interface"));
            wlSurfaceIface = reinterpret_cast<const AmuseicWlInterface *>(wlLib.resolve("wl_surface_interface"));
            wlRegionIface = reinterpret_cast<const AmuseicWlInterface *>(wlLib.resolve("wl_region_interface"));
        }
    }
    if (!fnRoundtrip || !fnFlush || !fnAddListener || !fnProxyDestroy || !fnMarshal
        || !fnMarshalCtor || !fnMarshalCtorVer || !wlRegistryIface || !wlSurfaceIface || !wlRegionIface) {
        return;
    }

    static const AmuseicWlInterface *kBlurNullTypes[1] = { nullptr };
    static const AmuseicWlInterface *kBlurSetRegionTypes[1] = { wlRegionIface };
    static const AmuseicWlMessage kBlurRequests[3] = {
        { "commit", "", kBlurNullTypes },
        { "set_region", "?o", kBlurSetRegionTypes },
        { "release", "", kBlurNullTypes },
    };
    static const AmuseicWlInterface kBlurIface = {
        "org_kde_kwin_blur", 1, 3, kBlurRequests, 0, nullptr
    };

    static const AmuseicWlInterface *kBlurMgrCreateTypes[2] = { &kBlurIface, wlSurfaceIface };
    static const AmuseicWlInterface *kBlurMgrUnsetTypes[1] = { wlSurfaceIface };
    static const AmuseicWlMessage kBlurMgrRequests[2] = {
        { "create", "no", kBlurMgrCreateTypes },
        { "unset", "o", kBlurMgrUnsetTypes },
    };
    static const AmuseicWlInterface kBlurMgrIface = {
        "org_kde_kwin_blur_manager", 1, 2, kBlurMgrRequests, 0, nullptr
    };

    static void *cachedDisplay = nullptr;
    static void *blurManager = nullptr;
    static bool registryQueried = false;

    if (cachedDisplay != wlDisplay) {
        cachedDisplay = wlDisplay;
        blurManager = nullptr;
        registryQueried = false;
    }

    if (!registryQueried) {
        registryQueried = true;
        constexpr uint32_t kWlDisplayGetRegistry = 1u;
        constexpr uint32_t kWlRegistryBind = 0u;
        void *registry = fnMarshalCtor(wlDisplay, kWlDisplayGetRegistry, wlRegistryIface, nullptr);
        if (registry) {
            AmuseicWlRegistryState state;
            static const AmuseicWlRegistryListener kListener = {
                &amuseic_wl_registry_global,
                &amuseic_wl_registry_global_remove
            };
            fnAddListener(
                registry,
                reinterpret_cast<void (**)(void)>(const_cast<AmuseicWlRegistryListener *>(&kListener)),
                &state
            );
            fnRoundtrip(wlDisplay);
            if (state.blurManagerName != 0u && state.blurManagerVersion != 0u) {
                blurManager = fnMarshalCtorVer(
                    registry,
                    kWlRegistryBind,
                    &kBlurMgrIface,
                    state.blurManagerVersion,
                    state.blurManagerName,
                    kBlurMgrIface.name,
                    state.blurManagerVersion,
                    nullptr
                );
            }
            fnProxyDestroy(registry);
        }
    }

    if (!blurManager) {
        return;
    }

    constexpr uint32_t kBlurMgrCreate = 0u;
    constexpr uint32_t kBlurCommit = 0u;
    constexpr uint32_t kBlurSetRegion = 1u;
    constexpr uint32_t kBlurRelease = 2u;

    bool anyApplied = false;
    for (QWindow *win : QGuiApplication::topLevelWindows()) {
        if (!amuseic_is_miniplayer_window(win)) {
            continue;
        }

        const quintptr prevSurfacePtr = win->property("_amuseicWaylandBlurSurface").value<quintptr>();
        const quintptr prevBlurPtr = win->property("_amuseicWaylandBlurObj").value<quintptr>();

        if (!win->isVisible()) {
            if (prevBlurPtr != 0) {
                void *oldBlur = reinterpret_cast<void *>(prevBlurPtr);
                fnMarshal(oldBlur, kBlurRelease);
                fnProxyDestroy(oldBlur);
                win->setProperty("_amuseicWaylandBlurObj", QVariant::fromValue<quintptr>(0));
                win->setProperty("_amuseicWaylandBlurSurface", QVariant::fromValue<quintptr>(0));
                anyApplied = true;
            }
            continue;
        }

        void *wlSurface = native->nativeResourceForWindow(QByteArrayLiteral("surface"), win);
        if (!wlSurface) {
            continue;
        }

        const quintptr surfacePtr = reinterpret_cast<quintptr>(wlSurface);
        if (prevSurfacePtr == surfacePtr && prevBlurPtr != 0) {
            continue;
        }
        if (prevBlurPtr != 0) {
            void *oldBlur = reinterpret_cast<void *>(prevBlurPtr);
            fnMarshal(oldBlur, kBlurRelease);
            fnProxyDestroy(oldBlur);
            win->setProperty("_amuseicWaylandBlurObj", QVariant::fromValue<quintptr>(0));
        }

        void *blurObj = fnMarshalCtor(blurManager, kBlurMgrCreate, &kBlurIface, nullptr, wlSurface);
        if (!blurObj) {
            continue;
        }
        // Passing nullptr for set_region blurs the entire surface and tracks resizes automatically.
        fnMarshal(blurObj, kBlurSetRegion, nullptr);
        fnMarshal(blurObj, kBlurCommit);

        win->setProperty("_amuseicWaylandBlurSurface", QVariant::fromValue<quintptr>(surfacePtr));
        win->setProperty("_amuseicWaylandBlurObj", QVariant::fromValue<quintptr>(reinterpret_cast<quintptr>(blurObj)));

        if (!win->property("_amuseicWaylandBlurCleanup").toBool()) {
            win->setProperty("_amuseicWaylandBlurCleanup", true);
            QObject::connect(win, &QObject::destroyed, [](QObject *destroyedObj) {
                if (QCoreApplication::closingDown() || !destroyedObj) {
                    return;
                }
                const quintptr ptr = destroyedObj->property("_amuseicWaylandBlurObj").value<quintptr>();
                if (ptr != 0) {
                    void *obj = reinterpret_cast<void *>(ptr);
                    fnMarshal(obj, kBlurRelease);
                    fnProxyDestroy(obj);
                }
            });
        }

        win->requestUpdate();
        anyApplied = true;
    }

    if (anyApplied) {
        fnFlush(wlDisplay);
    }
}
#endif

static void amuseic_apply_linux_miniplayer_blur() {
    const QString platform = QGuiApplication::platformName();
    if (platform.startsWith(QLatin1String("wayland"))) {
#if AMUSEIC_HAS_QPA_NATIVE_INTERFACE
        amuseic_apply_linux_wayland_miniplayer_blur();
#endif
        return;
    }

    // On X11 (KDE KWin and compatible compositors), advertise _KDE_NET_WM_BLUR_BEHIND_REGION
    // via dynamically loaded libxcb so no build-time X11 headers or link flags are needed.
    if (platform != QLatin1String("xcb")) {
        return;
    }
    struct XcbInternAtomCookie { uint32_t sequence; };
    struct XcbInternAtomReply {
        uint8_t response_type;
        uint8_t pad0;
        uint16_t sequence;
        uint32_t length;
        uint32_t atom;
    };
    struct XcbVoidCookie { uint32_t sequence; };
    using XcbConnectFn = void *(*)(const char *, int *);
    using XcbDisconnectFn = void (*)(void *);
    using XcbConnectionHasErrorFn = int (*)(void *);
    using XcbInternAtomFn = XcbInternAtomCookie (*)(void *, uint8_t, uint16_t, const char *);
    using XcbInternAtomReplyFn = XcbInternAtomReply *(*)(void *, XcbInternAtomCookie, void **);
    using XcbChangePropertyFn = XcbVoidCookie (*)(void *, uint8_t, uint32_t, uint32_t, uint32_t, uint8_t, uint32_t, const void *);
    using XcbFlushFn = int (*)(void *);

    static QLibrary xcbLib(QStringLiteral("xcb"), 1);
    static bool resolved = false;
    static XcbConnectFn fnConnect = nullptr;
    static XcbDisconnectFn fnDisconnect = nullptr;
    static XcbConnectionHasErrorFn fnHasError = nullptr;
    static XcbInternAtomFn fnInternAtom = nullptr;
    static XcbInternAtomReplyFn fnInternAtomReply = nullptr;
    static XcbChangePropertyFn fnChangeProperty = nullptr;
    static XcbFlushFn fnFlush = nullptr;

    if (!resolved) {
        resolved = true;
        if (xcbLib.load()) {
            fnConnect = reinterpret_cast<XcbConnectFn>(xcbLib.resolve("xcb_connect"));
            fnDisconnect = reinterpret_cast<XcbDisconnectFn>(xcbLib.resolve("xcb_disconnect"));
            fnHasError = reinterpret_cast<XcbConnectionHasErrorFn>(xcbLib.resolve("xcb_connection_has_error"));
            fnInternAtom = reinterpret_cast<XcbInternAtomFn>(xcbLib.resolve("xcb_intern_atom"));
            fnInternAtomReply = reinterpret_cast<XcbInternAtomReplyFn>(xcbLib.resolve("xcb_intern_atom_reply"));
            fnChangeProperty = reinterpret_cast<XcbChangePropertyFn>(xcbLib.resolve("xcb_change_property"));
            fnFlush = reinterpret_cast<XcbFlushFn>(xcbLib.resolve("xcb_flush"));
        }
    }
    if (!fnConnect || !fnDisconnect || !fnHasError || !fnInternAtom || !fnInternAtomReply || !fnChangeProperty || !fnFlush) {
        return;
    }

    void *conn = fnConnect(nullptr, nullptr);
    if (!conn || fnHasError(conn)) {
        if (conn) {
            fnDisconnect(conn);
        }
        return;
    }

    static const char kBlurAtomName[] = "_KDE_NET_WM_BLUR_BEHIND_REGION";
    const XcbInternAtomCookie cookie = fnInternAtom(conn, 0, static_cast<uint16_t>(std::strlen(kBlurAtomName)), kBlurAtomName);
    XcbInternAtomReply *reply = fnInternAtomReply(conn, cookie, nullptr);
    const uint32_t blurAtom = reply ? reply->atom : 0u;
    if (reply) {
        std::free(reply);
    }

    if (blurAtom != 0u) {
        constexpr uint8_t kXcbPropModeReplace = 0;
        constexpr uint32_t kXcbAtomCardinal = 6;
        for (QWindow *win : QGuiApplication::topLevelWindows()) {
            if (!amuseic_is_miniplayer_window(win)) {
                continue;
            }
            const WId wid = win->winId();
            if (!wid) {
                continue;
            }
            fnChangeProperty(conn, kXcbPropModeReplace, static_cast<uint32_t>(wid), blurAtom, kXcbAtomCardinal, 32, 0, nullptr);
        }
        fnFlush(conn);
    }
    fnDisconnect(conn);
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
        // A Flickable's start is originX - leftMargin, not 0; atXBeginning accounts for both.
        const QVariant atStart = item->property("atXBeginning");
        if (atStart.isValid() && !atStart.toBool()) {
            return true;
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
        if (obj != m_window || !m_window) {
            return false;
        }
        if (ev->type() == QEvent::MouseButtonPress) {
            auto *me = static_cast<QMouseEvent *>(ev);
            if (me->button() == Qt::BackButton || me->button() == Qt::ForwardButton) {
                const int key = (me->button() == Qt::BackButton) ? Qt::Key_Left : Qt::Key_Right;
                QKeyEvent press(QEvent::KeyPress, key, Qt::AltModifier);
                QKeyEvent release(QEvent::KeyRelease, key, Qt::AltModifier);
                QCoreApplication::sendEvent(m_window, &press);
                QCoreApplication::sendEvent(m_window, &release);
                me->accept();
                return true;
            }
            return false;
        }
        if (ev->type() != QEvent::Wheel) {
            return false;
        }
        if (m_resendingWheel) {
            return false;
        }
        auto *we = static_cast<QWheelEvent *>(ev);
        if (we->pixelDelta().isNull() && we->angleDelta().y() != 0 && we->phase() == Qt::NoScrollPhase) {
            const int lines = (QGuiApplication::styleHints() && QGuiApplication::styleHints()->wheelScrollLines() > 0)
                ? QGuiApplication::styleHints()->wheelScrollLines()
                : 3;
            const int scaledY = we->angleDelta().y() * lines;
            QPoint scaledAngle(we->angleDelta().x(), scaledY);
            QWheelEvent scaled(
                we->position(),
                we->globalPosition(),
                we->pixelDelta(),
                scaledAngle,
                we->buttons(),
                we->modifiers(),
                we->phase(),
                we->inverted(),
                we->source(),
                we->pointingDevice()
            );
            scaled.setTimestamp(we->timestamp());
            m_resendingWheel = true;
            QCoreApplication::sendEvent(m_window, &scaled);
            m_resendingWheel = false;
            we->accept();
            return true;
        }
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
    bool m_resendingWheel = false;
};

static void amuseic_install_platform_swipe_filter() {
    for (QWindow *win : QGuiApplication::topLevelWindows()) {
        auto *qwin = qobject_cast<QQuickWindow *>(win);
        if (!qwin) {
            continue;
        }
        const bool isAudioMiniPlayer = amuseic_is_miniplayer_window(qwin);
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

void amuseic_configure_macos_windows() {
    amuseic_apply_app_metadata();
#ifdef _WIN32
    amuseic_apply_windows_dwm();
#elif defined(__linux__)
    amuseic_apply_linux_miniplayer_blur();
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
