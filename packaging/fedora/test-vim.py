"""Exercise dictation in a disposable terminal Vim without using a microphone."""
import os
from pathlib import Path
import runpy
import tempfile
import time

import pexpect

root = Path(__file__).resolve().parent
exchange = runpy.run_path(str(root / "vocaltype-hold.py"))["vim_exchange"]
with tempfile.TemporaryDirectory() as tmp:
    os.environ["XDG_RUNTIME_DIR"] = tmp
    doc = Path(tmp) / "sample"
    doc.write_text("ab\n")
    vim = pexpect.spawn("/usr/bin/vim", ["-Nu", "NONE", "-i", "NONE", "-n", "-X",
                        "-S", str(root / "vocaltype.vim"), str(doc)],
                        encoding="utf-8", timeout=3, env=dict(os.environ, TERM="xterm"))
    try:
        vim.expect("ab")
        assert exchange(vim.pid) is None
        vim.send("a")
        vim.expect("INSERT")
        state = exchange(vim.pid)
        assert state, "No Insert mode state"
        assert exchange(vim.pid, state, "Café 🌱")
        assert not exchange(vim.pid, state, "duplicate")
        vim.send("!\x1b")
        time.sleep(.2)
        assert not exchange(vim.pid, state, "wrong mode")
        vim.send(":wq\r")
        vim.expect(pexpect.EOF)
        assert doc.read_text() == "aCafé 🌱!b\n", repr(doc.read_text())
    finally:
        vim.close(force=True)
print("Vim Insert mode, Unicode, cursor placement and stale-target checks passed")
with tempfile.TemporaryDirectory() as tmp:
    os.environ["XDG_RUNTIME_DIR"] = tmp
    doc = Path(tmp) / "test-vocal.text"
    vim = pexpect.spawn("/usr/bin/vim", ["-Nu", "NONE", "-i", "NONE", "-n", "-X",
                        "--cmd", "source " + str(root / "vocaltype.vim"), str(doc)],
                        encoding="utf-8", timeout=3, env=dict(os.environ, TERM="xterm"))
    try:
        vim.expect("New")
        state = exchange(vim.pid)
        assert state and state[0] == "n", state
        assert exchange(vim.pid, state, "First line")
        vim.expect("INSERT")
        state = exchange(vim.pid)
        assert state and state[0] == "i"
        assert exchange(vim.pid, state, " continued")
        vim.send("\x1b:wq\r")
        vim.expect(pexpect.EOF)
        assert doc.read_text() == "First line continued\n",repr(doc.read_text())
    finally:
        vim.close(force=True)
print("New blank file and continued insertion passed")

# Dictate, save, quit, reopen, then continue at the release caret on line 3.
api = runpy.run_path(str(root / "vocaltype-hold.py"))
with tempfile.TemporaryDirectory() as tmp:
    os.environ["XDG_RUNTIME_DIR"] = tmp
    doc = Path(tmp) / "reopen.text"
    def launch():
        return pexpect.spawn("/usr/bin/vim", ["-Nu", "NONE", "-i", "NONE", "-n", "-X",
            "--cmd", "source " + str(root / "vocaltype.vim"), str(doc)],
            encoding="utf-8", timeout=4, env=dict(os.environ, TERM="xterm"))
    vim = launch()
    try:
        vim.expect("New")
        assert exchange(vim.pid, exchange(vim.pid), "First dictation")
        vim.expect("INSERT")
        vim.send("\x1b:wq\r")
        vim.expect(pexpect.EOF)
    finally:
        vim.close(force=True)
    vim = launch()
    try:
        vim.expect("First dictation")
        vim.send("Go\r")
        vim.expect("INSERT")
        def target():
            return ("konsole", "tab", vim.pid, "vim", exchange(vim.pid))
        start = target()
        assert start[4][0] == "i"
        vim.send(" ")
        time.sleep(.2)
        end = target()
        assert start != end
        release = api["vim_release_target"](start, end)
        assert release == end
        api["send_draft"].__globals__["terminal_target"] = target
        assert api["send_draft"](release, "Second dictation")
        assert not api["send_draft"](release, "stale")
        vim.send("\x1bi")
        time.sleep(.2)
        assert api["vim_release_target"](end, target()) is None
        vim.send("\x1b:wq\r")
        vim.expect(pexpect.EOF)
        assert doc.read_text() == "First dictation\n\n Second dictation\n",repr(doc.read_text())
    finally:
        vim.close(force=True)
print("Save, quit, reopen, changed release caret and stale session passed")
