# Benchmark harness

Measures Word Error Rate (WER) and Character Error Rate (CER) of the ASR backend on real recordings.

## Data layout

Either a folder of pairs:

```
bench/data/manglish/
  meetup_01.wav
  meetup_01.txt      # human reference transcript
```

or a JSON manifest:

```json
[
  { "audio": "meetup_01.wav", "text": "human reference transcript" }
]
```

## Run

```bash
uv run python bench/evaluate.py --data bench/data/manglish --model large-v3-turbo --language ml
uv run python bench/evaluate.py --manifest bench/data/manifest.json --out bench/results/latest.json
```

The script normalizes text (lowercase, punctuation stripped, whitespace collapsed) before scoring, so script and punctuation differences do not inflate the error rate.

## Notes

- For Manglish, decide one reference script (Malayalam script or Latin Manglish) and keep it consistent across clips.
- Compare models by swapping `--model` (e.g. `large-v3-turbo`, `large-v3`, `small`).
- The Rust app can be scored the same way by running `transcripx transcribe <clip> --out notes.md` and comparing the transcript section.
