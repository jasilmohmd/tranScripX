// The mic test never creates a MediaRecorder or a session.
let preview, opening = false;
function postJSON(path, body) {
  return api(path, {method:"POST", headers:{"Content-Type":"application/json"}, body:JSON.stringify(body)});
}

async function microphones() {
  const select = $("#microphone");
  const previous = select.value;
  try {
    const list = (await navigator.mediaDevices.enumerateDevices()).filter(d=>d.kind==="audioinput" && d.deviceId && d.deviceId!=="default");
    select.replaceChildren(new Option("System default",""), ...list.map((d,i)=>new Option(d.label || "Input "+(i+1),d.deviceId)));
    if (list.some(d=>d.deviceId===previous)) select.value = previous;
  } catch { /* Permission may be required before devices can be listed. */ }
}

function release(r) {
  if (!r) return;
  cancelAnimationFrame(r.frame);
  clearInterval(r.timer);
  clearTimeout(r.muteTimer);
  clearTimeout(r.previewTimer);
  r.stream.getTracks().forEach(t=>t.stop());
  r.ctx?.close().catch(()=>{});
}

async function input() {
  const id = $("#microphone").value;
  const stream = await navigator.mediaDevices.getUserMedia({audio:{
    deviceId:id ? {exact:id} : undefined, echoCancellation:true,noiseSuppression:true,autoGainControl:true
  }});
  const r = {stream};
  try {
    r.ctx = new AudioContext();
    r.analyser = r.ctx.createAnalyser();
    r.analyser.fftSize = 1024;
    r.ctx.createMediaStreamSource(stream).connect(r.analyser);
    microphones();
    return r;
  } catch (e) { release(r); throw e; }
}

function levels(r) {
  const test = !r;
  const canvas = $(test ? "#meter" : "#wave");
  const ctx = canvas.getContext("2d");
  const data = new Uint8Array(1024);
  const history = [];
  function draw() {
    const source = test ? preview : r;
    const active = source && !source.paused && !source.stopped;
    let peak = 0;
    if (active) {
      source.analyser.getByteTimeDomainData(data);
      for (const x of data) peak = Math.max(peak,Math.abs(x-128)/128);
    }
    history.push(peak);
    if (history.length>100) history.shift();
    ctx.clearRect(0,0,canvas.width,canvas.height);
    const count = test ? 62 : 100;
    for (let i=0;i<count;i++) {
      const h = test ? 12 : 5 + (active ? Math.sqrt(history[i+history.length-count] || 0)*104 : 0);
      ctx.fillStyle = test ? (i < Math.sqrt(peak)*count ? "#181818" : "#0002") : "#ffffffcf";
      ctx.beginPath();
      ctx.roundRect(i*10,(canvas.height-h)/2,6,h,3);
      ctx.fill();
    }
    if (source && !source.stopped) source.frame = requestAnimationFrame(draw);
  }
  draw();
}

function endPreview() {
  release(preview);
  preview = null;
  $("#checkMic").textContent = "Test microphone";
  $("#meterLabel").textContent = "Test without saving";
  levels();
}

function lockSetup(busy) {
  opening = busy;
  for (const el of $$("#recBtn,#checkMic,#microphone,#newBtn,#importMode,#consentCheck,#openSettings")) el.disabled = busy;
}

function micError(e) {
  return e.name==="NotAllowedError" ? "Microphone access denied. Allow access and try again." : "Cannot start. "+e.message;
}

async function testMic() {
  if (preview) return endPreview();
  if (opening || state.rec) return;
  lockSetup(true);
  $("#recStatus").textContent = "";
  try {
    preview = await input();
    preview.stream.getAudioTracks()[0].onended = endPreview;
    preview.previewTimer = setTimeout(endPreview,15000);
    $("#checkMic").textContent = "End test";
    $("#meterLabel").textContent = "Listening · Not saved";
    levels();
  } catch (e) { $("#recStatus").textContent = micError(e); }
  finally { lockSetup(false); }
}

function setMode(importing) {
  if (state.rec || opening) return;
  endPreview();
  showHome();
  $("#consentCheck").checked = false;
  $("#micSetup").classList.toggle("hidden", importing);
  $("#recBtn").classList.toggle("hidden", importing);
  $(".upload").classList.toggle("hidden", !importing);
  $("#setupTitle").textContent = importing ? "Import audio" : "New recording";
  $("#setupHint").textContent = importing ? "Choose an existing AAC, MP3, WAV or WebM recording." : "Record a conversation in Malayalam, English or both.";
  $("#agreement").textContent = importing ? "Before you import" : "Before you record";
  $("#consentText").textContent = importing ? "I have permission to transcribe this recording." : "I asked everyone and each person agreed to be recorded.";
  $("#recStatus").textContent = "";
}

function roomStatus(title, ml, status) {
  $("#roomStatus").textContent = title;
  $("#roomMl").textContent = ml;
  $("#room").dataset.status = title;
  $("#saveStatus").textContent = status;
}

function live() {
  roomStatus("Recording","റെക്കോർഡ് ചെയ്യുന്നു","Saving on this computer");
  $("#pauseBtn").textContent = "Pause";
}

function updateTimer() {
  const r = state.rec;
  if (r) $("#timer").textContent = fmtTime((r.elapsed+(r.paused || r.stopped ? 0 : performance.now()-r.start))/1000);
}

