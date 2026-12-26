# tranScripX · Week 1 product review

Reviewed 27 December 2026 against [Make with Makey, Capture the conversation](https://makerfaire.in/makewithmakey/challenges/1). The listed deadline is 20 January at 23:59 IST.

## Approved scope

The organiser workflow was approved on 27 December 2026. Continue from the [session handoff](HANDOFF.md). The walkthrough is a design reference. The evidence below describes the existing workspace build.

Give a meetup organiser one Windows app that records a room with agreement, protects the audio and leaves a readable record for someone who missed the conversation. Keep recording and playback available before optional AI features are ready.

| Challenge requirement | Evidence in the current build | Remaining test |
| --- | --- | --- |
| Real conversation with several voices, at least two minutes, readable output | The short private sample exercises mixed Malayalam and English. A simulated microphone recorded 124.2 seconds in Edge with two repeating synthetic speakers, 41 rows and a timed export. | Record a consenting group for 3–5 minutes in a real room. Have an absent reader describe what was discussed and verify two points by replay. |
| Finished installable product | Tauri launches a local service. Bundling is off. The current launcher requires this workspace. | Install and run on a clean Windows PC without a developer terminal or preinstalled speech tools. |
| Organiser setup within five minutes | Untimed on a new machine. Speech files alone are about 4.5 GB before Python, optional Ollama and runtime libraries. | Time a new organiser from receiving the build through successful microphone capture. Record any download, setup and first-transcript times separately. |
| Agreement and visible status | Checkbox, backend agreement check, spoken start cue and a red strip. The strip still says recording on pause. A host checkbox cannot establish that every participant agreed. | Have the host ask each participant. Check the status from the back of the room, including pause and resume. Verify cancellation and permission denial. |

## Approved build order

1. **Package and verify first use.** Resolve redistribution rights for imported code and weights before sharing a build. See [provenance](review/README.md). Start with a preloaded offline kit for the venue. Bundle the local service, required DLLs, ffmpeg, speech runtime and approved models. Resolve files from the installed resources and store private data under the user's profile. Provide a CPU-compatible path and test without CUDA, developer tools or Ollama. Test with networking disconnected. A minimal installer that only records audio still needs a working offline way to produce a readable transcript.
2. **Protect the recording.** Keep the organiser screen focused on selecting a microphone, checking levels without saving, and confirming agreement. Make import separate. Start a local session before recording, append numbered chunks and acknowledge disk writes. Finalise once, recover interrupted sessions and retain the original if transcription fails. Address microphone loss, low disk space, window close and retry. Test the recording and paused states independently.
3. **Make the room view legible.** Hide history, settings and import during capture. Show a large bilingual status, elapsed recording time, input level and pause/stop controls. Clearly distinguish saving, paused, stopped and failed states. Do not claim everyone agreed on a banner. Make it possible to stop promptly if anyone withdraws.
4. **Deliver a record.** Open on readable time-linked excerpts and switch easily to the full transcript. Prioritise flagged audio, renaming speakers, correcting the script and keeping note excerpts in sync with edits. Offer a printable local copy alongside Markdown. Move raw recogniser details, questions and translation into optional tools. Require a separate sharing choice before publishing anything.

## Implementation checks

- [Desktop](desktop/src/main.rs) finds a workspace-relative service and [Tauri configuration](desktop/tauri.conf.json) disables bundling. [Runtime configuration](rust/src/config.rs) defaults to project data and model folders. [Audio conversion](rust/src/audio.rs) expects ffmpeg on PATH. [Review](rust/src/review.rs) starts a Python worker from the local virtual environment. The current Windows build targets CUDA.
- [Recorder](web/app.js) accumulates MediaRecorder blobs in memory until stop. It collects consent details at upload. A crash before upload can lose a session. [Server](rust/src/server.rs) buffers a multipart request with a 256 MiB limit. Switching to durable chunks requires a matching API and recovery tests.
- [Transcript review](web/review.js) offers playback, alternatives and editing. The saved edits appear in transcript exports. Notes are first-pass excerpts and may still contain the earlier wording. Speaker names typed at setup are consent metadata, without a verified mapping to numbered voices.
- The [speech worker](review/conversation.py) now checks repeated English words across neighbouring turns and rechecks interrupted restarts. Short samples do not establish a general accuracy rate. The synthetic microphone test had a deliberate pause mid-sentence and confused “hall” with “haul” in two repetitions. Evaluate a separate, consented mixed-language recording before changing defaults again.

## Stretch features and demonstration

The [challenge stretch goals](https://makerfaire.in/makewithmakey/challenges/1) include speaker labels, offline operation, Malayalam and Manglish, a visible signal and automated publishing. The first four have working elements locally. Test them together on the packaged build. Automatic publishing is absent and lower priority. Keep local export as the default.

Run `node scripts/test-capture.cjs` with Edge, Playwright Core, the built service and the synthetic fixture described in [review checks](review/README.md). It uses a fake microphone, a fresh database and the real recorder. It checks blocking before agreement, timer pause, resume, recording length, full review, multiple labels and text past two minutes in the export. It cannot verify physical microphones or group agreement.

For the demonstration, show a first-time organiser preparing a clean laptop, requesting agreement, recording a real group, pausing and resuming, opening the result offline, correcting one uncertain passage and exporting it. Obtain permission separately for any demonstration material that will be shared.
