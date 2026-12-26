#!/usr/bin/bash
# Run on a Fedora test host with Beta 4 and tmux already installed.
set -euo pipefail
command -v tmux >/dev/null || { echo "Install tmux before testing"; exit 1; }
test -f /usr/share/applications/com.ktamulonis.vocaltype.desktop
(cd target && sha256sum -c VocalType-Fedora44-KDE-Beta4.tar.gz.sha256)
sandbox=$(mktemp -d)
trap 'rm -rf -- "$sandbox"' EXIT
export HOME="$sandbox"
export XDG_DATA_HOME=$HOME/.local/share
tar xzf target/VocalType-Fedora44-KDE-Beta4.tar.gz -C "$HOME"
cd "$HOME"/VocalType-*
sha256sum --check --quiet SHA256SUMS
bash -n install.sh
printf 'y\ny\ny\ny\ny\ny\ny\n' | python3 setup.py
grep -h '^Exec=' "$XDG_DATA_HOME"/applications/*.desktop
test -e "$HOME/.local/lib/vocaltype-hold/keyboard-paste"
test -f "$HOME/.vim/plugin/vocaltype.vim"
test -x "$HOME/.local/bin/vocaltype-prompt"
printf 'n\nn\nn\nn\nn\nn\nn\n' | python3 setup.py
test ! -e "$HOME/.local/lib/vocaltype-hold/keyboard-paste"
python3 setup.py --remove
test ! -e "$HOME/.local/lib/vocaltype-hold/libvocalkeys.so"
echo "Kit setup, reconfiguration and removal passed"
