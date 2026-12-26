"""Decode speech before attaching speakers. Keep independently timed evidence for review."""
from bisect import bisect_right
from dataclasses import dataclass
from difflib import SequenceMatcher
import re

import numpy as np

from provision import WEIGHTS, SOURCES, verify
from voices import RATE, Span, refine


@dataclass
class Word:
    text: str
    at: float


def load_koyal():
    import onnx_asr
    import onnxruntime as ort
    path = WEIGHTS / "koyal"
    for name, digest in SOURCES["koyal"][2].items():
        verify(path / name, digest)
    opts = ort.SessionOptions()
    opts.intra_op_num_threads = 4
    opts.inter_op_num_threads = 1
    return onnx_asr.load_model("nemo-conformer-tdt", path, sess_options=opts,
                               providers=["CPUExecutionProvider"]).with_timestamps()


def windows(audio):
    """Prefer a sustained quiet interval; don't strand the last few words."""
    pos = 0
    while pos < len(audio):
        end = len(audio)
        if end - pos > 14 * RATE:
            low, high = pos + 7*RATE, min(pos + 13*RATE, end - 3*RATE)
            end = min(range(low, high, 320),
                      key=lambda i: np.mean(audio[i-1600:i+1600]**2))
        yield pos, end
        pos = end


def tokens(pieces, times, offset, duration):
    words = []
    boundary = True
    for piece, t in zip(pieces, times):
        piece = piece.replace("▁", " ")
        if not piece.strip():
            boundary = True
            continue
        if not words or boundary or piece.startswith(" "):
            words.append(Word("", offset + min(duration, max(0., t))))
        words[-1].text += piece.strip()
        boundary = False
    return words


def sherpa(engine, x, offset):
    stream = engine.create_stream()
    stream.accept_waveform(RATE, x)
    engine.decode_stream(stream)
    result = stream.result
    return tokens(result.tokens, result.timestamps, offset, len(x)/RATE), result.text.strip()


def join(words):
    return " ".join(w.text for w in words).strip()


def english_agreement(first, second):
    a, b = [re.sub("[^a-z]", "", s.lower()) for s in (first, second)]
    return len(a) >= 8 and SequenceMatcher(None, a, b, autojunk=False).ratio() >= .68


def decode_window(model, koyal, x, start):
    from bilingual import recognize
    en, text = sherpa(model.english, x, start)
    verifier = recognize(model.verifier, x)
    if en and english_agreement(text, verifier):
        return en, [], [], True
    padded = np.pad(x, (1920, 4800))
    joint = [Word(w, start + max(0., a-.36)) for w,a,_ in model.joint.words(padded)]
    if en and joint and all(not re.search("[ഀ-ൿ]", w.text) for w in joint) and english_agreement(text, join(joint)):
        return en, joint, [], True
    result = koyal.recognize(padded)
    words = tokens(result.tokens, [t-.12 for t in result.timestamps], start, len(x)/RATE)
    return words or joint, joint, en, False


# Only restore an English spelling when both the sound and a second reading
# support it. Do not project arbitrary English recognizer output onto Malayalam.
CONS = dict(zip("കഖഗഘങചഛജഝഞടഠഡഢണതഥദധനപഫബഭമയരലവശഷസഹളഴറൺൻർൽൾ",
                "kkggnccjjnttddnttddnpfbbmyrlvssshlzrnnrll"))
CONS["ം"] = "m"


def sound_key(word):
    word = word.lower()
    if re.search("[ഀ-ൿ]", word):
        key = "".join(CONS.get(c, "") for c in word)
    else:
        key = re.sub("c(?=[eiy])", "s", word)
        key = re.sub("sh|ch|ph|th", lambda m: {"sh":"s","ch":"c","ph":"f","th":"t"}[m[0]], key)
        key = re.sub("[^b-df-hj-np-tv-z]", "", key)
    return re.sub(r"(.)\1+", r"\1", key)


def restore_switches(text, joint, english):
    en = [v.lower() for v in re.findall("[A-Za-z]{3,}", english)]
    evidence = re.findall("[A-Za-z]{3,}", joint)
    has_anchor = any(v.lower() in en or any(
        sound_key(v) == sound_key(e) and SequenceMatcher(None,v.lower(),e).ratio() >= .72
        for e in en) for v in evidence)
    out = []
    for word in text.split():
        root = word.rstrip(".,?!;:")
        ending = word[len(root):]
        if not re.fullmatch("[ഀ-ൿ]+", root) or any(ch.isdigit() for ch in root):
            out.append(word)
            continue
        replacement = None
        for suffix, latin in (("ിലാണ്","-ilaanu"),("ിലാ","-ilaa"),("ിൽ","-il"),("ില്","-il"),("","")):
            if not root.endswith(suffix):
                continue
            key = sound_key(root.removesuffix(suffix))
            if len(key) < 2:
                continue
            for mixed in evidence:
                if sound_key(mixed) != key:
                    continue
                alternate = next((e for e in en if sound_key(e)==key and
                                  SequenceMatcher(None,e,mixed.lower()).ratio() >= .72), None)
                if alternate or len(key)>=3 or has_anchor:
                    replacement = (alternate if alternate and mixed.lower()!=alternate else mixed) + latin
                    evidence.remove(mixed)
                    break
            if replacement:
                break
        out.append((replacement + ending) if replacement else word)
    return " ".join(out)


