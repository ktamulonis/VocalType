#!/usr/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ $EUID == 0 ]]; then echo "Run as your desktop user. DNF will ask for a password."; exit 1; fi
[[ $(uname -m) == x86_64 && $(rpm -E %fedora) == 44 ]] || { echo 'Requires Fedora 44 x86-64 KDE.'; exit 1; }
sha256sum --check --quiet SHA256SUMS
if [[ ${1:-} == --remove ]]; then exec /usr/bin/python3 setup.py --remove; fi
if pgrep -u "$UID" -f '^/usr/libexec/vocaltype/vocal-type-(avx2|generic)( |$)' >/dev/null; then
  echo "Quit VocalType from the tray before setup."; exit 1
fi
rpmfile=vocaltype-0.1.0-0.4.beta4.fc44.x86_64.rpm
echo "VocalType for Fedora 44 KDE. Installing the unsigned Beta 4 RPM and desktop dependencies."
sudo dnf install "./$rpmfile" python3-gobject-base gtk3 at-spi2-core xdg-desktop-portal-kde util-linux-core desktop-file-utils wl-clipboard
[[ $(rpm -q vocaltype) == "${rpmfile%.rpm}" ]] || { echo "This companion requires the exact Beta 4 RPM."; exit 1; }
echo "Checking Whisper Base (148 MB download if missing)."
/usr/bin/vocaltype-model base
/usr/bin/python3 setup.py
kbuildsycoca6 >/dev/null
echo "Shortcut mode · Enter keeps the current mode (Raw on first install)."
echo "1) Raw Whisper only   2) Clean 1.7B (+1.11 GB)   3) Clean 4B (+2.50 GB)"
read -r -p "Choose 1, 2 or 3 [keep]: " choice
case "$choice" in
  1) mode=raw ;;
  2) mode=1.7 ;;
  3) mode=4 ;;
  *) mode="" ;;
esac
if [[ -n "$mode" ]]; then
  /usr/bin/python3 -c 'import sys,vocaltype_cleanup; vocaltype_cleanup.select(sys.argv[1])' "$mode" ||
      echo "Could not set up cleanup. Previous mode retained."
fi
echo "Change this later in Applications → VocalType Shortcut Mode."
echo "Start VocalType from Applications. Approve KDE shortcuts. Restart selected apps."
