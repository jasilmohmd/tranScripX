/* One player per session. Editing never mutates the ASR readings. */
function resetAudio() {
  const player = $("#player");
  player.pause();
  player.ontimeupdate = null;
  player.removeAttribute("src");
  player.load();
  player.hidden = true;
}

function mountReview(session) {
  const tr = session.transcript;
  const player = $("#player");
  player.hidden = false;
  player.src = "/api/sessions/" + session.id + "/audio";
  let stopAt = null;
  player.ontimeupdate = () => {
    if (stopAt !== null && player.currentTime >= stopAt) {
      player.pause();
      stopAt = null;
    }
  };
  const panel = $("#tab-transcript");
  const latin = session.options.script === "manglish";
  const edits = tr.edits || tr.display.map(() => "");
  const names = tr.names || {};
  const speaker = id => names[id] || "Speaker "+(id+1);
  async function persist(next,labels) {
    const data = await postJSON("/api/sessions/"+session.id+"/edits",{edits:next,names:labels});
    if (state.currentId!==session.id) return;
    session.notes = data.notes;
    tr.note_indices = data.indices;
    showNotes();
  }
  const readings = tr.review?.rows || [];
  const status = {
    complete: "Full bilingual review",
    failed: "Review failed. Showing Whisper.",
    missing: "Review models unavailable. Showing Whisper.",
    off: "Whisper only",
  }[tr.review?.status] || "Whisper";
  const label = latin ? "Manglish" : "Malayalam";
  let busy = false;
  function render() {
    panel.innerHTML = `<div class="review-head"><strong>${label}</strong> · ${status}
      <span id="editStatus" role="status">${edits.some(Boolean) ? "Edits saved · Notes updated" : "Select a time to replay"}</span></div>`;
    const naming = document.createElement("details");
    naming.className = "naming";
    naming.innerHTML = "<summary>Name speakers</summary><p>Replay a line before assigning a name to a voice.</p>";
    const fields = [];
    for (const id of new Set(tr.display.map(u=>u.speaker))) {
      const label = document.createElement("label");
      label.textContent = "Speaker "+(id+1);
      const field = document.createElement("input");
      field.type="text";
      field.maxLength=50;
      field.value=names[id] || "";
      fields.push([id,field]);
      label.append(field);
      naming.append(label);
    }
    const saveNames = document.createElement("button");
    saveNames.className = "btn primary";
    saveNames.textContent = "Save names";
    saveNames.onclick = async ()=>{
      if (busy) return;
      busy=true;
      const next = Object.fromEntries(fields.map(([id,field])=>[id,field.value.trim()]));
      try {
        await persist(edits,next);
        if (state.currentId!==session.id) return;
        Object.assign(names,next);
        panel.querySelectorAll(".reading .spk").forEach((el,i)=>el.textContent=speaker(tr.display[i].speaker));
        naming.open=false;
        $("#editStatus").textContent = "Speaker names saved";
      } catch(e) { $("#editStatus").textContent=e.message; }
      finally { busy=false; }
    };
    naming.append(saveNames);
    panel.append(naming);
    tr.display.forEach((line, i) => {
      const row = document.createElement("section");
      row.className = "reading";
      const text = edits[i] || line.text;
      const review = readings[i];
      // A Whisper segment may straddle two turns. Show it only once, where its
      // midpoint falls, and label the range so the listener can check alignment.
      const matches = [];
      if (review) (tr.whisper || []).forEach((u,j) => {
        const mid = (u.start + u.end) / 2;
        if (mid >= line.start && mid < line.end && (review.engine || u.speaker === line.speaker)) {
          matches.push({...u, latin: tr.whisper_latin?.[j]});
        }
      });
      row.innerHTML = `<div class="utt">
        <button class="t seek" aria-label="Replay at ${fmtTime(line.start)}">▶ ${fmtTime(line.start)}</button>
        <span class="spk spk-${line.speaker % 6}">${esc(speaker(line.speaker))}</span>
        <div><span class="txt">${esc(text)}</span>
        <details><summary>${edits[i] ? "Edited · " : ""}Compare &amp; edit</summary>
        <div class="versions"></div>
        <textarea rows="2" maxlength="3500" aria-label="Edit line ${i+1}">${esc(text)}</textarea>
        <div class="actions"><button class="btn primary save">Save line</button>
        <button class="btn restore">Restore original</button></div></details>
        </div></div>`;
      const field = row.querySelector("textarea");
      const versions = row.querySelector(".versions");
      function addVersion(name, source, replacement) {
        if (!source) return;
        const item = document.createElement("div");
        item.innerHTML = `<small>${esc(name)}</small><p>${esc(source)}</p>`;
        if (replacement && replacement !== text) {
          const use = document.createElement("button");
          use.className = "link-btn";
          use.textContent = "Use this reading";
          use.onclick = () => { field.value = replacement; field.focus(); };
          item.append(use);
        }
        versions.append(item);
      }
      addVersion("Source", tr.utterances[i].text, line.text);
      if (!latin) addVersion("Manglish", tr.latin[i]);
      if (review) {
        if (review.draft !== review.text) addVersion(review.engine ? "Longer context" : "First draft", review.draft, latin ? tr.draft_latin[i] : review.draft);
        if (![review.text,review.draft].includes(review.strict)) addVersion(review.engine ? "Short reply" : "Strict review", review.strict, latin ? tr.strict_latin?.[i] : review.strict);
        addVersion("Alternative", review.alternative, latin ? tr.alternate_latin[i] : review.alternative);
        if (matches.length) {
          const raw = matches.map(u => u.text).join(" ");
          const candidate = latin ? matches.map(u => u.latin || "").join(" ").trim() : raw;
          if (raw !== review.text && !raw.includes("�")) {
            const range = fmtTime(matches[0].start) + " – " + fmtTime(matches.at(-1).end);
            addVersion("Whisper · " + range + " · Check timing", raw, candidate);
          }
        }
      }
      if (review?.flags?.length) {
        const flag = document.createElement("div");
        flag.className = "check-reading";
        flag.textContent = review.flags.join(" · ");
        row.querySelector("details").before(flag);
      }
      for (const other of review?.interruptions || []) {
        const play = document.createElement("button");
        play.className = "btn";
        play.textContent = "▶ " + fmtTime(other.start) + " · Possible second voice · " +
          (latin ? other.latin : other.text);
        play.title = "Check this suggestion against the recording";
        play.onclick = async () => {
          stopAt = other.end;
          player.currentTime = other.start;
          try { await player.play(); } catch { $("#editStatus").textContent = "Audio unavailable"; }
        };
        row.querySelector("details").before(play);
      }
      if (/[ാ-ൗ][ാ-ൌ]|�/u.test(tr.utterances[i].text)) {
        row.querySelector("summary").prepend("Check spelling · ");
        row.querySelector("summary").style.color = "var(--accent-dark)";
      }
      row.querySelector(".seek").onclick = async () => {
        stopAt = line.end;
        player.currentTime = line.start;
        try { await player.play(); } catch { $("#editStatus").textContent = "Audio unavailable"; }
      };
      async function save(value) {
        if (busy || !value.trim()) return;
        busy = true;
        const next = edits.slice();
        const clean = value.trim().replace(/[\r\n]+/g," ");
        next[i] = clean === line.text ? "" : clean;
        const msg = $("#editStatus");
        msg.textContent = "Saving…";
        try {
          await persist(next,names);
          edits[i] = next[i];
          row.querySelector(".txt").textContent = clean;
          field.value = clean;
          row.querySelector("summary").textContent = (edits[i] ? "Edited · " : "") + "Compare & edit";
          row.querySelector("details").open = false;
          msg.textContent = edits.some(Boolean) ? "Edits saved · Notes updated" : "Original restored";
        } catch (err) {
          msg.textContent = "Could not save. " + err.message;
        } finally { busy = false; }
      }
      row.querySelector(".save").onclick = () => save(field.value);
      row.querySelector(".restore").onclick = () => save(line.text);
      panel.append(row);
    });
    const risky = panel.querySelectorAll(".check-reading");
    if (risky.length) {
      const filter = document.createElement("button");
      filter.className = "btn";
      filter.setAttribute("aria-pressed","false");
      filter.textContent = "Check " + risky.length + " passages";
      filter.onclick = () => {
        const active = filter.getAttribute("aria-pressed") === "false";
        filter.setAttribute("aria-pressed", String(active));
        filter.textContent = active ? "Show all lines" : "Check " + risky.length + " passages";
        panel.querySelectorAll(".reading").forEach(r => r.hidden = active && !r.querySelector(".check-reading"));
      };
      panel.querySelector(".review-head").append(filter);
    }
    showNotes();
  }
  function showNotes() {
    $("#tab-notes").innerHTML=renderMarkdown(session.notes || "No notes yet.");
    let n=0;
    document.querySelectorAll("#tab-notes li").forEach(item=>{
      const time = item.textContent.match(/^\[(\d+:\d+)\] (.+?) — /);
      if (!time) return;
      const line = tr.display[tr.note_indices?.[n++]] || tr.display.find(u=>fmtTime(u.start)===time[1] && speaker(u.speaker)===time[2] && item.textContent.endsWith(u.text));
      if (!line) return;
      const link = document.createElement("button");
      link.className = "note-seek";
      link.textContent = "▶ " + time[1];
      link.onclick = async () => {
        stopAt = line.end;
        player.currentTime = line.start;
        try { await player.play(); } catch { link.textContent = "Audio unavailable"; }
      };
      item.firstChild.textContent = item.firstChild.textContent.slice(time[1].length+2);
      item.prepend(link);
    });
  }
  render();
}
