# tranScripX session handoff

Updated 27 December 2026 · Windows · `E:\Work\tranScripX` · branch `main`

## Resume here

The approved organiser workflow is implemented locally. The user also asked for a monochrome glass interface, automatic GPU preference and a manual switch. **Next checkpoint — validate first use on clean Windows and a real room recording.** The private kit is for this laptop only until the [provenance and redistribution review](review/README.md#provenance) is resolved.

**Public source boundary** · The owner authorised publishing to `jasilmohmd/tranScripX` with `review/vartha/` excluded from every commit. On the original laptop, local `main` retains the complete history. Only the filtered `public-main` branch goes to `origin/main`. Never merge the full local history into the public branch or push all refs. Verify excluded paths and blobs across the entire public history before each push. The ignore rule alone cannot protect previously tracked files.

## Private build and operation

- Use [README](README.md#stage-and-check-the-private-kit) to rebuild. The private kit under `.build/private-kit` is 6,090,413,802 bytes at this checkpoint. Its 19 speech files total 4,508,928,708 bytes. Tauri's own installer is still disabled. The local copy installer supports first installation under the user's Programs folder. The test destination bypasses shortcut creation and automatic launch. There is no upgrade or uninstaller yet.
- The packaged launcher resolves the adjacent resources folder, starts a CPU service and stores data separately under `%LOCALAPPDATA%\local.transcripx.desktop\sessions` unless TRANSCRIPX_DATA is set. Keep the existing workspace launcher and data separate. The kit includes Python 3.13 with isolated search paths, the worker, ffmpeg, VC runtime, Sherpa, ONNX and CUDA runtime files. Windows, WebView2, AVX2 and optional NVIDIA drivers still come from the host. Ollama defaults off in the kit.
- **Settings → Whisper transcription** persists Automatic, CPU or NVIDIA GPU in SQLite. Automatic probes a separate process for a loaded Whisper context and CUDA backend. It falls back on a failed probe or GPU job. Forced GPU reports a retryable error if unavailable. The probe is cached until restart. Bilingual checks and speaker detection use CPU. The original development command still builds with CUDA.
- [Recorder](web/record.js) sends numbered WebM chunks. [Storage](rust/src/capture.rs) syncs each write before committing offsets and acknowledging it. A new service can recover saved audio after a crash. Unsaved tail audio may be lost. Low-space protection uses a 32 MiB floor on Windows. Import remains a separate multipart upload limited to 256 MiB. Keep a single service per data folder.
- The setup screen offers a 15-second unsaved level test. Import and recording have separate agreement wording. Paused capture freezes the timer and switches the dark room view to light. A muted track pauses and requires manual resume after unmute, or stops after ten seconds. A lost track stops. Notes open first, edits and names refresh linked excerpts without reselecting sections, and Print includes notes and transcript. Optional tools are collapsed.

## Verification on this laptop

- Copied a fresh staged kit to a Windows temp directory outside the repo and updated the test copy with the final executables and CUDA folder. [Native test](scripts/test-kit.cjs) uses the actual WebView2 window, a different working directory, a new profile and session directory, a synthetic mic, System32-only PATH and no Ollama. CPU and Automatic CUDA both completed full review, playback and edited timed Markdown. Automatic chose the RTX 3060. [Device test](scripts/test-device.cjs) verified CPU fallback with CUDA hidden and persisted device choices after restarting. Network adapters were left connected.
- [Capture](scripts/test-capture.cjs) passed in Edge with 124.2 seconds, two synthetic speakers and 41 transcript rows on CPU. The check includes no saved session from the level test, a paused banner assertion, frozen timer, persisted chunks and timed export. [Recovery](scripts/test-recovery.cjs) passed with consent rejected, simulated denial, mute/unmute, an abrupt service kill, interrupted WebM recovery, replay without a model, retry, original byte retention, simulated low space and track loss.
- [Studio](scripts/test-studio.cjs) passed with CUDA and local Ollama, including replay, edits, restore, naming, Markdown, print CSS and PDF generation, optional tools and deletion. See ignored `.build/kit-*.png` and `.build/test-print.pdf`. Seven Rust tests passed in each build, plus 16 review, 20 Vartha and 3 benchmark tests. Model digest checks passed.
- One early native synthetic run stopped unexpectedly after 12.18 seconds. Thirteen chunks survived. The cause was not established. Later runs passed. Recheck microphone interruption, pause, window close, low disk and native export on real hardware. Time a nontechnical organiser from receipt through first capture, test with networking disconnected, and verify an absent reader can follow a consented 3–5 minute group conversation. Keep these open even if automated tests pass.

Forcing CPU with a working GPU passed playback, notes edits and Markdown. Its automated CloseMainWindow request left that test pair open after the WebView debugging connection closed. Only the finished synthetic test pair was stopped. The test now checks process exit. A second fresh installation of the complete kit copied 20,235 files with zero failures. Automatic selected NVIDIA GPU, recorded 16.5 seconds with two synthetic voices, completed full review, replay and edited export, and exited cleanly. Verify normal window shutdown and relaunch manually too. The staged kit and synthetic screenshots remain in `.build`.

## Local evidence and open questions

Open these files directly on this laptop. They are private, ignored by Git and absent from a fresh clone.

| Path relative to the repo | Purpose |
| --- | --- |
| `reference\tranScripX-review\v3\Walkthrough.html` | Approved four-step concept with a toggle for current screenshots. Controls simulate the proposed experience. |
| `reference\tranScripX-review\v3\Comparison.html` | Replay v2 and v3 against the original AAC. Passages 4 and 5 contain the changes. Keep the AAC in its original location. |
| `reference\tranScripX-review\v3\` | Transcript.md, Notes.md, session.json and screenshots. Keep earlier reviews intact and use a fresh directory for future runs. |

The last implementation checkpoint was `b747075` after `4649a7a` and `2cfc89f`. The speech changes run in the Python worker on new full-review jobs. Re-import to compare. The 42.45-second private sample produced two speakers and 17 rows. V3 recovered a repeated English word around 19 seconds and a restart around 25 seconds. The question ending near 13 seconds, part of the reply near 19 seconds and the overlapping end around 39 seconds remain uncertain. No independent word error rate is available.

An earlier Edge run used a looping synthetic English microphone. It recorded 124.2 seconds, two speaker labels and 41 rows, with a timed export beyond two minutes. It confused “hall” with “haul” twice. A real consented discussion of at least two minutes with several speakers is still needed. Aim for 3–5 minutes of mixed speech and verify the room indicator from a distance. Check the [challenge plan](CHALLENGE.md) before claiming readiness.

## Local commands and safeguards

Run PowerShell from the project root. The existing desktop starts with `.\tranScripX.cmd`. It uses `desktop\target\release\transcripx-studio.exe` and `.build\backend\release\transcripx-engine.exe`. A legacy browser server may also be running. Check live processes before rebuilding. Windows can lock open executables. Preserve any active recording and use separate output paths for tests.

```powershell
Set-Location E:\Work\tranScripX
git status -sb
git log -4 --oneline
Get-Process -Name 'transcripx*' -ErrorAction SilentlyContinue | Select-Object Id,Path
```

[README.md](README.md) covers setup. Rebuild embedded web assets and Rust changes with `.\scripts\build-desktop.ps1` when the target executables are free. It runs the CUDA Rust tests. Run [worker and model checks](review/README.md#checks) separately. Rerun affected tests after changes.

```powershell
# This laptop's Playwright Core location
$env:NODE_PATH = 'D:\npm-global\node_modules\@playwright\cli\node_modules'
node scripts/test-recovery.cjs
node scripts/test-capture.cjs
$env:TEST_FULL = '1'
node scripts/test-studio.cjs
Remove-Item Env:TEST_FULL
```

These scripts use Edge, a separate database and `data\test_conversation.wav`. Generate that synthetic fixture with `.\scripts\make_test_audio.ps1` if absent. Full studio checks use local Ollama. The capture test runs for over two minutes plus processing time.

Keep recordings, generated reviews, databases, models and local builds out of Git. Treat `E:\Work\vartha` as the source reference. See [provenance](review/README.md#provenance) before distributing imported code or weights. Public source approval excludes the private kit and its dependencies.

At the next checkpoint update this file and the evidence table in [CHALLENGE.md](CHALLENGE.md) with results, remaining checks and the next concrete task.
