"""Refine coarse turn labels with short, independent voice embeddings."""
from dataclasses import dataclass
from pathlib import Path

import numpy as np

RATE = 16000


@dataclass
class Span:
    start: float
    end: float
    speaker: int
    overlap: bool = False
    unsure: bool = False


def regions(turns, duration):
    """Keep an overlap visible without treating a nested voice as a new hard cut."""
    result = []
    for t in sorted(turns, key=lambda v: v["start"]):
        a, b = max(0., t["start"]), min(duration, t["end"])
        if b <= a:
            continue
        current = Span(a, b, t["speaker"])
        if result and a < result[-1].end:
            prev = result[-1]
            if prev.speaker != current.speaker:
                prev.overlap = current.overlap = True
            if b <= prev.end:
                continue
            # The outgoing speaker is often audible throughout the intersection.
            # Keep the new speaker's uncontested audio for the voice estimate.
            current.start = prev.end
        result.append(current)
    return result


def split_regions(spans):
    parts = []
    for span in spans:
        n = max(1, round((span.end - span.start) / 1.05))
        edges = np.linspace(span.start, span.end, n+1)
        for a, b in zip(edges, edges[1:]):
            parts.append(Span(float(a), float(b), span.speaker, span.overlap))
    return parts


def unit(x):
    return x / max(np.linalg.norm(x), 1e-8)


def cluster(vectors, durations):
    """Bounded online clustering, then reassign against supported centroids."""
    centers, groups = [], []
    # Start with long, reliable samples, then assign shorter interjections.
    for i in sorted(range(len(vectors)), key=lambda i: -durations[i]):
        if vectors[i] is None:
            continue
        sim = [float(vectors[i] @ unit(c)) for c in centers]
        if not sim or (max(sim) < .38 and len(groups) < 32):
            centers.append(vectors[i].copy())
            groups.append([i])
        else:
            j = int(np.argmax(sim))
            centers[j] += vectors[i]
            groups[j].append(i)
    keep = [unit(c) for c,g in zip(centers,groups)
            if sum(durations[i] for i in g) >= 1.4]
    if not keep:
        return None
    labels = []
    for x in vectors:
        if x is None:
            labels.append((None, True))
            continue
        sim = np.array(keep) @ x
        top = int(np.argmax(sim))
        dubious = sim[top] < .29 or (len(sim) > 1 and np.sort(sim)[-2] > sim[top] - .08)
        labels.append((top, bool(dubious)))
    return labels


def refine(samples, turns, weights, requested=-1):
    coarse = regions(turns, len(samples) / RATE)
    path = Path(weights) / "diarization/nemo_en_titanet_small.onnx"
    if len(coarse) < 2 or not path.is_file() or requested == 1:
        return coarse
    import sherpa_onnx as so
    extractor = so.SpeakerEmbeddingExtractor(so.SpeakerEmbeddingExtractorConfig(
        model=str(path), num_threads=2))
    parts = split_regions(coarse)
    vectors = []
    for part in parts:
        if part.end - part.start < .44:
            vectors.append(None)
            continue
        stream = extractor.create_stream()
        stream.accept_waveform(RATE, samples[int(part.start*RATE):int(part.end*RATE)])
        stream.input_finished()
        vectors.append(unit(np.array(extractor.compute(stream))))
    labels = cluster(vectors, [s.end-s.start for s in parts])
    count = len({k for k,_ in labels or [] if k is not None})
    if count < 2 or (requested > 0 and count != requested):
        return coarse
    ids = {}
    out = []
    for i, (s, (k, unsure)) in enumerate(zip(parts,labels)):
        if k is None:
            k = out[-1].speaker if out else 0
        else:
            k = ids.setdefault(k, len(ids))
        if out and out[-1].speaker == k and abs(out[-1].end-s.start) < .01:
            out[-1].end = s.end
            out[-1].overlap |= s.overlap
            out[-1].unsure |= unsure
        else:
            out.append(Span(s.start,s.end,k,s.overlap,unsure))
    return out
