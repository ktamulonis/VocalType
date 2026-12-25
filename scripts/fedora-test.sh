#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target
gcc -Wall packaging/fedora/test-portal.c -o target/test-portal $(pkg-config --cflags --libs gtk+-3.0 atspi-2)
target/test-portal
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export XDG_DATA_HOME="$dir"
echo 'truncated' >"$dir/test.bin"
if packaging/fedora/vocaltype-model base "$dir/test.bin"; then exit 1; fi
test ! -e "$dir/com.ktamulonis.vocaltype/ggml-base.bin"
echo "Invalid model rejected"
