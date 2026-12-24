# Native inference experiment

macOS 26.6.2 arm64, Rust 1.91.1, Node 26.7.0. Run
`sh scripts/link.sh /path/to/ggml-base.bin` on the development Mac.
Homebrew whisper.cpp 1.9.4 and llama.cpp 0.4.1 reference ggml 0.23 and
0.24 respectively with the same install name. With 0.24 installed, both
linked, llama backend initialized and Whisper Base loaded and freed on CPU.
This does not establish ABI safety, concurrent inference or generation.
Test a pinned Qwen GGUF and repeated CPU/Metal runs before shipping cleanup.
The app separately embeds whisper-rs 0.16 (whisper.cpp 1.8.3) from Cargo.lock.
Keep the Homebrew probe out of the bundle.
