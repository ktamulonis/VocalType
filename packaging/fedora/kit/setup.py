"""Install per-user components without replacing unrelated desktop overrides."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

home = Path.home()
data = Path(os.environ.get("XDG_DATA_HOME", home / ".local/share"))
apps = data / "applications"
lib = home / ".local/lib/vocaltype-hold"
state = lib / "installed.json"
sources = [home / ".local/share/flatpak/exports/share/applications",
           Path("/var/lib/flatpak/exports/share/applications"), Path("/usr/share/applications")]
base = Path(__file__).parent
launchers = {
    "Slack": ["com.slack.Slack.desktop", "slack.desktop"],
    "Firefox": ["org.mozilla.firefox.desktop", "firefox.desktop"],
    "Google Chrome": ["com.google.Chrome.desktop", "google-chrome.desktop", "chromium-browser.desktop",
                      "org.chromium.Chromium.desktop", "chromium.desktop"],
    "VS Code": ["com.microsoft.VSCode.desktop", "code.desktop", "com.visualstudio.code.desktop"],
}


def ask(question):
    return input(question + " [y/N] ").strip().lower() in ("y", "yes")


def slack_display():
    # Respect effective Flatpak socket permissions, including user overrides.
    info = subprocess.run(["flatpak", "info", "--show-permissions", "com.slack.Slack"],
                          capture_output=True, text=True)
    sockets = next((line[8:].split(";") for line in info.stdout.splitlines()
                    if line.startswith("sockets=")), [])
    if "x11" in sockets and "wayland" not in sockets:
        return " --ozone-platform=x11"
    return ""


def launcher(src, app):
    lines = []
    for line in src.read_text().splitlines():
        if line.startswith("Exec="):
            cmd = line[5:]
            flag = "" if app == "Firefox" else " --force-renderer-accessibility"
            if "flatpak run " in cmd:
                cmd = cmd.replace("flatpak run ", "flatpak run --env=GNOME_ACCESSIBILITY=1 ", 1)
                if src.stem == "com.slack.Slack":
                    flag = slack_display() + flag
                marker = " " + src.stem
                if marker not in cmd:
                    raise ValueError(f"Unknown Flatpak launcher: {src}")
                cmd = cmd.replace(marker, marker + flag, 1)
            else:
                exe, _, args = cmd.partition(" ")
                cmd = f"/usr/bin/env GNOME_ACCESSIBILITY=1 {exe}{flag} {args}".rstrip()
            line = "Exec=" + cmd
        if line == "DBusActivatable=true":
            line = "DBusActivatable=false"
        lines.append(line)
    return ("\n".join(lines) + "\n").encode()


def configure():
    files = {}
    for name in ("vocaltype-hold-launch", "vocaltype-hold.py", "vocaltype_paste.py", "libvocalkeys.so",
                 "vocaltype_cleanup.py", "vocaltype-mode.py", "vocal-clean-avx2"):
        files[lib / name] = (base / name).read_bytes()
    desktop = "com.ktamulonis.vocaltype.desktop"
    command = str(lib / "vocaltype-hold-launch")
    if any(c in command for c in '"$\x60\\%\n'):
        raise ValueError("Unsupported desktop launcher path")
    files[apps / desktop] = (Path("/usr/share/applications") / desktop).read_bytes().replace(
        b"Exec=/usr/bin/vocal-type", f'Exec="{command}"'.encode())
    files[apps / "com.ktamulonis.vocaltype.mode.desktop"] = (
        "[Desktop Entry]\nType=Application\nName=VocalType Shortcut Mode\n"
        "Comment=Choose Whisper only or clean dictation with local Qwen\n"
        f'Exec=/usr/bin/python3 "{lib}/vocaltype-mode.py"\n'
        "Icon=com.ktamulonis.vocaltype\nCategories=Utility;Accessibility;\n"
    ).encode()
    print("Accessibility lets local accessibility clients inspect app content, including private windows.")
    for app, names in launchers.items():
        src = next((d / n for n in names for d in sources if (d / n).is_file()), None)
        if src and ask(f"Enable accessibility for {app} launched from KDE?"):
            files[apps / src.name] = launcher(src, app)
    print("Slack, VS Code, Chrome and rich editors such as Miro in Firefox may require KDE keyboard control. This grants broad input permission.")
    print("The helper uses it only for Ctrl+V in verified fields. Transcripts replace the clipboard and may enter clipboard history.")
    if ask("Request keyboard paste permission on launch?"):
        files[lib / "keyboard-paste"] = b"enabled\n"
    if ask("Install the optional Vim plugin?"):
        files[home / ".vim/plugin/vocaltype.vim"] = (base / "vocaltype.vim").read_bytes()
    if ask("Integrate terminal Codex with Konsole and Bash via tmux?"):
        if not shutil.which("tmux"):
            subprocess.run(["sudo", "dnf", "install", "tmux"], check=True)
        files[home / ".local/bin/vocaltype-prompt"] = (base / "vocaltype-prompt").read_bytes()
        files[home / ".bashrc.d/vocaltype-codex.bash"] = (base / "vocaltype-codex.bash").read_bytes()
    return files


def apply(files):
    old = json.loads(state.read_text()) if state.exists() else {}
    def owned(path):
        return path.is_file() and not path.is_symlink() and old.get(str(path)) == sha256(path.read_bytes()).hexdigest()
    for path, content in files.items():
        if (path.exists() or path.is_symlink()) and not owned(path):
            raise SystemExit(f"Kept existing file. Move it aside before installing: {path}")
        if path.suffix == ".desktop":
            with tempfile.TemporaryDirectory() as tmp:
                test = Path(tmp) / path.name
                test.write_bytes(content)
                subprocess.run(["desktop-file-validate", str(test)], check=True)
    for path in map(Path, old):
        if path not in files and owned(path):
            path.unlink()
    if not files:
        state.unlink(missing_ok=True)
        print("Removed managed user files. Modified files, models and RPM were retained.")
        return
    lib.mkdir(parents=True, exist_ok=True)
    for path, content in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
            f.write(content)
        os.chmod(f.name, 0o755 if path.name in ("vocaltype-hold-launch","vocaltype-prompt","vocal-clean-avx2") else 0o644)
        os.replace(f.name, path)
    state.write_text(json.dumps({str(p):sha256(v).hexdigest() for p,v in files.items()}))


if __name__ == "__main__":
    apply({} if sys.argv[1:] == ["--remove"] else configure())
