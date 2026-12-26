# VocalType for Fedora 44 KDE

This experimental x86-64 kit contains the unsigned Beta 4 RPM and a local
companion. It requires standard DNF Fedora, KDE Plasma Wayland and an
administrator password. Do not run the installer with sudo. Ask the sender
for the archive checksum through a trusted channel before running it.

1. Extract the archive. Open a terminal inside the extracted folder.
2. Quit any earlier VocalType from the tray and run `bash install.sh`.
   DNF installs dependencies and the installer downloads the verified
   148 MB Whisper Base model if needed. Answer each optional prompt.
3. For Slack, VS Code or Chrome, choose accessibility for that app and keyboard
   paste. For Miro in Firefox, enable both options too. Restart those apps
   completely and open them from the KDE Applications menu.
4. Open VocalType from Applications. Approve Plasma's shortcut dialog.
   If enabled, grant the keyboard-only desktop control request. You may
   decline and use Copy. Set **System Settings → Keyboard → Shortcuts →
   VocalType → Hold to dictate** to Ctrl+Meta+Space if unassigned.
5. Click inside a blank draft, hold **Ctrl+Meta+Space**, wait for Listening,
   speak for up to 30 seconds and release. Keep the cursor there and check
   the draft before sending. The helper never sends Enter.

Meta is the Start key. Choose English for faster English dictation. The
helper reloads Whisper each time. Beta 4's window
shows its own shortcut state. Do not click its separate setup button while
the companion is running. Launch from Applications, not `vocal-type`.

## Choose a shortcut mode

Press Enter at the mode prompt for raw Whisper on a new install. No cleanup
weights are needed. To try cleanup during setup select 2 for Qwen3 1.7B
(1.11 GB) or 3 for 4B (2.50 GB). Models are verified after downloading.

Open **VocalType Shortcut Mode** in Applications to change this later. Select
a model, edit the sample and click **Test sample** to see its output and timing.
This can download a missing model. Click **Use for shortcut** to save for
the next recording. The desktop **Record a preview** selector is independent
and uses the stock RPM's slower worker. Shortcut cleanup uses AVX2 when
available, or the RPM worker otherwise.

If the model is missing, times out or fails the content checks, the shortcut
uses the original transcript. Review dates, corrections and numbers even
after a successful edit. Cleanup can change the meaning or leave a correction
unresolved. No audio or text is sent to an online model.

## Privacy and limits

Accessibility can expose content including private browser and chat windows
to desktop accessibility clients. The keyboard portal grants broad control.
The companion only requests Ctrl+V for verified fields without direct editing.
This replaces the clipboard and may leave text in clipboard history. Focus can
change between verification and paste. Avoid sensitive text. The launcher
limits screen reader access to VocalType itself to avoid a WebKit crash.

For Slack, try an unsent direct message and a thread reply. For VS Code, try an unsaved editor first and then click the Codex chat
composer. For Chrome or Firefox, try an unsent Gmail draft. Keep only the
insertion caret in the field. If a target fails, check that its first
process started from the new KDE launcher after quitting every window.
On Fedora 44 KDE we verified insertion in a VS Code editor, a local
ProseMirror webview and temporary Chrome and Firefox compose boxes.
These tests used known phrases, not personal email. The actual Codex
extension exposed the matching editable field, but the separate live paste
test timed out waiting for KDE approval. Some custom
web editors, extensions and sandboxed apps do not expose a usable cursor.
Selections, password fields, unsupported terminals and unverified targets
use review. Confirm the destination before pasting manually. VS Code's
integrated terminal is deliberately excluded. The optional terminal Codex
integration is for interactive Bash in Konsole with tmux. Use a new shell.
Vim users can press i before recording. In Vim, stay in the same buffer and Insert session through release. Keep
the cursor still while transcribing. A brand-new blank named buffer
also accepts its first phrase in Normal mode.

## Remove

Quit VocalType. From this folder run `bash install.sh --remove` to remove
unmodified managed user files. Restart affected apps. To also remove the
system package run `sudo dnf remove vocaltype`. Models remain in your profile.
