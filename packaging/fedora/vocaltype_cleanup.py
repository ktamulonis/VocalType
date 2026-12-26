"""Optional offline cleanup for the Fedora Beta 4 shortcut companion."""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile

DATA = Path(os.getenv("XDG_DATA_HOME") or Path.home()/".local/share")/"com.ktamulonis.vocaltype"
SETTING = DATA/"shortcut-mode"
MODES = {"raw": "Raw · Whisper only", "1.7": "Clean · Qwen3 1.7B", "4": "Clean · Qwen3 4B"}
WORKER = Path(__file__).resolve().with_name("vocal-clean-avx2")
MANIFEST = Path("/usr/share/vocaltype/cleanup.tsv")
DAYS = set("monday tuesday wednesday thursday friday saturday sunday lunes martes miércoles jueves viernes sábado domingo".split())


def mode():
    try:
        value = SETTING.read_text().strip()
        if value in MODES:
            return value
    except (OSError, UnicodeError):
        pass
    return "raw"


def select(value):
    if value not in MODES:
        raise ValueError(value)
    if value != "raw":
        subprocess.run(["/usr/bin/vocaltype-model", value], check=True)
    DATA.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=DATA, delete=False) as f:
        f.write(value.encode())
    os.replace(f.name, SETTING)


def model(size):
    return DATA / f"Qwen3-{size}B-Q4_K_M.gguf"


def worker():
    if WORKER.is_file() and subprocess.check_output(
            ["/usr/bin/vocal-type", "--cpu"], timeout=3).strip() == b"avx2":
        return WORKER
    return Path("/usr/libexec/vocaltype/vocal-clean")


def protected(text):
    for word in text.split():
        word = word.strip('.,?!:;"')
        if (any(c.isnumeric() or c in "_/@$%" for c in word)
                or word.lower() in {"not","never","no","nunca","cannot","sin"}
                or word.lower().endswith(("n't","n’t"))):
            yield word


def acceptable(raw, out):
    # Match the desktop cleaner's conservative fallback for meaning changes.
    if (not out or not out.isprintable() or len(out.encode()) > len(raw.encode())*2+12
            or any(tag in out for tag in ("<|","<think","</think","`"*3,"Example output:","Cleaned text:"))
            or (raw.endswith("?") and not out.endswith("?"))
            or list(protected(raw)) != list(protected(out))):
        return False
    before, after = (re.findall(r"[^\W_]+", s.lower()) for s in (raw, out))
    if [w for w in before if w in DAYS][-1:] != [w for w in after if w in DAYS][-1:]:
        return False
    for i in reversed(range(len(before))):
        if before[i] in ("actually", "rather", "mejor"):
            if any(w not in after and w not in ("um", "uh", "eh") for w in before[i+1:]):
                return False
            break
    same = sum(w in before for w in after)
    return bool(after) and same*4 >= len(after)*3 and same*2 >= len(before)


def clean(raw, size):
    """Return None on failure. Never download weights during a recording."""
    if size not in ("1.7", "4") or not raw or len(raw.encode()) > 4096 or not raw.isprintable() or "<|" in raw:
        return None
    try:
        path = model(size)
        info = next(line.split() for line in MANIFEST.read_text().splitlines() if line.startswith(size+" "))
        if path.is_symlink() or not path.is_file() or path.stat().st_size != int(info[3]):
            return None
        with path.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != info[4]:
                return None
        result = subprocess.run([worker(), path, "cpu"], input=raw.encode()+b"\n",
                                stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                timeout=60, check=True, env={})
        ready, header, body = result.stdout.split(b"\n", 2)
        if not ready.startswith(b"ready ") or len(body)>8192 or int(header.split()[0]) != len(body):
            return None
        text = body.decode().strip()
        return text if acceptable(raw, text) else None
    except (OSError, ValueError, IndexError, StopIteration, subprocess.SubprocessError):
        return None