def attach(track, spans):
    """Assign words once, by emission time, even in gaps in speaker coverage."""
    values = [[] for _ in spans]
    boundaries = [(a.end+b.start)/2 for a,b in zip(spans,spans[1:])]
    for w in track:
        values[bisect_right(boundaries,w.at)].append(w)
    return values


def key(text):
    return re.sub(r"[^\wഀ-ൿ]", "", text.casefold())


def echoed_term(previous, original, local, joint):
    """Check a short reply repeating a loanword from the previous turn."""
    context, short, mixed = original.split(), local.split(), joint.split()
    if not context or not 3 <= len(mixed) <= 5 or not 3 <= len(short) <= 6:
        return ""
    if not re.fullmatch("[a-zA-Z]{4,}", mixed[0]):
        return ""
    phonetic = sound_key(mixed[0])
    if len(phonetic) < 2 or any(sound_key(word) != phonetic for word in (context[0],short[0])):
        return ""
    # The bilingual recognizer must also agree on the rest of the reply.
    if len(short) not in (len(mixed), len(mixed)+1):
        return ""
    if key(" ".join(mixed[1:])) != key(" ".join(short[1-len(mixed):])):
        return ""
    if any(re.search(r"\d|ല്ല|ഇല്ല|വേണ്ട|അരുത്|\?", v) for v in (original,local,joint)):
        return ""
    for term in re.findall("[A-Za-z]{4,}", previous):
        if sound_key(term) == phonetic and SequenceMatcher(
                None, term.lower(), mixed[0].lower()).ratio() >= .75:
            return " ".join([term, *mixed[1:]])
    return ""


def restarted_phrase(row, following, clips):
    """Recover only the part independently audible before a nested voice.

    Two short decodes must agree, and the same speaker must audibly repeat
    the final words in their next turn. Never copy words out of that turn.
    """
    if row["speaker"] != following["speaker"] or following["start"] - row["end"] > 3:
        return ""
    if len(clips) < 2 or not key(clips[0]) or key(clips[0]) != key(clips[1]):
        return ""
    words = clips[0].rstrip(".,?!… ").split()
    if len(words) < 3 or re.findall(r"\d+", clips[0]) != re.findall(r"\d+", row["text"]):
        return ""
    if not key(row["text"]).startswith(key(" ".join(words[:-1]))):
        return ""
    # A following vowel can take the place of the final virama in a fused word.
    if not key(row["draft"]).startswith(key(clips[0]).removesuffix("്")):
        return ""
    for n in range(2, min(4,len(words))+1):
        tail = key(" ".join(words[-n:]))
        if len(tail) >= 7 and key(following["text"]).startswith(tail):
            return " ".join(words) + "…"
    return ""


def recheck_restarts(rows, samples, koyal):
    for row, following in zip(rows,rows[1:]):
        interruptions = row.get("interruptions", [])
        if len(interruptions) != 1 or row["speaker"] != following["speaker"]:
            continue
        other = interruptions[0]
        if row["end"] - other["end"] > .4 or other["start"] - row["start"] < .7:
            continue
        if not key(row["text"]).endswith(key(other["text"].split()[-1])):
            continue
        # The stereo replay includes 180 ms of context before the intrusion.
        clips = []
        for extra in (.10,.15):
            end = other["start"] + .18 + extra
            x = samples[int(row["start"]*RATE):int(end*RATE)]
            clips.append(koyal.recognize(np.pad(x,(1600,4000))).text.strip())
        candidate = restarted_phrase(row,following,clips)
        if candidate:
            row["text"] = candidate
            row["flags"].append("Interrupted and repeated")


