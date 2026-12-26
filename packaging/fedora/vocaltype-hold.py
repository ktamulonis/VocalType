"""Optional KDE push-to-talk companion for the Beta 4 --draft engine."""
import ctypes as C
import vocaltype_cleanup as cleanup
import os
import json
import socket
import struct
from pathlib import Path
import pty
import subprocess
import threading
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gio, GLib, Gtk

BUS = Gio.BusType.SESSION
PREFIX = "org.kde.konsole-"
SESSION = "org.kde.konsole.Session"
notice_id = 0
paste_portal = None


def call(name, path, iface, method, params=None):
    result = bus.call_sync(name, path, iface, method, params, None,
                           Gio.DBusCallFlags.NO_AUTO_START, 500, None).unpack()
    return result[0] if result else None


TMUX = ["/usr/bin/tmux", "-L", "vocaltype-prompt"]


def tmux_read(socket, *args):
    return subprocess.check_output(TMUX[:2] + [socket, *args], timeout=1,
                                   stderr=subprocess.DEVNULL, text=True).strip()


def prompt_pane(client):
    try:
        socket = f"vocaltype-prompt-{client}"
        try:
            clients = tmux_read(socket, "list-clients", "-F", "#{client_pid}:#{session_name}")
        except subprocess.CalledProcessError:
            # A Beta 4 session opened before per-client sockets were introduced.
            socket = TMUX[2]
            clients = tmux_read(socket, "list-clients", "-F", "#{client_pid}:#{session_name}")
        if clients != f"{client}:vocaltype":
            return None
        line = tmux_read(socket, "list-panes", "-a", "-F",
                         "#{pane_id}:#{pane_pid}:#{pane_current_command}:#{pane_in_mode}:#{pane_dead}")
        pane, pid, command, mode, dead = line.split(":")
        if (command == "codex" and mode == dead == "0" and
                Path(f"/proc/{int(pid)}/exe").resolve(strict=True).name == "codex"):
            return pane, pid, socket
    except (OSError, ValueError, subprocess.SubprocessError):
        pass
    return None


def vim_exchange(pid, expected=None, text=None):
    """Ask only the foreground Vim process for a verified cursor state."""
    runtime = os.environ.get("XDG_RUNTIME_DIR")
    if not runtime:
        return None
    path = Path(runtime) / f"vocaltype-vim-{pid}"
    try:
        with socket.socket(socket.AF_UNIX) as server:
            server.bind(str(path))
            try:
                server.listen(1)
                server.settimeout(0.35)
                peer, _ = server.accept()
                with peer:
                    creds = peer.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12)
                    if struct.unpack("3i", creds)[:2] != (pid, os.getuid()):
                        return None
                    peer.settimeout(0.3)
                    with peer.makefile("rb") as stream:
                        state = json.loads(stream.readline(256))
                        if text is None:
                            peer.sendall(b"\n")
                            return state
                        if state != expected:
                            return None
                        msg = json.dumps({"state": state, "text": text}, ensure_ascii=False)
                        peer.sendall(msg.encode() + b"\n")
                        return stream.readline(8) == b"ok\n"
            finally:
                path.unlink(missing_ok=True)
    except (OSError, ValueError):
        return None


def trace(event):
    # Never pass transcript, buffer content, file paths or window titles here.
    print("VocalType hold:", event, flush=True)


def terminal_target(on_vim_miss=None):
    """Identify the focused Konsole tab and foreground editor."""
    try:
        for name in call("org.freedesktop.DBus", "/org/freedesktop/DBus",
                         "org.freedesktop.DBus", "ListNames"):
            if not name.startswith(PREFIX) or not name[len(PREFIX):].isdigit():
                continue
            pid = int(name[len(PREFIX):])
            owner = call("org.freedesktop.DBus", "/org/freedesktop/DBus",
                         "org.freedesktop.DBus", "GetConnectionUnixProcessID",
                         GLib.Variant("(s)", (name,)))
            if owner != pid or Path(f"/proc/{pid}/exe").resolve() != Path("/usr/bin/konsole"):
                continue
            if not call(name, "/konsole/MainWindow_1", "org.freedesktop.DBus.Properties",
                        "Get", GLib.Variant("(ss)", ("org.qtproject.Qt.QWidget", "isActiveWindow"))):
                continue
            sid = call(name, "/Windows/1", "org.kde.konsole.Window", "currentSession")
            path = f"/Sessions/{sid}"
            fg = call(name, path, SESSION, "foregroundProcessId")
            if fg <= 1:
                continue
            executable = Path(f"/proc/{fg}/exe").resolve(strict=True)
            if executable == Path("/usr/bin/vim"):
                state = vim_exchange(fg)
                if state:
                    return name, path, fg, "vim", state
                if on_vim_miss:
                    on_vim_miss()
                trace("Vim did not confirm a writable cursor")
                return None
            if executable == Path("/usr/bin/tmux"):
                pane = prompt_pane(fg)
                if pane:
                    return name, path, fg, pane
            if executable.name == "codex":
                return name, path, fg
    except (GLib.Error, OSError):
        return None


