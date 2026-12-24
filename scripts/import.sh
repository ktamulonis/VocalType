#!/bin/sh
set -eu
dir="$HOME/Library/Application Support/com.ktamulonis.vocaltype"
mkdir -p "$dir"
tmp=$(mktemp "$dir/base.XXXXXXXX")
trap 'rm -f "$tmp"' EXIT
cp "$1" "$tmp"
test "$(shasum -a 256 < "$tmp" | cut -d' ' -f1)" = 60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe || { echo 'Incorrect Whisper Base checksum'; exit 1; }
mv "$tmp" "$dir/ggml-base.bin"
