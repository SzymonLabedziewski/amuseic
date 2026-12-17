#include "macos_window.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QDebug>
#include <QtCore/QEvent>
#include <QtCore/QIODevice>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QVariant>
#include <QtGui/QGuiApplication>
#include <QtGui/QWheelEvent>
#include <QtGui/QWindow>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <algorithm>
#include <cmath>

#ifdef __APPLE__
#import <Cocoa/Cocoa.h>
#import <IOKit/pwr_mgt/IOPMLib.h>

#if !__has_feature(objc_arc)
#define AMUSEIC_AUTORELEASE(expr) [(expr) autorelease]
#else
#define AMUSEIC_AUTORELEASE(expr) (expr)
#endif
#import <QuartzCore/QuartzCore.h>

static NSString *const kAmuseicMiniVibrancyId = @"AmuseicMiniVibrancy";

using AmuseicMenuActionCallback = void (*)(const char *);
static AmuseicMenuActionCallback g_menu_action_cb = nullptr;

extern "C" void amuseic_set_menu_action_callback(AmuseicMenuActionCallback cb) {
    g_menu_action_cb = cb;
}

@interface AmuseicMenuTarget : NSObject
+ (instancetype)shared;
- (void)handleMenuAction:(NSMenuItem *)sender;
@end

@implementation AmuseicMenuTarget
+ (instancetype)shared {
    static AmuseicMenuTarget *instance = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        instance = [[AmuseicMenuTarget alloc] init];
    });
    return instance;
}

- (void)handleMenuAction:(NSMenuItem *)sender {
    if (!g_menu_action_cb) {
        return;
    }
    id rep = sender.representedObject;
    if ([rep isKindOfClass:[NSString class]]) {
        const char *utf8 = [static_cast<NSString *>(rep) UTF8String];
        if (utf8) {
            g_menu_action_cb(utf8);
        }
    }
}
@end

static NSImage *amuseic_sf_symbol(NSString *name) {
    if (!name || name.length == 0) {
        return nil;
    }
    if (@available(macOS 11.0, *)) {
        NSImage *img = [NSImage imageWithSystemSymbolName:name accessibilityDescription:nil];
        if (img) {
            [img setTemplate:YES];
            return img;
        }
    }
    return nil;
}

static NSMenuItem *amuseic_action_item(
    NSString *title,
    NSString *actionId,
    NSString *keyEquivalent,
    NSEventModifierFlags modifiers,
    NSString *sfSymbol
) {
    NSMenuItem *item = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] initWithTitle:title
                                                                      action:@selector(handleMenuAction:)
                                                               keyEquivalent:(keyEquivalent ?: @"")]);
    if (keyEquivalent.length > 0) {
        item.keyEquivalentModifierMask = modifiers;
    }
    item.target = [AmuseicMenuTarget shared];
    item.representedObject = actionId;
    item.image = amuseic_sf_symbol(sfSymbol);
    return item;
}

static NSMenuItem *amuseic_responder_item(
    NSString *title,
    SEL selector,
    NSString *keyEquivalent,
    NSEventModifierFlags modifiers,
    NSString *sfSymbol
) {
    NSMenuItem *item = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] initWithTitle:title
                                                                      action:selector
                                                               keyEquivalent:(keyEquivalent ?: @"")]);
    if (keyEquivalent.length > 0) {
        item.keyEquivalentModifierMask = modifiers;
    }
    item.image = amuseic_sf_symbol(sfSymbol);
    return item;
}

struct AmuseicMenuHandles {
    bool built = false;
    NSMenuItem *newPlaylistItem = nil;
    NSMenuItem *favoriteItem = nil;
    NSMenuItem *addToLibraryItem = nil;
    NSMenuItem *goToAlbumItem = nil;
    NSMenuItem *goToArtistItem = nil;
    NSMenuItem *lyricsItem = nil;
    NSMenuItem *queueItem = nil;
    NSMenuItem *miniPlayerItem = nil;
    NSMenuItem *winMiniPlayerItem = nil;
    NSMenuItem *fullScreenItem = nil;
    NSMenuItem *backItem = nil;
    NSMenuItem *forwardItem = nil;
    NSMenuItem *playPauseItem = nil;
    NSMenuItem *nextItem = nil;
    NSMenuItem *prevItem = nil;
    NSMenuItem *muteItem = nil;
    NSMenuItem *shuffleItem = nil;
    NSMenuItem *repeatItem = nil;
    NSMenuItem *autoplayItem = nil;
    NSMenuItem *accountHeaderItem = nil;
    NSMenuItem *accountAuthItem = nil;
};

static AmuseicMenuHandles &amuseic_menu_handles() {
    static AmuseicMenuHandles handles;
    return handles;
}

