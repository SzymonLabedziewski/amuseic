#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#include <stdbool.h>
#include <stdint.h>

// Matches NX_KEYTYPE_* in <IOKit/hidsystem/ev_keymap.h>; Rust maps these to OsMediaCommand.
enum { kKeyPlay = 16, kKeyNext = 17, kKeyPrevious = 18 };
// NX_SUBTYPE_AUX_CONTROL_BUTTONS: the system-defined subtype carrying media keys.
enum { kAuxControlButtons = 8 };

typedef void (*amuseic_media_key_fn)(void *ctx, int32_t key);
typedef bool (*amuseic_keep_running_fn)(void *ctx);

typedef struct {
    void *ctx;
    amuseic_media_key_fn on_key;
    CFMachPortRef tap;
} TapState;

static CGEventRef amuseic_media_key_callback(CGEventTapProxy proxy, CGEventType type, CGEventRef event, void *user) {
    (void)proxy;
    TapState *state = (TapState *)user;
    // macOS disables taps that are slow or interrupted by secure input; turn it back on.
    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        CGEventTapEnable(state->tap, true);
        return event;
    }
    if ((NSEventType)type != NSEventTypeSystemDefined) {
        return event;
    }
    NSEvent *ns = [NSEvent eventWithCGEvent:event];
    if (ns.subtype != kAuxControlButtons) {
        return event;
    }
    NSInteger data = ns.data1;
    int32_t key = (int32_t)((data & 0xFFFF0000) >> 16);
    if (key != kKeyPlay && key != kKeyNext && key != kKeyPrevious) {
        return event;
    }
    bool key_down = ((data & 0xFF00) >> 8) == 0xA;
    bool repeat = (data & 0x1) != 0;
    if (key_down && !repeat) {
        state->on_key(state->ctx, key);
    }
    // Swallow both down and up so the system never routes the key to the Now Playing app.
    return NULL;
}

// Blocks the calling thread until keep_running returns false. Waits for Accessibility
// permission first (prompting once), since an active event tap cannot be created without it.
// Returns false only when the tap could not be created.
extern "C" bool amuseic_media_key_tap_run(void *ctx, amuseic_media_key_fn on_key, amuseic_keep_running_fn keep_running) {
    @autoreleasepool {
        NSDictionary *opts = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt: @YES};
        bool trusted = AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)opts);
        while (!trusted) {
            if (!keep_running(ctx)) {
                return true;
            }
            [NSThread sleepForTimeInterval:1.0];
            trusted = AXIsProcessTrusted();
        }

        TapState state = {ctx, on_key, NULL};
        state.tap = CGEventTapCreate(kCGSessionEventTap, kCGHeadInsertEventTap, kCGEventTapOptionDefault,
                                     CGEventMaskBit(NSEventTypeSystemDefined), amuseic_media_key_callback, &state);
        if (state.tap == NULL) {
            return false;
        }
        CFRunLoopSourceRef source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, state.tap, 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopDefaultMode);
        CGEventTapEnable(state.tap, true);

        while (keep_running(ctx)) {
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 1.0, false);
        }

        CGEventTapEnable(state.tap, false);
        CFRunLoopRemoveSource(CFRunLoopGetCurrent(), source, kCFRunLoopDefaultMode);
        CFMachPortInvalidate(state.tap);
        CFRelease(source);
        CFRelease(state.tap);
        return true;
    }
}