def choose(context, local, joint, duration):
    if not local or (context and re.findall(r"\d+",context) != re.findall(r"\d+",local)):
        return context
    if not context or key(context) == key(local):
        return context if context.endswith(("?", ".", "!")) and not local.endswith("?") else local
    if local.startswith(context.rstrip(".,")) and len(local.split()[-1]) == 1:
        return context
    if len(key(local)) < .55*len(key(context)):
        return context
    # A short reply may disappear in a long decode or acquire a neighbour's
    # punctuation. Confirm it from the corresponding audio plus a small collar.
    if local.endswith("?") or duration < 3.4:
        return local
    match = lambda s: SequenceMatcher(None,key(s),key(joint),autojunk=False).ratio()
    return local if match(local) > match(context) + .04 else context


def decode(model, koyal, samples, turns, requested=-1, source=None):
    primary, mixed, english, windows_used = [], [], [], []
    for a,b in windows(samples):
        x = samples[a:b]
        if len(x) < 1600 or np.max(np.abs(x)) < .003:
            continue
        words, alt, en, is_en = decode_window(model, koyal, x, a/RATE)
        primary.extend(words)
        mixed.extend(alt)
        english.extend(en)
        windows_used.append((a/RATE,b/RATE,is_en))
    spans = refine(samples, turns, WEIGHTS.parent, requested)
    if not spans:
        spans = [Span(a,b,0,unsure=True) for a,b,_ in windows_used]
    if not spans:
        return []
    # Bound any single continuous turn, without altering the first pass.
    bounded = []
    for s in spans:
        if s.end-s.start <= 14:
            bounded.append(s)
            continue
        for a,b in windows(samples[int(s.start*RATE):int(s.end*RATE)]):
            bounded.append(Span(s.start+a/RATE,s.start+b/RATE,s.speaker,s.overlap,s.unsure))
    spans = bounded
    tracks = [attach(track, spans) for track in (primary,mixed,english)]
    rows = []
    for i, s in enumerate(spans):
        original, joint, en = (join(track[i]) for track in tracks)
        left = 0 if i==0 else (spans[i-1].end+s.start)/2
        right = len(samples)/RATE if i==len(spans)-1 else (spans[i+1].start+s.end)/2
        mid = (s.start+s.end)/2
        is_en = any(a<=mid<b and flag for a,b,flag in windows_used)
        local = ""
        if not is_en and .45 <= s.end-s.start < 8:
            collar = .08 if s.overlap else .14
            x = samples[max(0,int((s.start-collar)*RATE)):int((s.end+.06)*RATE)]
            if np.max(np.abs(x)) >= .003:
                local = koyal.recognize(np.pad(x,(1600,4000))).text.strip()
        # An isolated final consonant is often a clipped next word.
        if local and original and len(local.split()[-1]) == 1 and key(local[:-1]) == key(original):
            local = original
        reading = choose(original,local,joint,s.end-s.start)
        if not reading:
            continue
        text = restore_switches(reading,joint,en) if not is_en else reading
        echo = ""
        if (not is_en and rows and rows[-1]["speaker"] != s.speaker
                and s.start-rows[-1]["end"] < 1 and s.end-s.start < 2):
            echo = echoed_term(rows[-1]["text"],original,local,joint)
            text = echo or text
        alt = next((v for v in (joint,local) if v and key(v) not in {key(text),key(original)}), "")
        flags = []
        if s.overlap:
            flags.append("Overlapping voices")
        if s.unsure:
            flags.append("Check speaker")
        if not is_en and (echo or not original or (local and SequenceMatcher(
                None,key(original),key(local),autojunk=False).ratio() < .65)):
            flags.append("Readings differ")
        start = max(left,s.start-.15)
        end = min(right,s.end+.15)
        if tracks[0][i]:
            start = max(left,min(start,tracks[0][i][0].at-.13))
            end = min(right,max(end,tracks[0][i][-1].at+.38))
        rows.append(dict(start=start,end=end,speaker=s.speaker,draft=original,
                         strict=local or original,text=text,alternative=alt,
                         flags=flags,engine="Parakeet" if is_en else "Koyal"))
    flag_uncertain_endings(rows)
    if source:
        import subprocess
        from overlap import check_overlap
        try:
            check_overlap(source, turns, spans, rows, koyal)
            recheck_restarts(rows, samples, koyal)
        except (OSError, ValueError, subprocess.SubprocessError):
            for row in rows:
                if "Overlapping voices" in row["flags"]:
                    row["flags"].append("Stereo check unavailable")
    return rows


def flag_uncertain_endings(rows):
    """Do not silently change a statement into a question from context alone."""
    for a,b in zip(rows,rows[1:]):
        left, right = key(a["text"]), key(b["text"])
        if (a["speaker"] != b["speaker"] and b["start"]-a["end"] < .8
                and left.endswith("ാണ്") and right.endswith("ല്ല")
                and len(left)>5 and left[:4]==right[:4] and "?" not in a["text"]):
            a["flags"].append("Check question ending")
