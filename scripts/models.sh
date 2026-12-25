#!/bin/sh
set -eu
dir="${VOCALTYPE_MODELS:-$HOME/Library/Application Support/com.ktamulonis.vocaltype}"
mkdir -p "$dir"
while read -r size owner revision bytes hash; do
  [ "${1:-all}" = all ] || [ "$1" = "$size" ] || continue
  model="Qwen3-${size}B"
  file="$model-Q4_K_M.gguf"
  verify() {
    [ "$(wc -c < "$1" | tr -d ' ')" = "$bytes" ] &&
    [ "$(shasum -a 256 < "$1" | cut -d' ' -f1)" = "$hash" ]
  }
  if [ -f "$dir/$file" ] && verify "$dir/$file"; then continue; fi
  tmp=$(mktemp "$dir/.download.XXXXXXXX")
  trap 'rm -f "$tmp"' EXIT
  curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 "https://huggingface.co/$owner/$model-GGUF/resolve/$revision/$file" -o "$tmp"
  verify "$tmp" || exit 1
  mv "$tmp" "$dir/$file"
  echo "Verified $file"
done < models/cleanup.tsv
