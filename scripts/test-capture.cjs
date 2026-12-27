// Exercise the live recording path with a looping synthetic microphone in Edge.
// This is a duration and UI check, never a substitute for a real group discussion.
const { chromium } = require("playwright-core");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

async function main() {
  const root = path.resolve(__dirname, "..");
  const fixture = path.join(root, "data/test_conversation.wav");
  assert.ok(fs.existsSync(fixture), "Generate the synthetic fixture first");
  const scratch = fs.mkdtempSync(path.join(root, ".build", "capture-test-"));
  const backend = spawn(process.env.TEST_ENGINE || path.join(root, ".build/backend/release/transcripx-engine.exe"),
    ["serve", "--port", "0", "--no-open"], {
      cwd:root, windowsHide:true, env:{...process.env, TRANSCRIPX_DATA:scratch, TRANSCRIPX_LLM_ENABLED:"0"}
    });
  backend.stderr.resume();
  let browser;
  try {
    const [line] = await once(backend.stdout,"data");
    const url = line.toString().trim().split(" ").pop();
    assert.match(url, /^http:\/\/127\.0\.0\.1:\d+$/);
    browser = await chromium.launch({channel:"msedge", headless:true, args:[
      "--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream",
      "--use-file-for-fake-audio-capture="+fixture
    ]});
    const page = await browser.newPage({viewport:{width:1220,height:820}});
    const errors = [];
    page.on("pageerror", err=>errors.push(err.message));
    await page.goto(url);
    await page.click("#checkMic");
    await page.waitForSelector("#meterLabel:text('Not saved')");
    await page.click("#checkMic");
    assert.deepEqual(await (await page.request.get(url+"/api/sessions")).json(),[]);
    await page.click("#recBtn");
    assert.match(await page.innerText("#recStatus"), /consent/i);
    assert.ok(await page.isHidden("#recBanner"));
    await page.check("#consentCheck");
    await page.fill("#title","Simulated discussion");
    await page.click("#recBtn");
    await page.waitForSelector("#recBanner:visible");
    assert.match(await page.innerText("#recBanner"), /Recording/);
    assert.ok(await page.isHidden(".sidebar"));
    assert.ok(await page.isHidden("#importMode"));
    await page.waitForTimeout(3000);
    await page.screenshot({path:path.join(root,".build/capturing.png")});
    await page.click("#pauseBtn");
    await page.waitForTimeout(350);
    const time = await page.innerText("#timer");
    await page.waitForTimeout(1200);
    assert.equal(await page.innerText("#timer"),time);
    assert.equal(await page.innerText("#roomStatus"),"Paused");
    assert.doesNotMatch(await page.innerText("#recBanner"), /recording/i);
    const [live] = await (await page.request.get(url+"/api/sessions")).json();
    assert.equal(live.status,"capturing");
    assert.ok((await (await page.request.get(url+"/api/sessions/"+live.id)).json()).chunks>=2);
    await page.click("#pauseBtn");
    assert.equal(await page.innerText("#roomStatus"),"Recording");
    await page.waitForFunction(()=>document.querySelector("#timer").textContent >= "02:04",null,{timeout:145000});
    assert.ok(await page.isVisible("#recBanner"));
    console.log("Stopping at", await page.innerText("#timer"));
    await page.click("#stopBtn");
    await page.waitForSelector("#recBanner",{state:"hidden"});
    await page.waitForSelector(".reading, #view-session:not(.hidden) #pError:not(:empty)",{state:"attached",timeout:900000});
    assert.ok(await page.isVisible("#tab-notes"));
    await page.click('[data-tab="transcript"]');
    assert.equal(await page.innerText("#pError"),"");
    const session = (await (await page.request.get(url+"/api/sessions")).json())[0];
    console.log("Duration",session.duration,"Speakers",session.speakers,"Rows",await page.locator(".reading").count());
    assert.ok(session.duration>=120);
    assert.ok(session.speakers>=2);
    const hasReview = (await (await page.request.get(url+"/api/health")).json()).review;
    assert.match(await page.innerText(".review-head"), hasReview ? /Full bilingual/ : /Whisper only/);
    const text = await (await page.request.get(url+await page.getAttribute("#exportBtn","href"))).text();
    assert.match(text,/library/i);
    assert.match(text,/\[0[2-9]:\d\d\] Speaker/);
    assert.deepEqual(errors,[]);
    console.log("PASS simulated microphone, consent, pause, resume, two minutes, recognition and timed export");
  } finally {
    if(browser) await browser.close();
    backend.kill();
  }
}
main().catch(e=>{console.error(e);process.exitCode=1;});
