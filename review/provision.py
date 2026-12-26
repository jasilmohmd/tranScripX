"""Explicit, restartable installation only. The recognition worker never downloads."""
import hashlib
import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
WEIGHTS = Path(os.getenv("TRANSCRIPX_MODELS", ROOT / "models")) / "weights"
SOURCES = {
    "koyal": ("adalat-ai/koyal-ml-120m-1.0-onnx", "ed18dec018d95dd099ce22dbd6e951dd1e28bf55", {
        "config.json": "81f3716a75219511ecec12e9df30080c50e7fc17cf4f48eb985bd0e98d6a3336",
        "vocab.txt": "c2db7814441179ee8eb587120d9449fc398971b3197aa53136e0f104625ebfa4",
        "decoder_joint-model.onnx": "c87008adb979379d2196af64f9d4e717f17397c8fd85cc064863ba9bf1a6d872",
        "encoder-model.onnx": "1cdb0d8c7bc28e3ff7fe764b8bc01abea25adbf829469014f487539f2e38f623",
    }),
    "indic-ml": ("akm9191/sherpa-onnx-indicconformer-ml-int8", "main", {
        "model.int8.onnx": "390b8f9e7092324d9da586829114db62f792e917d59e86e57771f058ff0d6733",
        "tokens.txt": "6b025c3055708763a952d21b73556ed02c9abd88cc706ff42e3cb94a984bdb88",
    }),
    "gama": ("Thanushttk/gama", "377e3c1bc6e2aade8866f216b7647e328c111a35", {
        "indic-streaming-stt.nemo": "1f0949f560f3e14b80b77fa0f483aa480ef23abecc198508b73e337fdad84eb0",
    }),
    "parakeet": ("csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8", "c71fb9dd741f3f98f5149db796c59affd29341f3", {
        "decoder.int8.onnx": "4d097bae3bac5c96018d5293ba39f1b657296102b142affda40378f38b020f41",
        "encoder.int8.onnx": "928beda4b0aeebed5f577a60d7047a798228073fc3d32782ed3e7526f5760353",
        "joiner.int8.onnx": "77a29f3e5ac7d37074e0af465391b80f314015d5b97f0f90c6c7767f1d56f428",
        "tokens.txt": "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d",
    }),
    "zip-en": ("csukuangfj/sherpa-onnx-zipformer-small-en-2023-06-26", "e8add5377a6cb7b629b5a0e08d6afe7a73442814", {
        "decoder-epoch-99-avg-1.int8.onnx": "f462ab9189ba6f9b2658774e6bf3d651913de54a3833655dc5e093e2f5e4c2b6",
        "encoder-epoch-99-avg-1.int8.onnx": "3a6ac78a31cc2c60ca8c1e2e2f43c878fbbcaf051ada4900e0a42ef8ba53d375",
        "joiner-epoch-99-avg-1.int8.onnx": "6b183b6ec656e4d3ca6b86d0aeca992dac14df80aae6b416d7c068d0ff2bd4d7",
        "tokens.txt": "49e3c2646595fd907228b3c6787069658f67b17377c60aeb8619c4551b2316fb",
    }),
}


def verify(path, expected):
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != expected:
            raise ValueError(f"Unexpected file contents for {path.name}")


def install(item):
    folder, name = item
    repo, version, files = SOURCES[folder]
    dest = WEIGHTS / folder / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.exists() or "--check" in sys.argv:
        verify(dest, files[name])
    else:
        tmp = dest.with_suffix(dest.suffix + ".part")
        url = f"https://huggingface.co/{repo}/resolve/{version}/{name}"
        subprocess.run(["curl", "--fail", "--location", "--silent", "--show-error",
                        "--proto", "=https", "--retry", "3", "--connect-timeout", "20",
                        "--max-time", "1200", "-o", str(tmp), url], check=True)
        try:
            verify(tmp, files[name])
        except ValueError:
            tmp.unlink()
            raise
        tmp.replace(dest)
    print("Verified", folder, name, flush=True)


if __name__ == "__main__":
    items = [(folder, name) for folder, (_, _, files) in SOURCES.items() for name in files]
    with ThreadPoolExecutor(3) as pool:
        list(pool.map(install, items))
