# Benchmark harness

Measures Word Error Rate (WER) and Character Error Rate (CER) of the ASR backend on real recordings.

## Desktop pipeline

Keep speech accuracy and recorder reliability separate. The private v3 listening comparison checks individual passages. The two-minute simulated capture test exercises recording, timing and export. Neither supplies an independent accuracy score or a real multi-speaker challenge demo. See the [handoff](../HANDOFF.md) for the saved evidence.

For the next evaluation, save a fresh session JSON and a separately checked transcript from a different consented discussion. Keep them in ignored local folders. Compare the same audio, language and script settings across builds. Review speaker changes, interrupted turns and question endings by timestamp in addition to WER and CER. The text metrics do not measure speaker attribution.

New sessions label the readings `long_context`, `short_reply` and `reviewed`. The short reply stage keeps the longer reading on lines without a second pass. Older sessions use `draft`, `strict` and `full_phrases`. Separate interruption suggestions are excluded from scoring.

Generate JSON with the Rust CLI using `--session-json data\private-session.json`. Score each original-script draft against the same independently checked bilingual transcript. Score Manglish separately against a checked Latin transliteration. Leave out speaker labels and timestamps. Keep these files local.

```powershell
.\.review-venv\Scripts\python.exe bench\evaluate.py --session data\private-session.json --reference reference\original.txt --manglish-reference reference\manglish.txt
```

Missing references or stages produce null scores. Empty references are invalid. Normalization preserves Malayalam vowel signs, combining marks and joiners. Character error rate counts Unicode code points excluding whitespace. Different transliteration conventions can change the score. The commands below cover the separate Python Whisper baseline.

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

The baseline report includes text and local paths. Save it only in an ignored local directory.

## Notes

- For Manglish, decide one reference script (Malayalam script or Latin Manglish) and keep it consistent across clips.
- Compare models by swapping `--model` (e.g. `large-v3-turbo`, `large-v3`, `small`).
- The Rust app can be scored the same way by running `transcripx transcribe <clip> --out notes.md` and comparing the transcript section.
