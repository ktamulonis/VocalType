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
// Restrict the first adapter to native TextEdit document areas.
static NSArray *snapshot(void) {
    NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
    if (!trusted(false) || ![app.bundleIdentifier isEqual:@"com.apple.TextEdit"]) return nil;
    id ax = CFBridgingRelease(AXUIElementCreateApplication(app.processIdentifier));
    AXUIElementSetMessagingTimeout((__bridge AXUIElementRef)ax, 0.15);
    id field = attr(ax, @"AXFocusedUIElement");
    id window = attr(ax, @"AXFocusedWindow");
    if (!window || ![window isEqual:attr(field,@"AXWindow")] ||
        ![attr(field,@"AXRole") isEqual:@"AXTextArea"] ||
        ![attr(field,@"AXEnabled") isEqual:@YES]) return nil;
    Boolean writable = false;
    if (AXUIElementIsAttributeSettable((__bridge AXUIElementRef)field, kAXSelectedTextAttribute, &writable) || !writable) return nil;
    id value = attr(field,@"AXSelectedTextRange");
    CFRange range;
    if (!value || CFGetTypeID((__bridge CFTypeRef)value)!=AXValueGetTypeID() ||
        !AXValueGetValue((__bridge AXValueRef)value,kAXValueCFRangeType,&range)) return nil;
    NSNumber *count = attr(field,@"AXNumberOfCharacters");
    if (!count || range.location<0 || range.length<0 || range.location>count.integerValue-range.length) return nil;
    return @[field, window, @(app.processIdentifier), @(range.location), @(range.length), count];
}
// Only the serialized session worker accesses target.
static NSArray *target;
bool capture(void) {
    @autoreleasepool { target = snapshot(); return target != nil; }
}
bool commit_text(const char *utf8) {
    @autoreleasepool {
        NSArray *saved = target;
        target = nil;
        if (!utf8 || !saved) return false;
        NSString *text = [NSString stringWithUTF8String:utf8];
        if (!text || ![saved isEqual:snapshot()]) return false;
        return AXUIElementSetAttributeValue((__bridge AXUIElementRef)saved[0], kAXSelectedTextAttribute, (__bridge CFStringRef)text)==kAXErrorSuccess;
    }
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
        if (level == -1) { [panel orderOut:nil]; return; }
        label.stringValue = level < 0 ? @"  Transcribing…" :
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
