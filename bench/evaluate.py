"""WER/CER benchmark for tranScripX ASR backends.

Put reference pairs in a folder:  clip1.wav + clip1.txt, clip2.wav + clip2.txt ...
or pass a JSON manifest: [{"audio": "clip1.wav", "text": "reference transcript"}, ...]

Usage:
    uv run python bench/evaluate.py --data bench/data/manglish --model large-v3-turbo
    uv run python bench/evaluate.py --manifest bench/data/manifest.json --language ml
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import time
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

AUDIO_EXTS = {".wav", ".mp3", ".m4a", ".webm", ".ogg", ".flac", ".mp4"}


def normalize(text: str) -> str:
    text = unicodedata.normalize("NFC", text).lower()
    text = re.sub(r"[^\w\s]", " ", text, flags=re.UNICODE)
    text = re.sub(r"\s+", " ", text).strip()
    return text


def edit_distance(a: list, b: list) -> int:
    if len(a) < len(b):
        a, b = b, a
    prev = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        cur = [i]
        for j, y in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (x != y)))
        prev = cur
    return prev[-1]


def wer(ref: str, hyp: str) -> float:
    r, h = normalize(ref).split(), normalize(hyp).split()
    if not r:
        return 0.0 if not h else 1.0
    return edit_distance(r, h) / len(r)


def cer(ref: str, hyp: str) -> float:
    r, h = list(normalize(ref).replace(" ", "")), list(normalize(hyp).replace(" ", ""))
    if not r:
        return 0.0 if not h else 1.0
    return edit_distance(r, h) / len(r)


def load_pairs(args) -> list[tuple[Path, str]]:
    pairs: list[tuple[Path, str]] = []
    if args.manifest:
        manifest = json.loads(Path(args.manifest).read_text(encoding="utf-8"))
        base = Path(args.manifest).parent
        for item in manifest:
            pairs.append(((base / item["audio"]).resolve(), item["text"]))
    else:
        data = Path(args.data)
        for audio in sorted(data.iterdir()):
            if audio.suffix.lower() not in AUDIO_EXTS:
                continue
            ref = audio.with_suffix(".txt")
            if ref.exists():
                pairs.append((audio, ref.read_text(encoding="utf-8").strip()))
    if args.limit:
        pairs = pairs[: args.limit]
    return pairs


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", help="folder with audio + .txt pairs")
    ap.add_argument("--manifest", help="JSON manifest of {audio, text}")
    ap.add_argument("--model", default="large-v3-turbo")
    ap.add_argument("--language", default="")
    ap.add_argument("--device", default="auto")
    ap.add_argument("--compute", default="auto")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--out", default="")
    args = ap.parse_args()
    if not args.data and not args.manifest:
        ap.error("pass --data or --manifest")

    pairs = load_pairs(args)
    if not pairs:
        print("No audio/reference pairs found.")
        return

    from app import asr, audio, config

    config.WHISPER_MODEL = args.model
    config.WHISPER_DEVICE = args.device
    config.WHISPER_COMPUTE = args.compute

    results = []
    total_wer = 0.0
    total_cer = 0.0
    for audio_path, ref in pairs:
        wav = config.DATA_DIR / "bench" / f"{audio_path.stem}.wav"
        audio.convert_to_wav(audio_path, wav)
        t0 = time.time()
        segments, lang, prob = asr.transcribe(wav, language=args.language or None)
        elapsed = time.time() - t0
        hyp = " ".join(s["text"] for s in segments).strip()
        w, c = wer(ref, hyp), cer(ref, hyp)
        total_wer += w
        total_cer += c
        results.append(
            {
                "audio": str(audio_path),
                "language": lang,
                "wer": round(w, 4),
                "cer": round(c, 4),
                "seconds": round(elapsed, 1),
                "reference": ref,
                "hypothesis": hyp,
            }
        )
        print(f"{audio_path.name}: WER {w:.1%}  CER {c:.1%}  ({elapsed:.1f}s, lang={lang})")

    n = len(results)
    summary = {
        "model": args.model,
        "clips": n,
        "mean_wer": round(total_wer / n, 4),
        "mean_cer": round(total_cer / n, 4),
        "results": results,
    }
    print(f"\nMean WER {summary['mean_wer']:.1%}  |  Mean CER {summary['mean_cer']:.1%}  over {n} clip(s)")
    if args.out:
        Path(args.out).write_text(json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
