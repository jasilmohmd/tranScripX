"""Gather notices from the local Cargo sources used to build each executable."""
import re
import sys
import tomllib
from collections import defaultdict
from pathlib import Path

sources = set()
for build in sys.argv[1:]:
    for dep in Path(build).rglob("*.d"):
        if dep.parent.name not in ("deps", "out") and "build" not in dep.parts:
            continue
        first = dep.open("rb").readline().decode("utf-8", "replace").replace("\\ ", " ")
        for match in re.finditer(r"([A-Za-z]:[^:\n]*?[\\/]registry[\\/]src[\\/][^\\/]+[\\/][^\\/\s]+)[\\/]", first):
            folder = Path(match[1])
            if (folder / "Cargo.toml").is_file():
                sources.add(folder)
assert len(sources) > 100, "Missing Cargo build records"
notices = defaultdict(list)
with Path(".build/NOTICE.txt").open("w",encoding="utf-8") as out:
    print("""tranScripX Whisper edition
Original app source and installer: https://github.com/jasilmohmd/tranScripX
Third-party materials retain their own terms. Includes build tools for completeness.

Whisper and whisper.cpp: https://github.com/openai/whisper and https://github.com/ggml-org/whisper.cpp
Downloaded separately during installation:
FFmpeg by Gyan: https://github.com/GyanD/codexffmpeg/releases/tag/9.1
Sherpa and models: https://github.com/k2-fsa/sherpa-onnx
ONNX Runtime: https://github.com/microsoft/onnxruntime
Speaker segmentation: https://huggingface.co/pyannote/segmentation-3.0
Speaker embeddings: https://huggingface.co/nvidia/speakerverification_en_titanet_small
Whisper weights: https://huggingface.co/ggerganov/whisper.cpp
Optional CUDA runtime files come from the existing NVIDIA Toolkit on this computer.
""",file=out)
    for folder in sorted(sources):
        pkg=tomllib.loads((folder/"Cargo.toml").read_text("utf-8"))["package"]
        print(folder.name,pkg.get("license",pkg.get("license-file","")),file=out)
        files = [f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE","LICENCE","COPYING","NOTICE","COPYRIGHT"))]
        if folder.name.startswith("whisper-rs-sys-"):
            files.append(folder/"whisper.cpp/LICENSE")
        for f in sorted(files):
            content=f.read_text("utf-8",errors="replace").strip()
            if content:
                notices[content].append(folder.name+"/"+f.name)
    for content, names in notices.items():
        print("\n"+"="*60,"\n",", ".join(names),"\n\n",content,file=out)
print("Cargo packages:",len(sources),"Distinct notices:",len(notices))
