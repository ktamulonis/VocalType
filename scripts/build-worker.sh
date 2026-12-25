#!/bin/sh
set -eu
root="$PWD/target"
mkdir -p "$root"
archive="$root/llama.tar.gz"
if [ ! -f "$archive" ]; then
    curl -fLsS --retry 3 https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/v1.2.0 -o "$archive.tmp"
    mv "$archive.tmp" "$archive"
fi
test "$(shasum -a 256 < "$archive" | cut -d' ' -f1)" = 37b7738ab4410424bc0534720c39b9cfd0157f2ee99f971b2428f512c386f895 || { echo 'Incorrect llama.cpp source checksum'; exit 1; }
src="$root/llama.cpp-1.2.0"
if [ ! -f "$src/CMakeLists.txt" ]; then tar xzf "$archive" -C "$root"; fi
cmake -S native -B target/native -DLLAMA_SOURCE="$src" -DCMAKE_BUILD_TYPE=Release
cmake --build target/native --target vocal-clean --parallel 8
