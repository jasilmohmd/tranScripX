from __future__ import annotations


def _speaker_at(t: float, turns: list[dict]) -> int:
    for d in turns:
        if d["start"] <= t <= d["end"]:
            return d["speaker"]
    best, best_dist = 0, float("inf")
    for d in turns:
        dist = min(abs(t - d["start"]), abs(t - d["end"]))
        if dist < best_dist:
            best, best_dist = d["speaker"], dist
    return best


def merge_speakers(asr_segments: list[dict], turns: list[dict]) -> list[dict]:
    if not turns:
        return [
            {"start": s["start"], "end": s["end"], "speaker": 0, "text": s["text"]}
            for s in asr_segments
            if s["text"].strip()
        ]

    utterances: list[dict] = []
    for seg in asr_segments:
        words = seg.get("words") or []
        if not words:
            spk = _speaker_at((seg["start"] + seg["end"]) / 2, turns)
            utterances.append({"start": seg["start"], "end": seg["end"], "speaker": spk, "text": seg["text"]})
            continue
        groups: list[dict] = []
        for w in words:
            spk = _speaker_at((w["start"] + w["end"]) / 2, turns)
            if groups and groups[-1]["speaker"] == spk:
                groups[-1]["end"] = w["end"]
                groups[-1]["text"] += w["word"]
            else:
                groups.append({"start": w["start"], "end": w["end"], "speaker": spk, "text": w["word"]})
        merged: list[dict] = []
        for g in groups:
            if merged and (g["end"] - g["start"] < 0.6 or len(g["text"].strip()) < 3):
                merged[-1]["end"] = g["end"]
                merged[-1]["text"] += g["text"]
            else:
                merged.append(g)
        utterances.extend(merged)

    for u in utterances:
        u["text"] = " ".join(u["text"].split())
    return [u for u in utterances if u["text"]]
