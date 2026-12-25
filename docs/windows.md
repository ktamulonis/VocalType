# VocalType for Windows x64

This preview targets Windows 11 on Intel or AMD. Use a standard desktop
account. The app uses WASAPI, WebView2, Windows UI Automation and a local
CPU speech engine. Setup may need internet access for WebView2. The app
does not upload recordings.

## Installation

Open [Beta 1](https://github.com/ktamulonis/VocalType/releases/tag/windows-v0.1.0-beta.1). Download the Windows
setup executable and SHA256SUMS from the same release into a new folder.
The preview installer is unsigned. In PowerShell inside that folder, check
the installer against the release checksum before running it.

```powershell
$setup = Get-Item .\*-setup.exe
if (@($setup).Count -ne 1) { throw "Expected one installer" }
$expected = ((Get-Content .\SHA256SUMS -Raw) -split '\s+')[0]
if ((Get-FileHash $setup.FullName).Hash -ne $expected) { throw "Checksum mismatch" }
Start-Process $setup.FullName -Wait
```

1. Start VocalType from Start. Enable microphone access for desktop apps
   under Settings → Privacy & security → Microphone.
2. Click **Download Whisper Base** (148 MB). For offline import, quit from
   the tray and place the verified `ggml-base.bin` in
   `%APPDATA%\com.ktamulonis.vocaltype`. Reopen the app.
3. Click **Record a preview**, speak for a few seconds, stop and review.
4. Open an empty Notepad document. Press Ctrl+Alt+D, speak when the tray
   icon turns red, then press the shortcut again and release the keys.
   Amber means processing. Keep the same caret until it finishes.
   Hold Ctrl+Alt+Space for push-to-talk. Ctrl+Alt+X cancels. The limit
   is 30 seconds. If registration conflicts, use the preview button.

## Editor testing

Test a blank document first. Try a browser textarea, an unsent Slack or
Teams draft, an untitled VS Code editor or a [Studio scratch script](roblox-studio.md).
Direct insertion is experimental. It requires a recognized app, a focused
writable non-password UI Automation text control and a single empty selection.
Some custom editors do not expose this information. VS Code needs a recognized
Monaco input class. Use preview and manual Copy in terminals.

VocalType rechecks focus and makes one Unicode input request. Windows may
redirect input during a focus race and applications may accept only part
of it. It does not send Enter. Check the destination before using Copy.
Do not run elevated to reach another app. Test cancellation, moving the
caret, switching windows and a disposable password box with dummy words.
Report issues without including private transcripts.

## Optional cleanup

Raw mode needs only Whisper. To add Clean, use a model in
[the pinned manifest](../models/cleanup.tsv). The columns are size,
Hugging Face owner, revision, bytes and SHA-256. Download the matching
`Qwen3-<size>B-Q4_K_M.gguf` into the same model directory and select that
profile. VocalType verifies the file before running the local worker.

## Building from source

Use Windows x64, Visual Studio 2022 C++ desktop tools and Windows SDK,
LLVM with LIBCLANG_PATH set to its bin directory, CMake, stable Rust MSVC,
Node 22, npm and PowerShell 7. From the project root run `npm ci` and
`./scripts/windows.ps1`. Output is under `target/windows-out`. The Windows
x64 GitHub workflow also tests silent installation on a disposable runner.
Uninstall from Windows Installed apps. Delete the per-user model directory
only if you also want to remove the downloads.
