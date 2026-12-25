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
npm run tauri -- build --bundles app
codesign --force --timestamp=none --sign "$identity" "$app"
codesign --verify --strict "$app"
