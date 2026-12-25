# Development dependency notes

The MIT license in this repository covers original VocalType code.
Cargo.lock and package-lock.json identify the resolved dependencies.

- [Whisper.cpp](https://github.com/ggml-org/whisper.cpp) MIT via whisper-rs 0.16.
- [Whisper model](https://github.com/openai/whisper/blob/main/LICENSE) MIT, supplied separately.
- [Tauri and plugins](https://github.com/tauri-apps/tauri) Apache-2.0 or MIT.
- [CPAL](https://github.com/RustAudio/cpal) Apache-2.0.
- [Stimulus](https://github.com/hotwired/stimulus), [Tailwind](https://github.com/tailwindlabs/tailwindcss) and [Vite](https://github.com/vitejs/vite) MIT. TypeScript Apache-2.0.
- [Llama.cpp](https://github.com/ggml-org/llama.cpp) MIT, private local cleanup helper and developer probe.

Complete transitive attribution, source revision audit, SBOM and model
redistribution review are pending before distribution.

## Optional Clean profiles

- [Qwen3 1.7B](https://huggingface.co/Qwen/Qwen3-1.7B) quantized by
  [Unsloth](https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/tree/d7f544eead698dbd1f15126ef60b45a1e1933222), Q4_K_M, Apache-2.0.
- [Qwen3 4B GGUF](https://huggingface.co/Qwen/Qwen3-4B-GGUF/tree/bc640142c66e1fdd12af0bd68f40445458f3869b), official Q4_K_M, Apache-2.0.
- [Apache 2.0 license](https://www.apache.org/licenses/LICENSE-2.0).
  Weights are downloaded separately. Exact artifact sizes and SHA-256
  values are pinned in models/cleanup.tsv. The eight benchmark examples
  are synthetic project fixtures, not user recordings.
