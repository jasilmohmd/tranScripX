# tranScripX · Week 1 product review

Reviewed 27 December 2026 against [Make with Makey, Capture the conversation](https://makerfaire.in/makewithmakey/challenges/1). The listed deadline is 20 January at 23:59 IST.

## Approved scope

The organiser workflow was approved on 27 December 2026. Continue from the [session handoff](HANDOFF.md). The walkthrough is a design reference. The evidence below covers the workspace and the private Windows kit.

Give a meetup organiser one Windows app that records a room with agreement, protects the audio and leaves a readable record for someone who missed the conversation. Keep recording and playback available before optional AI features are ready.

| Challenge requirement | Evidence in the current build | Remaining test |
| --- | --- | --- |
| Real conversation with several voices, at least two minutes, readable output | The short private sample exercises mixed Malayalam and English. A simulated microphone recorded 124.2 seconds in Edge with two repeating synthetic speakers, 41 rows and a timed export. | Record a consenting group for 3–5 minutes in a real room. Have an absent reader describe what was discussed and verify two points by replay. |
| Finished installable product | The private first-install script copied the kit outside the repo. WebView2 ran the adjacent service using separate test data. Local CPU and NVIDIA CUDA both produced transcripts, playback and edited Markdown without Ollama. | Install and run on a clean Windows PC without a developer terminal or preinstalled speech tools. |
| Organiser setup within five minutes | The staged kit is 5.67 GiB. Automated starts on this development laptop do not measure first use by an organiser. | Time a new organiser from receiving the build through successful microphone capture. Record any download, setup and first-transcript times separately. |
| Agreement and visible status | The unsaved microphone test, agreement gate and bilingual room view are implemented. Edge checked paused text and timer, resume and hidden controls. A checkbox cannot establish individual consent. | Have the host ask each participant. Check the status from the back of the room, including pause and resume. Verify cancellation and permission denial. |

## Approved build order

1. **Package and verify first use.** Resolve redistribution rights for imported code and weights before sharing a build. See [provenance](review/README.md). Start with a preloaded offline kit for the venue. Bundle the local service, required DLLs, ffmpeg, speech runtime and approved models. Resolve files from the installed resources and store private data under the user's profile. Provide a CPU-compatible path and test without CUDA, developer tools or Ollama. Test with networking disconnected. A minimal installer that only records audio still needs a working offline way to produce a readable transcript.
2. **Protect the recording.** Keep the organiser screen focused on selecting a microphone, checking levels without saving, and confirming agreement. Make import separate. Start a local session before recording, append numbered chunks and acknowledge disk writes. Finalise once, recover interrupted sessions and retain the original if transcription fails. Address microphone loss, low disk space, window close and retry. Test the recording and paused states independently.
3. **Make the room view legible.** Hide history, settings and import during capture. Show a large bilingual status, elapsed recording time, input level and pause/stop controls. Clearly distinguish saving, paused, stopped and failed states. Do not claim everyone agreed on a banner. Make it possible to stop promptly if anyone withdraws.
4. **Deliver a record.** Open on readable time-linked excerpts and switch easily to the full transcript. Prioritise flagged audio, renaming speakers, correcting the script and keeping note excerpts in sync with edits. Offer a printable local copy alongside Markdown. Move raw recogniser details, questions and translation into optional tools. Require a separate sharing choice before publishing anything.

## Implementation checks

- [Desktop](desktop/src/main.rs) uses adjacent resources in the [staged kit](scripts/stage-private.ps1). The workspace still has its own launcher. Automatic chose CUDA on the RTX 3060 and CPU with CUDA hidden. [Settings tests](scripts/test-device.cjs) cover persistence and switching. Check the default installation path, shortcut, disconnected use and driver-free startup on a clean PC. WebView2 and AVX2 remain prerequisites.
- [Recorder](web/record.js) and [storage](rust/src/capture.rs) persist ordered chunks before acknowledgement. [Recovery tests](scripts/test-recovery.cjs) cover a killed service, retained audio, replay and retry without Whisper, and simulated permission, space and microphone failures. An early native trial stopped unexpectedly after 12.18 seconds. Later runs passed. Verify hardware unplug, disk exhaustion and closing the actual window.
- [Review](web/review.js) opens on time-linked notes. Manual speaker names and edits update matching excerpts and Markdown. The [studio test](scripts/test-studio.cjs) generated a print PDF. Check physical print and names with real speakers.
- The [speech worker](review/conversation.py) now checks repeated English words across neighbouring turns and rechecks interrupted restarts. Short samples do not establish a general accuracy rate. The synthetic microphone test had a deliberate pause mid-sentence and confused “hall” with “haul” in two repetitions. Evaluate a separate, consented mixed-language recording before changing defaults again.

## Stretch features and demonstration

The [challenge stretch goals](https://makerfaire.in/makewithmakey/challenges/1) include speaker labels, offline operation, Malayalam and Manglish, a visible signal and automated publishing. The first four have working elements locally. Test them together on the packaged build. Automatic publishing is absent and lower priority. Keep local export as the default.

Run `node scripts/test-capture.cjs` with Edge, Playwright Core, the built service and the synthetic fixture described in [review checks](review/README.md). It uses a fake microphone, a fresh database and the real recorder. It checks blocking before agreement, timer pause, resume, recording length, full review, multiple labels and text past two minutes in the export. It cannot verify physical microphones or group agreement.

For the demonstration, show a first-time organiser preparing a clean laptop, requesting agreement, recording a real group, pausing and resuming, opening the result offline, correcting one uncertain passage and exporting it. Obtain permission separately for any demonstration material that will be shared.
