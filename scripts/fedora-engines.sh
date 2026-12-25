#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/fedora-env.sh
rustc --edition=2024 -O packaging/fedora/launcher.rs -o target/vocal-type
# whisper-rs-sys does not track changes in GGML_* environment variables.
# Rebuild its CMake cache for each ISA, retaining unrelated Rust dependencies.
for variant in generic avx2; do
  if [[ $variant == avx2 ]]; then
    export GGML_AVX=ON GGML_AVX2=ON GGML_FMA=ON GGML_F16C=ON GGML_BMI2=ON GGML_SSE42=ON
  fi
  cargo clean --release -p whisper-rs-sys
  cargo build --release --locked --features custom-protocol
  cp target/release/vocal-type "target/vocal-type-$variant"
done
