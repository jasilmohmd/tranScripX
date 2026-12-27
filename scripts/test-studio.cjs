// Runs against an isolated database. Provide a synthetic, non-private test recording.
const { chromium } = require("playwright-core");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

async function main() {
  const root = path.resolve(__dirname, "..");
  const scratch = fs.mkdtempSync(path.join(root, ".build", "studio-test-"));
  const backend = spawn(process.env.TEST_ENGINE || path.join(root, ".build/backend/release/transcripx-engine.exe"), ["serve", "--port", "0", "--no-open"], {
    cwd: root, windowsHide: true, env: {...process.env, TRANSCRIPX_DATA:scratch, OLLAMA_URL:"http://127.0.0.1:11434", TRANSCRIPX_LLM_ENABLED:process.env.TEST_FULL ? "1":"0"}
  });
  backend.stderr.resume();
  let browser;
  try {
    const [line] = await once(backend.stdout, "data");
    const url = line.toString().trim().split(" ").pop();
    assert.match(url, /^http:\/\/127\.0\.0\.1:\d+$/);
    browser = await chromium.launch({channel:"msedge",headless:true});
    const page = await browser.newPage({viewport:{width:1220,height:820}});
    const errors = [];
    page.on("pageerror", err=>errors.push(err.message));
    await page.goto(url);
    await page.waitForSelector("#health .ok");
    await page.screenshot({path:path.join(root,".build/studio.png")});
    assert.equal(await page.locator("#script").inputValue(), "manglish");
    const hasReview = (await (await page.request.get(url+"/api/health")).json()).review;
    assert.equal(await page.locator("#review").inputValue(), hasReview ? "full" : "off");
    await page.click("#recBtn");
    assert.match(await page.innerText("#recStatus"),/consent/i);
    await page.click("#importMode");
    assert.ok(await page.isHidden("#micSetup"));
    await page.check("#consentCheck");
    await page.fill("#title","Meetup planning");
    if (!process.env.TEST_FULL && hasReview) {
      await page.click("#modeLabel");
      await page.selectOption("#review","off");
    }
    await page.setInputFiles("#fileInput", path.join(root, "data/test_conversation.wav"));
    await page.waitForSelector(".reading, #view-session:not(.hidden) #pError:not(:empty)", {state:"attached",timeout:420000});
    assert.equal(await page.innerText("#pError"), "");
    assert.ok(await page.isVisible("#tab-notes"));
    await page.click('[data-tab="transcript"]');
    await page.screenshot({path:path.join(root,".build/reading.png")});
    if(process.env.TEST_FULL) assert.match(await page.innerText(".review-head"),/Full bilingual/);
    const src = await page.locator("#player").getAttribute("src");
    const audio = await page.request.get(url+src,{headers:{Range:"bytes=0-511"}});
    assert.equal(audio.status(),206);
    await page.locator(".seek").first().click();
    await page.waitForFunction(()=>document.querySelector("#player").currentTime>0);
    await page.locator(".reading summary").first().click();
    if (process.env.TEST_FULL) {
      const versions = page.locator(".versions").filter({hasText:"Whisper ·"});
      assert.ok(await versions.count() > 0, "Missing aligned Whisper options");
      const choice = versions.first().locator("button").first();
      const parent = versions.first().locator("..");
      await parent.evaluate(d => d.open = true);
      await choice.click();
      assert.ok((await parent.locator("textarea").inputValue()).length > 0);
    }
    await page.locator(".reading textarea").first().fill("Edited meeting line");
    await page.locator(".save").first().click();
    await page.waitForFunction(()=>document.querySelector(".reading .txt").textContent==="Edited meeting line");
    const exportUrl = url + await page.locator("#exportBtn").getAttribute("href");
    assert.match(await (await page.request.get(exportUrl)).text(),/Edited meeting line/);
    await page.reload();
    await page.click(".session-item");
    await page.click('[data-tab="transcript"]');
    await page.waitForSelector(".reading");
    assert.equal(await page.locator(".reading .txt").first().innerText(),"Edited meeting line");
    await page.locator(".reading summary").first().click();
    await page.locator(".restore").first().click();
    await page.waitForFunction(()=>document.querySelector(".reading .txt").textContent!=="Edited meeting line");
    assert.doesNotMatch(await (await page.request.get(exportUrl)).text(),/Edited meeting line/);
    await page.click('[data-tab="notes"]');
    await page.waitForSelector("#tab-notes .note-seek");
    await page.locator(".note-seek").first().click();
    await page.waitForFunction(()=>!document.querySelector("#player").paused);
    await page.locator("#player").evaluate(el=>el.pause());
    await page.click('[data-tab="transcript"]');
    await page.click(".naming summary");
    await page.locator(".naming input").first().fill("Anu");
    await page.click(".naming button");
    await page.waitForFunction(()=>document.querySelector(".reading .spk").textContent==="Anu");
    assert.match(await (await page.request.get(exportUrl)).text(),/Anu: /);
    await page.emulateMedia({media:"print"});
    assert.ok(await page.isVisible("#tab-notes"));
    assert.ok(await page.isVisible("#tab-transcript"));
    assert.ok(await page.isHidden(".sidebar"));
    await page.pdf({path:path.join(root,".build/test-print.pdf"),format:"A4"});
    await page.emulateMedia({media:"screen"});
    await page.click("#tools");
    assert.ok(await page.isVisible('[data-tab="raw"]'));
    if (process.env.TEST_FULL) {
      await page.click('[data-tab="explore"]');
      await page.fill("#question", "What venue is mentioned?");
      await page.click("#ask button[type=submit]");
      await page.waitForSelector("#translate:enabled", {timeout:120000});
      console.log("Venue answer mentions library:", /library/i.test(await page.innerText("#answer")));
      await page.click("#translate");
      await page.waitForSelector("#translate:enabled", {timeout:120000});
      console.log("Translation preserved speaker format:", /Speaker \d+:/i.test(await page.innerText("#answer")));
    }
    page.on("dialog", d=>d.accept());
    await page.click("#deleteBtn");
    await page.waitForSelector("#view-home");
    assert.equal(fs.readdirSync(path.join(scratch,"audio")).length,0);
    assert.equal(fs.readdirSync(path.join(scratch,"uploads")).length,0);
    assert.deepEqual(errors, []);
    console.log("PASS consent, upload, recognition, playback, edit, export, reload, restore and delete");
  } finally {
    if (browser) await browser.close();
    backend.kill();
  }
}
main().catch(e=>{console.error(e); process.exitCode=1;});
