"""Simulate the draft process, never open the mic or send terminal input."""
import runpy
from pathlib import Path
import subprocess
import sys
from unittest.mock import Mock, patch

api = runpy.run_path(str(Path(__file__).with_name("vocaltype-hold.py")))
env = api["Hold"].event.__globals__
target = ("org.kde.konsole-123", "/Sessions/1", 456)
env["terminal_target"] = lambda *_: target
env["call"] = Mock()
assert not api["send_draft"](None, "wrong target")
assert not api["send_draft"](target, "test\n")
assert not api["send_draft"](target, "/quit")
assert not api["send_draft"](("other", "", 0), "test")
env["call"].assert_not_called()
assert api["send_draft"](target, "test")
assert env["call"].call_args.args[-1].unpack() == ("test",)
spawn = subprocess.Popen
def fake(command, **kwargs):
    assert command == ["/usr/bin/vocal-type", "--draft"]
    return spawn([sys.executable, "-c",
                  "import sys; print('Listening',file=sys.stderr); input(); print('hello')"], **kwargs)
env["cleanup"].mode = lambda: "raw"
env["notify"] = Mock(return_value=False)
env["send_draft"] = Mock(return_value=True)
env["review"] = Mock()
with patch.object(subprocess, "Popen", fake):
    for cancel in (False, True):
        hold = api["Hold"]()
        hold.event(0, True)
        hold.event(2 if cancel else 0, cancel)
        while hold.process:
            api["GLib"].MainContext.default().iteration(True)
env["send_draft"].assert_called_once_with(target, "hello")
env["review"].assert_not_called()
print("Hold, release, cancel and draft validation passed")

pane_target = (*target, ("%1", "123", "vocaltype-prompt-456"))
env["terminal_target"] = lambda: pane_target
with patch.object(subprocess, "run") as run:
    assert api["send_draft"](pane_target, "Café")
    assert run.call_args.args[0][2] == "vocaltype-prompt-456"
    assert run.call_args.kwargs["input"] == "Café".encode()
    assert run.call_args.args[0][-1] == "%1"
    assert not api["send_draft"](pane_target, "line\nnext")
    assert run.call_count == 1
print("Dedicated tmux paste passed")

# Confirm the active tab, rather than the number of tabs, determines the target.
client = 456
tabs = {1: client, 2: 789}
active = 1
def konsole(name, path, iface, method, params=None):
    if method == "ListNames":
        return [target[0]]
    if method == "GetConnectionUnixProcessID":
        return 123
    if method == "Get":
        return True
    if method == "currentSession":
        return active
    if method == "foregroundProcessId":
        return tabs[int(path.split("/")[-1])]
    raise AssertionError(method)

env["call"] = konsole
env["terminal_target"] = api["terminal_target"]
env["prompt_pane"] = lambda pid: pane_target[3] if pid == client else None
with patch.object(Path, "resolve", lambda self, **kw:
                  Path("/usr/bin/konsole") if str(self)=="/proc/123/exe" else Path("/usr/bin/tmux")):
    assert api["terminal_target"]() == pane_target
    active = 2
    assert api["terminal_target"]() is None
    assert not api["send_draft"](pane_target, "stale")
print("Multiple tabs and changed target passed")

# The companion reads the mode per recording and falls back to raw on failure.
env["terminal_target"] = lambda *_: target
for result in ("Hello.", None):
    env["send_draft"].reset_mock()
    with patch.object(env["cleanup"], "mode", return_value="1.7"), \
         patch.object(env["cleanup"], "clean", return_value=result) as clean, \
         patch.object(subprocess, "Popen", fake):
        hold = api["Hold"]()
        hold.event(0, True)
        hold.event(0, False)
        while hold.process:
            api["GLib"].MainContext.default().iteration(True)
        clean.assert_called_once_with("hello", "1.7")
        env["send_draft"].assert_called_once_with(target, result or "hello")
print("Cleanup and raw fallback passed")

# Editor-specific instructions should never appear for an unidentified app.
import os
for vim_miss in (False, True):
    hold = api["Hold"]()
    hold.master = os.open(os.devnull, os.O_RDONLY)
    hold.vim_stale = hold.raw_fallback = hold.captured = False
    hold.vim_miss = vim_miss
    env["review"].reset_mock()
    hold.finish("Test")
    reason = env["review"].call_args.args[1]
    assert ("Vim" in reason) == vim_miss, reason
print("Context-specific fallback messages passed")

# Slack to Codex: allow transient missing focus, never redirect a pending paste.
env["terminal_target"] = lambda: pane_target
env["call"] = konsole
active = 1
assert api["codex_status"](pane_target) == "ready"
active = 2
assert api["codex_status"](pane_target) == "different tab"
for checks, expected in [
    (["inactive window", "ready"], True),
    (["pane unavailable", "ready"], True),
    (["different tab"], False),
    (["different process"], False),
    (["inactive window"]*3, False),
]:
    hold = api["Hold"]()
    hold.master = os.open(os.devnull, os.O_RDONLY)
    hold.target = pane_target
    hold.raw_fallback = hold.vim_stale = hold.vim_miss = False
    env["send_draft"].reset_mock()
    env["review"].reset_mock()
    env["codex_status"] = Mock(side_effect=checks)
    with patch.object(api["GLib"], "timeout_add", lambda delay, fn, *args: fn(*args)):
        hold.finish("test")
    assert env["send_draft"].call_count == int(expected)
    assert env["review"].call_count == int(not expected)
print("Transient focus recovery, no duplicate paste and changed destinations passed")
