"""Optional stereo cross-check of a voice fully inside a longer turn.

This is not source separation. Different filters can leave fragments of the
louder voice. Keep these suggestions separate from transcript excerpts.
"""
from collections import Counter
from pathlib import Path
import os
import re
import subprocess

import numpy as np
from voices import RATE


def filtered(y, reference, target, window):
    # Estimate the transfer between the two channels on a nearby solo turn.
    # Subtract the predictable part, then check a weighted residual as well.
    w = np.hanning(window)
    def frames(times):
        a,b = times
        x = y[int(a*RATE):int(b*RATE)]
        return np.fft.rfft(np.lib.stride_tricks.sliding_window_view(x,window,axis=0)[::window//4]*w)

    noise, speech = frames(reference), frames(target)
    left, right = noise[:,0], noise[:,1]
    h = (left*right.conj()).mean(0)/((abs(right)**2).mean(0)+1e-5)
    residual = speech[:,0] - h*speech[:,1]
    weight = abs(residual)/(abs(speech[:,0])+abs(h*speech[:,1])+1e-6)
    for signal in (residual, residual*weight):
        out = np.zeros((len(signal)-1)*window//4+window)
        for j, block in enumerate(np.fft.irfft(signal)*w):
            out[j*window//4:j*window//4+window] += block
        yield (out*.7).astype(np.float32)


def consensus(plain, weighted, original):
    normalize = lambda s: re.sub(r"[^\wഀ-ൿ]", "", s.casefold())
    counts = Counter(normalize(s) for s in plain)
    for s in weighted:
        k = normalize(s)
        if len(k) >= 5 and len(s.split()) >= 2 and counts[k] >= 2 and k not in normalize(original):
            return s
    return ""


def check_overlap(path, turns, spans, rows, koyal):
    if not path or not Path(path).is_file():
        return
    tasks = []
    for t in turns:
        if t["end"] + .26 > 1200 or not .25 <= t["end"] - t["start"] <= 2.5:
            continue
        for s in spans:
            if not (s.overlap and s.start+.35 < t["start"] and t["end"] < s.end):
                continue
            ref = min((v for v in spans if v.speaker==s.speaker and not v.overlap
                       and v.end <= 1200 and v.end-v.start>.9), key=lambda v:abs(v.start-t["start"]), default=None)
            if not ref or abs(ref.start-t["start"])>20:
                continue
            row = next((r for r in rows if r["start"] <= t["start"] < r["end"]), None)
            if row and row["engine"]=="Koyal":
                tasks.append((ref,t,row))
    if not tasks:
        return
    # Read only up to the last required sample. Bound memory for long meetings.
    until = max(max(r.end,t["end"]+.26) for r,t,_ in tasks)
    if until > 1200:
        return
    pcm = subprocess.check_output([os.getenv("TRANSCRIPX_FFMPEG", "ffmpeg"),"-nostdin","-loglevel","error",
        "-protocol_whitelist","file,pipe","-i",str(path),"-t",str(until+.2),
        "-ar",str(RATE),"-ac","2","-f","s16le","pipe:1"],
        creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0), timeout=90)
    y = np.frombuffer(pcm,dtype="<i2").reshape(-1,2).astype(np.float32)/32768
    if np.array_equal(y[:,0],y[:,1]):
        return
    for ref,t,row in tasks:
        target = (max(0.,t["start"]-.18), min(len(y)/RATE,t["end"]+.26))
        if target[1]-target[0] < .3 or ref.end > len(y)/RATE+.03:
            continue
        plain, weighted = [], []
        for size in (256,512,1024):
            for dst, x in zip((plain,weighted),filtered(y,(ref.start+.06,ref.end),target,size)):
                dst.append(koyal.recognize(np.pad(x,(2400,5000))).text.strip()
                           if np.max(abs(x)) > .003 else "")
        text = consensus(plain,weighted,row["text"])
        if text:
            row.setdefault("interruptions",[]).append(dict(start=target[0],end=target[1],text=text))
