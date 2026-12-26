# tranScripX session handoff

Updated 27 December 2026 · Windows · `E:\Work\tranScripX` · branch `main`

## Resume here

The user approved the organiser workflow and priorities in [CHALLENGE.md](CHALLENGE.md). Proceed with implementation on resume. This handoff covers the existing build and approved work. The redesign has not shipped.

**First task — make a private Windows build run outside the repo.** Start with the launcher and resource paths. Prepare the files under `.build`, then copy the staged bundle to a fresh folder under the Windows temporary directory outside the repo. Give it separate writable test data and launch from an unrelated working directory. This prevents parent-folder discovery from silently using the workspace service. Verify the packaged service, microphone UI, offline transcription, playback and export. Record which dependencies still come from the development machine. A successful run on this laptop leaves the clean-PC test open.

1. Inspect [desktop startup](desktop/src/main.rs), [Tauri config](desktop/tauri.conf.json), [runtime paths](rust/src/config.rs), [audio conversion](rust/src/audio.rs), [review worker launcher](rust/src/review.rs) and [build script](scripts/build-desktop.ps1). The app currently searches parent folders for the Rust executable. Bundling is disabled. The engine expects the project tree, ffmpeg on PATH, a Python environment and local models.
2. Separate read-only resources from writable per-user data. Preserve the existing workspace launcher and user sessions. Test with `TRANSCRIPX_ROOT`, `TRANSCRIPX_DATA` and `TRANSCRIPX_MODELS` as appropriate. Plan a CPU path for machines without CUDA and keep Ollama optional. Budget about 4.5 GB for current speech files alone.
3. Work toward a preloaded installer. Time a first-time nontechnical organiser on a clean Windows PC with no developer dependencies. Target under five minutes to first capture and verify a readable result offline. Resolve redistribution rights before sharing any bundle. Local staging can proceed now.

## Approved product decisions

- Build for a meetup organiser using a Windows laptop. Prioritise accuracy over speed, keep full bilingual review and Latin Manglish as defaults, and keep advanced controls optional.
- **Setup and agreement.** Show readiness, microphone choice and an explicit unsaved level check. Separate import from live recording. Explain storage and intended sharing. Confirm agreement before capture.
- **Protect the audio.** Replace the in-memory recording and single final upload with durable ordered chunks, acknowledgements, recovery and safe finalisation. Handle microphone loss, low disk space, early close and transcription retry. Start in [web/app.js](web/app.js) and [rust/src/server.rs](rust/src/server.rs).
- **Room view.** Show large English and Malayalam recording or paused status, timer, levels and clear controls. Hide history, import and settings during capture. Fix the observed bug where the banner still says recording while paused. Extend [the capture test](scripts/test-capture.cjs) to assert the banner state. It currently logs the banner and checks the timer.
- **Review and export.** Lead with time-linked notes. Keep full text, replay, flagged passages, editing and speaker naming accessible. Refresh note excerpts after edits. Today edits update the transcript and its Markdown export while notes keep first-pass wording. Add a printable copy. Keep publishing opt-in and lower priority.

## Local evidence and open questions

Open these files directly on this laptop. They are private, ignored by Git and absent from a fresh clone.

| Path relative to the repo | Purpose |
| --- | --- |
| `reference\tranScripX-review\v3\Walkthrough.html` | Approved four-step concept with a toggle for current screenshots. Controls simulate the proposed experience. |
| `reference\tranScripX-review\v3\Comparison.html` | Replay v2 and v3 against the original AAC. Passages 4 and 5 contain the changes. Keep the AAC in its original location. |
| `reference\tranScripX-review\v3\` | Transcript.md, Notes.md, session.json and screenshots. Keep earlier reviews intact and use a fresh directory for future runs. |

The last implementation checkpoint was `b747075` after `4649a7a` and `2cfc89f`. The speech changes run in the Python worker on new full-review jobs. Re-import to compare. The 42.45-second private sample produced two speakers and 17 rows. V3 recovered a repeated English word around 19 seconds and a restart around 25 seconds. The question ending near 13 seconds, part of the reply near 19 seconds and the overlapping end around 39 seconds remain uncertain. No independent word error rate is available.

The previous Edge run used a looping synthetic English microphone. It recorded 124.2 seconds, two speaker labels and 41 rows, with a timed export beyond two minutes. It confused “hall” with “haul” twice. A real consented discussion of at least two minutes with several speakers is still needed. Aim for 3–5 minutes of mixed speech and verify the room indicator from a distance. Check the [challenge plan](CHALLENGE.md) before claiming readiness.

## Local commands and safeguards

Run PowerShell from the project root. The existing desktop starts with `.\tranScripX.cmd`. It uses `desktop\target\release\transcripx-studio.exe` and `.build\backend\release\transcripx-engine.exe`. A legacy browser server may also be running. Check live processes before rebuilding. Windows can lock open executables. Preserve any active recording and use separate output paths for tests.

```powershell
Set-Location E:\Work\tranScripX
git status -sb
git log -4 --oneline
Get-Process -Name 'transcripx*' -ErrorAction SilentlyContinue | Select-Object Id,Path
```

[README.md](README.md) covers setup. Rebuild embedded web assets and Rust changes with `.\scripts\build-desktop.ps1` when the target executables are free. It runs the CUDA Rust tests. Run [worker and model checks](review/README.md#checks) separately. The previous runs passed 16 review, 20 Vartha, 3 benchmark and 4 Rust tests. Rerun affected tests after changes.

```powershell
# This laptop's Playwright Core location
$env:NODE_PATH = 'D:\npm-global\node_modules\@playwright\cli\node_modules'
node scripts/test-capture.cjs
$env:TEST_FULL = '1'
node scripts/test-studio.cjs
Remove-Item Env:TEST_FULL
```

These scripts use Edge, a separate database and `data\test_conversation.wav`. Generate that synthetic fixture with `.\scripts\make_test_audio.ps1` if absent. Full studio checks use local Ollama. The capture test runs for over two minutes plus processing time.

Keep recordings, generated reviews, databases, models and local builds out of Git. Treat `E:\Work\vartha` as the source reference. See [provenance](review/README.md#provenance) before distributing imported code or weights. No public release or external sharing has been authorised.

At the next checkpoint update this file and the evidence table in [CHALLENGE.md](CHALLENGE.md) with results, remaining checks and the next concrete task.
