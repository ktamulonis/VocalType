"""User settings for the separate Beta 4 hold-to-talk companion."""
from pathlib import Path
import subprocess
import threading
import time
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import GLib, Gtk
import vocaltype_cleanup as cleanup


class Modes(Gtk.Window):
    def __init__(self):
        super().__init__(title="VocalType · Shortcut mode")
        self.set_icon_name("com.ktamulonis.vocaltype")
        self.set_default_size(490, -1)
        self.set_border_width(22)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        self.add(box)
        def label(text):
            widget = Gtk.Label(label=text, xalign=0, wrap=True, max_width_chars=57)
            box.pack_start(widget, False, False, 0)
            return widget
        label("Hold Ctrl + Meta + Space to dictate. These settings control the shortcut. The main window has a separate preview selector.")
        self.picker = Gtk.ComboBoxText()
        box.pack_start(self.picker, False, False, 0)
        for key, name in cleanup.MODES.items():
            if key != "raw" and not cleanup.model(key).is_file():
                name += " · Download " + ("1.11 GB" if key == "1.7" else "2.50 GB")
            self.picker.append(key, name)
        self.picker.set_active_id(cleanup.mode())
        label("Raw is fastest. Clean runs locally after Whisper. It can remove fillers and add punctuation, but may change meaning. Check before sending.")
        self.sample = Gtk.Entry()
        self.sample.set_text("Um, I I like the idea can we meet tomorrow")
        box.pack_start(self.sample, False, False, 0)
        self.status = label("Current shortcut mode · " + cleanup.MODES[cleanup.mode()])
        self.status.set_selectable(True)
        actions = Gtk.ButtonBox(orientation=Gtk.Orientation.HORIZONTAL)
        self.test = Gtk.Button(label="Test sample")
        self.apply = Gtk.Button(label="Use for shortcut")
        self.apply.get_style_context().add_class("suggested-action")
        for btn in (self.test, self.apply):
            actions.add(btn)
            btn.connect("clicked", self.run)
        box.pack_start(actions, False, False, 0)
        self.connect("destroy", Gtk.main_quit)

    def run(self, button):
        size = self.picker.get_active_id()
        sample = self.sample.get_text().strip()
        save = button == self.apply
        if not save and not sample:
            self.status.set_text("Enter sample text to test.")
            return
        for item in (self.test, self.apply, self.picker, self.sample):
            item.set_sensitive(False)
        self.status.set_text("Verifying or downloading the model…" if size != "raw" else "Applying…")
        def action():
            try:
                if save:
                    cleanup.select(size)
                    msg = "Ready for the next recording · " + cleanup.MODES[size]
                elif size == "raw":
                    msg = "Raw · " + sample
                else:
                    subprocess.run(["/usr/bin/vocaltype-model", size], check=True)
                    GLib.idle_add(self.status.set_text, "Cleaning the sample locally…")
                    start = time.monotonic()
                    result = cleanup.clean(sample, size)
                    msg = f"{time.monotonic()-start:.1f} s · " + (result or "Cleanup unavailable or rejected. Raw text retained.")
            except (OSError, subprocess.SubprocessError):
                msg = "Model setup failed. Check your connection and disk space. Previous mode retained."
            GLib.idle_add(self.complete, msg)
        threading.Thread(target=action, daemon=True).start()

    def complete(self, msg):
        self.status.set_text(msg)
        for item in (self.test, self.apply, self.picker, self.sample):
            item.set_sensitive(True)


if __name__ == "__main__":
    window = Modes()
    window.show_all()
    Gtk.main()
