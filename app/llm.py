from __future__ import annotations

import json
import re

import httpx

from . import config


def _tags() -> list[str]:
    try:
        r = httpx.get(f"{config.OLLAMA_URL}/api/tags", timeout=2.0)
        if r.status_code == 200:
            return [m.get("name", "") for m in r.json().get("models", [])]
    except Exception:
        pass
    return []


def available() -> bool:
    return config.LLM_ENABLED and bool(_tags())


def has_model(model: str | None = None) -> bool:
    m = model or config.OLLAMA_MODEL
    return any(n == m or n.split(":")[0] == m.split(":")[0] for n in _tags())


def generate(prompt: str, system: str | None = None, fmt: str | None = None, timeout: float = 900.0) -> str:
    payload = {
        "model": config.OLLAMA_MODEL,
        "prompt": prompt,
        "stream": False,
        "think": False,
        "options": {"temperature": 0.1, "num_ctx": 8192},
    }
    if system:
        payload["system"] = system
    if fmt:
        payload["format"] = fmt
    r = httpx.post(f"{config.OLLAMA_URL}/api/generate", json=payload, timeout=timeout)
    if r.status_code >= 400 and "think" in r.text.lower():
        payload.pop("think", None)
        r = httpx.post(f"{config.OLLAMA_URL}/api/generate", json=payload, timeout=timeout)
    r.raise_for_status()
    return r.json().get("response", "")


def _ts(seconds: float) -> str:
    seconds = int(seconds)
    return f"{seconds // 60:02d}:{seconds % 60:02d}"


def format_lines(utterances: list[dict]) -> str:
    return "\n".join(f"[{_ts(u['start'])}] Speaker {u['speaker'] + 1}: {u['text']}" for u in utterances)


def _chunks(lines: list[str], limit: int = 5000) -> list[list[str]]:
    out, cur, size = [], [], 0
    for line in lines:
        if cur and size + len(line) > limit:
            out.append(cur)
            cur, size = [], 0
        cur.append(line)
        size += len(line) + 1
    if cur:
        out.append(cur)
    return out


CLEAN_SYSTEM = (
    "You are a careful transcript editor for Malayalam-English (Manglish) conversations. "
    "You receive raw ASR output with speaker labels and timestamps. Rewrite each line into clean, readable {script_desc}, "
    "fixing obvious ASR errors, spelling and punctuation. Do not add, remove, or summarize content. "
    "Keep the exact same format: [mm:ss] Speaker N: text. Keep the same number of lines, timestamps and speaker labels. "
    "Output only the transcript lines, nothing else."
)

NOTES_SYSTEM = (
    "You turn meeting transcripts into concise, faithful notes. Use only information present in the transcript. "
    "Do not invent facts, names, numbers or decisions. Return JSON with keys: "
    "title (string), summary (string, 2-3 sentences), key_points (array of strings), "
    "decisions (array of strings), action_items (array of objects with task and owner), "
    "quotes (array of strings, at most 3). If a section has nothing, return an empty array."
)


def clean_transcript(utterances: list[dict], glossary: str = "", script: str = "manglish") -> str:
    lines = format_lines(utterances).split("\n")
    script_desc = (
        "Manglish (Malayalam words written in Latin script, English words kept in English)"
        if script != "malayalam"
        else "Malayalam script, keeping English words in English"
    )
    system = CLEAN_SYSTEM.format(script_desc=script_desc)
    out: list[str] = []
    for chunk in _chunks(lines):
        prompt = ""
        if glossary.strip():
            prompt += f"Glossary (prefer these spellings): {glossary.strip()}\n\n"
        prompt += "\n".join(chunk)
        try:
            text = generate(prompt, system=system).strip()
            text = re.sub(r"^```[a-z]*\s*|\s*```$", "", text).strip()
            out.append(text)
        except Exception:
            out.append("\n".join(chunk))
    return "\n".join(out)


def _parse_json(text: str) -> dict:
    text = re.sub(r"^```[a-z]*\s*|\s*```$", "", text.strip())
    try:
        return json.loads(text)
    except Exception:
        m = re.search(r"\{.*\}", text, re.S)
        if m:
            try:
                return json.loads(m.group(0))
            except Exception:
                pass
    return {}


def _fallback_notes(utterances: list[dict], title: str) -> str:
    lines = [f"# {title}", "", "## Summary", ""]
    for u in utterances[:3]:
        lines.append(f"- **Speaker {u['speaker'] + 1}:** {u['text']}")
    lines += ["", "## Key points", ""]
    for u in utterances[:10]:
        lines.append(f"- [{_ts(u['start'])}] Speaker {u['speaker'] + 1}: {u['text']}")
    lines += ["", "_Notes were generated without the local language model (extractive fallback)._"]
    return "\n".join(lines)


def make_notes(utterances: list[dict], title: str, glossary: str = "", cleaned: str = "") -> str:
    if not available() or not has_model():
        return _fallback_notes(utterances, title)
    source = cleaned.strip() or format_lines(utterances)
    if len(source) > 12000:
        source = source[:12000] + "\n[transcript truncated]"
    prompt = ""
    if glossary.strip():
        prompt += f"Glossary (prefer these spellings): {glossary.strip()}\n\n"
    prompt += f"Transcript:\n{source}"
    try:
        raw = generate(prompt, system=NOTES_SYSTEM, fmt="json")
        data = _parse_json(raw)
    except Exception:
        return _fallback_notes(utterances, title)
    if not data:
        return _fallback_notes(utterances, title)

    out = [f"# {data.get('title') or title}", ""]
    if data.get("summary"):
        out += ["## Summary", "", str(data["summary"]).strip(), ""]
    kp = data.get("key_points") or []
    if kp:
        out += ["## Key points", ""] + [f"- {p}" for p in kp] + [""]
    dec = data.get("decisions") or []
    if dec:
        out += ["## Decisions", ""] + [f"- {d}" for d in dec] + [""]
    acts = data.get("action_items") or []
    if acts:
        out += ["## Action items", ""]
        for a in acts:
            if isinstance(a, dict):
                task = a.get("task", "")
                owner = a.get("owner", "")
                out.append(f"- [ ] {task}" + (f" — {owner}" if owner else ""))
            else:
                out.append(f"- [ ] {a}")
        out.append("")
    quotes = data.get("quotes") or []
    if quotes:
        out += ["## Quotes", ""] + [f"> {q}" for q in quotes] + [""]
    return "\n".join(out).strip() + "\n"


def build_notes_and_clean(utterances: list[dict], title: str, glossary: str = "", script: str = "manglish") -> tuple[str, str]:
    cleaned = ""
    if available() and has_model():
        try:
            cleaned = clean_transcript(utterances, glossary=glossary, script=script)
        except Exception:
            cleaned = ""
    notes = make_notes(utterances, title, glossary=glossary, cleaned=cleaned)
    return notes, cleaned
