# Local cleanup benchmark

2026-12-24 · macOS 26.6.2 · Apple M4 Max · 36 GiB unified memory.
Run `sh scripts/models.sh && sh scripts/build-worker.sh && node scripts/bench.mjs`
in the project root. [Measurements and fixed examples](benchmark-m4-max.json)
include the pre-validation model output. These timings cover only cleanup.

| Qwen3 Q4_K_M | Device | Load ms | First ms | Warm median ms | Warm p95 ms | Peak RSS GiB | Loaded idle RSS GiB | Exact / 8 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1.7B | CPU | 687 | 513 | 496 | 549 | 2.43 | 2.43 | 3 |
| 1.7B | Metal | 137 | 310 | 107 | 135 | 1.40 | 1.40 | 3 |
| 4B | CPU | 1505 | 1232 | 1197 | 1295 | 5.09 | 5.09 | 5 |
| 4B | Metal | 187 | 265 | 246 | 287 | 2.76 | 2.76 | 5 |

Each row uses a fresh process, one initial request, then three passes over
eight short English/Spanish examples. Nearest-rank percentiles use the 24
warm requests. Worker initialization excludes download, SHA verification
and process launch. Files were recently read, so this is not a cold-disk
test. Peak uses getrusage, idle uses ps after the last request before
unloading. RSS covers the helper alone and may not include all GPU memory.
The figures exclude the UI, Whisper, insertion and recording. No claims
about whole-app latency, battery use, Fedora or Windows follow from these tests.

Prefer 4B on this machine when cleanup is wanted. It preserved the negated
invoice amount, formatted the question, cleaned the Spanish sentence and
kept the code path. Both sizes retained an initial filler in one case.
The 4B model retained both Monday and Tuesday instead of resolving the
correction. The smaller model incorrectly kept Monday alone. The Rust
guard now rejects that wrong-day edit. The smaller model also removed
the first clause of a dictated instruction, which the overlap check rejects.

Exact matches penalize minor punctuation differences. This small set is for
regression testing, not an independent accuracy estimate. The editing prompt
was revised during development and contains a near match for the first case.
Test additional spontaneous speech before enabling cleanup by default.

## Signed application check

With Whisper Base resident, the packaged app's `--check-clean` command
verified the negative invoice example twice on each model through Rust
and the signed helper. The first 1.7B call took 6458 ms and the next
126 ms. Switching to 4B took 5019 ms, then 277 ms. Both used Metal.
These single observations include verification, worker launch and model
startup on first use. Expect a pause after a cold start or idle unload.
