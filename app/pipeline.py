from __future__ import annotations

import json
import threading
import traceback
from pathlib import Path

from . import asr, audio, config, db, diarize, llm, transcript

_job_lock = threading.Lock()


def process_session(sid: str) -> None:
    with _job_lock:
        try:
            _run(sid)
        except Exception as e:
            traceback.print_exc()
            db.update_session(sid, status="error", stage="Failed", error=f"{type(e).__name__}: {e}")


def _run(sid: str) -> None:
    s = db.get_session(sid)
    if not s:
        return
    opts = json.loads(s.get("options") or "{}")
    db.update_session(sid, status="processing", stage="Converting audio", progress=0.05)

    src = Path(s["audio_path"])
    wav = config.AUDIO_DIR / f"{sid}.wav"
    audio.convert_to_wav(src, wav)
    duration = audio.wav_duration(wav)
    db.update_session(sid, duration=round(duration, 1), stage="Transcribing", progress=0.15)

    segments, lang, prob = asr.transcribe(
        wav,
        language=opts.get("language") or None,
        initial_prompt=opts.get("glossary") or None,
    )
    db.update_session(sid, language=lang, stage="Separating speakers", progress=0.55)

    turns: list[dict] = []
    try:
        turns = diarize.diarize(wav, num_speakers=int(opts.get("num_speakers") or -1))
    except Exception as e:
        print("diarization skipped:", e)

    utterances = transcript.merge_speakers(segments, turns)
    speakers = len({u["speaker"] for u in utterances}) if utterances else 0
    db.update_session(sid, speakers=speakers, stage="Writing notes", progress=0.7)

    notes, cleaned = llm.build_notes_and_clean(
        utterances,
        title=s["title"],
        glossary=opts.get("glossary") or "",
        script=opts.get("script") or "manglish",
    )

    data = {
        "language": lang,
        "language_probability": prob,
        "segments": segments,
        "utterances": utterances,
        "cleaned": cleaned,
        "diarization": turns,
    }
    db.update_session(
        sid,
        transcript=json.dumps(data, ensure_ascii=False),
        notes=notes,
        status="done",
        stage="Done",
        progress=1.0,
    )
