# Dictating into Roblox Studio

[Studio supports macOS and Windows](https://create.roblox.com/docs/studio/setup).
VocalType on Fedora can prepare text to copy, but Studio has no native
Fedora build. Studio integration is experimental on both desktop platforms.

1. Create an unpublished scratch place, open a new script and type
   `-- ` at the start of an empty line. Leave the caret after the space.
   Stay in edit mode, outside the Command Bar, game viewport and playtest.
2. With no selection, toggle dictation using Control+Option+D on Mac or
   Ctrl+Alt+D on Windows. Say “This is a test comment” and toggle again.
3. Release the keys and keep focus in the script. Check that only the
   comment changed once. VocalType does not run or publish scripts.
4. If nothing appeared, check VocalType for your transcript. Some Studio
   versions expose custom controls without a verifiable text caret.
   Use **Record a preview**, review, **Copy** and paste into your script.
   Check for a partial edit before pasting. Review generated text as prose,
   especially inside source code.

On Mac the adapter requires a writable native multiline accessibility
field and requests a selected-text edit. On Windows it requires a writable
UI Automation text range in RobloxStudioBeta.exe. Neither platform uses
the Roblox player as a target. For a negative check, move to a different
window while recording and stop. The original script should stay unchanged.