def vim_release_target(start, end):
    """Use the release caret only within one uninterrupted Vim insert session."""
    if not end or start[:4] != end[:4]:
        trace("Vim destination unavailable at release")
        return None
    before, after = start[4], end[4]
    if before == after:
        return end
    # Plugin fields: mode, insert epoch, window, buffer, changedtick, line, column.
    if before[0] == "i" and before[:4] == after[:4]:
        trace("Vim caret refreshed at release")
        return end
    trace("Vim mode, session, window or buffer changed during recording")
    return None


def codex_status(target):
    """Only retry missing focus or metadata. Never follow another tab or process."""
    name, path, pid, pane = target
    try:
        if not call(name, "/konsole/MainWindow_1", "org.freedesktop.DBus.Properties",
                    "Get", GLib.Variant("(ss)", ("org.qtproject.Qt.QWidget", "isActiveWindow"))):
            return "inactive window"
        sid = call(name, "/Windows/1", "org.kde.konsole.Window", "currentSession")
        if path != f"/Sessions/{sid}":
            return "different tab"
        if call(name, path, SESSION, "foregroundProcessId") != pid:
            return "different process"
        current = prompt_pane(pid)
        if not current:
            return "pane unavailable"
        return "ready" if current == pane else "different pane"
    except (GLib.Error, OSError):
        return "window unavailable"


def send_draft(target, text):
    if not target or not text or not text.isprintable():
        return False
    current = terminal_target()
    if current != target:
        if current and current[:4] == target[:4] and target[3:4] == ("vim",):
            fields = ("mode", "insert session", "window", "buffer", "revision", "line", "column")
            changed = [key for key, a, b in zip(fields, target[4], current[4]) if a != b]
            trace("Vim changed after release: " + ", ".join(changed))
        else:
            trace("Active destination could not be reverified")
        return False
    if len(target) == 5 and target[3] == "vim":
        inserted = bool(vim_exchange(target[2], target[4], text))
        trace("Vim acknowledged insertion" if inserted else "Vim did not acknowledge insertion")
        return inserted
    if text.lstrip().startswith("/"):
        return False
    if len(target) == 4:
        try:
            subprocess.run(TMUX[:2] + [target[3][2], "load-buffer", "-b", "draft", "-", ";",
                                   "paste-buffer", "-d", "-p", "-b", "draft", "-t", target[3][0]],
                           input=text.encode(), check=True, timeout=2)
            return True
        except (OSError, subprocess.SubprocessError):
            return False
    call(target[0], target[1], SESSION, "sendText", GLib.Variant("(s)", (text,)))
    return True


def notify(message):
    global notice_id
    try:
        timeout = 30000 if "Listening" in message else 3000
        notice_id = call("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
                         "org.freedesktop.Notifications", "Notify",
                         GLib.Variant("(susssasa{sv}i)", ("VocalType", notice_id,
                             "audio-input-microphone", "VocalType", message, [],
                             {"transient": GLib.Variant("b", True)}, timeout)))
    except GLib.Error:
        pass


def review(text, reason="Destination unavailable or focus changed."):
    window = Gtk.MessageDialog(text="VocalType · Review transcription",
                               buttons=Gtk.ButtonsType.CLOSE)
    window.format_secondary_text(f"{reason}\n\n{text}")
    window.add_button("Copy", 1)
    def respond(dialog, response):
        if response == 1:
            native.copy_result(text.encode())
        dialog.destroy()
    window.connect("response", respond)
    window.show_all()


