#!/bin/sh
set -eu
app=${1:-"$HOME/Applications/VocalType.app"}
case "$app" in /*) ;; *) echo "Use an absolute app path" >&2; exit 2;; esac
test -d "$app" || { echo "App not found: $app" >&2; exit 1; }
mkdir -p "$HOME/Library/LaunchAgents" "$HOME/.local/bin"
python3 - "$app" "$HOME/Library/LaunchAgents/com.ktamulonis.vocaltype.plist" <<'PY'
import plistlib,sys
from pathlib import Path
app,dest=sys.argv[1:]
plist={"Label":"com.ktamulonis.vocaltype",
       "ProgramArguments":[f"{app}/Contents/MacOS/vocal-type"],
       "RunAtLoad":True}
Path(dest).write_bytes(plistlib.dumps(plist))
PY
cp "$(dirname "$0")/vocal" "$HOME/.local/bin/vocal"
chmod 755 "$HOME/.local/bin/vocal"
