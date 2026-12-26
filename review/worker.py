"""One local request over stdin. JSON results only on stdout. Never opens a network socket."""
from pathlib import Path
import json
import sys
import wave

import numpy as np
from provision import SOURCES, WEIGHTS, verify

sys.path.insert(0, str(Path(__file__).parent / "vartha"))
RATE = 16000


def load_model():
    import sherpa_onnx
    from bilingual import Bilingual
    ml = WEIGHTS / "indic-ml"
    for name, sha in SOURCES["indic-ml"][2].items():
        verify(ml / name, sha)
    indic = sherpa_onnx.OfflineRecognizer.from_nemo_ctc(
        model=str(ml / "model.int8.onnx"), tokens=str(ml / "tokens.txt"), num_threads=4)
    return Bilingual(indic)


def spans(samples, turns):
    """Partition all samples. Never combine two different speaker turns for review."""
    n = len(samples)
    start = 0
    speaker = turns[0]["speaker"] if turns else 0
    last_end = 0
    windows = []
    for t in turns:
        if t["speaker"] != speaker:
            boundary = int((t["start"] + last_end) * RATE / 2)
            boundary = min(n, max(start, boundary))
            if boundary > start:
                windows.append((start, boundary, speaker))
            start, speaker = boundary, t["speaker"]
        last_end = t["end"]
    if start < n:
        windows.append((start, n, speaker))
    for start, end, speaker in windows:
        while start < end:
            # Prefer a quiet 40 ms interval near the five-second mark.
            cut = end
            if end - start > 6 * RATE:
                low = start + 4 * RATE
                high = min(end - RATE, start + 6 * RATE)
                cut = min(range(low, high, 320),
                          key=lambda x: float(np.mean(samples[x-320:x+320] ** 2)))
            yield start, cut, speaker
            start = cut


def decode(model, samples, turns):
    from context_review import suggest, readings
    from review import review
    sections = list(spans(samples, turns))
    rows = []
    i = 0
    while i < len(sections):
        first = sections[i]
        i += 1
        group = [first]
        if i < len(sections) and sections[i][2] == first[2]:
            group.append(sections[i])
            i += 1
        start, end = first[0], group[-1][1]
        drafts, checks = [], []
        for a, b, _ in group:
            audio = samples[a:b]
            if len(audio) < 1600 or np.max(np.abs(audio)) < 0.003:
                continue
            draft = model.transcribe(audio).strip()
            if draft:
                drafts.append(draft)
                checks.append(review(model, audio, draft))
        if not drafts:
            continue
        strict = " ".join(checks)
        checked = suggest(strict, **readings(model, samples[start:end]))
        rows.append(dict(start=start/RATE, end=end/RATE, speaker=first[2],
                         draft=" ".join(drafts), strict=strict,
                         text=checked["text"] or strict, alternative=checked["alternative"]))
    return rows


def main():
    request = json.load(sys.stdin)
    with wave.open(request["wav"], "rb") as f:
        if (f.getnchannels(), f.getsampwidth(), f.getframerate()) != (1, 2, RATE):
            raise ValueError("Expected mono 16 kHz PCM16")
        samples = np.frombuffer(f.readframes(f.getnframes()), dtype="<i2").astype(np.float32) / 32768
    model = load_model()
    turns = request.get("turns", [])
    if (WEIGHTS / "koyal").is_dir():
        from conversation import decode as conversation, load_koyal
        rows = conversation(model, load_koyal(), samples, turns,
                            request.get("speakers", -1), request.get("source"))
    else:
        rows = decode(model, samples, turns)
    json.dump(rows, sys.stdout, ensure_ascii=True, allow_nan=False)


if __name__ == "__main__":
    main()