static void amuseic_build_macos_menu_bar() {
    AmuseicMenuHandles &h = amuseic_menu_handles();
    if (h.built || !NSApp) {
        return;
    }
    h.built = true;

    NSMenu *mainMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"MainMenu"]);

    NSMenuItem *appMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *appMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"AMuseic"]);
    appMenu.autoenablesItems = NO;

    NSMenuItem *aboutItem = amuseic_responder_item(@"About AMuseic", @selector(orderFrontStandardAboutPanel:), @"", 0, @"info.circle");
    aboutItem.target = NSApp;
    [appMenu addItem:aboutItem];
    [appMenu addItem:[NSMenuItem separatorItem]];
    [appMenu addItem:amuseic_action_item(@"Settings…", @"open_settings", @",", NSEventModifierFlagCommand, @"gearshape")];
    [appMenu addItem:[NSMenuItem separatorItem]];

    NSMenuItem *servicesItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] initWithTitle:@"Services" action:nil keyEquivalent:@""]);
    servicesItem.image = amuseic_sf_symbol(@"gearshape.2");
    NSMenu *servicesMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"Services"]);
    servicesItem.submenu = servicesMenu;
    [NSApp setServicesMenu:servicesMenu];
    [appMenu addItem:servicesItem];
    [appMenu addItem:[NSMenuItem separatorItem]];

    NSMenuItem *hideItem = amuseic_responder_item(@"Hide AMuseic", @selector(hide:), @"h", NSEventModifierFlagCommand, @"eye.slash");
    hideItem.target = NSApp;
    [appMenu addItem:hideItem];

    NSMenuItem *hideOthersItem = amuseic_responder_item(@"Hide Others", @selector(hideOtherApplications:), @"h", NSEventModifierFlagCommand | NSEventModifierFlagOption, @"eye.slash.fill");
    hideOthersItem.target = NSApp;
    [appMenu addItem:hideOthersItem];

    NSMenuItem *showAllItem = amuseic_responder_item(@"Show All", @selector(unhideAllApplications:), @"", 0, @"eye");
    showAllItem.target = NSApp;
    [appMenu addItem:showAllItem];

    [appMenu addItem:[NSMenuItem separatorItem]];

    NSMenuItem *quitItem = amuseic_responder_item(@"Quit AMuseic", @selector(terminate:), @"q", NSEventModifierFlagCommand, @"power");
    quitItem.target = NSApp;
    [appMenu addItem:quitItem];

    appMenuItem.submenu = appMenu;
    [mainMenu addItem:appMenuItem];

    NSMenuItem *fileMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *fileMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"File"]);
    fileMenu.autoenablesItems = NO;

    h.newPlaylistItem = amuseic_action_item(@"New Playlist…", @"new_playlist", @"n", NSEventModifierFlagCommand, @"music.note.list");
    [fileMenu addItem:h.newPlaylistItem];
    [fileMenu addItem:[NSMenuItem separatorItem]];
    NSMenuItem *closeItem = amuseic_responder_item(@"Close Window", @selector(performClose:), @"w", NSEventModifierFlagCommand, @"xmark.square");
    [fileMenu addItem:closeItem];

    fileMenuItem.submenu = fileMenu;
    [mainMenu addItem:fileMenuItem];

    NSMenuItem *editMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *editMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"Edit"]);
    [editMenu addItem:amuseic_responder_item(@"Undo", @selector(undo:), @"z", NSEventModifierFlagCommand, @"arrow.uturn.backward")];
    [editMenu addItem:amuseic_responder_item(@"Redo", @selector(redo:), @"z", NSEventModifierFlagCommand | NSEventModifierFlagShift, @"arrow.uturn.forward")];
    [editMenu addItem:[NSMenuItem separatorItem]];
    [editMenu addItem:amuseic_responder_item(@"Cut", @selector(cut:), @"x", NSEventModifierFlagCommand, @"scissors")];
    [editMenu addItem:amuseic_responder_item(@"Copy", @selector(copy:), @"c", NSEventModifierFlagCommand, @"doc.on.doc")];
    [editMenu addItem:amuseic_responder_item(@"Paste", @selector(paste:), @"v", NSEventModifierFlagCommand, @"doc.on.clipboard")];
    [editMenu addItem:amuseic_responder_item(@"Select All", @selector(selectAll:), @"a", NSEventModifierFlagCommand, @"selection.pin.in.out")];
    [editMenu addItem:[NSMenuItem separatorItem]];
    [editMenu addItem:amuseic_action_item(@"Find…", @"focus_search", @"f", NSEventModifierFlagCommand, @"magnifyingglass")];

    editMenuItem.submenu = editMenu;
    [mainMenu addItem:editMenuItem];

    NSMenuItem *songMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *songMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"Song"]);
    songMenu.autoenablesItems = NO;

    h.favoriteItem = amuseic_action_item(@"Favorite", @"toggle_favorite", @"l", NSEventModifierFlagCommand | NSEventModifierFlagShift, @"heart");
    h.favoriteItem.enabled = NO;
    [songMenu addItem:h.favoriteItem];

    h.addToLibraryItem = amuseic_action_item(@"Add to Library", @"add_to_library", @"", 0, @"plus.circle");
    h.addToLibraryItem.enabled = NO;
    [songMenu addItem:h.addToLibraryItem];

    [songMenu addItem:[NSMenuItem separatorItem]];

    h.goToAlbumItem = amuseic_action_item(@"Go to Album", @"go_to_album", @"", 0, @"square.stack");
    h.goToAlbumItem.enabled = NO;
    [songMenu addItem:h.goToAlbumItem];

    h.goToArtistItem = amuseic_action_item(@"Go to Artist", @"go_to_artist", @"", 0, @"music.mic");
    h.goToArtistItem.enabled = NO;
    [songMenu addItem:h.goToArtistItem];

    songMenuItem.submenu = songMenu;
    [mainMenu addItem:songMenuItem];

    NSMenuItem *viewMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *viewMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"View"]);
    viewMenu.autoenablesItems = NO;

    [viewMenu addItem:amuseic_action_item(@"Home", @"nav_home", @"1", NSEventModifierFlagCommand, @"house")];
    [viewMenu addItem:amuseic_action_item(@"New", @"nav_new", @"2", NSEventModifierFlagCommand, @"sparkles")];
    [viewMenu addItem:amuseic_action_item(@"Radio", @"nav_radio", @"3", NSEventModifierFlagCommand, @"dot.radiowaves.left.and.right")];
    [viewMenu addItem:amuseic_action_item(@"Library", @"nav_library", @"4", NSEventModifierFlagCommand, @"music.note.square.stack")];
    [viewMenu addItem:amuseic_action_item(@"Search", @"nav_search", @"5", NSEventModifierFlagCommand, @"magnifyingglass")];
    [viewMenu addItem:[NSMenuItem separatorItem]];

    h.lyricsItem = amuseic_action_item(@"Show Lyrics", @"toggle_lyrics", @"l", NSEventModifierFlagCommand | NSEventModifierFlagOption, @"quote.bubble");
    [viewMenu addItem:h.lyricsItem];

    h.queueItem = amuseic_action_item(@"Show Up Next", @"toggle_queue", @"q", NSEventModifierFlagCommand | NSEventModifierFlagOption, @"list.bullet");
    [viewMenu addItem:h.queueItem];

    [viewMenu addItem:[NSMenuItem separatorItem]];

    h.miniPlayerItem = amuseic_action_item(@"MiniPlayer", @"toggle_miniplayer", @"m", NSEventModifierFlagCommand | NSEventModifierFlagShift, @"pip");
    [viewMenu addItem:h.miniPlayerItem];

    h.fullScreenItem = amuseic_action_item(@"Full Screen Player", @"open_fullscreen", @"f", NSEventModifierFlagCommand | NSEventModifierFlagShift, @"arrow.up.left.and.arrow.down.right");
    h.fullScreenItem.enabled = NO;
    [viewMenu addItem:h.fullScreenItem];

    [viewMenu addItem:amuseic_action_item(@"Toggle Appearance", @"toggle_appearance", @"d", NSEventModifierFlagCommand | NSEventModifierFlagShift, @"circle.lefthalf.filled")];

    [viewMenu addItem:[NSMenuItem separatorItem]];

    h.backItem = amuseic_action_item(@"Back", @"nav_back", @"[", NSEventModifierFlagCommand, @"chevron.left");
    h.backItem.enabled = NO;
    [viewMenu addItem:h.backItem];

    h.forwardItem = amuseic_action_item(@"Forward", @"nav_forward", @"]", NSEventModifierFlagCommand, @"chevron.right");
    h.forwardItem.enabled = NO;
    [viewMenu addItem:h.forwardItem];

    viewMenuItem.submenu = viewMenu;
    [mainMenu addItem:viewMenuItem];

    NSMenuItem *controlsMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *controlsMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"Controls"]);
    controlsMenu.autoenablesItems = NO;

    h.playPauseItem = amuseic_action_item(@"Play", @"toggle_play", @"", 0, @"play.fill");
    h.playPauseItem.enabled = NO;
    [controlsMenu addItem:h.playPauseItem];

    NSString *rightKey = [NSString stringWithFormat:@"%C", static_cast<unichar>(NSRightArrowFunctionKey)];
    NSString *leftKey = [NSString stringWithFormat:@"%C", static_cast<unichar>(NSLeftArrowFunctionKey)];
    NSString *upKey = [NSString stringWithFormat:@"%C", static_cast<unichar>(NSUpArrowFunctionKey)];
    NSString *downKey = [NSString stringWithFormat:@"%C", static_cast<unichar>(NSDownArrowFunctionKey)];

    h.nextItem = amuseic_action_item(@"Next", @"next_track", rightKey, NSEventModifierFlagCommand, @"forward.fill");
    h.nextItem.enabled = NO;
    [controlsMenu addItem:h.nextItem];

    h.prevItem = amuseic_action_item(@"Previous", @"prev_track", leftKey, NSEventModifierFlagCommand, @"backward.fill");
    h.prevItem.enabled = NO;
    [controlsMenu addItem:h.prevItem];

    [controlsMenu addItem:[NSMenuItem separatorItem]];

    [controlsMenu addItem:amuseic_action_item(@"Increase Volume", @"volume_up", upKey, NSEventModifierFlagCommand, @"speaker.wave.3.fill")];
    [controlsMenu addItem:amuseic_action_item(@"Decrease Volume", @"volume_down", downKey, NSEventModifierFlagCommand, @"speaker.wave.1.fill")];

    h.muteItem = amuseic_action_item(@"Mute", @"toggle_mute", @"m", NSEventModifierFlagCommand | NSEventModifierFlagOption, @"speaker.slash.fill");
    [controlsMenu addItem:h.muteItem];

    [controlsMenu addItem:[NSMenuItem separatorItem]];

    h.shuffleItem = amuseic_action_item(@"Shuffle", @"toggle_shuffle", @"s", NSEventModifierFlagCommand | NSEventModifierFlagShift, @"shuffle");
    [controlsMenu addItem:h.shuffleItem];

    h.repeatItem = amuseic_action_item(@"Repeat: Off", @"cycle_repeat", @"r", NSEventModifierFlagCommand | NSEventModifierFlagShift, @"repeat");
    [controlsMenu addItem:h.repeatItem];

    h.autoplayItem = amuseic_action_item(@"Autoplay", @"toggle_autoplay", @"", 0, @"infinity");
    [controlsMenu addItem:h.autoplayItem];

    controlsMenuItem.submenu = controlsMenu;
    [mainMenu addItem:controlsMenuItem];

    NSMenuItem *accountMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *accountMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"Account"]);
    accountMenu.autoenablesItems = NO;

    h.accountHeaderItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] initWithTitle:@"Not Signed In" action:nil keyEquivalent:@""]);
    h.accountHeaderItem.enabled = NO;
    h.accountHeaderItem.image = amuseic_sf_symbol(@"person.crop.circle");
    [accountMenu addItem:h.accountHeaderItem];

    h.accountAuthItem = amuseic_action_item(@"Sign In…", @"toggle_auth", @"", 0, @"person.badge.key");
    [accountMenu addItem:h.accountAuthItem];

    [accountMenu addItem:[NSMenuItem separatorItem]];
    [accountMenu addItem:amuseic_action_item(@"Authorizations…", @"open_account_settings", @"", 0, @"lock.shield")];
    [accountMenu addItem:amuseic_action_item(@"Manage Devices…", @"open_manage_devices", @"", 0, @"laptopcomputer.and.iphone")];
    [accountMenu addItem:[NSMenuItem separatorItem]];
    [accountMenu addItem:amuseic_action_item(@"Region & Language…", @"open_locale", @"", 0, @"globe")];

    accountMenuItem.submenu = accountMenu;
    [mainMenu addItem:accountMenuItem];

    NSMenuItem *windowMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *windowMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"Window"]);

    [windowMenu addItem:amuseic_responder_item(@"Minimize", @selector(performMiniaturize:), @"m", NSEventModifierFlagCommand, @"minus.square")];
    [windowMenu addItem:amuseic_responder_item(@"Zoom", @selector(performZoom:), @"", 0, @"plus.square")];
    h.winMiniPlayerItem = amuseic_action_item(@"MiniPlayer", @"toggle_miniplayer", @"", 0, @"pip");
    [windowMenu addItem:h.winMiniPlayerItem];
    [windowMenu addItem:[NSMenuItem separatorItem]];
    NSMenuItem *frontItem = amuseic_responder_item(@"Bring All to Front", @selector(arrangeInFront:), @"", 0, @"macwindow.on.rectangle");
    frontItem.target = NSApp;
    [windowMenu addItem:frontItem];

    windowMenuItem.submenu = windowMenu;
    [mainMenu addItem:windowMenuItem];
    [NSApp setWindowsMenu:windowMenu];

    NSMenuItem *helpMenuItem = AMUSEIC_AUTORELEASE([[NSMenuItem alloc] init]);
    NSMenu *helpMenu = AMUSEIC_AUTORELEASE([[NSMenu alloc] initWithTitle:@"Help"]);
    helpMenu.autoenablesItems = NO;

    [helpMenu addItem:amuseic_action_item(@"Keyboard Shortcuts", @"open_shortcuts", @"", 0, @"keyboard")];
    [helpMenu addItem:amuseic_action_item(@"Settings & Diagnostics", @"open_settings", @"", 0, @"wrench.and.screwdriver")];

    helpMenuItem.submenu = helpMenu;
    [mainMenu addItem:helpMenuItem];
    [NSApp setHelpMenu:helpMenu];

    [NSApp setMainMenu:mainMenu];
}

