#include <Cocoa/Cocoa.h>
#include <CoreServices/CoreServices.h>
#include <ServiceManagement/ServiceManagement.h>
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <Foundation/Foundation.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static NSString *const kLaunchAgentLabel = @"com.bykenx.daily-wallpaper";

static NSString *launchAgentPlistPath(void)
{
    return [NSString stringWithFormat:@"%@/Library/LaunchAgents/%@.plist", NSHomeDirectory(), kLaunchAgentLabel];
}

static void removeLegacySessionLoginItems(void)
{
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    NSString *appPath = [[NSBundle mainBundle] bundlePath];
    if (!appPath)
        return;
    LSSharedFileListRef loginItems = LSSharedFileListCreate(NULL, kLSSharedFileListSessionLoginItems, NULL);
    if (!loginItems)
        return;
    UInt32 seedValue = 0;
    NSArray *loginItemsArray = (NSArray *)LSSharedFileListCopySnapshot(loginItems, &seedValue);
    CFURLRef tempUrl = (CFURLRef)[NSURL fileURLWithPath:appPath];
    for (NSInteger i = 0; i < (NSInteger)[loginItemsArray count]; i++)
    {
        LSSharedFileListItemRef itemRef = (LSSharedFileListItemRef)[loginItemsArray objectAtIndex:i];
        if (LSSharedFileListItemResolve(itemRef, 0, &tempUrl, NULL) == noErr)
        {
            NSString *urlPath = [(NSURL *)tempUrl path];
            if ([urlPath compare:appPath] == NSOrderedSame)
                LSSharedFileListItemRemove(loginItems, itemRef);
        }
    }
    [loginItemsArray release];
    CFRelease(loginItems);
#pragma clang diagnostic pop
}

static BOOL runLaunchctl(NSArray *arguments)
{
    NSTask *task = [[NSTask alloc] init];
    task.launchPath = @"/bin/launchctl";
    task.arguments = arguments;
    NSPipe *devNull = [NSPipe pipe];
    task.standardOutput = devNull;
    task.standardError = devNull;
    BOOL ok = NO;
    @try
    {
        [task launch];
        [task waitUntilExit];
        ok = ([task terminationStatus] == 0);
    }
    @catch (NSException *e)
    {
        (void)e;
        ok = NO;
    }
    [task release];
    return ok;
}

static BOOL launchctlLoadPlist(NSString *plistPath)
{
    NSOperatingSystemVersion ver = [[NSProcessInfo processInfo] operatingSystemVersion];
    if (ver.majorVersion >= 11)
    {
        NSString *domain = [NSString stringWithFormat:@"gui/%u", getuid()];
        return runLaunchctl(@[ @"bootstrap", domain, plistPath ]);
    }
    return runLaunchctl(@[ @"load", @"-w", plistPath ]);
}

static void launchctlUnloadPlistIgnoringErrors(NSString *plistPath)
{
    NSOperatingSystemVersion ver = [[NSProcessInfo processInfo] operatingSystemVersion];
    if (ver.majorVersion >= 11)
    {
        NSString *domain = [NSString stringWithFormat:@"gui/%u", getuid()];
        runLaunchctl(@[ @"bootout", domain, plistPath ]);
        return;
    }
    runLaunchctl(@[ @"unload", @"-w", plistPath ]);
}

static void removeLaunchAgentFiles(void)
{
    NSString *plistPath = launchAgentPlistPath();
    NSFileManager *fm = [NSFileManager defaultManager];
    if (![fm fileExistsAtPath:plistPath])
        return;
    launchctlUnloadPlistIgnoringErrors(plistPath);
    [fm removeItemAtPath:plistPath error:NULL];
}

static BOOL isMainBundleAppBundle(void)
{
    NSString *path = [[NSBundle mainBundle] bundlePath];
    return path != nil && [path hasSuffix:@".app"];
}

