// Apple Terminal exposes the selected tab's tty via Apple Events.
// The query is constant and never receives dictated text.
#import <Carbon/Carbon.h>
#import <sys/sysctl.h>
#import <sys/stat.h>

static NSNumber *foregroundCodex(NSString *tty) {
    if (![tty hasPrefix:@"/dev/ttys"] || tty.length <= 9 ||
        [[tty substringFromIndex:9] rangeOfCharacterFromSet:
          NSCharacterSet.decimalDigitCharacterSet.invertedSet].location != NSNotFound) return nil;
    struct stat sb;
    if (stat(tty.fileSystemRepresentation, &sb) || !S_ISCHR(sb.st_mode)) return nil;
    int mib[] = {CTL_KERN, KERN_PROC, KERN_PROC_TTY, (int)sb.st_rdev};
    struct kinfo_proc processes[128];
    size_t bytes = sizeof(processes);
    if (sysctl(mib, 4, processes, &bytes, NULL, 0)) return nil;
    for (size_t i=0; i<bytes/sizeof(*processes); i++) {
        struct kinfo_proc *p = &processes[i];
        if (p->kp_eproc.e_tdev == sb.st_rdev &&
            p->kp_eproc.e_tpgid == p->kp_proc.p_pid &&
            p->kp_eproc.e_pgid == p->kp_proc.p_pid &&
            p->kp_eproc.e_ucred.cr_uid == getuid() &&
            strcmp(p->kp_proc.p_comm, "codex")==0) return @(p->kp_proc.p_pid);
    }
    return nil;
}
static NSArray *terminalIdentity(int *failure) {
    if (IsSecureEventInputEnabled()) return nil;
    *failure = 9;
    NSAppleScript *query = [[NSAppleScript alloc] initWithSource:
        @"with timeout of 2 seconds\ntell application id \"com.apple.Terminal\" to get tty of selected tab of front window\nend timeout"];
    NSString *tty = [query executeAndReturnError:NULL].stringValue;
    if (!tty.length) return nil;
    *failure = 10;
    NSNumber *pid = foregroundCodex(tty);
    return pid ? @[tty, pid] : nil;
}