static NSImage *amuseic_rounded_mask_image(CGFloat radius) {
    const CGFloat edge = radius * 2.0 + 1.0;
    NSImage *mask = [NSImage imageWithSize:NSMakeSize(edge, edge)
                                   flipped:NO
                            drawingHandler:^BOOL(NSRect dstRect) {
        [[NSColor blackColor] setFill];
        NSBezierPath *path = [NSBezierPath bezierPathWithRoundedRect:dstRect xRadius:radius yRadius:radius];
        [path fill];
        return YES;
    }];
    mask.capInsets = NSEdgeInsetsMake(radius, radius, radius, radius);
    mask.resizingMode = NSImageResizingModeStretch;
    return mask;
}

static void amuseic_apply_miniplayer_vibrancy(NSWindow *nsWin, NSView *qtView, bool darkMode) {
    if (!nsWin || !qtView) {
        return;
    }
    nsWin.opaque = NO;
    nsWin.backgroundColor = [NSColor clearColor];
    nsWin.hasShadow = YES;
    nsWin.level = NSFloatingWindowLevel;
    nsWin.movableByWindowBackground = NO;
    nsWin.collectionBehavior = (nsWin.collectionBehavior & ~NSWindowCollectionBehaviorMoveToActiveSpace)
                             | NSWindowCollectionBehaviorCanJoinAllSpaces
                             | NSWindowCollectionBehaviorFullScreenAuxiliary;

    if (@available(macOS 10.14, *)) {
        nsWin.appearance = [NSAppearance appearanceNamed:(darkMode ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua)];
    }

    qtView.wantsLayer = YES;
    if (qtView.layer) {
        qtView.layer.opaque = NO;
        qtView.layer.backgroundColor = [[NSColor clearColor] CGColor];
        qtView.layer.cornerRadius = 18.0;
        qtView.layer.masksToBounds = YES;
    }

    NSView *container = [qtView superview];
    if (!container) {
        return;
    }

    NSVisualEffectView *effectView = nil;
    for (NSView *sub in container.subviews) {
        if ([sub isKindOfClass:[NSVisualEffectView class]] && [sub.identifier isEqualToString:kAmuseicMiniVibrancyId]) {
            effectView = static_cast<NSVisualEffectView *>(sub);
            break;
        }
    }
    if (!effectView) {
        effectView = AMUSEIC_AUTORELEASE([[NSVisualEffectView alloc] initWithFrame:qtView.frame]);
        effectView.identifier = kAmuseicMiniVibrancyId;
        effectView.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        effectView.blendingMode = NSVisualEffectBlendingModeBehindWindow;
        effectView.state = NSVisualEffectStateActive;
        if (@available(macOS 10.14, *)) {
            effectView.material = NSVisualEffectMaterialPopover;
        } else {
            effectView.material = NSVisualEffectMaterialSidebar;
        }
        effectView.maskImage = amuseic_rounded_mask_image(18.0);
        effectView.wantsLayer = YES;
        effectView.layer.cornerRadius = 18.0;
        effectView.layer.masksToBounds = YES;
        [container addSubview:effectView positioned:NSWindowBelow relativeTo:qtView];
    } else {
        effectView.frame = qtView.frame;
    }
    if (@available(macOS 10.14, *)) {
        effectView.appearance = [NSAppearance appearanceNamed:(darkMode ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua)];
    }
    [nsWin invalidateShadow];
}
#endif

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
}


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

