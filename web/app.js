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
    if (!h.review) {
      const review = $("#review");
      review.value = "off";
      review.querySelector('[value="full"]').disabled = true;
      review.dispatchEvent(new Event("change"));
    }
    const rows = [
      ["Transcription", h.asr.ready ? h.asr.device.toUpperCase() : "unavailable", h.asr.ready],
      ["Bilingual review", h.review ? "installed" : "not installed", h.review],
      ["Speakers", h.diarization ? "ready" : "not installed", h.diarization],
      ["Local notes", h.llm.available && h.llm.has_model ? h.llm.model.split("-")[0] : "Excerpts", true],
    ];
    el.innerHTML = rows
      .map(([k, v, ok]) => `<div class="h-row"><span>${esc(k)}</span><span class="${ok ? "ok" : "off"}">${esc(v)}</span></div>`)
      .join("");
    refreshDevice();
  } catch (e) {
    el.innerHTML = `<div class="h-row"><span>Backend</span><span class="off">unreachable</span></div>`;
  }
}

let deviceTimer, requestVersion = 0;
async function refreshDevice(preference) {
  clearTimeout(deviceTimer);
  const version = ++requestVersion;
  const inputs = $$('input[name="device"]');
  try {
    if (preference) inputs.forEach(el=>el.disabled=true);
    const info = await (preference ? postJSON("/api/device",preference) : api("/api/device"));
    if (version!==requestVersion) return;
    inputs.forEach(el=>{
      el.checked=el.value===info.preference;
      el.disabled=el.value==="gpu" && info.gpu===false;
    });
    const label = {cpu:"CPU",gpu:"NVIDIA GPU",checking:"Checking…",unavailable:"Unavailable"}[info.device];
    const cell = $("#health .h-row span:last-child");
    if (cell) cell.textContent = label;
    $("#gpuStatus").textContent = info.gpu===false ? "Unavailable" : info.gpu ? "CUDA ready" : "CUDA";
    $("#deviceStatus").textContent = info.device==="checking" ? "Checking GPU support…" :
      info.device==="unavailable" ? "GPU unavailable. Select Automatic or CPU." : "Selected for transcription · "+label;
    if (info.device==="checking") deviceTimer=setTimeout(()=>refreshDevice(),500);
  } catch {
    inputs.forEach(el=>el.disabled=false);
    $("#deviceStatus").textContent="Could not load or save the device setting.";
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
      const bits = [fmtDate(s.created_at), dur, s.status==="capturing" ? "Recover" : s.status==="error" ? "Retry" : ""].filter(Boolean).join(" · ");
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
  if (state.rec || opening) return;
  endPreview();
  resetAudio();
  stopPolling();
  state.currentId = null;
  $("#view-home").classList.remove("hidden");
  $("#view-session").classList.add("hidden");
  renderSessionList();
}

async function openSession(id) {
  if (state.rec || opening) return;
  endPreview();
  $("#notice").hidden = true;
  resetAudio();
  $('.tab[data-tab="notes"]').click();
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
  const summary = state.sessions.find(row=>row.id===id);
  if (summary && (summary.status!==s.status || summary.duration!==s.duration)) {
    summary.status=s.status;
    summary.duration=s.duration;
    renderSessionList();
  }
  renderSession(s);
  if (s.status === "queued" || s.status === "processing") {
    state.pollTimer = setTimeout(() => refreshSession(id), 1500);
  }
}

function renderSession(s) {
  $("#sTitle").textContent = s.title;
  const chips = [];
  if (s.duration) chips.push(fmtTime(s.duration));
  if (s.transcript?.device) chips.push(s.transcript.device);
  if (s.language) chips.push(`lang: ${s.language}`);
  if (s.speakers) chips.push(`${s.speakers} speaker${s.speakers > 1 ? "s" : ""}`);
  chips.push(fmtDate(s.created_at));
  $("#sMeta").innerHTML = chips.map((c) => `<span class="chip">${esc(c)}</span>`).join("");
  $("#exportBtn").href = `/api/sessions/${s.id}/export`;

  const proc = $("#processingCard");
  const body = $("#sessionBody");
  const pending = ["queued","processing"].includes(s.status);
  const recover = s.status==="capturing";
  const retry = $("#retryBtn");
  for (const el of [$("#exportBtn"),$("#printBtn")]) el.classList.toggle("hidden",s.status!=="done");
  $("#deleteBtn").disabled = pending;
  $("#pBar").style.background = "";
  $("#pError").textContent = "";
  $(".spinner").classList.toggle("hidden",!pending);
  $(".progress").classList.toggle("hidden",!pending);
  retry.classList.add("hidden");
  if (s.playable && !$("#player").getAttribute("src")) {
    $("#player").src = "/api/sessions/"+s.id+"/audio";
    $("#player").hidden = false;
  }
  if (recover || s.status==="error") {
    proc.classList.remove("hidden");
    body.classList.add("hidden");
    $("#pStage").textContent = recover ? "Unfinished recording" : "Transcription stopped";
    $("#pError").textContent = recover ? (s.chunks ? "Recover the audio saved before the interruption. The last seconds may be missing." : "No audio reached disk.") : s.error;
    retry.classList.toggle("hidden",recover && !s.chunks);
    retry.disabled = false;
    retry.textContent = recover ? "Recover saved audio" : "Retry transcription";
    retry.onclick = async ()=>{
      retry.disabled = true;
      try {
        await postJSON("/api/sessions/"+s.id+(recover?"/finish":"/retry"),{chunks:s.chunks});
        if (state.currentId===s.id) await openSession(s.id);
      } catch(e) { $("#pError").textContent=e.message; retry.disabled=false; }
    };
    return;
  }
  if (pending) {
    proc.classList.remove("hidden");
    body.classList.add("hidden");
    $("#pStage").textContent = s.stage || "Working…";
    $("#pBar").style.width = `${Math.round((s.progress || 0) * 100)}%`;
    $("#pError").textContent = "";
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
    $("#recStatus").textContent = "";
  } catch (e) {
    $("#recStatus").textContent = `Upload failed: ${e.message}`;
  }
}

/* ---------------- events ---------------- */
function bindEvents() {
  $("#openSettings").onclick = ()=>{
    endPreview();
    $("#settings").showModal();
    refreshDevice();
  };
  for (const input of $$('input[name="device"]')) input.onchange=()=>refreshDevice(input.value);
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
    $("#review").disabled = hi || $("#review").querySelector('[value="full"]').disabled;
    const mode = hi || $("#review").value === "off" ? "Whisper only" : "Full review";
    const speakers = $("#numSpeakers").value;
    $("#modeLabel").textContent = [mode, $("#script").value === "manglish" ? "Manglish" : "Malayalam",
      speakers === "-1" ? "Auto-detect speakers" : speakers + " speakers"].join(" · ");
  }
  $$(".options select").forEach(el => el.addEventListener("change", updateMode));
  updateMode();
  $("#newBtn").onclick = ()=>setMode(false);
  $("#importMode").onclick = ()=>setMode(true);
  $("#checkMic").onclick = testMic;
  $("#microphone").onchange = endPreview;
  $("#printBtn").onclick = ()=>window.print();
  $("#tools").onclick = ()=>{
    const more = $("#tools").getAttribute("aria-expanded")==="false";
    $("#tools").setAttribute("aria-expanded",String(more));
    $("#tools").textContent = more ? "Fewer tools" : "More tools";
    if (!more && $(".tab.active").matches('[data-tab="raw"],[data-tab="explore"]')) $('.tab[data-tab="notes"]').click();
    for (const tab of $$('.tab[data-tab="raw"],.tab[data-tab="explore"]')) tab.classList.toggle("hidden",!more);
  };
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
    } catch (e) { $("#notice").hidden=false; $("#notice").textContent=e.message; return; }
    await loadSessions();
    showHome();
  });
}

/* ---------------- boot ---------------- */
levels();
microphones();
navigator.mediaDevices?.addEventListener("devicechange",microphones);
bindTabs();
bindEvents();
loadHealth();
loadSessions();
