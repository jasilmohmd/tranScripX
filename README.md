# tranScripX

Challenge: Week 1 — Capture the conversation
Team: Muhammed Jasil · City: Calicut

tranScripX turns a discussion into a speaker-labelled transcript and readable notes on a Windows laptop. The local pipeline works offline once the required tools and models are installed.

**Public checkout** · The public repository excludes the eight Vartha-derived files in `review/vartha/`. Choose **Fast · Whisper only** for transcription with the public source. Full specialist review, its regression tests and the private kit require the separate files described in [provenance](review/README.md#provenance). Recordings, model weights and compiled builds are also excluded.

**Continuing development?** Start with [HANDOFF.md](HANDOFF.md) for the approved direction, current checkpoint and next task. The [challenge plan](CHALLENGE.md) lists the acceptance tests.

## Windows desktop

**Private test kit.** Run `.build\private-kit\transcripx-studio.exe` directly or use **Install locally.cmd** in that folder for a first per-user installation with a Start menu shortcut. The installer declines to overwrite an existing installation. The 5.67 GiB kit targets Windows x64 with AVX2 and the system WebView2 runtime. It includes a CPU service, CUDA worker, speech files, ffmpeg, runtime DLLs and isolated Python worker. Keep the entire kit private pending [distribution review](review/README.md#provenance).

**Settings → Whisper transcription** defaults to **Automatic**. The app checks whether Whisper can initialise the model and a CUDA backend with the installed NVIDIA driver. Automatic prefers a working GPU, then uses CPU if the probe or GPU job fails. Choose **CPU** or **NVIDIA GPU** to override that choice for subsequent transcriptions. A forced GPU failure keeps the audio for retry after selecting CPU or Automatic. Settings persist in the session database. The sidebar shows the selected device and the session shows the device used. Speaker detection and bilingual review still run on CPU.

The packaged app saves sessions under `%LOCALAPPDATA%\local.transcripx.desktop\sessions`. The separate workspace launcher **tranScripX.cmd** still uses the development engine and project data folder. Rebuild before using changed web assets. Each desktop starts its own Rust service on a free loopback port. Use a different absolute TRANSCRIPX_DATA folder for tests.

1. Choose a microphone. **Test microphone** shows levels for up to 15 seconds without creating a session. Explain local storage and planned sharing, ask everyone and confirm agreement. For an existing file, choose **Import audio** instead. Full review and Latin Manglish are the defaults.
2. **Pause** freezes the timer and changes the room display. **Stop & save** releases the microphone and finishes pending writes before transcription. Each numbered audio chunk is acknowledged after writing to disk. If the app closes early, open the unfinished conversation and choose **Recover saved audio**. Unacknowledged audio can be lost. A microphone interruption may require manual resume or stop.
3. Replay audio while processing or retry if transcription fails. Open **Notes** to replay an excerpt. In **Transcript**, check flagged lines, correct wording and name speakers after listening. Edits refresh matching excerpts and Markdown. **Print** includes notes and transcript. Optional questions and translation are under **More tools**. They require local Ollama, disabled in the kit unless TRANSCRIPX_LLM_ENABLED is set to 1.
4. Deleting the conversation leaves separately exported files and the original import in place. Share copies only with permission.

Full review uses Koyal, Gama, Parakeet and Zipformer on the CPU. It transcribes longer passages before assigning speakers and rechecks short replies. Use the flagged lines filter to review overlaps and uncertain readings. Stereo recordings may have separate interruption suggestions. Full review can take longer than the recording. See [model provenance, limitations and tests](review/README.md). Accuracy on natural conversations still needs checked references. Re-import older recordings to use the new models in a separate session.

### Rebuild on this Windows laptop

Use this machine's existing VS 2022 Build Tools, CUDA 13.4, libclang, Rust, WebView2, Python, uv, curl and ffmpeg. Provision Whisper and speaker models as documented below. Install the optional local Ollama model for notes, questions and translation.

```powershell
uv venv .review-venv --python 3.13
uv pip install --python .review-venv\Scripts\python.exe -r review\requirements.txt
.\.review-venv\Scripts\python.exe review\provision.py
.\scripts\build-desktop.ps1
.\tranScripX.cmd
```

### Stage and check the private kit

On the build laptop, use a provisioned review environment and the actual ffmpeg executable. The script builds in separate CPU and desktop output folders and verifies the staged specialist files. To test without changing the Start menu, copy to a **new** external folder using the installer test variable.

```powershell
.\scripts\stage-private.ps1
$kit = Join-Path $env:TEMP ("tranScripX test " + [guid]::NewGuid())
$env:TRANSCRIPX_TEST_INSTALL = $kit
try { & '.\.build\private-kit\Install locally.cmd' } finally { Remove-Item Env:TRANSCRIPX_TEST_INSTALL }
$env:NODE_PATH = 'D:\npm-global\node_modules\@playwright\cli\node_modules'
node scripts/test-kit.cjs $kit
# On a CUDA-capable test machine, also check fallback and persisted overrides
node scripts/test-device.cjs $kit
```

The WebView2 test starts the external executable with a fresh profile and the synthetic microphone fixture. See [HANDOFF.md](HANDOFF.md) for open checks. This is a local staging workflow. No public installer has been approved.

### Browser and CLI

```powershell
cd E:\Work\tranScripX
.\.build\backend\release\transcripx-engine.exe serve --port 8766
```

CLI transcription:

```powershell
.\.build\backend\release\transcripx-engine.exe transcribe meeting.wav --language ml --out notes.md --session-json data\private-session.json
```

## The problem

Conversations in Kerala often switch languages in the middle of a sentence. tranScripX records with visible consent, checks bilingual readings against the audio and keeps a separate Manglish view. Listeners can replay uncertain phrases and correct them before exporting.

## Demo

[Watch the 98-second walkthrough](https://jasilmohmd.github.io/tranScripX/) · [Download the MP4](https://raw.githubusercontent.com/jasilmohmd/tranScripX/main/docs/tranScripX-demo.mp4)

Who will send the registration link? Two synthetic voices from ChatGPT Sound plan a robotics workshop in Malayalam and English. Watch the organiser replay the question, correct the Manglish draft and export the notes.

This screen recording uses the local Windows build with bilingual review. The public checkout supports Whisper without the private review modules. Processing and some edits are shortened. A real group discussion still needs testing.

| Recording | Reviewing the draft | Corrected notes |
| --- | --- | --- |
| [![Live recording with a Malayalam status and waveform](docs/recording.png)](docs/recording.png) | [![Comparing Malayalam readings against the Manglish draft](docs/review.png)](docs/review.png) | [![Reviewed notes with replay buttons and speaker names](docs/notes.png)](docs/notes.png) |

## How it works

```mermaid
flowchart LR
    A[Browser UI<br/>consent + record] -->|ordered WebM chunks or file import| B[Local server<br/>Rust + axum]
    B --> C[ffmpeg<br/>16 kHz mono wav]
    C --> D[Whisper large-v3-turbo<br/>whisper.cpp / whisper-rs]
    C --> E[Speaker diarization<br/>sherpa-onnx pyannote + TitaNet]
    D --> F[Merge words with speaker turns]
    E --> F
    E --> R[Local bilingual decoding and phrase review]
    R --> H[Editable Manglish display]
    F --> H
    R --> G[Local Ollama notes]
    G --> I
    H --> I[SQLite + Markdown export]
```

1. **Consent-first capture** — the browser UI requires an explicit "everyone agrees" confirmation before recording, shows large bilingual recording and pause states, and uses a spoken cue when a local English voice is available.
2. **Local pipeline** — the server converts audio with ffmpeg, transcribes with Whisper large-v3-turbo (token timestamps), diarizes with sherpa-onnx (pyannote segmentation + TitaNet speaker embeddings), and merges word timings with speaker turns.
3. **Review and notes** — full review rechecks the audio. A deterministic transliterator renders Malayalam in Latin characters while retaining English. Notes quote timestamped lines and follow corrections. Local Qwen3 can select line numbers for highlights, decisions and actions. Without it, the app still extracts questions and highlights.
4. **Output** — notes and transcript are stored in SQLite and can be printed or exported as Markdown.

## Bill of materials

| Part | Qty | ₹ | Link |
| --- | ---: | ---: | --- |
| Laptop (existing) — Ryzen 7 5800H, 16 GB RAM, RTX 3060 6 GB | 1 | 0 | owned |
| Whisper large-v3-turbo GGML q5_0 model | 1 | 0 | https://huggingface.co/ggerganov/whisper.cpp |
| sherpa-onnx pyannote segmentation + TitaNet embedding | 1 | 0 | https://github.com/k2-fsa/sherpa-onnx |
| Qwen3 4B Instruct (Ollama) | 1 | 0 | https://ollama.com/library/qwen3 |
| ffmpeg | 1 | 0 | https://ffmpeg.org |
| **Total** | | **₹0** | |

The specialist models need additional disk space. See the provenance notes before sharing code or weights.

## Build steps

### Rust app (primary)

1. Install [Rust](https://rustup.rs), [ffmpeg](https://ffmpeg.org) and [Ollama](https://ollama.com).
2. Download the models:
   ```bash
   cd rust
   cargo run --release -- download
   ollama pull qwen3:4b-instruct-2507-q4_K_M
   ```
3. Build and run:
   ```bash
   cargo build --release                    # CPU
   cargo build --release --features cuda    # NVIDIA GPU (or --features metal on macOS)
   ./target/release/transcripx serve
   ```
   The app opens at http://127.0.0.1:8765.

   **Windows + CUDA notes:** whisper-rs needs `libclang` for bindgen (`pip install libclang`, then set `LIBCLANG_PATH` to its `clang/native` folder), and CMake needs a CUDA-capable generator. If Visual Studio's CUDA build customization is not installed, build with Ninja from a `vcvars64` shell — see `rust/build-cuda.bat` (it calls `vcvars64.bat`, sets `CMAKE_GENERATOR=Ninja`, `CUDACXX=nvcc`, and clears `VSINSTALLDIR`). Delete `target/release/build/whisper-rs-sys` if you switch generators.
4. CLI transcription:
   ```bash
   ./target/release/transcripx transcribe meeting.wav --language ml --out notes.md
   ```

### Python reference implementation

The `app/` folder holds the original Python/FastAPI pipeline used for benchmarking. Use the Rust service for the current web UI and recording API.

```bash
uv sync
uv run python scripts/download_models.py
ollama pull qwen3:4b-instruct-2507-q4_K_M
uv run uvicorn app.main:app --host 127.0.0.1 --port 8765
```

## Code and files

```
rust/            Rust app: axum server, whisper-rs ASR, sherpa-onnx diarization, Ollama harness
app/             Python reference pipeline (FastAPI + faster-whisper + sherpa-onnx)
web/             Browser UI (embedded into the Rust binary)
scripts/         Setup, run and test-audio helpers
bench/           WER/CER evaluation harness
```

## Original Whisper benchmark before desktop integration

Tested on a 46-second, two-speaker conversation (synthetic TTS voices, English) on the RTX 3060 laptop:

| Run | ASR | Diarization | Notes | Total |
| --- | --- | --- | --- | --- |
| Rust app (CUDA, whisper.cpp large-v3-turbo q5_0) | GPU | sherpa-onnx, 2 speakers | Qwen3 4B Instruct | **~13 s** (including model load) |
| Python reference (CPU int8, faster-whisper) | CPU | sherpa-onnx, 2 speakers | Qwen3 4B Instruct | ~50 s |

- Diarization found both speakers and assigned every turn correctly (alternating Speaker 1 / Speaker 2 across 7 utterances).
- The SLM harness produced a title, summary, key points, decisions, action items and quotes, and a cleaned speaker-labelled transcript.
- Export to Markdown, session list and delete were verified through the HTTP API.
- _Real Malayalam/Manglish recording results and WER numbers to be added._

## Lessons from the original prototype

- Whisper large-v3-turbo handles Malayalam and English but code-mixed Manglish needs a cleanup pass; a small local LLM (Qwen3 4B Instruct) fixes spelling, punctuation and script choice quickly.
- Thinking-mode models (Qwen3 4B, Qwen3.5 4B) waste minutes on chain-of-thought for simple rewrites; the non-thinking `qwen3:4b-instruct-2507` variant is ~50x faster for this task.
- sherpa-onnx gives fully offline speaker diarization with no Hugging Face token, which keeps the consent story clean.
- On Windows, CTranslate2's CUDA path needs CUDA 12 DLLs; whisper.cpp (Rust) builds against the installed CUDA 13 toolkit and runs on the GPU.
- whisper.cpp on CPU is far too slow for large-v3-turbo (a 46 s clip did not finish in 7 minutes); the CUDA build finishes the whole pipeline in ~13 s.
- Speaker assignment works best at the segment level: assign each Whisper segment to the speaker with the most diarization overlap, and only split a segment when a speaker change falls well inside it. Word-level lookup fails in the short gaps between diarization turns.

## Credits and AI use

- The local desktop version uses Tauri and the Vartha speech lab. [Provenance and distribution limits](review/README.md) apply to the imported code and models. Keep this integration private pending review.
- Codex assisted with desktop integration, the local review pipeline, scoring and validation.
- OpenAI Whisper (MIT) and whisper.cpp (MIT); faster-whisper (MIT); sherpa-onnx (Apache-2.0); Ollama; Qwen3 (Apache-2.0); ffmpeg.
- AI tools used: Capy (coding agent) for scaffolding, research and implementation; the app itself runs local models only.