class AmuseicSwipeBackFilter : public QObject {
public:
    explicit AmuseicSwipeBackFilter(QQuickWindow *win)
        : QObject(win), m_window(win) {}

protected:
    bool eventFilter(QObject *obj, QEvent *ev) override {
        if (!m_window || obj != m_window.data() || ev->type() != QEvent::Wheel) {
            return false;
        }
        auto *we = static_cast<QWheelEvent *>(ev);
        const Qt::ScrollPhase phase = we->phase();
        if (phase == Qt::NoScrollPhase) {
            return false;
        }

        if (phase == Qt::ScrollMomentum) {
            if (m_state == State::SwipeLocked) {
                const qreal finalOffset = m_swipeOffset;
                m_state = State::Idle;
                m_accumX = 0.0;
                m_accumY = 0.0;
                m_swipeOffset = 0.0;
                m_absorbMomentum = true;
                invokeQml(2, finalOffset);
                we->accept();
                return true;
            }
            if (m_absorbMomentum) {
                we->accept();
                return true;
            }
            return false;
        }

        if (phase == Qt::ScrollBegin) {
            m_absorbMomentum = false;
            m_accumX = 0.0;
            m_accumY = 0.0;
            m_swipeOffset = 0.0;
            const bool enabled = m_window->property("amuseicSwipeBackEnabled").toBool();
            const qreal minX = m_window->property("amuseicSwipeMinX").toReal();
            if (!enabled || we->position().x() < minX) {
                m_state = State::ScrollLocked;
                return false;
            }
            if (amuseic_item_can_scroll_left(m_window->contentItem(), we->position())) {
                m_state = State::ScrollLocked;
                return false;
            }
            m_state = State::Pending;
            return false;
        }

        if (phase == Qt::ScrollUpdate) {
            if (m_state == State::ScrollLocked || m_state == State::Idle) {
                return false;
            }
            const QPoint pd = we->pixelDelta();
            const qreal dx = pd.x();
            const qreal dy = pd.y();

            if (m_state == State::Pending) {
                m_accumX += dx;
                m_accumY += dy;
                const qreal ax = std::abs(m_accumX);
                const qreal ay = std::abs(m_accumY);
                if (ay >= 6.0 || m_accumX <= -6.0) {
                    m_state = State::ScrollLocked;
                    return false;
                }
                if (m_accumX >= 10.0 && ax > ay * 2.0) {
                    m_state = State::SwipeLocked;
                    m_swipeOffset = std::max<qreal>(0.0, m_accumX - 10.0);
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

        if (phase == Qt::ScrollEnd) {
            const bool wasSwipe = (m_state == State::SwipeLocked);
            const qreal finalOffset = m_swipeOffset;
            m_state = State::Idle;
            m_accumX = 0.0;
            m_accumY = 0.0;
            m_swipeOffset = 0.0;
            if (wasSwipe) {
                m_absorbMomentum = true;
                invokeQml(2, finalOffset);
                we->accept();
                return true;
            }
            m_absorbMomentum = false;
            return false;
        }

        return false;
    }

private:
    enum class State { Idle, Pending, SwipeLocked, ScrollLocked };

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

    QPointer<QQuickWindow> m_window;
    State m_state = State::Idle;
    bool m_absorbMomentum = false;
    qreal m_accumX = 0.0;
    qreal m_accumY = 0.0;
    qreal m_swipeOffset = 0.0;
};

void amuseic_configure_macos_windows() {
    amuseic_apply_app_metadata();

#ifdef __APPLE__
    // Headless runs (QT_QPA_PLATFORM=offscreen) have no NSView behind winId().
    if (QGuiApplication::platformName() != QLatin1String("cocoa")) {
        return;
    }
    @autoreleasepool {
    amuseic_build_macos_menu_bar();

    for (QWindow *win : QGuiApplication::topLevelWindows()) {
        if (!win) {
            continue;
        }
        WId wid = win->winId();
        if (!wid) {
            continue;
        }
        NSView *view = reinterpret_cast<NSView *>(wid);
        NSWindow *nsWin = [view window];
        if (!nsWin) {
            continue;
        }
        const bool isAudioMiniPlayer = (win->objectName() == QStringLiteral("amuseicMiniPlayerWindow")
            || win->title() == QStringLiteral("AMuseic MiniPlayer")
            || win->title() == QStringLiteral("Amuseic MiniPlayer"));
        const bool isContextPopup = (win->objectName() == QStringLiteral("amuseicMiniContextWindow"))
            || ((win->flags() & Qt::Popup) == Qt::Popup);
        const bool isFloatingFrameless = !isAudioMiniPlayer && !isContextPopup
            && (win->flags() & Qt::WindowStaysOnTopHint)
            && (win->flags() & Qt::FramelessWindowHint);
        if (isAudioMiniPlayer) {
            const QVariant darkProp = win->property("amuseicDarkAppearance");
            const bool darkMode = darkProp.isValid() ? darkProp.toBool() : true;
            amuseic_apply_miniplayer_vibrancy(nsWin, view, darkMode);
            continue;
        }
        if (isContextPopup) {
            // Context menu renders its own soft RectShadow; disable native NSWindow shadow
            // so WindowServer does not draw a dark contour halo around the alpha shadow edges.
            nsWin.opaque = NO;
            nsWin.backgroundColor = [NSColor clearColor];
            nsWin.hasShadow = NO;
            nsWin.level = NSPopUpMenuWindowLevel;
            nsWin.collectionBehavior = (nsWin.collectionBehavior & ~NSWindowCollectionBehaviorMoveToActiveSpace)
                                     | NSWindowCollectionBehaviorCanJoinAllSpaces
                                     | NSWindowCollectionBehaviorFullScreenAuxiliary;
            view.wantsLayer = YES;
            if (view.layer) {
                view.layer.opaque = NO;
                view.layer.backgroundColor = [[NSColor clearColor] CGColor];
                view.layer.cornerRadius = 0.0;
                view.layer.masksToBounds = NO;
            }
            continue;
        }
        if (isFloatingFrameless) {
            nsWin.opaque = NO;
            nsWin.backgroundColor = [NSColor clearColor];
            nsWin.hasShadow = YES;
            nsWin.level = NSFloatingWindowLevel;
            nsWin.movableByWindowBackground = NO;
            nsWin.collectionBehavior = (nsWin.collectionBehavior & ~NSWindowCollectionBehaviorMoveToActiveSpace)
                                     | NSWindowCollectionBehaviorCanJoinAllSpaces
                                     | NSWindowCollectionBehaviorFullScreenAuxiliary;
            view.wantsLayer = YES;
            if (view.layer) {
                view.layer.opaque = NO;
                view.layer.backgroundColor = [[NSColor clearColor] CGColor];
                view.layer.cornerRadius = 16.0;
                view.layer.masksToBounds = YES;
            }
            continue;
        }
        if (auto *qwin = qobject_cast<QQuickWindow *>(win)) {
            if (!qwin->property("_amuseicSwipeFilterInstalled").toBool()) {
                qwin->setProperty("_amuseicSwipeFilterInstalled", true);
                qwin->installEventFilter(new AmuseicSwipeBackFilter(qwin));
            }
        }

        nsWin.opaque = YES;
        nsWin.level = NSNormalWindowLevel;
        if (view.layer) {
            view.layer.cornerRadius = 0.0;
        }
        nsWin.styleMask |= NSWindowStyleMaskFullSizeContentView;
        nsWin.titlebarAppearsTransparent = YES;
        nsWin.titleVisibility = NSWindowTitleHidden;
        nsWin.movableByWindowBackground = NO;
        if (@available(macOS 11.0, *)) {
            nsWin.titlebarSeparatorStyle = NSTitlebarSeparatorStyleNone;
            const BOOL isFullScreen = (nsWin.styleMask & NSWindowStyleMaskFullScreen) != 0;
            win->setProperty("nativeMacFullScreen", static_cast<bool>(isFullScreen));
            if (isFullScreen) {
                nsWin.toolbar = nil;
            } else {
                if (!nsWin.toolbar) {
                    NSToolbar *tb = AMUSEIC_AUTORELEASE([[NSToolbar alloc] initWithIdentifier:@"AmuseicUnifiedTitlebar"]);
                    nsWin.toolbar = tb;
                }
                nsWin.toolbarStyle = NSWindowToolbarStyleUnified;
            }
            if (!win->property("_amuseicFsToolbarObserver").toBool()) {
                win->setProperty("_amuseicFsToolbarObserver", true);
                NSNotificationCenter *nc = [NSNotificationCenter defaultCenter];
                QPointer<QWindow> safeWin(win);
                id<NSObject> enterObs = [nc addObserverForName:NSWindowWillEnterFullScreenNotification
                                object:nsWin
                                 queue:nil
                            usingBlock:^(NSNotification *note) {
                                NSWindow *w = note.object;
                                if (w) {
                                    w.toolbar = nil;
                                }
                                if (safeWin) {
                                    safeWin->setProperty("nativeMacFullScreen", true);
                                }
                            }];
                id<NSObject> willExitObs = [nc addObserverForName:NSWindowWillExitFullScreenNotification
                                object:nsWin
                                 queue:nil
                            usingBlock:^(NSNotification *note) {
                                Q_UNUSED(note);
                                if (safeWin) {
                                    safeWin->setProperty("nativeMacFullScreen", false);
                                }
                            }];
                id<NSObject> exitObs = [nc addObserverForName:NSWindowDidExitFullScreenNotification
                                object:nsWin
                                 queue:nil
                            usingBlock:^(NSNotification *note) {
                                NSWindow *w = note.object;
                                if (w) {
                                    if (!w.toolbar) {
                                        NSToolbar *tb = AMUSEIC_AUTORELEASE([[NSToolbar alloc] initWithIdentifier:@"AmuseicUnifiedTitlebar"]);
                                        w.toolbar = tb;
                                    }
                                    w.toolbarStyle = NSWindowToolbarStyleUnified;
                                    w.titlebarSeparatorStyle = NSTitlebarSeparatorStyleNone;
                                }
                                if (safeWin) {
                                    safeWin->setProperty("nativeMacFullScreen", false);
                                }
                            }];
#if !__has_feature(objc_arc)
                if (enterObs) [enterObs retain];
                if (willExitObs) [willExitObs retain];
                if (exitObs) [exitObs retain];
#endif
                QObject::connect(win, &QObject::destroyed, [enterObs, willExitObs, exitObs]() {
                    @autoreleasepool {
                        NSNotificationCenter *center = [NSNotificationCenter defaultCenter];
                        if (enterObs) {
                            [center removeObserver:enterObs];
#if !__has_feature(objc_arc)
                            [enterObs release];
#endif
                        }
                        if (willExitObs) {
                            [center removeObserver:willExitObs];
#if !__has_feature(objc_arc)
                            [willExitObs release];
#endif
                        }
                        if (exitObs) {
                            [center removeObserver:exitObs];
#if !__has_feature(objc_arc)
                            [exitObs release];
#endif
                        }
                    }
                });
            }
        }
    }
    }
#endif
}

void amuseic_set_keep_awake(bool enabled) {
    static IOPMAssertionID assertionId = kIOPMNullAssertionID;

    if (enabled && assertionId == kIOPMNullAssertionID) {
        const IOReturn result = IOPMAssertionCreateWithName(
            kIOPMAssertionTypeNoDisplaySleep,
            kIOPMAssertionLevelOn,
            CFSTR("AMuseic lyrics are open"),
            &assertionId
        );
        if (result != kIOReturnSuccess) {
            qWarning() << "Unable to prevent sleep while lyrics are open:" << result;
        }
    } else if (!enabled && assertionId != kIOPMNullAssertionID) {
        const IOReturn result = IOPMAssertionRelease(assertionId);
        if (result == kIOReturnSuccess) {
            assertionId = kIOPMNullAssertionID;
        } else {
            qWarning() << "Unable to release lyrics sleep assertion:" << result;
        }
    }
}

void amuseic_set_cast_keep_awake(bool enabled) {
    static IOPMAssertionID castAssertionId = kIOPMNullAssertionID;
    static id<NSObject> castActivity = nil;

    @autoreleasepool {
        if (enabled) {
            if (castAssertionId == kIOPMNullAssertionID) {
                IOPMAssertionCreateWithName(
                    kIOPMAssertionTypePreventUserIdleSystemSleep,
                    kIOPMAssertionLevelOn,
                    CFSTR("AMuseic Cast TV visuals"),
                    &castAssertionId
                );
            }
            if (castActivity == nil) {
                const NSActivityOptions opts = NSActivityUserInitiated | NSActivityLatencyCritical;
                castActivity = [[NSProcessInfo processInfo]
                    beginActivityWithOptions:opts
                                      reason:@"AMuseic Cast TV offscreen rendering"];
#if !__has_feature(objc_arc)
                [castActivity retain];
#endif
            }
        } else {
            if (castAssertionId != kIOPMNullAssertionID) {
                if (IOPMAssertionRelease(castAssertionId) == kIOReturnSuccess) {
                    castAssertionId = kIOPMNullAssertionID;
                }
            }
            if (castActivity != nil) {
                [[NSProcessInfo processInfo] endActivity:castActivity];
#if !__has_feature(objc_arc)
                [castActivity release];
#endif
                castActivity = nil;
            }
        }
    }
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
#ifdef __APPLE__
    @autoreleasepool {
    amuseic_build_macos_menu_bar();
    AmuseicMenuHandles &h = amuseic_menu_handles();

    h.favoriteItem.enabled = has_track;
    h.favoriteItem.title = track_is_favorited ? @"Unfavorite" : @"Favorite";
    h.favoriteItem.image = amuseic_sf_symbol(track_is_favorited ? @"heart.fill" : @"heart");

    h.addToLibraryItem.enabled = has_track;
    h.goToAlbumItem.enabled = has_track && has_album;
    h.goToArtistItem.enabled = has_track && has_artist;

    h.lyricsItem.title = lyrics_open ? @"Hide Lyrics" : @"Show Lyrics";
    h.lyricsItem.state = lyrics_open ? NSControlStateValueOn : NSControlStateValueOff;

    h.queueItem.title = queue_open ? @"Hide Up Next" : @"Show Up Next";
    h.queueItem.state = queue_open ? NSControlStateValueOn : NSControlStateValueOff;

    h.miniPlayerItem.state = miniplayer_open ? NSControlStateValueOn : NSControlStateValueOff;
    h.winMiniPlayerItem.state = miniplayer_open ? NSControlStateValueOn : NSControlStateValueOff;
    h.fullScreenItem.enabled = has_track;

    h.backItem.enabled = can_go_back;
    h.forwardItem.enabled = can_go_forward;

    h.playPauseItem.enabled = has_track;
    h.playPauseItem.title = is_playing ? @"Pause" : @"Play";
    h.playPauseItem.image = amuseic_sf_symbol(is_playing ? @"pause.fill" : @"play.fill");

    h.nextItem.enabled = has_track;
    h.prevItem.enabled = has_track;

    h.muteItem.state = is_muted ? NSControlStateValueOn : NSControlStateValueOff;
    h.shuffleItem.state = is_shuffled ? NSControlStateValueOn : NSControlStateValueOff;

    if (repeat_mode == 1) {
        h.repeatItem.title = @"Repeat: All";
        h.repeatItem.state = NSControlStateValueOn;
        h.repeatItem.image = amuseic_sf_symbol(@"repeat");
    } else if (repeat_mode == 2) {
        h.repeatItem.title = @"Repeat: One";
        h.repeatItem.state = NSControlStateValueOn;
        h.repeatItem.image = amuseic_sf_symbol(@"repeat.1");
    } else {
        h.repeatItem.title = @"Repeat: Off";
        h.repeatItem.state = NSControlStateValueOff;
        h.repeatItem.image = amuseic_sf_symbol(@"repeat");
    }

    h.autoplayItem.state = autoplay_enabled ? NSControlStateValueOn : NSControlStateValueOff;

    if (is_authenticated) {
        NSString *name = user_display_name.trimmed().isEmpty()
            ? @"Signed In"
            : [NSString stringWithUTF8String:user_display_name.toUtf8().constData()];
        h.accountHeaderItem.title = name;
        h.accountHeaderItem.image = amuseic_sf_symbol(@"person.crop.circle.fill");
        h.accountAuthItem.title = @"Sign Out";
        h.accountAuthItem.image = amuseic_sf_symbol(@"rectangle.portrait.and.arrow.right");
    } else {
        h.accountHeaderItem.title = @"Not Signed In";
        h.accountHeaderItem.image = amuseic_sf_symbol(@"person.crop.circle");
        h.accountAuthItem.title = @"Sign In…";
        h.accountAuthItem.image = amuseic_sf_symbol(@"person.badge.key");
    }
    }
#else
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
#endif
}

QString amuseic_preferred_language() {
#ifdef __APPLE__
    @autoreleasepool {
        NSArray<NSString *> *langs = [NSLocale preferredLanguages];
        if (langs.count > 0 && langs[0].length > 0) {
            return QString::fromUtf8([langs[0] UTF8String]);
        }
    }
#endif
    return QString();
}
