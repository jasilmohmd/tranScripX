// Exercise abrupt service loss, interrupted WebM recovery, and retry without a model.
const {chromium} = require("playwright-core");
const {spawn} = require("node:child_process");
const {once} = require("node:events");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

async function test() {
  const root = path.resolve(__dirname,"..");
  const data = fs.mkdtempSync(path.join(root,".build/recovery-"));
  const engine = process.env.TEST_ENGINE || path.join(root,".build/backend/release/transcripx-engine.exe");
  let service,browser;
  async function start() {
    service = spawn(engine,["serve","--port","0","--no-open"],{cwd:root,windowsHide:true,
      env:{...process.env,TRANSCRIPX_DATA:data,TRANSCRIPX_LLM_ENABLED:"0",TRANSCRIPX_WHISPER_MODEL:path.join(data,"absent.bin")}});
    service.stderr.resume();
    return (await once(service.stdout,"data"))[0].toString().trim().split(" ").pop();
  }
  try {
    let url = await start();
    browser = await chromium.launch({channel:"msedge",headless:true,args:[
      "--use-fake-device-for-media-stream","--use-fake-ui-for-media-stream",
      "--use-file-for-fake-audio-capture="+path.join(root,"data/test_conversation.wav")
    ]});
    let page = await browser.newPage();
    await page.goto(url);
    const denied = await page.request.post(url+"/api/captures",{data:{title:"No consent",consent:{agreed:false},language:"",script:"manglish",glossary:"",num_speakers:-1,review:true}});
    assert.match(await denied.text(),/consent is required/);
    await page.evaluate(()=>{
      const media=navigator.mediaDevices;
      const original=media.getUserMedia.bind(media);
      media.getUserMedia=()=>{media.getUserMedia=original;throw new DOMException("Denied","NotAllowedError");};
    });
    await page.check("#consentCheck");
    await page.click("#recBtn");
    await page.waitForSelector("#recStatus:text('denied')");
    assert.deepEqual(await (await page.request.get(url+"/api/sessions")).json(),[]);
    await page.click("#recBtn");
    await page.waitForSelector("#room:visible");
    await page.evaluate(()=>state.rec.stream.getAudioTracks()[0].dispatchEvent(new Event("mute")));
    assert.equal(await page.innerText("#roomStatus"),"Paused");
    assert.ok(await page.isDisabled("#pauseBtn"));
    await page.evaluate(()=>state.rec.stream.getAudioTracks()[0].dispatchEvent(new Event("unmute")));
    assert.equal(await page.innerText("#roomStatus"),"Paused");
    await page.click("#pauseBtn");
    await page.waitForTimeout(4800);
    const [row] = await (await page.request.get(url+"/api/sessions")).json();
    const source = path.join(data,"uploads",row.id+".webm");
    assert.ok(fs.statSync(source).size>1000);
    const exited = once(service,"exit");
    service.kill();
    await exited;
    await page.close();
    const original = fs.readFileSync(source);
    url = await start();
    page = await browser.newPage();
    await page.goto(url);
    await page.click(".session-item");
    await page.waitForSelector("#retryBtn:text('Recover saved audio'):visible");
    assert.match(await page.innerText("#pStage"),/Unfinished/);
    await page.click("#retryBtn");
    await page.waitForSelector("#retryBtn:text('Retry transcription')");
    await page.waitForFunction(()=>document.querySelector("#player").duration>2);
    await page.locator("#player").evaluate(p=>p.play());
    await page.waitForFunction(()=>document.querySelector("#player").currentTime>0);
    await page.click("#retryBtn");
    await page.waitForSelector("#retryBtn:text('Retry transcription'):enabled");
    assert.deepEqual(fs.readFileSync(source),original);
    await page.click("#newBtn");
    await page.route("**/api/captures/*/2",route=>route.fulfill({
      status:507,contentType:"application/json",body:JSON.stringify({error:"Low disk space"})
    }));
    await page.check("#consentCheck");
    await page.click("#recBtn");
    await page.waitForSelector("#room:visible");
    await page.waitForSelector("#notice:text('Low disk space')");
    assert.ok(await page.isHidden("#room"));
    assert.match(await page.innerText("#retryBtn"),/Recover/);
    await page.unroute("**/api/captures/*/2");
    await page.click("#newBtn");
    await page.check("#consentCheck");
    await page.click("#recBtn");
    await page.waitForSelector("#room:visible");
    await page.waitForTimeout(1800);
    await page.evaluate(()=>state.rec.stream.getAudioTracks()[0].dispatchEvent(new Event("ended")));
    await page.waitForSelector("#notice:text('Microphone disconnected')");
    assert.ok(await page.isHidden("#room"));
    assert.ok(await page.evaluate(()=>!state.rec));
    console.log("PASS consent, denial, mute, crash, recovery, playback without model, retry, source retention, simulated low space and disconnect");
  } finally {
    if (browser) await browser.close();
    service?.kill();
  }
}
test().catch(e=>{console.error(e);process.exitCode=1;});