static NSArray *launchAgentProgramArguments(void)
{
    if (isMainBundleAppBundle())
        return @[ @"/usr/bin/open", @"-gj", [[NSBundle mainBundle] bundlePath], @"--args", @"--background" ];
    NSString *exe = [[NSBundle mainBundle] executablePath];
    if (!exe)
        return nil;
    return @[ exe, @"--background" ];
}

static BOOL installLaunchAgent(void)
{
    NSArray *args = launchAgentProgramArguments();
    if (!args)
        return NO;
    NSString *plistPath = launchAgentPlistPath();
    NSString *agentsDir = [NSString stringWithFormat:@"%@/Library/LaunchAgents", NSHomeDirectory()];
    NSFileManager *fm = [NSFileManager defaultManager];
    if ([fm fileExistsAtPath:plistPath])
        return YES;
    [fm createDirectoryAtPath:agentsDir withIntermediateDirectories:YES attributes:nil error:NULL];
    NSDictionary *plist =
        [NSDictionary dictionaryWithObjectsAndKeys:kLaunchAgentLabel, @"Label", args, @"ProgramArguments",
                           [NSNumber numberWithBool:YES], @"RunAtLoad", @"Aqua", @"LimitLoadToSessionType", nil];
    if (![plist writeToFile:plistPath atomically:YES])
        return NO;
    return launchctlLoadPlist(plistPath);
}

static BOOL isMacOSAtLeast(NSInteger majorVersion)
{
    NSOperatingSystemVersion ver = [[NSProcessInfo processInfo] operatingSystemVersion];
    return ver.majorVersion >= majorVersion;
}

static BOOL registerLoginItemWithSMAppService(void)
{
    if (isMacOSAtLeast(13) && NSClassFromString(@"SMAppService") != nil)
    {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wunguarded-availability-new"
        NSError *err = nil;
        SMAppService *service = [SMAppService mainAppService];
        SMAppServiceStatus st = service.status;
        if (st == SMAppServiceStatusEnabled || st == SMAppServiceStatusRequiresApproval)
            return YES;
        if ([service registerAndReturnError:&err])
            return YES;
        if (err)
            NSLog(@"SMAppService register failed: %@", err);
#pragma clang diagnostic pop
    }
    return NO;
}

bool dw_set_start_at_login(bool startAtLogin)
{
    @autoreleasepool {
        if (isMacOSAtLeast(13) && NSClassFromString(@"SMAppService") != nil)
        {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wunguarded-availability-new"
            NSError *err = nil;
            SMAppService *service = [SMAppService mainAppService];
            if (startAtLogin)
            {
                removeLegacySessionLoginItems();
                removeLaunchAgentFiles();
                if (registerLoginItemWithSMAppService())
                    return true;
                return installLaunchAgent() == YES;
            }
            BOOL ok = [service unregisterAndReturnError:&err];
            if (err)
                NSLog(@"SMAppService unregister failed: %@", err);
            removeLaunchAgentFiles();
            return ok == YES;
#pragma clang diagnostic pop
        }

        if (startAtLogin)
            return installLaunchAgent() == YES;
        removeLaunchAgentFiles();
        return true;
    }
}

static BOOL screenIsLocked(void)
{
    CFDictionaryRef session = CGSessionCopyCurrentDictionary();
    if (session == NULL)
    {
        return NO;
    }
    CFBooleanRef locked = (CFBooleanRef)CFDictionaryGetValue(session, CFSTR("CGSSessionScreenIsLocked"));
    BOOL isLocked = (locked == kCFBooleanTrue);
    CFRelease(session);
    return isLocked;
}

char *dw_set_wallpaper_all_screens(const char *path)
{
    @autoreleasepool {
        if (screenIsLocked())
        {
            return strdup("屏幕已锁定，稍后重试");
        }

        NSString *pathString = [NSString stringWithUTF8String:path];
        NSURL *imageURL = [NSURL fileURLWithPath:pathString];
        NSArray<NSScreen *> *screens = [NSScreen screens];
        NSWorkspace *workspace = [NSWorkspace sharedWorkspace];

        for (NSScreen *screen in screens)
        {
            NSError *error = nil;
            BOOL ok = [workspace setDesktopImageURL:imageURL forScreen:screen options:@{} error:&error];
            if (!ok)
            {
                NSString *message = error ? [error localizedDescription] : @"设置壁纸失败";
                return strdup([message UTF8String]);
            }
        }

        return NULL;
    }
}

