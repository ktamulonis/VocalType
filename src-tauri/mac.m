#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <ApplicationServices/ApplicationServices.h>

bool trusted(bool prompt) {
    if (!prompt) return AXIsProcessTrusted();
    return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)@{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES});
}
bool microphone(bool prompt) {
    AVAuthorizationStatus s = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    if (prompt && s == AVAuthorizationStatusNotDetermined)
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL granted){ (void)granted; }];
    return s == AVAuthorizationStatusAuthorized;
}
static id attr(id obj, NSString *key) {
    CFTypeRef v = NULL;
    if (!obj || AXUIElementCopyAttributeValue((__bridge AXUIElementRef)obj, (__bridge CFStringRef)key, &v)) return nil;
    return CFBridgingRelease(v);
}
#import "terminal.h"
// Diagnostic codes only. Never retain field contents or AppleScript error text.
static int failure;
// Limit Chrome to ordinary web controls. Never target browser UI.
static id chromeDocument(id field) {
    if (IsSecureEventInputEnabled() || !CGPreflightPostEventAccess() ||
        ![attr(field,@"AXFocused") isEqual:@YES] ||
        [attr(field,@"AXProtectedContent") boolValue]) return nil;
    CFTypeRef sub = NULL;
    AXError status = AXUIElementCopyAttributeValue((__bridge AXUIElementRef)field,kAXSubroleAttribute,&sub);
    if (sub) { CFRelease(sub); return nil; }
    if (status != kAXErrorAttributeUnsupported && status != kAXErrorNoValue) return nil;
    Boolean writable = false;
    if (AXUIElementIsAttributeSettable((__bridge AXUIElementRef)field,kAXValueAttribute,&writable) || !writable) return nil;
    id node = field;
    for (int i=0; node && i<32; ++i) {
        node = attr(node,@"AXParent");
        if ([attr(node,@"AXRole") isEqual:@"AXWebArea"]) return node;
    }
    return nil;
}
static NSArray *snapshot(void) {
    failure = 6;
    if (!trusted(false)) return nil;
    failure = 7;
    NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
    BOOL terminal = [app.bundleIdentifier isEqual:@"com.apple.Terminal"];
    BOOL chrome = [app.bundleIdentifier isEqual:@"com.google.Chrome"];
    if (!chrome && !terminal && ![app.bundleIdentifier isEqual:@"com.apple.TextEdit"]) return nil;
    id ax = CFBridgingRelease(AXUIElementCreateApplication(app.processIdentifier));
    AXUIElementSetMessagingTimeout((__bridge AXUIElementRef)ax, 0.15);
    if (chrome) {
        failure = 11;
        AXUIElementSetAttributeValue((__bridge AXUIElementRef)ax,CFSTR("AXManualAccessibility"),kCFBooleanTrue);
    }
    id field = attr(ax, @"AXFocusedUIElement");
    NSString *role = attr(field,@"AXRole");
    id window = attr(ax, @"AXFocusedWindow");
    if (!window || ![window isEqual:attr(field,@"AXWindow")] ||
        !([role isEqual:@"AXTextArea"] || (chrome && [role isEqual:@"AXTextField"]))) return nil;
    NSNumber *enabled = attr(field,@"AXEnabled");
    // Terminal exposes AXFocused but omits AXEnabled on its text area.
    if (enabled && ![enabled isEqual:@YES]) return nil;
    if (terminal) {
        if (![attr(field,@"AXFocused") isEqual:@YES]) return nil;
        failure = 8;
        if (IsSecureEventInputEnabled() || !CGPreflightPostEventAccess()) return nil;
        NSArray *identity = terminalIdentity(&failure);
        if (!identity || !app.active || ![field isEqual:attr(ax,@"AXFocusedUIElement")] ||
            ![window isEqual:attr(ax,@"AXFocusedWindow")]) return nil;
        return @[field, window, @(app.processIdentifier), identity];
    }
    if (!enabled) return nil;
    id document = chrome ? chromeDocument(field) : nil;
    if (chrome && !document) return nil;
    Boolean writable = false;
    if (AXUIElementIsAttributeSettable((__bridge AXUIElementRef)field, kAXSelectedTextAttribute, &writable) || !writable) return nil;
    id value = attr(field,@"AXSelectedTextRange");
    CFRange range;
    if (!value || CFGetTypeID((__bridge CFTypeRef)value)!=AXValueGetTypeID() ||
        !AXValueGetValue((__bridge AXValueRef)value,kAXValueCFRangeType,&range)) return nil;
    NSNumber *count = attr(field,@"AXNumberOfCharacters");
    if (!count || range.location<0 || range.length<0 || range.location>count.integerValue-range.length) return nil;
    NSArray *selection = @[field, window, @(app.processIdentifier), @(range.location), @(range.length), count];
    if (!chrome) return selection;
    if (!app.active || ![field isEqual:attr(ax,@"AXFocusedUIElement")]) return nil;
    return [selection arrayByAddingObject:document];
}
// Only the serialized session worker accesses target.
static NSArray *target;
int diagnose(void) {
    @autoreleasepool {
        NSArray *first = snapshot();
        if (!first) return failure;
        return [first isEqual:snapshot()] ? (first.count == 7 ? 12 : first.count == 4 ? 2 : 1) : 0;
    }
}
bool capture(void) {
    @autoreleasepool { target = snapshot(); return target != nil; }
}
// Post only Unicode key events to the captured PID. Never generate Return.
// A terminal cannot acknowledge delivery, so the caller retains recovery text.
static int typeLine(NSArray *saved, NSString *text) {
    if (!text.length || text.length > 4096 ||
        [text rangeOfCharacterFromSet:NSCharacterSet.controlCharacterSet].location != NSNotFound ||
        [text rangeOfCharacterFromSet:NSCharacterSet.newlineCharacterSet].location != NSNotFound) return 0;
    pid_t pid = [saved[2] intValue];
    BOOL chrome = saved.count == 7;
    NSUInteger pos = 0;
    while (pos < text.length) {
        NSUInteger n = MIN(20, text.length-pos);
        if (CFStringIsSurrogateHighCharacter([text characterAtIndex:pos+n-1])) n--;
        if (!n || ![saved isEqual:snapshot()] || IsSecureEventInputEnabled()) return pos ? 3 : 0;
        UniChar chars[20];
        [text getCharacters:chars range:NSMakeRange(pos,n)];
        CGEventRef down = CGEventCreateKeyboardEvent(NULL, 0, true);
        CGEventRef up = CGEventCreateKeyboardEvent(NULL, 0, false);
        if (!down || !up) {
            if (down) CFRelease(down);
            if (up) CFRelease(up);
            return pos ? 3 : 0;
        }
        CGEventSetFlags(down, 0);
        CGEventSetFlags(up, 0);
        CGEventKeyboardSetUnicodeString(down,n,chars);
        CGEventKeyboardSetUnicodeString(up,n,chars);
        CGEventPostToPid(pid,down);
        CGEventPostToPid(pid,up);
        CFRelease(down);
        CFRelease(up);
        if (chrome) {
            // Chrome applies keyboard events asynchronously. Never repeat an
            // event. Continue only after the expected selection change.
            NSMutableArray *expected = [saved mutableCopy];
            expected[3] = @([saved[3] integerValue] + n);
            expected[4] = @0;
            expected[5] = @([saved[5] integerValue] - [saved[4] integerValue] + n);
            BOOL confirmed = NO;
            for (int i=0;i<12;i++) {
                [NSThread sleepForTimeInterval:0.01];
                NSArray *current = snapshot();
                if ([expected isEqual:current]) { confirmed = YES; break; }
                if (![saved isEqual:current]) return 3;
            }
            if (!confirmed) return 3;
            saved = expected;
        }
        pos += n;
    }
    return chrome ? 12 : 2;
}
int commit_text(const char *utf8) {
    @autoreleasepool {
        NSArray *saved = target;
        target = nil;
        if (!utf8 || !saved) return failure;
        NSString *text = [NSString stringWithUTF8String:utf8];
        if (saved.count == 4 || saved.count == 7) return typeLine(saved,text);
        if (!text || ![saved isEqual:snapshot()]) return 0;
        return AXUIElementSetAttributeValue((__bridge AXUIElementRef)saved[0], kAXSelectedTextAttribute, (__bridge CFStringRef)text)==kAXErrorSuccess ? 1 : 3;
    }
}
static NSPanel *draftPanel;
static NSTextField *draftLabel;
void show_draft(const char *utf8) {
    NSString *text = [NSString stringWithUTF8String:utf8];
    dispatch_async(dispatch_get_main_queue(), ^{
        if (!draftPanel) {
            draftPanel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,460,44) styleMask:NSWindowStyleMaskNonactivatingPanel|NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
            draftPanel.level = NSFloatingWindowLevel;
            draftPanel.hidesOnDeactivate = NO;
            draftPanel.ignoresMouseEvents = YES;
            draftPanel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
            draftLabel = [NSTextField labelWithString:@""];
            draftLabel.frame = NSMakeRect(14,11,432,22);
            draftLabel.lineBreakMode = NSLineBreakByTruncatingHead;
            draftLabel.font = [NSFont systemFontOfSize:15];
            [draftPanel.contentView addSubview:draftLabel];
        }
        draftLabel.stringValue = text;
        NSRect f = NSScreen.mainScreen.visibleFrame;
        [draftPanel setFrameOrigin:NSMakePoint(NSMidX(f)-230,NSMinY(f)+94)];
        [draftPanel orderFrontRegardless];
    });
}
void indicator(int level) {
    dispatch_async(dispatch_get_main_queue(), ^{
        static NSPanel *panel;
        static NSTextField *label;
        if (!panel) {
            panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,220,42)
              styleMask:NSWindowStyleMaskNonactivatingPanel|NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
            panel.level = NSFloatingWindowLevel;
            panel.hidesOnDeactivate = NO;
            panel.ignoresMouseEvents = YES;
            panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
            panel.backgroundColor = [NSColor colorWithRed:.06 green:.14 blue:.16 alpha:.96];
            label = [NSTextField labelWithString:@""];
            label.frame = NSMakeRect(12,10,196,22);
            label.textColor = NSColor.whiteColor;
            label.font = [NSFont monospacedSystemFontOfSize:14 weight:NSFontWeightMedium];
            [panel.contentView addSubview:label];
        }
        if (level < 0) { [draftPanel orderOut:nil]; draftLabel.stringValue = @""; }
        if (level == -1) { [panel orderOut:nil]; return; }
        label.stringValue = level == -3 ? @"  Cleaning up…" : level < 0 ? @"  Transcribing…" :
            [@"● Listening  " stringByAppendingString:[@"▮▮▮▮▮▮▮▮" substringToIndex:level]];
        if (!panel.visible) {
            NSRect f = NSScreen.mainScreen.visibleFrame;
            [panel setFrameOrigin:NSMakePoint(NSMidX(f)-110,NSMinY(f)+48)];
            [panel orderFrontRegardless];
        }
    });
}
bool copy_result(const char *utf8) {
    NSString *text = [NSString stringWithUTF8String:utf8];
    if (!text.length) return false;
    NSPasteboard *board = NSPasteboard.generalPasteboard;
    [board clearContents];
    return [board setString:text forType:NSPasteboardTypeString];
}

// Show only the reason for recovery, never the transcript.
void notice(const char *message) {
    NSString *reason = [NSString stringWithUTF8String:message];
    dispatch_async(dispatch_get_main_queue(), ^{
        NSPanel *panel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,410,86)
            styleMask:NSWindowStyleMaskNonactivatingPanel|NSWindowStyleMaskBorderless
            backing:NSBackingStoreBuffered defer:NO];
        panel.level = NSFloatingWindowLevel;
        panel.hidesOnDeactivate = NO;
        panel.ignoresMouseEvents = YES;
        panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
        NSTextField *label = [NSTextField wrappingLabelWithString:
            [@"VT · Direct typing unavailable\n" stringByAppendingString:reason]];
        label.frame = NSMakeRect(14,8,382,68);
        [panel.contentView addSubview:label];
        NSRect f = NSScreen.mainScreen.visibleFrame;
        [panel setFrameOrigin:NSMakePoint(NSMidX(f)-205,NSMinY(f)+100)];
        [panel orderFrontRegardless];
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 5*NSEC_PER_SEC),dispatch_get_main_queue(), ^{
            [panel orderOut:nil];
        });
    });
}

void open_accessibility(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        trusted(true);
        [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:
            @"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"]];
    });
}
