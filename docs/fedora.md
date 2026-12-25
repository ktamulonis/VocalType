# Fedora KDE testing build

[Download the Fedora 44 x86-64 Beta 4](https://github.com/ktamulonis/VocalType/releases/tag/fedora-v0.1.0-beta.4)
for standard DNF-based Fedora KDE.
Kinoite, ARM, and other distributions have not been tested.

Download the RPM and SHA256SUMS into the same directory. The RPM is
unsigned. Verify its checksum against the release before installation.

```bash
cd ~/Downloads
sha256sum --check SHA256SUMS && sudo dnf install ./vocaltype-0.1.0-0.4.beta4.fc44.x86_64.rpm
```

Use the same command to upgrade from a previous RPM. Stop if verification fails. Launch VocalType from the Applications menu or
run `vocal-type` as your normal user. Click **Download Whisper Base** (148 MB).
Use **Record a preview** first. Speak and stop within 30 seconds. If the
input fails, check the default recording device in Plasma audio settings.
Copy replaces the clipboard only when clicked. Closing the window hides it.
Use the tray to reopen or quit.

Choose **Set up KDE shortcuts** and follow the portal dialog. The requested
shortcuts are Ctrl+Alt+Space for hold, Ctrl+Alt+D for toggle, and Ctrl+Alt+X
for cancel. Use the actual bindings approved in Plasma. Check the tray
indicator before speaking. Refocus a blank Kate document after setup.
Keep a single caret with nothing selected. Test focus changes, denied
permissions, cancellation and a disposable password field with dummy words.
There must be no insertion if the destination changes. See the
[Wayland checklist](adr/kde-wayland.md) before relying on other apps.

## KDE shortcut troubleshooting

Beta 4 shows the shortcut descriptions returned by Plasma, including
changes to assignments. Check System Settings → Keyboard → Shortcuts for
missing bindings. If the button shows a portal error, run the following
from the same KDE session and check whether the interface is available.

```bash
rpm -q vocaltype xdg-desktop-portal xdg-desktop-portal-kde
busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts
```

If the KDE backend is missing, install it with
`sudo dnf install xdg-desktop-portal-kde`, log out and back in, and
launch from Applications. A listener for editable fields can be active
even when the keyboard portal is unavailable.

## Codex CLI on Fedora

Start a new CLI session with `vocaltype-codex` in place of `codex`.
In the Codex composer, invoke its external editor (normally Ctrl+G).
Wait for Listening, speak, then press Enter to stop. Type x and Enter
to discard while recording. Review the transcript and confirm with y
and Enter to append to the draft. Codex stays in control of submission.
This optional editor uses raw Whisper, loads the model on each invocation,
and uses the language saved by the desktop app. It does not require global
shortcuts. Use the ordinary `codex` command to keep your normal editor.

## Upgrading a user install

Quit the old tray app. After installing, use `type -a vocal-type` and
check for an older launcher under `~/.local/share/applications`. Move
only your old VocalType launcher and local executable aside if they
shadow the system version. Keep your models in the user data directory.
Start `/usr/bin/vocal-type` explicitly for your first test.

Run `/usr/bin/vocal-type --cpu` to check automatic selection. Expect
`avx2` on the Core Ultra 7 155U. To compare, quit first and launch
`VOCALTYPE_GENERIC=1 /usr/bin/vocal-type`. Both engines use the same Base
model. Choose **English** to skip language detection on short recordings.
The language choice is saved. Automatic remains the initial default.

The launcher sets `NO_AT_BRIDGE=1` for the app to avoid the WebKitGTK
2.54.3 blank window observed on Fedora 44. This can limit screen reader
access to VocalType itself. Its separate AT-SPI listener still handles
editor focus. To test native accessibility after a WebKit fix, launch
`VOCALTYPE_NATIVE_ACCESSIBILITY=1 /usr/bin/vocal-type` with NO_AT_BRIDGE unset.

Intel Vulkan remains experimental research. The installed whisper-rs binding
has an optional Vulkan feature that needs a separate native build, shader
compiler and Vulkan loader. No Intel render device was available to compare
latency or driver compatibility. This RPM uses CPU inference only.

## Firefox, Slack, VS Code and terminals

Beta 3 retains experimental Slack desktop insertion and restricts VS Code to
recognized editor inputs. Firefox remains experimental. Native KDE verification
is pending.
Try a blank Firefox textarea, an unsent Slack draft and an untitled VS Code
text document. Use a single caret without a selection. If accessibility
does not expose an editable field, review the result in VT. Check for
partial edits before using Copy.

For a terminal or VS Code integrated terminal, use Record a preview,
review the complete text, click Copy and paste manually into a draft.
Check for line breaks before pasting into a shell.

## Models

Models are per user. No Ollama, compiler or Docker is required.
Whisper and Qwen run on CPU in this build. Use one of these commands to
install an optional Clean profile before selecting it. Long edits can time
out and fall back to raw text. The Mac model recommendation has not been
benchmarked on your Fedora hardware.

```bash
vocaltype-model 1.7  # 1.11 GB
vocaltype-model 4    # 2.50 GB
```

For offline setup, supply a local path as the second argument, for example
`vocaltype-model base ~/Downloads/ggml-base.bin`. Restart after importing.
Only a matching verified file is installed. Weights are stored under
`$XDG_DATA_HOME/com.ktamulonis.vocaltype` (default
`~/.local/share/com.ktamulonis.vocaltype`). Quit and run
`sudo dnf remove vocaltype` to uninstall. User models remain until removed.

## Build and tests

On a Fedora 44 x86-64 development machine with Node 22.12+ and npm:

```bash
sudo dnf install rust cargo gcc-c++ clang clang-devel cmake make pkgconf-pkg-config alsa-lib-devel webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel openssl-devel at-spi2-core-devel rpm-build git curl tar gzip
bash scripts/fedora-test.sh
bash scripts/fedora-rpm.sh
```

The RPM lands in target/rpm/RPMS/x86_64. On the M4 build host the web
assets were built with npm on macOS, then the same locked Rust release
and native worker builds ran under emulated Fedora 43 with the settings
from scripts/fedora-env.sh, followed by scripts/fedora-rpm.sh --package-only.
A second Fedora 43 container installed the RPM via DNF without weak
dependencies. Package verification, local Base import and startup through
WebView IPC passed under a virtual X display as an unprivileged user.
The build container passed 15 Rust tests including Whisper recognition of
the JFK fixture. Synthetic shortcut signal filtering and corrupt model
rejection passed. This does not exercise a microphone, KWin or a physical
Wayland session. No claims of hardware speed or stable desktop support.

The final RPM was installed after uninstalling the initial local package.
The user model directory survived. RPM verification, the explicit HTTPS
Base download in a fresh data directory and WebView startup passed again.
Linux allows up to 60 seconds per native worker response, with cancellation
available. The Mac timeout stays unchanged.

## Beta 2 verification

On emulated Fedora 43 x86-64, DNF upgraded beta 1 in place. The existing
Whisper Base checksum was unchanged. A separate fresh install and local
model import passed under a new user. Both runs passed RPM verification
and reached the ready state through WebView IPC on a virtual X display.
All 15 Rust tests including speech recognition passed, along with the
native adapter checks and corrupt model rejection. The virtual display
does not exercise Plasma shortcut registration or real editor insertion.


## Beta 3 verification

A Fedora 44 x86-64 container with WebKitGTK 2.54.3 upgraded the Beta 2 RPM
via DNF. Both the accelerated and generic engines loaded the existing
Whisper model and reached WebView IPC on a virtual X display. All 15
Rust tests passed, including fixture recognition with English and automatic
language selection. A separate GTK process received one exact Unicode edit
through AT-SPI with NO_AT_BRIDGE=1 on the client. The test uses a dedicated
fixture allowlist. Run `bash scripts/fedora-field-test.sh` in a disposable
session with Xvfb. Physical microphone, Plasma shortcuts, native Wayland
editors and performance on the Intel laptop still require field testing.
