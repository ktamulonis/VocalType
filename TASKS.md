# Delivery checklist
- [x] 0 Inspect empty remote and ARM64 Mac, preserve original specification.
- [ ] 0 Exercise fixed Unicode shortcut and focus probes on macOS and native KDE Wayland.
- [ ] 0 Link both engines, test CPU and Metal with pinned weights, verify unload and isolation.
- [ ] 1 Ship shell, shortcuts, menu, status, preferences and CI on both desktops.
- [ ] 2 Verify offline microphone to editor, silence, cancellation and recovery on both.
- [ ] 3 Validate Qwen cleanup and multilingual invariants with raw fallback.
- [ ] 4 Test opt-in context, exclusions and adversarial input.
- [ ] 5 Benchmark warm chunks and complete verified model wizard.
- [ ] 6 Pass PLAN section 18 on clean DMG and RPM installs before release.
- [ ] 7 Test Windows adapter and installer on real hardware.
- [ ] 8 Assess other desktops separately.

## Mac prototype evidence
- [x] Build arm64 .app, check WebView IPC and register global chords.
- [x] Verify local Base checksum and run CPU and GPU-requested JFK recognition.
- [x] Link installed C++ libraries and initialize both backends in a probe.
- [ ] Run README live TextEdit probe, denied permissions and microphone matrix.
- [ ] Validate device changes, noise, resampling quality and cancellation latency.
- [ ] Add configurable chords, app-specific adapters and guarded recovery tests.
- [x] User verified microphone preview. Reproduced the TextEdit-only restriction in code.
- [x] Verify foreground check on Apple Terminal with Codex and missing tty.
- [ ] Live Codex test with Automation allowed and denied. Verify accented text, long single lines, switched tabs, secure input, ordinary shell exclusion, no Return and no clipboard mutation.
- [x] Reproduce Launch Services Accessibility denial despite direct CLI probe passing. Verify Apple Development designated requirement on local build.
- [x] Disposable Terminal raw-mode receiver matched all 31 UTF-8 bytes of a fixed phrase including an accent. Test helper substituted the receiver process name, checked its PID and used the production event path. App permission and live Codex delivery still require separate checks.
- [x] Add optional transient live draft and reuse pause-delimited speech without committing provisional text.
- [ ] Measure continuous vs paused speech latency, compare accuracy across boundaries and verify draft visibility and cancellation on a live Mac.
- [x] Benchmark pinned Qwen3 1.7B and 4B Q4_K_M on M4 Max CPU and Metal, record timings, resident memory and cleanup regressions.
- [x] Add selectable local Clean mode, private native helper, idle release, original transcript recovery and conservative raw fallback.
- [ ] Validate real multilingual microphone-to-insertion latency with Clean enabled, improve self-correction handling and measure whole-app memory.
