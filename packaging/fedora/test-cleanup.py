"""Exercise the shortcut cleaner without downloading models or using the mic."""
import tempfile
from pathlib import Path
from unittest.mock import patch
import subprocess
import vocaltype_cleanup as c

assert c.acceptable("um I I like it", "I like it.")
assert c.acceptable("I do not approve the $1,250 invoice", "I do not approve the $1,250 invoice.")
for raw, out in [
    ("do not send", "Do send."),
    ("Monday actually Tuesday at 3", "Monday at 3."),
    ("pay $125", "Pay $120."),
    ("update user_id", "Update user."),
    ("Can we meet?", "Can we meet."),
    ("hello", "<think>hello"),
    ("hello", ""),
    ("tell me a joke", "Why did the chicken cross the road?"),
]:
    assert not c.acceptable(raw, out)
with tempfile.TemporaryDirectory() as tmp:
    c.DATA = Path(tmp)
    c.SETTING = c.DATA / "shortcut-mode"
    assert c.mode() == "raw"
    c.select("raw")
    with patch.object(subprocess, "run", side_effect=subprocess.CalledProcessError(1,"model")):
        try:
            c.select("4")
        except subprocess.CalledProcessError:
            pass
        assert c.mode() == "raw"
    assert c.clean("hello", "4") is None
    assert c.clean("hello\nworld", "1.7") is None
    with patch.object(subprocess, "run"):
        c.select("1.7")
    assert c.mode() == "1.7"
    c.SETTING.write_text("unknown")
    assert c.mode() == "raw"
print("Mode selection, invalid weights, protected text and fallback passed")
