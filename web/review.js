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
      <span id="editStatus" role="status">${edits.some(Boolean) ? "Edits saved · Notes reflect the first draft" : "Select a time to replay"}</span></div>`;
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
        if (mid >= line.start && mid < line.end && u.speaker === line.speaker) {
          matches.push({...u, latin: tr.whisper_latin?.[j]});
        }
      });
      row.innerHTML = `<div class="utt">
        <button class="t seek" aria-label="Replay at ${fmtTime(line.start)}">▶ ${fmtTime(line.start)}</button>
        <span class="spk spk-${line.speaker % 6}">Speaker ${line.speaker + 1}</span>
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
        if (review.draft !== review.text) addVersion("First draft", review.draft, latin ? tr.draft_latin[i] : review.draft);
        if (![review.text,review.draft].includes(review.strict)) addVersion("Strict review", review.strict);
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
          await api("/api/sessions/" + session.id + "/edits", {
            method:"POST", headers:{"Content-Type":"application/json"}, body:JSON.stringify(next)
          });
          edits[i] = next[i];
          row.querySelector(".txt").textContent = clean;
          field.value = clean;
          row.querySelector("summary").textContent = (edits[i] ? "Edited · " : "") + "Compare & edit";
          row.querySelector("details").open = false;
          msg.textContent = edits.some(Boolean) ? "Edits saved · Notes reflect the first draft" : "Original restored";
        } catch (err) {
          msg.textContent = "Could not save. " + err.message;
        } finally { busy = false; }
      }
      row.querySelector(".save").onclick = () => save(field.value);
      row.querySelector(".restore").onclick = () => save(line.text);
      panel.append(row);
    });
  }
  render();
}
