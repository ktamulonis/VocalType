# VocalType

[Install on Fedora KDE](#install-on-fedora-kde) · [Try the Mac build](#try-the-mac-build) · [Windows x64](docs/windows.md) · [Roblox Studio](docs/roblox-studio.md)

Offline dictation for Apple Silicon, Fedora KDE and Windows x64 (early builds). Raw recognition
runs in-process with Whisper Base. No account, Ollama or network service.
Optional local cleanup runs in a bundled llama.cpp worker. The original specification is in [PLAN.md](PLAN.md). See [TASKS.md](TASKS.md)
for remaining desktop checks.

## Windows x64 preview

Download [Windows Beta 1](https://github.com/ktamulonis/VocalType/releases/tag/windows-v0.1.0-beta.1). Use the [Windows installation guide](docs/windows.md) for checksum checks,
microphone setup, shortcuts and model downloads. Windows builds use a
per-user NSIS installer. Live Windows desktop dictation is unverified.

For [Roblox Studio](docs/roblox-studio.md), start with an unpublished
script comment on Mac or Windows. Use preview and Copy if the editor
does not expose a writable text range.

## Install on Fedora KDE

### Fedora 44 KDE dictation kit (experimental)

For hold-to-dictate in Firefox, Chrome, Slack, VS Code, Vim and Codex in
Konsole, use the **full kit**. The standalone Beta 4 RPM below lacks the
companion. Use a regular x86-64 Fedora KDE Wayland session with DNF.

If a teammate gave you the archive and checksum, verify the checksum
through a trusted channel, then run these commands from Downloads.
Stop if verification fails.

```bash
sha256sum -c VocalType-Fedora44-KDE-Beta4.tar.gz.sha256 &&
  tar -xzf VocalType-Fedora44-KDE-Beta4.tar.gz &&
  bash VocalType-Fedora44-KDE-Beta4/install.sh
```

To build directly from this checkout, run these commands at the repo root.
The build downloads and verifies the released RPM and llama.cpp source.

```bash
sudo dnf install gcc gcc-c++ cmake make pkgconf-pkg-config gtk3-devel at-spi2-core-devel curl tar gzip
bash scripts/fedora-kit.sh &&
  tar -xzf target/VocalType-Fedora44-KDE-Beta4.tar.gz -C target &&
  bash target/VocalType-Fedora44-KDE-Beta4/install.sh
```

Run the installer as your desktop user. Choose accessibility for the apps
you use and enable keyboard paste for Chrome, Slack, VS Code or Miro.
Restart those apps from KDE, launch **VocalType** from Applications and
approve the KDE prompts. Hold **Ctrl+Meta+Space** in a blank draft and
release to insert. See [permissions, cleanup modes and removal](packaging/fedora/kit/README.md).

### Standalone Beta 4 RPM

Beta 4 targets **Fedora 44 KDE, x86-64** with DNF. Quit VocalType from
the tray if upgrading from an earlier RPM. The same steps work for a fresh install.

Open the [beta 4 release](https://github.com/ktamulonis/VocalType/releases/tag/fedora-v0.1.0-beta.4).
Download both the RPM and `SHA256SUMS` to `~/Downloads`. The RPM is unsigned.
Check the checksum before installing. Stop if verification fails.

```bash
cd ~/Downloads
sha256sum --check SHA256SUMS && sudo dnf install ./vocaltype-0.1.0-0.4.beta4.fc44.x86_64.rpm
```

If you previously used a user-local build, quit it and check for
[launcher overrides](docs/fedora.md#upgrading-a-user-install). Select
**English** for English-only dictation to skip language detection.

1. Open VocalType from Applications or run `vocal` in a terminal. The Fedora package installs a `vocal` command and enables launch at login. To stop automatic startup, remove VocalType from System Settings → Autostart.
2. Choose **Download Whisper Base** (148 MB) if needed. Use **Record a preview** and stop within 30 seconds.
3. Choose **Set up KDE shortcuts** and approve the bindings in Plasma. The requested defaults are Ctrl+Alt+D to toggle, Ctrl+Alt+Space to hold and Ctrl+Alt+X to cancel.
4. Try dictating into a blank Kate document with nothing selected. Keep the cursor there until insertion finishes.

Native Wayland testing is pending. Firefox, Slack and VS Code insertion
are experimental. For terminals, review the preview and paste manually.
See the [Fedora guide](docs/fedora.md) for optional cleanup models,
troubleshooting and removal.

For Codex CLI, start `vocaltype-codex` and use Ctrl+G in its composer.
See [Fedora shortcut diagnostics and draft editing](docs/fedora.md#kde-shortcut-troubleshooting).

## Try the Mac build

### Prepare an Apple Silicon Mac

The Mac version builds locally from source. There is no notarized Mac
installer in the Fedora release. These steps assume access to the private
GitHub repository. The tested build used macOS 26.6.2 arm64, Node 26.7.0
and Rust 1.91.1.

Run `xcode-select --install` in Terminal if the Apple Command Line Tools
are missing. Finish the installation before continuing. Install Node.js
with npm and CMake, for example with `brew install node cmake` if you use
[Homebrew](https://brew.sh/). Install Rust with [rustup](https://rustup.rs/),
then open a new Terminal window.

### Download and check the project

For a new checkout, run the following commands. If you already have a
checkout, open its directory instead of cloning again.

```sh
git clone https://github.com/ktamulonis/VocalType.git vocal_type
cd vocal_type
```

Run the remaining commands from the project directory. Stop if any step
fails. Quit VocalType from the VT menu before replacing an existing build.

```sh
rustup component add clippy rustfmt
npm ci
npm run check
```

Download [multilingual Whisper Base](https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.bin)
(148 MB) to Downloads. Import it once. The script verifies SHA-256 before
installing it in your user Library.

```sh
sh scripts/import.sh "$HOME/Downloads/ggml-base.bin"
```

### Build and launch

Choose **one** signing method. Without an Apple Development certificate,
use local ad hoc signing. You may need to grant Accessibility again after
each rebuild.

```sh
VOCALTYPE_SIGN_ID=- sh scripts/mac-local.sh
```

If you have a single Apple Development identity in Keychain, run
`sh scripts/mac-local.sh` instead. For multiple identities, use
`security find-identity -v -p codesigning` and set `VOCALTYPE_SIGN_ID`
to the desired fingerprint. Both methods bundle the cleanup worker.

Launch the built app with this command. To reopen it later, use the same
command from the project directory or double-click the app in Finder.
Keep the same app path and signing identity for updates.

```sh
open target/release/bundle/macos/VocalType.app
```

Optional cleanup models are separate. Run `sh scripts/models.sh 1.7` for
the smaller model, `sh scripts/models.sh 4` for the larger one, or
`sh scripts/models.sh` for both (about 3.6 GB). Raw mode needs only Whisper.
For development use `npm run tauri dev`.

### Start VocalType automatically on Mac

After installing or building the app in `~/Applications/VocalType.app`, run:

```sh
sh packaging/macos/install-launch-agent.sh
```

This adds a per-user login item and installs `~/.local/bin/vocal`. Ensure
`$HOME/.local/bin` is on your shell PATH, then type `vocal` in Terminal.
Use `VOCALTYPE_APP=/absolute/path/VocalType.app vocal` for another app
location. To disable automatic startup, run
`launchctl bootout gui/$(id -u) "$HOME/Library/LaunchAgents/com.ktamulonis.vocaltype.plist"`
and remove that plist. Keep the app at the same path so login startup can
find it.

### First recording and permissions

1. Allow microphone access. Choose **Record a preview**, speak for several
   seconds, stop and review. Default input must provide float32 audio.
2. For direct insertion allow Accessibility in System Settings → Privacy &
   Security. Start with a disposable TextEdit document. Hold Control + Option +
   Space, speak after the meter appears, then release. Control + Option + D
   toggles. Control + Option + X cancels. Capture ends at 30 seconds.
3. Open **VT → Open VocalType** for recovery. The window close button hides
   the window. Use VT → Quit to exit. Preview and menu starts always use
   recovery. Explicit Copy replaces clipboard contents.

## Clean mode

Open VT → Open VocalType, select a Clean profile and record a preview.
Your selection applies to both previews and shortcuts until you quit.
Raw is the startup default. The first request verifies the local model and
starts a private worker. Its memory is reclaimed after five idle minutes.
To remove a profile, quit the app and delete its Qwen3 file from the same
Application Support directory as Whisper. Model downloads require explicit
invocation of the script. The signed local build script bundles the worker.
A bare Tauri build or dev run lacks the helper and falls back to Raw.

Clean can fix punctuation, remove filler and interpret corrections. It can
also change meaning. Use preview for important text and inspect the result.
**Show original** recovers the Whisper transcript for copying without a
second insertion. If a check fails the app uses the raw transcript and
displays a note. A mode change never triggers a new recording.

Run `node scripts/bench.mjs` after building and downloading both models.
The command uses only the checked-in examples. For a signed integration
check with Whisper loaded, run
`target/release/bundle/macos/VocalType.app/Contents/MacOS/vocal-type --check-clean`.

## Safety and limitations

TextEdit requires a writable document area. The adapter checks application,
window, field, range and character count twice and sets selected text once.
Same-length edits and changes between validation and mutation can escape
detection. Check the document before copying a result. TextEdit uses no synthetic keystrokes.

For Codex in Apple Terminal, focus the draft and use Control + Option + D.
Allow Automation access to Terminal when prompted, then retry if needed.
VocalType queries the selected tab’s tty, checks the foreground process
group leader is named codex under your account and checks for secure input.
It sends a single line as PID-directed Unicode key events in small chunks,
rechecking the same Terminal field, window, tty and Codex PID each time.
It never sends Return and leaves the clipboard alone. The result stays
available in VT because event delivery is unconfirmed. Verify the draft
before sending. Do not move the cursor or change modes during dictation.
Terminal does not expose the Codex draft caret or distinguish prompt modes.
The process name check is not an authentication mechanism and there is a
race between focus checks and event handling. Avoid sensitive sessions.
Plain shells, other terminal emulators and other apps use manual recovery. Use only in
non-sensitive fields. No surrounding text is read. There is no
configurable binding, full VAD, model wizard or device selector yet.
The energy gate can miss quiet speech or admit noise. Cancellation during
decoding discards the result while the single worker finishes.

Audio and results remain in process memory until consumed, dismissed or
replaced. No intentional recording files, transcript history or telemetry.
OS swap, crash reports and the system clipboard have separate lifetimes.
Remove the app and its model in
`~/Library/Application Support/com.ktamulonis.vocaltype/` to uninstall.
Report security concerns privately to the repository owner without private
speech or transcripts. For contributions run the checks and include platform
test evidence. Never commit model files or user data.

## Reproduce the checks

The separate integration test uses the JFK sample from Homebrew whisper.cpp
1.9.4, converted locally with FFmpeg. The fixture is not distributed.

```sh
export MODEL="$HOME/Library/Application Support/com.ktamulonis.vocaltype/ggml-base.bin"
mkdir -p target
ffmpeg -i /opt/homebrew/opt/whisper.cpp/share/whisper.cpp/jfk.wav -f s16le -ac 1 -ar 16000 target/jfk.pcm
cargo test fixture -- --ignored
GPU=1 cargo test fixture -- --ignored
VOCALTYPE_SMOKE=1 target/release/bundle/macos/VocalType.app/Contents/MacOS/vocal-type
```

Observed on this Mac: six standard tests, TypeScript build, formatting and
Clippy passed. CPU and GPU-requested fixture runs recognized the expected
word. Metal crashed inside the restricted sandbox and passed outside it.
The app uses CPU. Packaged smoke verified frontend IPC, model readiness
and registration of all three shortcuts. Live microphone, key events,
permissions, undo, indicator placement and insertion remain unverified.

For the manual adapter test quit other instances and run the packaged
executable with `VOCALTYPE_PROBE=1`. In TextEdit select a word and press
Control + Option + P. Expect “Café 🌱” once after 900 ms. Undo, repeat while
moving the caret or changing windows, and expect recovery without edits.
Repeat in a password field and terminal using dummy content. Deny permissions,
test cancellation during recording and decoding, then run the full matrix
in PLAN §15. Record observed app versions and results before claiming support.

### Troubleshoot direct typing

If the app shows **Direct typing is off**, click Open Accessibility
settings. Remove any stale VocalType entry, then use + and Command Shift G
to select `~/Code/vocal_type/target/release/bundle/macos/VocalType.app`.
Enable it. Allow microphone and Terminal Automation separately when prompted.

To check the signed app using Launch Services, keep the Codex prompt focused
and run this from a development session with Codex in the foreground.

```sh
app=target/release/bundle/macos/VocalType.app
open -gnW --stdout "$PWD/target/check.out" --stderr "$PWD/target/check.err" "$app" --args --check-focus
cat target/check.out target/check.err
```

This compares two snapshots without recording or posting events. A plain
shell running the command directly will fail the Codex check. Running the
executable directly can inherit Terminal permissions and give a false pass.
On this Mac, Terminal reports AXFocused on the text area and omits AXEnabled. VocalType
requires positive focus, rejects explicitly disabled fields and still requires
positive AXEnabled in TextEdit. If verification fails, the brief panel gives
the reason and VT keeps the result for manual recovery.

## Live drafts

Enable **Show live draft while recording** before starting. This opt-in
resets on launch. The floating panel shows recent provisional words and can
be visible to others sharing your screen. It clears when you stop or cancel.
Speak for several seconds to see the first update. Only the final result
can reach the destination.

A background worker looks for 600 ms of quiet after speech. It can reuse
completed phrases even with display disabled. While the CPU is busy, new
snapshots are skipped. Continuous speech with previews enabled can require
another decode at stop. Noise, short clips and pauses may affect accuracy
and latency. Drafts are always raw. Clean runs once on the final text.

[Mac cleanup benchmark and limitations](docs/benchmarks.md)

## Try Firefox, VS Code and Slack on macOS

Open Firefox with `open -a Firefox "$PWD/fixtures/chrome.html"` or create an
untitled plain text file in VS Code. Click the editor, press Control + Option + D,
speak, then press it again. Insertion happens after stopping. If the first
attempt goes to review while accessibility initializes, check the field
before copying, then refocus for the next recording.

Local Mac tests verified multi-part Unicode replacement in Firefox inputs,
textareas and rich text. A password field was rejected and a read-only
field stayed unchanged. The signed shortcut probe passed in a textarea.
For a manual regression test launch with `VOCALTYPE_PROBE=1` and open
`fixtures/editor.html`. Restart normally afterward.

VS Code accepted multi-part Unicode in a plain text file with default
editor settings. Only Monaco editor inputs qualify. Integrated terminals,
chat panels and extensions are outside the tested scope. Slack desktop
support is experimental. Test in an unsent draft and check the result.
VocalType never presses Return.

## Try Chrome on macOS

Open the local practice page with `open -a "Google Chrome" "$PWD/fixtures/chrome.html"`.
Click in the box and press Control + Option + D to start, then again to
finish. Keep focus there. Closing VocalType's window leaves shortcuts active.
The app starts in Raw mode. Select Clean first if desired.

Chrome 159.0.8154.113 on this Mac accepted Unicode keyboard events in
a local input, textarea and contenteditable region. Tests replaced a selection
with a multi-chunk phrase containing Café and an emoji. Password and
read-only inputs were blocked. The signed fixed-string probe also replaced
a selection in a textarea and rich editor. Rich input events were observed,
but the packaged textarea run did not confirm the page's input-event flag.
Real ChatGPT, Gmail and Docs editors are unverified.

The adapter requires a focused editable web control under AXWebArea with
selection and character-count support. It rejects secure input and unexpected subroles.
It checks document, field, window, PID, count and range before each chunk,
then compares the expected caret and count. A site that intercepts keys,
reformats text or changes focus can interrupt delivery. Check the field
before copying from VT, since part of the text may have arrived. This is
not atomic and equal-length edits can escape detection. The adapter neither
reads page text nor stages clipboard contents. Websites can receive what
you dictate as they would typed text. The practice page has no network code.
