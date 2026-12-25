# Native Wayland gate remains open

No Fedora desktop available on this Mac. On the actual KDE login record
`cat /etc/fedora-release; echo "$XDG_SESSION_TYPE"; plasmashell --version; rpm -q kwin xdg-desktop-portal xdg-desktop-portal-kde at-spi2-core; lscpu; lspci`.
Check `busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop`.
Implement a persistent D-Bus session per PLAN §9.2. Bind hold and toggle,
count Activated/Deactivated across suspend and portal restart, test denial.
Confirm native surfaces in KWin. Compare AT-SPI editable identity and caret
before and after hold, replace a selection with “Café 🌱” exactly once.
Switch fields and repeat with password input expecting no mutation.
Evaluate consented RemoteDesktop only if safe direct editing fails.

| Target | Shortcut | Direct insertion | Context | Recovery |
|---|---|---|---|---|
| Kate | untested | untested | untested | untested |
| Firefox composer | untested | untested | untested | untested |
| VS Code Wayland | untested | untested | untested | untested |

## Beta 1 implementation

The Fedora adapter opens a portal session after a user action. Only the three
requested shortcut IDs from the bound session are handled. Session loss
cancels recording. A red tray icon indicates capture, amber processing.
A focus listener retains the latest AT-SPI object, without reading text.
Direct insertion is limited to text/entry roles in a short allowlist of
editors, with an active ancestor, editable state, no selection and unchanged
focus generation, character count and caret. It calls EditableText once.
Selection replacement and surrounding context are deferred. Check the
destination before copying because a successful response is not proof that
an app applied the edit. Unsupported fields use preview recovery.

Fedora 43 x86-64, AT-SPI 2.58.9, GTK 3.24.52, WebKitGTK 2.54.2.
Synthetic portal events and the package startup check passed. Native
Wayland rows above remain open. Run the checks from docs/fedora.md.
