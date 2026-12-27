// Exercise the actual WebView2 window in a separate, synthetic test profile.
const {chromium} = require("playwright-core");
const {spawn, spawnSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const assert = require("node:assert/strict");
const wait = require("node:timers/promises").setTimeout;

async function test() {
  const kit = path.resolve(process.argv[2]);
  const publicKit = fs.existsSync(path.join(kit,"resources","whisper-only"));
  assert.ok(!kit.startsWith(path.resolve(__dirname,"..")), "Use an external test copy");
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(),"tx-"));
  const fixture = path.join(scratch,"test.wav");
  fs.copyFileSync(path.join(__dirname,"../data/test_conversation.wav"), fixture);
  const profile = path.join(scratch,"webview");
  const sessions = path.join(scratch,"sessions");
  const env = Object.fromEntries(Object.entries(process.env).filter(([k])=>
    !/^(PATH$|TRANSCRIPX_|PYTHON|CUDA|OLLAMA|HF_|WEBVIEW2_)/i.test(k)));
  const t = Date.now();
  const app = spawn(path.join(kit,"transcripx-studio.exe"),[],{cwd:scratch,windowsHide:true,
    env:{...env, PATH:path.join(process.env.SystemRoot,"System32"), TRANSCRIPX_DATA:sessions,
      WEBVIEW2_USER_DATA_FOLDER:profile,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --use-fake-device-for-media-stream --use-fake-ui-for-media-stream --use-file-for-fake-audio-capture="'+fixture+'"'}});
  let browser;
  try {
    const portFile = path.join(profile,"EBWebView","DevToolsActivePort");
    for(let i=0;i<120 && !fs.existsSync(portFile) && app.exitCode===null;i++) await wait(250);
    assert.ok(fs.existsSync(portFile),"WebView2 did not start in "+scratch+" exit "+app.exitCode);
    const port = parseInt(fs.readFileSync(portFile,"utf8"));
    browser = await chromium.connectOverCDP("http://127.0.0.1:"+port);
    const context = browser.contexts()[0];
    const page = context.pages()[0] || await context.waitForEvent("page");
    await page.waitForSelector("#health .ok");
    page.on("pageerror",e=>console.error(e));
    const url = new URL(page.url()).origin;
    assert.match(url,/^http:\/\/127\.0\.0\.1:\d+$/);
    const get = async route => (await fetch(url+route)).json();
    await page.click("#openSettings");
    await page.waitForFunction(()=>document.querySelector("#deviceStatus").textContent.startsWith("Selected"));
    const health = await get("/api/health");
    console.log("Ready in",Date.now()-t,"ms",scratch,url,health);
    assert.ok(fs.existsSync(path.join(sessions,"transcripx.db")));
    const initial = await get("/api/device");
    assert.equal(initial.preference,"auto");
    assert.equal(initial.device,initial.gpu ? "gpu" : "cpu");
    if(process.env.EXPECT_DEVICE) assert.equal(initial.device,process.env.EXPECT_DEVICE);
    assert.equal(health.asr.device,initial.device);
    await shotSettings(page);
    async function choose(device) {
      const radio = page.locator('input[name="device"][value="'+device+'"]');
      await radio.check();
      await page.waitForFunction(value=>document.querySelector('input[value="'+value+'"]:checked:enabled'),device);
      assert.equal((await get("/api/device")).preference,device);
    }
    await choose("cpu");
    assert.equal((await get("/api/device")).device,"cpu");
    if(initial.gpu) await choose("gpu");
    await choose(process.env.TEST_DEVICE || "auto");
    const actual = (await get("/api/device")).device;
    await page.click("#settings button");
    assert.ok(health.asr.ready && health.review===!publicKit && health.diarization && !health.llm.available);
    if(publicKit) {
      assert.equal(await page.inputValue("#review"),"off");
      assert.ok(await page.isDisabled("#review"));
    }
    assert.deepEqual(await get("/api/sessions"),[]);
    const shot = name=>page.screenshot({path:path.join(__dirname,"../.build/kit-"+name+".png")});
    await shot("home");
    await page.click("#checkMic");
    await page.waitForSelector("#meterLabel:text('Not saved')");
    await wait(1250);
    await shot("mic");
    await page.click("#checkMic");
    assert.deepEqual(await get("/api/sessions"),[]);
    await page.check("#consentCheck");
    await page.fill("#title","Local meetup");
    await page.click("#recBtn");
    await page.waitForSelector("#recBanner:visible",{timeout:10000});
    await wait(3100);
    await shot("live");
    await page.click("#pauseBtn");
    await shot("paused");
    await wait(1250);
    await page.click("#pauseBtn");
    for(let i=0;i<13;i++) {
      await wait(1000);
      if(await page.isHidden("#stopBtn")) {
        await wait(500);
        throw Error("Capture interrupted. "+await page.innerText("#notice"));
      }
    }
    await page.click("#stopBtn");
    await page.waitForSelector(".reading, #view-session:not(.hidden) #pError:not(:empty)",{state:"attached",timeout:300000});
    const [row] = await get("/api/sessions");
    console.log(row);
    assert.equal(row.status,"done");
    const session = await get("/api/sessions/"+row.id);
    assert.equal(session.transcript.device,actual==="gpu" ? "NVIDIA GPU" : "CPU");
    assert.equal(session.transcript.review.status,publicKit ? "off":"complete");
    await page.click('[data-tab="notes"]');
    await shot("notes");
    await page.click(".note-seek");
    await page.waitForFunction(()=>document.querySelector("#player").currentTime>0 && !document.querySelector("#player").paused);
    const md = await (await fetch(url+await page.getAttribute("#exportBtn","href"))).text();
    assert.match(md,/library/i);
    assert.match(md,/\[\d+:\d+\] Speaker/);
    await page.click('[data-tab="transcript"]');
    const excerpt = (await page.locator("#tab-notes li").first().textContent()).split(" — ").slice(1).join(" — ");
    const index = session.transcript.display.findIndex(u=>u.text===excerpt);
    assert.ok(index>=0);
    const line = page.locator(".reading").nth(index);
    await line.locator("summary").click();
    await line.locator("textarea").fill("Updated excerpt");
    await line.locator(".save").click();
    await page.waitForFunction(()=>document.querySelector("#tab-notes").textContent.includes("Updated excerpt"));
    const revised = await (await fetch(url+await page.getAttribute("#exportBtn","href"))).text();
    assert.equal(revised.match(/Updated excerpt/g).length,2);
    console.log("PASS",session.transcript.device,publicKit?"Whisper":"full review","settings, playback, edited notes and timed Markdown in",Date.now()-t,"ms");
  } finally {
    if(browser) await browser.close();
    if(app.exitCode===null) {
      spawnSync("powershell.exe",["-NoProfile","-Command","(Get-Process -Id "+app.pid+").CloseMainWindow()"],{windowsHide:true});
      for(let i=0;i<40 && app.exitCode===null;i++) await wait(250);
      if(app.exitCode===null) {
        console.error("Test desktop still open after close request. Check PID",app.pid,"and profile",scratch);
        process.exitCode=1;
        app.unref();
        app.stdin.destroy();
        app.stdout.destroy();
        app.stderr.destroy();
      }
    }
  }
}
function shotSettings(page) {
  return page.screenshot({path:path.join(__dirname,"../.build/kit-settings.png")});
}
test().catch(e=>{console.error(e);process.exitCode=1;});
