"""Download the offline models tranScripX needs.

Usage:
    uv run python scripts/download_models.py            # diarization + whisper
    uv run python scripts/download_models.py --diar     # diarization only
    uv run python scripts/download_models.py --whisper  # whisper only
"""

from __future__ import annotations

import argparse
import sys
import tarfile
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from app import config  # noqa: E402

SEG_URL = "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/sherpa-onnx-pyannote-segmentation-3-0.tar.bz2"
EMB_URL = "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/nemo_en_titanet_small.onnx"


def download(url: str, dest: Path) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.exists() and dest.stat().st_size > 0:
        print(f"  already have {dest.name} ({dest.stat().st_size / 1e6:.1f} MB)")
        return
    tmp = dest.with_suffix(dest.suffix + ".part")
    print(f"  downloading {url.split('/')[-1]} ...")
    with urllib.request.urlopen(url) as r, tmp.open("wb") as f:
        total = int(r.headers.get("Content-Length") or 0)
        done = 0
        while True:
            chunk = r.read(1 << 20)
            if not chunk:
                break
            f.write(chunk)
            done += len(chunk)
            if total:
                print(f"\r    {done / 1e6:.1f}/{total / 1e6:.1f} MB", end="", flush=True)
    print()
    tmp.replace(dest)


def download_diarization() -> None:
    base = config.MODELS_DIR / "diarization"
    base.mkdir(parents=True, exist_ok=True)
    seg_dir = base / "sherpa-onnx-pyannote-segmentation-3-0"
    if not (seg_dir / "model.onnx").exists():
        archive = base / "sherpa-onnx-pyannote-segmentation-3-0.tar.bz2"
        download(SEG_URL, archive)
        print("  extracting segmentation model ...")
        with tarfile.open(archive, "r:bz2") as tf:
            tf.extractall(base)
        archive.unlink(missing_ok=True)
    else:
        print("  already have segmentation model")
    download(EMB_URL, config.DIAR_EMB_MODEL)
    print("Diarization models ready.")


def download_whisper() -> None:
    print(f"Preparing Whisper model '{config.WHISPER_MODEL}' (downloads on first use if missing) ...")
    from app import asr

    asr.get_model()
    print("Whisper model ready.")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--diar", action="store_true")
    ap.add_argument("--whisper", action="store_true")
    args = ap.parse_args()
    do_all = not args.diar and not args.whisper
    if do_all or args.diar:
        download_diarization()
    if do_all or args.whisper:
        download_whisper()


if __name__ == "__main__":
    main()