void dw_free_c_string(char *ptr)
{
    if (ptr != NULL)
    {
        free(ptr);
    }
}

void dw_set_dock_visible(bool visible)
{
    @autoreleasepool {
        NSApplicationActivationPolicy policy = visible
            ? NSApplicationActivationPolicyRegular
            : NSApplicationActivationPolicyAccessory;
        if ([NSApp activationPolicy] != policy)
        {
            [NSApp setActivationPolicy:policy];
        }
        if (visible)
        {
            [NSApp activateIgnoringOtherApps:YES];
        }
    }
}

typedef void (*dw_callback_t)(void *ctx);

@interface DWTrayDelegate : NSObject <NSApplicationDelegate>
@property (nonatomic, assign) dw_callback_t onTick;
@property (nonatomic, assign) dw_callback_t onReopen;
@property (nonatomic, assign) void *ctx;
@property (nonatomic, retain) NSTimer *timer;
@end

@implementation DWTrayDelegate

- (void)handleTick:(NSTimer *)timer
{
    (void)timer;
    if (self.onTick != NULL)
    {
        self.onTick(self.ctx);
    }
}

- (BOOL)applicationShouldHandleReopen:(NSApplication *)sender hasVisibleWindows:(BOOL)flag
{
    (void)sender;
    (void)flag;
    if (self.onReopen != NULL)
    {
        self.onReopen(self.ctx);
    }
    return NO;
}

- (void)dealloc
{
    [self.timer invalidate];
    [_timer release];
    [super dealloc];
}

@end

static DWTrayDelegate *gTrayDelegate = nil;

void dw_init_tray_daemon(void)
{
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    }
}

void dw_run_tray_daemon(dw_callback_t onTick, dw_callback_t onReopen, void *ctx)
{
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];

        gTrayDelegate = [[DWTrayDelegate alloc] init];
        gTrayDelegate.onTick = onTick;
        gTrayDelegate.onReopen = onReopen;
        gTrayDelegate.ctx = ctx;
        [NSApp setDelegate:gTrayDelegate];

        gTrayDelegate.timer = [NSTimer scheduledTimerWithTimeInterval:0.15
                                                               target:gTrayDelegate
                                                             selector:@selector(handleTick:)
                                                             userInfo:nil
                                                              repeats:YES];
        [[NSRunLoop mainRunLoop] addTimer:gTrayDelegate.timer forMode:NSRunLoopCommonModes];

        [NSApp finishLaunching];
        [NSApp run];

        [gTrayDelegate.timer invalidate];
        [NSApp setDelegate:nil];
        [gTrayDelegate release];
        gTrayDelegate = nil;
    }
}

void dw_stop_tray_daemon(void)
{
    @autoreleasepool {
        [NSApp stop:nil];
        NSEvent *dummy = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                            location:NSMakePoint(0, 0)
                                       modifierFlags:0
                                           timestamp:0
                                        windowNumber:0
                                             context:nil
                                             subtype:0
                                               data1:0
                                               data2:0];
        [NSApp postEvent:dummy atStart:YES];
    }
}

bool dw_activate_pid(int32_t pid)
{
    @autoreleasepool {
        NSRunningApplication *app = [NSRunningApplication runningApplicationWithProcessIdentifier:(pid_t)pid];
        if (app == nil || app.terminated)
        {
            return false;
        }
        if (isMacOSAtLeast(14))
        {
            return [app activateWithOptions:NSApplicationActivateAllWindows] == YES;
        }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        return [app activateWithOptions:(NSApplicationActivateAllWindows | NSApplicationActivateIgnoringOtherApps)] == YES;
#pragma clang diagnostic pop
    }
}
