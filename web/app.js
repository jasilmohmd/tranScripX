const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => Array.from(document.querySelectorAll(sel));

const state = {
  sessions: [],
  currentId: null,
  pollTimer: null,
  rec: null,
};

async function api(path, opts = {}) {
  const res = await fetch(path, opts);
  if (!res.ok) {
    let msg = `${res.status}`;
    try {
      const j = await res.json();
      msg = j.error || j.detail || msg;
    } catch (_) {}
    throw new Error(msg);
  }
  return res.json();
}

function esc(s) {
  return String(s ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function fmtTime(sec) {
  sec = Math.max(0, Math.floor(sec || 0));
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

function fmtDate(ts) {
  if (!ts) return "";
  const d = new Date(ts * 1000);
  return d.toLocaleDateString(undefined, { day: "numeric", month: "short" }) + " · " + d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

/* ---------------- health ---------------- */
async function loadHealth() {
  const el = $("#health");
  try {
    const h = await api("/api/health");
    const rows = [
      ["Whisper", h.asr.ready ? h.asr.device.toUpperCase() : "unavailable", h.asr.ready],
      ["Bilingual review", h.review ? "installed" : "not installed", h.review],
      ["Speakers", h.diarization ? "ready" : "not installed", h.diarization],
      ["Local notes", h.llm.available && h.llm.has_model ? h.llm.model.split("-")[0] : "extractive", h.llm.available && h.llm.has_model],
    ];
    el.innerHTML = rows
      .map(([k, v, ok]) => `<div class="h-row"><span>${esc(k)}</span><span class="${ok ? "ok" : "off"}">${esc(v)}</span></div>`)
      .join("");
  } catch (e) {
    el.innerHTML = `<div class="h-row"><span>Backend</span><span class="off">unreachable</span></div>`;
  }
}

/* ---------------- sessions list ---------------- */
async function loadSessions() {
  try {
    state.sessions = await api("/api/sessions");
  } catch (e) {
    state.sessions = [];
  }
  renderSessionList();
}

function renderSessionList() {
  const el = $("#sessionList");
  if (!state.sessions.length) {
    el.innerHTML = `<div class="empty">No conversations yet.</div>`;
    return;
  }
  el.innerHTML = state.sessions
    .map((s) => {
      const dur = s.duration ? fmtTime(s.duration) : "";
      const bits = [fmtDate(s.created_at), dur].filter(Boolean).join(" · ");
      return `<button class="session-item ${s.id === state.currentId ? "active" : ""}" data-id="${s.id}">
        <span class="si-title">${esc(s.title)}</span>
        <span class="si-meta"><span class="dot ${esc(s.status)}"></span>${esc(bits)}</span>
      </button>`;
    })
    .join("");
  $$(".session-item").forEach((b) => b.addEventListener("click", () => openSession(b.dataset.id)));
}

/* ---------------- views ---------------- */
function showHome() {
  if (state.rec) return;
  resetAudio();
  stopPolling();
  state.currentId = null;
  $("#view-home").classList.remove("hidden");
  $("#view-session").classList.add("hidden");
  renderSessionList();
}

async function openSession(id) {
  if (state.rec) return;
  resetAudio();
  $('.tab[data-tab="transcript"]').click();
  stopPolling();
  state.currentId = id;
  $("#question").value = $("#answer").textContent = "";
  $("#view-home").classList.add("hidden");
  $("#view-session").classList.remove("hidden");
  renderSessionList();
  await refreshSession(id);
}

function stopPolling() {
  if (state.pollTimer) {
    clearTimeout(state.pollTimer);
    state.pollTimer = null;
  }
}

async function refreshSession(id) {
  let s;
  try {
    s = await api(`/api/sessions/${id}`);
  } catch (e) {
    showHome();
    return;
  }
  if (state.currentId !== id) return;
  renderSession(s);
  if (s.status === "queued" || s.status === "processing") {
    state.pollTimer = setTimeout(() => refreshSession(id), 1500);
  }
}

function renderSession(s) {
  $("#sTitle").textContent = s.title;
  const chips = [];
  if (s.duration) chips.push(fmtTime(s.duration));
  if (s.language) chips.push(`lang: ${s.language}`);
  if (s.speakers) chips.push(`${s.speakers} speaker${s.speakers > 1 ? "s" : ""}`);
  chips.push(fmtDate(s.created_at));
  $("#sMeta").innerHTML = chips.map((c) => `<span class="chip">${esc(c)}</span>`).join("");
  $("#exportBtn").href = `/api/sessions/${s.id}/export`;

  const proc = $("#processingCard");
  const body = $("#sessionBody");
  if (s.status === "queued" || s.status === "processing") {
    proc.classList.remove("hidden");
    body.classList.add("hidden");
    $("#pStage").textContent = s.stage || "Working…";
    $("#pBar").style.width = `${Math.round((s.progress || 0) * 100)}%`;
    $("#pError").textContent = "";
    return;
  }
  if (s.status === "error") {
    proc.classList.remove("hidden");
    body.classList.add("hidden");
    $("#pStage").textContent = "Something went wrong";
    $("#pBar").style.width = "100%";
    $("#pBar").style.background = "var(--accent)";
    $("#pError").textContent = s.error || "Unknown error";
    return;
  }

  proc.classList.add("hidden");
  body.classList.remove("hidden");
  $("#pBar").style.background = "";

  const tr = s.transcript || {};
  $("#player").hidden = !tr.display;
  $("#tab-notes").innerHTML = renderMarkdown(s.notes || "_No notes yet._");
  $("#tab-transcript").innerHTML = renderTranscript(tr);
  if (tr.display) mountReview(s);
  $("#tab-raw").innerHTML = renderRaw(tr);
}

/* ---------------- markdown ---------------- */
function inlineMd(text) {
  return esc(text)
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\*(.+?)\*/g, "<em>$1</em>")
    .replace(/`(.+?)`/g, "<code>$1</code>");
}

function renderMarkdown(md) {
  const lines = String(md || "").split("\n");
  const out = [];
  let inList = false;
  const closeList = () => {
    if (inList) {
      out.push("</ul>");
      inList = false;
    }
  };
  for (const raw of lines) {
    const line = raw.trimEnd();
    if (/^###\s+/.test(line)) {
      closeList();
      out.push(`<h3>${inlineMd(line.replace(/^###\s+/, ""))}</h3>`);
    } else if (/^##\s+/.test(line)) {
      closeList();
      out.push(`<h2>${inlineMd(line.replace(/^##\s+/, ""))}</h2>`);
    } else if (/^#\s+/.test(line)) {
      closeList();
      out.push(`<h1>${inlineMd(line.replace(/^#\s+/, ""))}</h1>`);
    } else if (/^---+$/.test(line.trim())) {
      closeList();
      out.push("<hr>");
    } else if (/^>\s?/.test(line)) {
      closeList();
      out.push(`<blockquote>${inlineMd(line.replace(/^>\s?/, ""))}</blockquote>`);
    } else if (/^[-*]\s+/.test(line)) {
      if (!inList) {
        out.push("<ul>");
        inList = true;
      }
      const item = line.replace(/^[-*]\s+/, "").replace(/^\[ \]\s*/, "☐ ");
      out.push(`<li>${inlineMd(item)}</li>`);
    } else if (!line.trim()) {
      closeList();
    } else {
      closeList();
      out.push(`<p>${inlineMd(line)}</p>`);
    }
  }
  closeList();
  return out.join("\n");
}

/* ---------------- transcript ---------------- */
function renderTranscript(tr) {
  const cleaned = (tr.cleaned || "").trim();
  if (cleaned) {
    const rows = [];
    for (const line of cleaned.split("\n")) {
      const m = line.match(/^\[(\d{1,2}:\d{2})\]\s*Speaker\s*(\d+)\s*:\s*(.*)$/i);
      if (m) {
        const spk = Number(m[2]) - 1;
        rows.push(`<div class="utt"><span class="t">${esc(m[1])}</span><span class="spk spk-${spk % 6}">Speaker ${spk + 1}</span><span class="txt">${esc(m[3])}</span></div>`);
      } else if (line.trim()) {
        rows.push(`<div class="utt"><span class="t"></span><span></span><span class="txt">${esc(line)}</span></div>`);
      }
    }
    if (rows.length) return rows.join("");
  }
  const utts = tr.utterances || [];
  if (!utts.length) return `<div class="empty">No transcript.</div>`;
  return utts
    .map((u) => {
      const spk = u.speaker || 0;
      return `<div class="utt"><span class="t">${fmtTime(u.start)}</span><span class="spk spk-${spk % 6}">Speaker ${spk + 1}</span><span class="txt">${esc(u.text)}</span></div>`;
    })
    .join("");
}

function renderRaw(tr) {
  const segs = tr.segments || [];
  if (!segs.length) return `<div class="empty">No raw segments.</div>`;
  const warning = segs.some(s => s.text.includes("�"))
    ? '<p class="muted">Whisper returned damaged text in this draft. Check the audio and bilingual readings before using it.</p>' : "";
  return warning + segs
    .map((s) => `<div class="raw-seg"><span class="t">${fmtTime(s.start)} → ${fmtTime(s.end)}</span>${esc(s.text)}</div>`)
    .join("");
}

/* ---------------- tabs ---------------- */
function bindTabs() {
  $$(".tab").forEach((t) => {
    t.addEventListener("click", () => {
      $$(".tab").forEach((x) => x.classList.remove("active"));
      t.classList.add("active");
      $$(".tab-panel").forEach((p) => p.classList.add("hidden"));
      $(`#tab-${t.dataset.tab}`).classList.remove("hidden");
    });
  });
}

/* ---------------- recorder ---------------- */
function pickMime() {
  const candidates = ["audio/webm;codecs=opus", "audio/webm", "audio/mp4", "audio/ogg;codecs=opus"];
  for (const c of candidates) {
    if (window.MediaRecorder && MediaRecorder.isTypeSupported(c)) return c;
  }
  return "";
}

function drawIdleWave() {
  const canvas = $("#wave");
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = "#95ecc4";
  for (let i = 0; i < 106; i++) {
    const envelope = Math.sin(Math.PI * i / 106) ** 2;
    const h = 3 + envelope * (8 + 58 * Math.abs(Math.sin(i * 1.3) * Math.cos(i * .18)));
    ctx.beginPath();
    ctx.roundRect(i * 6 + 3, (96 - h) / 2, 3, h, 2);
    ctx.fill();
  }
}

function drawWave(analyser) {
  const canvas = $("#wave");
  const ctx = canvas.getContext("2d");
  const data = new Uint8Array(analyser.frequencyBinCount);
  const loop = () => {
    if (!state.rec || state.rec.stopped) return;
    analyser.getByteFrequencyData(data);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const bars = 64;
    const step = Math.floor(data.length / bars);
    const bw = canvas.width / bars;
    ctx.fillStyle = "#95ecc4";
    for (let i = 0; i < bars; i++) {
      let v = 0;
      for (let j = 0; j < step; j++) v = Math.max(v, data[i * step + j]);
      const h = Math.max(3, (v / 255) * canvas.height * 0.9);
      ctx.fillRect(i * bw + 2, (canvas.height - h) / 2, bw - 4, h);
    }
    state.rec.raf = requestAnimationFrame(loop);
  };
  loop();
}

function updateTimer() {
  if (!state.rec) return;
  const now = performance.now();
  const elapsed = state.rec.elapsed + (state.rec.paused ? 0 : now - state.rec.resumedAt);
  $("#timer").textContent = fmtTime(elapsed / 1000);
}

async function startRecording() {
  if (!$("#consentCheck").checked) {
    const box = $(".consent-box");
    box.style.outline = "2px solid var(--accent)";
    box.scrollIntoView({ behavior: "smooth", block: "center" });
    setTimeout(() => (box.style.outline = ""), 1600);
    $("#recStatus").textContent = "Tick the consent box first — everyone must agree.";
    return;
  }
  let stream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
  } catch (e) {
    $("#recStatus").textContent = "Microphone permission denied.";
    return;
  }

  const mime = pickMime();
  const recorder = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
  const chunks = [];
  recorder.ondataavailable = (e) => {
    if (e.data && e.data.size) chunks.push(e.data);
  };
  recorder.onstop = () => {
    const blob = new Blob(chunks, { type: recorder.mimeType || "audio/webm" });
    const ext = (recorder.mimeType || "").includes("mp4") ? "m4a" : (recorder.mimeType || "").includes("ogg") ? "ogg" : "webm";
    cleanupRecorder();
    uploadAudio(blob, `recording.${ext}`);
  };

  const audioCtx = new (window.AudioContext || window.webkitAudioContext)();
  const source = audioCtx.createMediaStreamSource(stream);
  const analyser = audioCtx.createAnalyser();
  analyser.fftSize = 512;
  source.connect(analyser);

  state.rec = {
    stream,
    recorder,
    audioCtx,
    analyser,
    elapsed: 0,
    resumedAt: performance.now(),
    paused: false,
    stopped: false,
    timer: setInterval(updateTimer, 250),
    raf: null,
  };

  recorder.start(1000);
  drawWave(analyser);

  $("#recBtn").classList.add("recording");
  $("#recBtn").disabled = true;
  $("#pauseBtn").classList.remove("hidden");
  $("#stopBtn").classList.remove("hidden");
  $("#pauseBtn").textContent = "Pause";
  $("#recStatus").textContent = "Recording…";
  $("#recBanner").classList.remove("hidden");
  $("#timer").textContent = "00:00";

  try {
    if (window.speechSynthesis) {
      const u = new SpeechSynthesisUtterance("Recording is starting.");
      u.rate = 1;
      window.speechSynthesis.speak(u);
    }
  } catch (_) {}
}

function togglePause() {
  const r = state.rec;
  if (!r) return;
  if (!r.paused) {
    r.recorder.pause();
    r.elapsed += performance.now() - r.resumedAt;
    r.paused = true;
    $("#pauseBtn").textContent = "Resume";
    $("#recStatus").textContent = "Paused";
  } else {
    r.recorder.resume();
    r.resumedAt = performance.now();
    r.paused = false;
    $("#pauseBtn").textContent = "Pause";
    $("#recStatus").textContent = "Recording…";
  }
}

function stopRecording() {
  const r = state.rec;
  if (!r) return;
  r.stopped = true;
  if (!r.paused) r.elapsed += performance.now() - r.resumedAt;
  try {
    if (r.recorder.state !== "inactive") r.recorder.stop();
  } catch (_) {
    cleanupRecorder();
  }
}

function cleanupRecorder() {
  const r = state.rec;
  if (!r) return;
  clearInterval(r.timer);
  if (r.raf) cancelAnimationFrame(r.raf);
  try {
    r.stream.getTracks().forEach((t) => t.stop());
  } catch (_) {}
  try {
    r.audioCtx.close();
  } catch (_) {}
  state.rec = null;
  $("#recBtn").classList.remove("recording");
  $("#recBtn").disabled = false;
  $("#pauseBtn").classList.add("hidden");
  $("#stopBtn").classList.add("hidden");
  $("#recBanner").classList.add("hidden");
  $("#recStatus").textContent = "Ready to record";
  drawIdleWave();
}

/* ---------------- upload ---------------- */
function collectOptions() {
  const names = $("#speakerNames").value.trim();
  return {
    title: $("#title").value.trim() || "Untitled conversation",
    consent: JSON.stringify({
      agreed: true,
      speaker_names: names,
      recorded_at: new Date().toISOString(),
    }),
    language: $("#language").value,
    script: $("#script").value,
    num_speakers: $("#numSpeakers").value,
    glossary: [$("#glossary").value.trim(), names].filter(Boolean).join(", "),
  };
}

async function uploadAudio(blob, filename) {
  const opts = collectOptions();
  const fd = new FormData();
  fd.append("audio", blob, filename);
  fd.append("title", opts.title);
  fd.append("consent", opts.consent);
  fd.append("language", opts.language);
  fd.append("script", opts.script);
  fd.append("review", $("#review").value);
  fd.append("num_speakers", opts.num_speakers);
  fd.append("glossary", opts.glossary);

  $("#recStatus").textContent = "Uploading…";
  try {
    const { id } = await api("/api/sessions", { method: "POST", body: fd });
    $("#title").value = "";
    $("#consentCheck").checked = false;
    $("#speakerNames").value = "";
    await loadSessions();
    await openSession(id);
  } catch (e) {
    $("#recStatus").textContent = `Upload failed: ${e.message}`;
  }
}

/* ---------------- events ---------------- */
function bindEvents() {
  async function explore(question) {
    const id = state.currentId;
    const output = $("#answer");
    const buttons = $$("#ask button");
    buttons.forEach(b => b.disabled = true);
    output.textContent = "Reading the transcript locally…";
    try {
      const result = await api("/api/sessions/" + id + "/explore", {
        method:"POST", headers:{"Content-Type":"application/json"}, body:JSON.stringify({question})
      });
      if (id === state.currentId) output.textContent = result.text;
    } catch (e) {
      if (id === state.currentId) output.textContent = e.message;
    } finally { buttons.forEach(b => b.disabled = false); }
  }
  $("#ask").onsubmit = e => {
    e.preventDefault();
    const q = $("#question").value.trim();
    if (q) explore(q); else $("#question").focus();
  };
  $("#translate").onclick = () => explore(null);
  $("#importBtn").onkeydown = e => {
    if (["Enter", " "].includes(e.key)) { e.preventDefault(); $("#fileInput").click(); }
  };
  function updateMode() {
    const hi = $("#language").value === "hi";
    $("#review").disabled = hi;
    const mode = hi || $("#review").value === "off" ? "Whisper only" : "Full review";
    const speakers = $("#numSpeakers").value;
    $("#modeLabel").textContent = [mode, $("#script").value === "manglish" ? "Manglish" : "Malayalam",
      speakers === "-1" ? "Auto-detect speakers" : speakers + " speakers"].join(" · ");
  }
  $$(".options select").forEach(el => el.addEventListener("change", updateMode));
  updateMode();
  $("#newBtn").addEventListener("click", () => {
    showHome();
    $("#title").focus();
  });
  $("#backBtn").addEventListener("click", showHome);
  $("#recBtn").addEventListener("click", startRecording);
  $("#pauseBtn").addEventListener("click", togglePause);
  $("#stopBtn").addEventListener("click", stopRecording);

  $("#fileInput").addEventListener("change", (e) => {
    const f = e.target.files && e.target.files[0];
    if (!f) return;
    if (!$("#consentCheck").checked) {
      const box = $(".consent-box");
      box.style.outline = "2px solid var(--accent)";
      box.scrollIntoView({ behavior: "smooth", block: "center" });
      setTimeout(() => (box.style.outline = ""), 1600);
      $("#recStatus").textContent = "Tick the consent box first — everyone must agree.";
      e.target.value = "";
      return;
    }
    uploadAudio(f, f.name);
    e.target.value = "";
  });

  $("#deleteBtn").addEventListener("click", async () => {
    if (!state.currentId) return;
    if (!confirm("Delete this conversation, its audio and notes?")) return;
    try {
      await api(`/api/sessions/${state.currentId}`, { method: "DELETE" });
    } catch (_) {}
    await loadSessions();
    showHome();
  });
}

/* ---------------- boot ---------------- */
drawIdleWave();
bindTabs();
bindEvents();
loadHealth();
loadSessions();
