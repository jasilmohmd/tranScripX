# tranScripX

Challenge: Week 1 — Capture the conversation
Team: Muhammed Jasil · City: Kerala

tranScripX turns a real-world discussion into a speaker-labelled transcript and readable notes — **100% offline**, on your own laptop. No cloud, no API keys, no audio leaving the machine.

## Quick start (this machine)

The Rust binary is already built with CUDA and the models are downloaded. The app is running at **http://127.0.0.1:8765** — open it in your browser, tick the consent box and record (or upload an audio file).

To start it again later:

```powershell
cd E:\Work\tranScripX
.\scripts\run-rust.ps1
```

CLI transcription:

```powershell
.\rust\target\release\transcripx.exe transcribe meeting.wav --language ml --out notes.md
```

## The problem

Talks, meetups and late-night discussions happen around us every day, and almost none of it is recorded. Off-the-shelf transcription tools still struggle with mixed Malayalam and English (Manglish) speech, and most of them ship your audio to a cloud service. tranScripX records a discussion with visible consent, transcribes it locally with Whisper, labels the speakers, and uses a small local language model to clean up the Manglish and write notes someone can read later.

## Demo (video link + photos)

- Demo video: _to be added_
- Photos: _to be added_

## How it works

```mermaid
flowchart LR
    A[Browser UI<br/>consent + record] -->|webm/wav upload| B[Local server<br/>Rust + axum]
    B --> C[ffmpeg<br/>16 kHz mono wav]
    C --> D[Whisper large-v3-turbo<br/>whisper.cpp / whisper-rs]
    C --> E[Speaker diarization<br/>sherpa-onnx pyannote + TitaNet]
    D --> F[Merge words with speaker turns]
    E --> F
    F --> G[Local SLM harness<br/>Qwen3 4B Instruct via Ollama]
    G --> H[Cleaned Manglish transcript<br/>+ notes: summary, decisions, actions]
    H --> I[SQLite + Markdown export]
```

1. **Consent-first capture** — the browser UI requires an explicit "everyone agrees" confirmation before recording, shows a fixed red RECORDING banner while the mic is live, and announces "Recording is starting."
2. **Local pipeline** — the server converts audio with ffmpeg, transcribes with Whisper large-v3-turbo (token timestamps), diarizes with sherpa-onnx (pyannote segmentation + TitaNet speaker embeddings), and merges word timings with speaker turns.
3. **SLM harness** — a local Qwen3 4B Instruct model (via Ollama) rewrites the raw ASR into clean Manglish (or Malayalam script), then produces structured notes: title, summary, key points, decisions, action items and quotes. If the model is unavailable, an extractive fallback still produces notes.
4. **Output** — notes and transcript are stored in SQLite and exported as Markdown.

## Bill of materials

| Part | Qty | ₹ | Link |
| --- | ---: | ---: | --- |
| Laptop (existing) — Ryzen 7 5800H, 16 GB RAM, RTX 3060 6 GB | 1 | 0 | owned |
| Whisper large-v3-turbo GGML q5_0 model | 1 | 0 | https://huggingface.co/ggerganov/whisper.cpp |
| sherpa-onnx pyannote segmentation + TitaNet embedding | 1 | 0 | https://github.com/k2-fsa/sherpa-onnx |
| Qwen3 4B Instruct (Ollama) | 1 | 0 | https://ollama.com/library/qwen3 |
| ffmpeg | 1 | 0 | https://ffmpeg.org |
| **Total** | | **₹0** | |

Everything is free and open source. No hardware is required beyond a laptop with a microphone.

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

The `app/` folder holds the original Python/FastAPI pipeline used for benchmarking and as a readable reference.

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

## Proof it works

Tested on a 46-second, two-speaker conversation (synthetic TTS voices, English) on the RTX 3060 laptop:

| Run | ASR | Diarization | Notes | Total |
| --- | --- | --- | --- | --- |
| Rust app (CUDA, whisper.cpp large-v3-turbo q5_0) | GPU | sherpa-onnx, 2 speakers | Qwen3 4B Instruct | **~13 s** (including model load) |
| Python reference (CPU int8, faster-whisper) | CPU | sherpa-onnx, 2 speakers | Qwen3 4B Instruct | ~50 s |

- Diarization found both speakers and assigned every turn correctly (alternating Speaker 1 / Speaker 2 across 7 utterances).
- The SLM harness produced a title, summary, key points, decisions, action items and quotes, and a cleaned speaker-labelled transcript.
- Export to Markdown, session list and delete were verified through the HTTP API.
- _Real Malayalam/Manglish recording results and WER numbers to be added._

## What we learned

- Whisper large-v3-turbo handles Malayalam and English but code-mixed Manglish needs a cleanup pass; a small local LLM (Qwen3 4B Instruct) fixes spelling, punctuation and script choice quickly.
- Thinking-mode models (Qwen3 4B, Qwen3.5 4B) waste minutes on chain-of-thought for simple rewrites; the non-thinking `qwen3:4b-instruct-2507` variant is ~50x faster for this task.
- sherpa-onnx gives fully offline speaker diarization with no Hugging Face token, which keeps the consent story clean.
- On Windows, CTranslate2's CUDA path needs CUDA 12 DLLs; whisper.cpp (Rust) builds against the installed CUDA 13 toolkit and runs on the GPU.
- whisper.cpp on CPU is far too slow for large-v3-turbo (a 46 s clip did not finish in 7 minutes); the CUDA build finishes the whole pipeline in ~13 s.
- Speaker assignment works best at the segment level: assign each Whisper segment to the speaker with the most diarization overlap, and only split a segment when a speaker change falls well inside it. Word-level lookup fails in the short gaps between diarization turns.

## Credits and AI use

- OpenAI Whisper (MIT) and whisper.cpp (MIT); faster-whisper (MIT); sherpa-onnx (Apache-2.0); Ollama; Qwen3 (Apache-2.0); ffmpeg.
- AI tools used: Capy (coding agent) for scaffolding, research and implementation; the app itself runs local models only.