async function sendChunk(r, seq, blob) {
  for (let attempt=0;attempt<3;attempt++) {
    try {
      const result = await api("/api/captures/"+r.id+"/"+seq, {
        method:"PUT",body:blob,signal:AbortSignal.timeout(8000)
      });
      if (result.next!==seq+1) throw Error("Unexpected save acknowledgement");
      r.saved = result.next;
      return;
    } catch (e) {
      if (attempt===2 || /space|disk/i.test(e.message)) throw e;
      await new Promise(resolve=>setTimeout(resolve,350));
    }
  }
}

function acceptChunk(r, blob) {
  if (!blob.size || r.failure) return;
  const seq = r.count++;
  r.writes = r.writes.then(()=>r.failure ? null : sendChunk(r,seq,blob)).catch(e=>{
    r.failure = e.message;
    stopRecording();
  });
  if (r.count-r.saved>=8) stopRecording("Saving fell behind. Recording stopped.");
}

async function startRecording() {
  if (opening || state.rec) return;
  if (!$("#consentCheck").checked) {
    $("#recStatus").textContent = "Confirm consent from each person first.";
    $("#consentCheck").focus();
    return;
  }
  endPreview();
  lockSetup(true);
  const options = collectOptions();
  $("#recStatus").textContent = "Opening microphone…";
  let r;
  try {
    r = await input();
    const recorder = new MediaRecorder(r.stream,{mimeType:"audio/webm;codecs=opus"});
    const {id} = await postJSON("/api/captures",{...options,consent:JSON.parse(options.consent),
      review:$("#review").value==="full",num_speakers:Number(options.num_speakers)});
    Object.assign(r,{recorder,id,count:0,saved:0,writes:Promise.resolve(),elapsed:0,start:performance.now()});
    recorder.ondataavailable = e=>acceptChunk(r,e.data);
    recorder.onstop = ()=>finishRecording(r);
    recorder.onerror = ()=>stopRecording("Recorder error. Check the saved audio.");
    const track = r.stream.getAudioTracks()[0];
    track.onended = ()=>stopRecording("Microphone disconnected. Check the saved audio.");
    track.onmute = ()=>{
      if (r.stopped || r.muteTimer) return;
      if (!r.paused) togglePause();
      $("#pauseBtn").disabled = true;
      $("#saveStatus").textContent = "Microphone unavailable. Saving will stop in 10 seconds.";
      r.muteTimer = setTimeout(()=>stopRecording("Microphone unavailable. Check the saved audio."),10000);
    };
    track.onunmute = ()=>{
      if (!r.muteTimer || r.stopped) return;
      clearTimeout(r.muteTimer);
      r.muteTimer = null;
      $("#pauseBtn").disabled = false;
      $("#saveStatus").textContent = "Microphone available. Resume when ready.";
    };
    if (track.readyState!=="live" || track.muted) throw Error("Microphone disconnected or muted");
    recorder.start(1000);
    state.rec = r;
    $("#room").classList.remove("hidden");
    $("#recBanner").classList.remove("hidden");
    document.body.classList.add("capturing");
    $("#stopBtn").disabled = $("#pauseBtn").disabled = false;
    live();
    levels(r);
    updateTimer();
    r.timer = setInterval(updateTimer,200);
    try {
      const cue = new SpeechSynthesisUtterance("Recording is starting.");
      const local = speechSynthesis.getVoices().find(v=>v.localService && v.lang.startsWith("en"));
      if (local) { cue.voice=local; speechSynthesis.speak(cue); }
    } catch {}
  } catch (e) {
    release(r);
    $("#recStatus").textContent = micError(e);
    lockSetup(false);
    if (r?.id) await loadSessions();
  }
}

function togglePause() {
  const r = state.rec;
  if (!r || r.stopped) return;
  if (r.paused) {
    r.recorder.resume();
    r.start = performance.now();
    r.paused = false;
    live();
  } else {
    r.recorder.pause();
    r.elapsed += performance.now()-r.start;
    r.paused = true;
    roomStatus("Paused","റെക്കോർഡിങ് നിർത്തിവെച്ചിരിക്കുന്നു","Audio capture paused");
    $("#pauseBtn").textContent = "Resume";
  }
  updateTimer();
}

function stopRecording(reason) {
  const r = state.rec;
  if (!r || r.stopped) return;
  r.stopped = true;
  if (typeof reason==="string") r.warning=reason;
  if (!r.paused) r.elapsed += performance.now()-r.start;
  updateTimer();
  $("#stopBtn").disabled = $("#pauseBtn").disabled = true;
  roomStatus("Stopped","റെക്കോർഡിങ് നിർത്തി","Saving audio…");
  if (r.recorder.state!=="inactive") r.recorder.stop();
  release(r);
}

async function finishRecording(r) {
  if (!r.stopped) stopRecording("Microphone interrupted. Check the saved audio.");
  await r.writes;
  try {
    if (r.failure) throw Error(r.failure);
    await postJSON("/api/sessions/"+r.id+"/finish",{chunks:r.saved});
  } catch (e) { r.warning = "Could not finish saving. "+e.message; }
  state.rec = null;
  lockSetup(false);
  document.body.classList.remove("capturing");
  $("#room").classList.add("hidden");
  $("#recBanner").classList.add("hidden");
  $("#title").value = $("#speakerNames").value = $("#recStatus").textContent = "";
  $("#consentCheck").checked = false;
  await loadSessions();
  await openSession(r.id);
  if (r.warning) {
    $("#notice").textContent = r.warning;
    $("#notice").hidden = false;
  }
}

window.addEventListener("beforeunload", e=>{
  if (state.rec) { e.preventDefault(); e.returnValue = true; }
});
