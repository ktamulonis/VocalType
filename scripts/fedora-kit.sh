#!/usr/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
file=vocaltype-0.1.0-0.4.beta4.fc44.x86_64.rpm
rpmfile="${1:-target/beta4/$file}"
digest=93fe7e5985e2a72115aa0f58bf85b620a3b164bf5b12b30a2b0a3084dd139e23
if [[ -z ${1:-} && ! -f $rpmfile ]]; then
    mkdir -p target/beta4
    download=$(mktemp target/beta4/download.XXXXXX)
    trap 'rm -f "$download"' EXIT
    curl -fLsS --retry 3 "https://github.com/ktamulonis/VocalType/releases/download/fedora-v0.1.0-beta.4/$file" -o "$download"
    echo "$digest  $download" | sha256sum -c
    mv "$download" "$rpmfile"
fi
echo "$digest  $rpmfile" | sha256sum -c
mkdir -p target
work=$(mktemp -d target/kit.XXXXXX)
name=VocalType-Fedora44-KDE-Beta4
out="$work/$name"
mkdir "$out"
if [[ -n ${2:-} ]]; then
    cp "$2" "$out/libvocalkeys.so"
else
    pkg-config --print-errors --exists gtk+-3.0 atspi-2
    gcc -O2 -Wall -shared -fPIC -DVT_HOLD_HELPER src-tauri/linux.c -o "$out/libvocalkeys.so" $(pkg-config --cflags --libs gtk+-3.0 atspi-2)
fi
cp "$rpmfile" "$out/$file"
if [[ -z ${3:-} ]]; then
    sh scripts/build-worker.sh --avx2
fi
cp "${3:-target/fast-clean/vocal-clean}" "$out/vocal-clean-avx2"
cp target/llama.cpp-1.2.0/LICENSE "$out/LICENSE.llama"
cp packaging/fedora/kit/{install.sh,setup.py,README.md} packaging/fedora/{vocaltype-hold-launch,vocaltype-hold.py,vocaltype_cleanup.py,vocaltype-mode.py,vocaltype_paste.py,vocaltype-prompt,vocaltype-codex.bash,vocaltype.vim} LICENSE THIRD_PARTY_NOTICES.md "$out/"
(cd "$out"; sha256sum * > SHA256SUMS; sha256sum -c --quiet SHA256SUMS)
tar -czf "target/$name.tar.gz" --owner=0 --group=0 -C "$work" "$name"
(cd target; sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out"
