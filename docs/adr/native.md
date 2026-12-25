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

## Cleanup worker

Use a separate statically linked llama.cpp process. The Whisper build and
the cleanup worker each own ggml symbols and a separate address space.
There is one private child, no HTTP listener or external model service.
The Mac script signs the child before its parent. The source tag v1.2.0
resolved to 7b923e60af99239b876f33c192b736623ab573cf. Check the archive
digest in scripts/build-worker.sh on upgrades. CPU uses six threads and
Metal requests all layers on the first GPU. Dynamic backend discovery is off.

Rust checks the model size and SHA-256 before cold load. The worker receives
only the model filename and device as arguments. Raw text is one UTF-8 line
on stdin, with special-token parsing disabled. Replies are a byte length,
elapsed milliseconds, and peak RSS in KiB, then the exact UTF-8 bytes.
The initial ready frame replaces the length with "ready". No prompt history
or KV state is carried over. Context is limited to 2048 tokens, generation
to 512. The model uses the Qwen3 non-thinking assistant prefix.
A failed Metal startup can retry on CPU before sending any dictation.
Cancellation, timeout (10 s per worker response), invalid output and unsafe
edits fail closed to cancellation or the raw transcript. Native initialization,
model hashing and OS scheduling can add time beyond that response deadline.
Release the helper after five minutes without a session, on changing models at
the next dictation or on process exit. The app keeps Whisper resident.
The preview and recovery UI keep original text in memory until dismissal
or the next session. No microphone samples are sent to this process.