class Hold:
    def __init__(self):
        self.process = None
        self.master = None
        self.cancelled = False
        self.target = None

    def mark_vim_miss(self):
        self.vim_miss = True

    def event(self, key, down):
        if key == -1:
            buf = C.create_string_buffer(1024)
            native.shortcut_status(buf, len(buf))
            print(buf.value.decode(), flush=True)
            if down:
                return
        if key == 1 and down:
            key, down = 0, not self.process
        if key == 0 and down:
            if self.process:
                return
            self.vim_miss = False
            self.vim_stale = False
            self.target = terminal_target(self.mark_vim_miss)
            self.captured = not self.target and native.capture()
            destination = ("Vim" if self.target[3:4] == ("vim",) else "Codex") if self.target else (
                "editable field" if self.captured else "unrecognized")
            trace("Hold started: " + destination)
            self.profile = cleanup.mode()
            self.cancelled = False
            self.released = False
            self.master, slave = pty.openpty()
            try:
                self.process = subprocess.Popen(["/usr/bin/vocal-type", "--draft"], stdin=slave,
                                                stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            finally:
                os.close(slave)
            threading.Thread(target=self.listen, daemon=True).start()
        elif self.process and (key == 0 or key == -1 or (key == 2 and down)):
            self.cancelled |= key != 0
            if not self.released:
                os.write(self.master, b"x\n" if self.cancelled else b"\n")
                self.released = True
                if not self.cancelled and self.target and self.target[3:4] == ("vim",):
                    end = vim_release_target(self.target, terminal_target())
                    self.vim_stale = end is None
                    if end:
                        self.target = end

    def listening(self):
        if not self.released:
            notify("🔴 Listening · " + cleanup.MODES[self.profile])

    def listen(self):
        for line in self.process.stderr:
            if line.startswith(b"Listening"):
                GLib.idle_add(self.listening)
            if line.startswith(b"Transcribing"):
                GLib.idle_add(notify, "Transcribing…")
        text = self.process.stdout.read().decode().strip()
        self.process.stdout.close()
        self.process.stderr.close()
        trace("Draft engine exited with status " + str(self.process.wait()))
        self.raw_fallback = False
        if text and not self.cancelled and self.profile != "raw":
            GLib.idle_add(notify, f"Cleaning locally · Qwen3 {self.profile}B…")
            result = cleanup.clean(text, self.profile)
            if result:
                text = result
            else:
                self.raw_fallback = True
        GLib.idle_add(self.finish, text)

    def finish(self, text, attempt=0):
        if text and not self.cancelled and self.target and len(self.target) == 4:
            status = codex_status(self.target)
            if status != "ready":
                trace("Codex focus check: " + status)
                if attempt < 2 and status in ("inactive window", "pane unavailable", "window unavailable"):
                    GLib.timeout_add(150, self.finish, text, attempt + 1)
                    return
                os.close(self.master)
                self.master = self.process = None
                review(text, "VocalType could not confirm the original Codex prompt. Keep that tab focused until cleanup finishes.")
                return
            if attempt:
                trace("Original Codex destination reverified")
        os.close(self.master)
        self.master = self.process = None
        if self.cancelled:
            notify("Cancelled")
            return
        if not text:
            notify("No transcript. Wait for Listening before speaking.")
            return
        if self.raw_fallback:
            notify("Cleanup unavailable or rejected · Using raw Whisper text")
        if self.vim_stale:
            review(text, "The Vim destination changed before release. Check where you want to paste.")
            return
        if self.target:
            try:
                if send_draft(self.target, text):
                    if not self.raw_fallback:
                        notify("Inserted into Vim" if len(self.target) == 5 else "Sent to Codex · Check the draft before submitting")
                    return
            except GLib.Error as error:
                if Gio.DBusError.get_remote_error(error) == "org.freedesktop.DBus.Error.AccessDenied":
                    review(text, "Konsole blocked direct insertion. Copy and paste with Ctrl+Shift+V.")
                else:
                    review(text, "Could not send the draft to Konsole. Check the prompt before pasting.")
                return
        elif self.vim_miss:
            review(text, "Vim did not confirm a writable cursor. Press i and check for -- INSERT -- before recording.")
            return
        elif not self.captured:
            review(text, "VocalType couldn’t find an editable text field when recording started. Copy your transcript below, or click in the field and try again.")
            return
        elif native.paste_target():
            if paste_portal and paste_portal.paste(native, text):
                notify("Paste requested · Check the field before submitting")
            else:
                review(text, "This field requires KDE keyboard paste. Check the field before copying.")
            return
        elif native.commit_text(text.encode()) == 14:
            return
        trace("Review required")
        if self.target and self.target[3:4] == ("vim",):
            review(text, "Vim insertion could not be confirmed. Check the buffer before pasting.")
        else:
            review(text)


if __name__ == "__main__":
    bus = Gio.bus_get_sync(BUS, None)
    native = C.CDLL(str(Path(__file__).with_name("libvocalkeys.so")))
    native.capture.restype = native.paste_target.restype = native.copy_result.restype = C.c_bool
    handler = C.CFUNCTYPE(None, C.c_int, C.c_bool)(Hold().event)
    native.linux_setup(handler)
    native.bind_shortcuts()
    if os.environ.get("VOCALTYPE_KEYBOARD_PASTE") == "1":
        from vocaltype_paste import Paste
        paste_portal = Paste(notify)
        paste_portal.start()
    Gtk.main()
