#!/bin/sh
set -eu
# Keep the same signing requirement between local builds. No secrets in Git.
identity=${VOCALTYPE_SIGN_ID:-}
if [ -z "$identity" ]; then
  ids=$(security find-identity -v -p codesigning | awk '/"Apple Development:/{print $2}')
  if [ "$(printf '%s\n' "$ids" | grep -c .)" != 1 ]; then
    echo 'Set VOCALTYPE_SIGN_ID to the desired local development signing identity.' >&2
    exit 1
  fi
  identity=$ids
fi
app=target/release/bundle/macos/VocalType.app
sh scripts/build-worker.sh
npm run tauri -- build --bundles app
helper="$app/Contents/MacOS/vocal-clean"
cp target/native/vocal-clean "$helper"
cp target/llama.cpp-1.2.0/LICENSE "$app/Contents/Resources/llama-LICENSE"
codesign --force --timestamp=none --sign "$identity" "$helper"
codesign --force --timestamp=none --sign "$identity" "$app"
codesign --verify --strict "$app"
