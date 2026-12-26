#!/bin/sh
set -eu
digest() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi; }
root="$PWD/target"
mkdir -p "$root"
archive="$root/llama.tar.gz"
if [ ! -f "$archive" ]; then
    curl -fLsS --retry 3 https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/v1.2.0 -o "$archive.tmp"
    mv "$archive.tmp" "$archive"
fi
test "$(digest < "$archive" | cut -d' ' -f1)" = 37b7738ab4410424bc0534720c39b9cfd0157f2ee99f971b2428f512c386f895 || { echo 'Incorrect llama.cpp source checksum'; exit 1; }
src="$root/llama.cpp-1.2.0"
if [ ! -f "$src/CMakeLists.txt" ]; then tar xzf "$archive" -C "$root"; fi
build=target/native
if [ "${1:-}" = --avx2 ]; then
    build=target/fast-clean
    set -- -DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_F16C=ON -DGGML_FMA=ON -DGGML_BMI2=ON -DGGML_SSE42=ON -DGGML_AVX512=OFF
fi
cmake -S native -B "$build" "$@" -DLLAMA_SOURCE="$src" -DCMAKE_BUILD_TYPE=Release
cmake --build "$build" --target vocal-clean --parallel "${CMAKE_BUILD_PARALLEL_LEVEL:-8}"
