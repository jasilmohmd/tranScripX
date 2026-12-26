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

AUDIO_EXTS = {".wav", ".mp3", ".m4a", ".aac", ".webm", ".ogg", ".flac", ".mp4"}


def normalize(text: str) -> str:
    text = unicodedata.normalize("NFC", text).casefold()
    # Vartha's LNM + joiners convention. Malayalam vowel signs are marks.
    kept = (ch if unicodedata.category(ch)[0] in "LNM" or ch in "\u200c\u200d"
            else " " for ch in text)
    return " ".join("".join(kept).split())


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
        raise ValueError("A nonempty checked reference is required")
    return edit_distance(r, h) / len(r)


def cer(ref: str, hyp: str) -> float:
    r, h = list(normalize(ref).replace(" ", "")), list(normalize(hyp).replace(" ", ""))
    if not r:
        raise ValueError("A nonempty checked reference is required")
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


def score_session(session, reference=None, manglish_reference=None):
    """Score the same audio at each stage. No raw audio or text in the report."""
    tr = session["transcript"]
    rows = tr.get("review", {}).get("rows", [])
    results = {}

    def compare(name, ref, hypothesis):
        if ref is None or hypothesis is None:
            results[name] = {"wer": None, "cer": None}
        else:
            results[name] = {"wer": wer(ref, hypothesis), "cer": cer(ref, hypothesis)}

    compare("whisper", reference, " ".join(s["text"] for s in tr["segments"]))
    labels = ("long_context", "short_reply", "reviewed") if any(
        r.get("engine") for r in rows) else ("draft", "strict", "full_phrases")
    for stage, label in zip(("draft", "strict", "text"), labels):
        compare(label, reference,
                " ".join(s[stage] for s in rows) if rows else None)
    cleaned = tr.get("cleaned", "")
    if session["options"].get("script") == "manglish" and cleaned:
        cleaned = re.sub(r"^\[\d+:\d+\] Speaker \d+: *", "", cleaned, flags=re.MULTILINE)
        compare("manglish", manglish_reference, cleaned)
    else:
        compare("manglish", manglish_reference, None)
    return results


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
    ap.add_argument("--session", type=Path, help="Saved Rust session JSON")
    ap.add_argument("--reference", type=Path, help="Checked bilingual text")
    ap.add_argument("--manglish-reference", type=Path, help="Checked Latin Manglish text")
    args = ap.parse_args()
    if args.session:
        read = lambda p: p.read_text(encoding="utf-8-sig") if p else None
        scores = score_session(json.loads(read(args.session)), read(args.reference),
                               read(args.manglish_reference))
        report = json.dumps(scores, indent=2)
        print(report)
        if args.out:
            Path(args.out).write_text(report, encoding="utf-8")
        return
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
