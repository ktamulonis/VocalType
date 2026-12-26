"""Optional keyboard-only XDG portal session. Only emit Ctrl+V."""
import subprocess
from gi.repository import Gio, GLib

SERVICE = "org.freedesktop.portal.Desktop"
PATH = "/org/freedesktop/portal/desktop"
REMOTE = "org.freedesktop.portal.RemoteDesktop"


class Paste:
    def __init__(self, notify):
        self.notify = notify
        self.ready = False
        self.session = self.request = None

    def invoke(self, method, params, reply=None, interface=REMOTE):
        return self.bus.call_sync(SERVICE, PATH, interface, method, params, reply,
                                  Gio.DBusCallFlags.NONE, 3000, None)

    def ask(self, method, signature, args):
        result = self.invoke(method, GLib.Variant(signature, args), GLib.VariantType.new("(o)"))
        self.request = result.unpack()[0]
        self.step = method

    def start(self):
        try:
            flags = (Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT |
                     Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION)
            address = Gio.dbus_address_get_for_bus_sync(Gio.BusType.SESSION, None)
            self.bus = Gio.DBusConnection.new_for_address_sync(address, flags, None, None)
            self.invoke("Register", GLib.Variant("(sa{sv})", ("com.ktamulonis.vocaltype", {})),
                        interface="org.freedesktop.host.portal.Registry")
            for iface, signal in (("Request", "Response"), ("Session", "Closed")):
                self.bus.signal_subscribe(SERVICE, "org.freedesktop.portal." + iface,
                                          signal, None, None, Gio.DBusSignalFlags.NONE, self.response)
            self.ask("CreateSession", "(a{sv})", ({"session_handle_token": GLib.Variant("s", "vtpaste")},))
        except GLib.Error:
            self.notify("KDE keyboard portal unavailable. Use Copy.")

    def response(self, bus, sender, path, iface, name, params):
        if name == "Closed" and path == self.session:
            self.ready = False
            return
        if name != "Response" or path != self.request:
            return
        self.request = None
        code, result = params.unpack()
        try:
            if code:
                self.notify("Keyboard permission declined. Use Copy.")
            elif self.step == "CreateSession":
                self.session = result["session_handle"]
                self.ask("SelectDevices", "(oa{sv})", (self.session, {"types": GLib.Variant("u", 1)}))
            elif self.step == "SelectDevices":
                self.ask("Start", "(osa{sv})", (self.session, "", {}))
            elif result.get("devices") == 1:
                self.ready = True
                self.notify("Keyboard paste enabled for verified fields")
        except (KeyError, GLib.Error):
            self.notify("KDE keyboard permission unavailable. Use Copy.")

    @staticmethod
    def clipboard(text):
        # The recorder has no focused Wayland surface. Verify the selection
        # before requesting paste, so an older clipboard item is never intended.
        try:
            subprocess.run(["/usr/bin/wl-copy", "--type", "text/plain;charset=utf-8"],
                           input=text.encode(), timeout=2, check=True)
            return subprocess.check_output(
                ["/usr/bin/wl-paste", "--no-newline", "--type", "text/plain;charset=utf-8"],
                timeout=2) == text.encode()
        except (OSError, subprocess.SubprocessError):
            return False

    def paste(self, native, text):
        if not self.ready or not text.isprintable() or not native.paste_target():
            return False
        if not self.clipboard(text) or not native.paste_target():
            return False
        def key(code, down):
            self.invoke("NotifyKeyboardKeycode",
                        GLib.Variant("(oa{sv}iu)", (self.session, {}, code, down)))
        try:
            try:
                key(29, 1)
                try:
                    key(47, 1)
                finally:
                    key(47, 0)
            finally:
                key(29, 0)
            return True
        except GLib.Error:
            self.ready = False
            return False
