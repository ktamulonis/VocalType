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
// Limit browser and Electron insertion to editable web controls.
static id webDocument(id field, BOOL firefox, BOOL code) {
    if (IsSecureEventInputEnabled() || !CGPreflightPostEventAccess() ||
        ![attr(field,@"AXFocused") isEqual:@YES] ||
        [attr(field,@"AXProtectedContent") boolValue]) return nil;
    CFTypeRef sub = NULL;
    AXError status = AXUIElementCopyAttributeValue((__bridge AXUIElementRef)field,kAXSubroleAttribute,&sub);
    if (sub) {
        id role = CFBridgingRelease(sub);
        if (!firefox || ![role isEqual:@"AXApplicationGroup"] ||
            ![attr(field,@"AXRole") isEqual:@"AXTextArea"]) return nil;
    } else if (status != kAXErrorAttributeUnsupported && status != kAXErrorNoValue) return nil;
    if (firefox && ![attr(field,@"AXEditableAncestor") isEqual:field]) return nil;
    // Monaco uses a textarea or EditContext. Never type into xterm's input.
    if (code) {
        NSArray *classes = attr(field,@"AXDOMClassList");
        if (![classes containsObject:@"inputarea"] &&
            ![classes containsObject:@"native-edit-context"]) return nil;
    }
    BOOL editor = NO;
    Boolean writable = false;
    if (AXUIElementIsAttributeSettable((__bridge AXUIElementRef)field,kAXValueAttribute,&writable) || !writable) return nil;
    id node = field;
    for (int i=0; node && i<32; ++i) {
        node = attr(node,@"AXParent");
        if (code && [attr(node,@"AXDOMClassList") containsObject:@"monaco-editor"]) editor = YES;
        if ([attr(node,@"AXRole") isEqual:@"AXWebArea"]) return (!code || editor) ? node : nil;
    }
    return nil;
}
static NSArray *snapshot(void) {
    failure = 6;
    if (!trusted(false)) return nil;
    failure = 7;
    NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
    BOOL terminal = [app.bundleIdentifier isEqual:@"com.apple.Terminal"];
    BOOL studio = [app.bundleIdentifier.lowercaseString isEqual:@"com.roblox.robloxstudio"] ||
        [app.executableURL.lastPathComponent isEqual:@"RobloxStudio"];
    BOOL chrome = [app.bundleIdentifier isEqual:@"com.google.Chrome"];
    BOOL firefox = [app.bundleIdentifier isEqual:@"org.mozilla.firefox"];
    BOOL code = [app.bundleIdentifier isEqual:@"com.microsoft.VSCode"];
    BOOL web = chrome || firefox || code || [app.bundleIdentifier isEqual:@"com.tinyspeck.slackmacgap"];
    BOOL notes = [app.bundleIdentifier isEqual:@"com.apple.Notes"];
    if (!web && !terminal && !studio && !notes &&
        ![app.bundleIdentifier isEqual:@"com.apple.TextEdit"]) return nil;
    id ax = CFBridgingRelease(AXUIElementCreateApplication(app.processIdentifier));
    AXUIElementSetMessagingTimeout((__bridge AXUIElementRef)ax, 0.15);
    if (web || studio || notes) failure = 11;
    if (web && !firefox) {
        AXUIElementSetAttributeValue((__bridge AXUIElementRef)ax,CFSTR("AXManualAccessibility"),kCFBooleanTrue);
    }
    id field = attr(ax, @"AXFocusedUIElement");
    NSString *role = attr(field,@"AXRole");
    id window = attr(ax, @"AXFocusedWindow");
    if (!window || ![window isEqual:attr(field,@"AXWindow")] ||
        !([role isEqual:@"AXTextArea"] || (web && [role isEqual:@"AXTextField"]))) return nil;
    NSNumber *enabled = attr(field,@"AXEnabled");
    // Notes and Terminal can omit AXEnabled. Always reject an explicit false.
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
    if (!enabled && !notes) return nil;
    if (notes && (!app.active || ![attr(field,@"AXFocused") isEqual:@YES] ||
        [attr(field,@"AXSubrole") isEqual:@"AXSecureTextField"] ||
        IsSecureEventInputEnabled() || [attr(field,@"AXProtectedContent") boolValue])) return nil;
    // Only native multiline text areas in Studio. Never post game or command keys.
    if (studio && (IsSecureEventInputEnabled() ||
        ![attr(field,@"AXFocused") isEqual:@YES] ||
        [attr(field,@"AXProtectedContent") boolValue] ||
        [attr(field,@"AXSubrole") isEqual:@"AXSecureTextField"])) return nil;
    id document = web ? webDocument(field,firefox,code) : nil;
    if (web && !document) return nil;
    Boolean writable = false;
    if (AXUIElementIsAttributeSettable((__bridge AXUIElementRef)field, kAXSelectedTextAttribute, &writable) || !writable) return nil;
    id value = attr(field,@"AXSelectedTextRange");
    CFRange range;
    if (!value || CFGetTypeID((__bridge CFTypeRef)value)!=AXValueGetTypeID() ||
        !AXValueGetValue((__bridge AXValueRef)value,kAXValueCFRangeType,&range)) return nil;
    NSNumber *count = attr(field,@"AXNumberOfCharacters");
    if (!count || range.location<0 || range.length<0 || range.location>count.integerValue-range.length) return nil;
    NSArray *selection = @[field, window, @(app.processIdentifier), @(range.location), @(range.length), count];
    if (studio) {
        if (range.length || !app.active || ![field isEqual:attr(ax,@"AXFocusedUIElement")]) return nil;
        return [selection arrayByAddingObjectsFromArray:@[@"studio",app.bundleIdentifier ?: @""]];
    }
    if (!web) return selection;
    if (!app.active || ![field isEqual:attr(ax,@"AXFocusedUIElement")]) return nil;
    return [selection arrayByAddingObject:document];
}
// Only the serialized session worker accesses target.
static NSArray *target;
int diagnose(void) {
    @autoreleasepool {
        NSArray *first = snapshot();
        if (!first) return failure;
        return [first isEqual:snapshot()] ? (first.count == 8 ? 14 : first.count == 7 ? 12 : first.count == 4 ? 2 : 1) : 0;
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
    BOOL web = saved.count == 7;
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
        if (web) {
            // Web editors apply keyboard events asynchronously. Never repeat an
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
                if (!current || current.count != 7 || ![saved[0] isEqual:current[0]] ||
                    ![saved[1] isEqual:current[1]] || ![saved[2] isEqual:current[2]] ||
                    ![saved[6] isEqual:current[6]]) return 3;
            }
            if (!confirmed) return 3;
            saved = expected;
        }
        pos += n;
    }
    return web ? 12 : 2;
}
int commit_text(const char *utf8) {
    @autoreleasepool {
        NSArray *saved = target;
        target = nil;
        if (!utf8 || !saved) return failure;
        NSString *text = [NSString stringWithUTF8String:utf8];
        if (saved.count == 4 || saved.count == 7) return typeLine(saved,text);
        if (!text || ![saved isEqual:snapshot()]) return 0;
        AXError result = AXUIElementSetAttributeValue((__bridge AXUIElementRef)saved[0],
            kAXSelectedTextAttribute, (__bridge CFStringRef)text);
        if (result != kAXErrorSuccess) return 3;
        return saved.count == 8 ? 14 : 1;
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
