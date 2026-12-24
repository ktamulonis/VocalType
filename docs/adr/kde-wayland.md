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
