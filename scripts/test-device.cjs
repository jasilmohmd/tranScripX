// Test hardware selection against the packaged service, with no developer tools on PATH.
const assert = require("node:assert/strict");
const {spawn} = require("node:child_process");
const {once} = require("node:events");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const wait = require("node:timers/promises").setTimeout;
const resources = path.resolve(process.argv[2],"resources");
const data = fs.mkdtempSync(path.join(os.tmpdir(),"tx-device-"));
let child, url;
async function stop() {
  if (child && child.exitCode===null) {
    const exit = once(child,"exit");
    child.kill();
    await exit;
  }
}
async function start(hideGpu) {
  await stop();
  const env = Object.fromEntries(Object.entries(process.env).filter(([key])=>
    !/^(PATH$|TRANSCRIPX_|PYTHON|CUDA|OLLAMA)/i.test(key)));
  child = spawn(path.join(resources,"transcripx-engine.exe"),["serve","--port","0","--no-open"],{
    cwd:data,windowsHide:true,env:{...env,PATH:path.join(env.SystemRoot,"System32"),
      TRANSCRIPX_ROOT:resources, TRANSCRIPX_PACKAGED:"1", TRANSCRIPX_DATA:data,
      ...(hideGpu ? {CUDA_VISIBLE_DEVICES:"-1"} : {})}});
  child.stderr.resume();
  url = (await once(child.stdout,"data"))[0].toString().trim().split(" ").pop();
  assert.match(url,/^http:\/\/127\.0\.0\.1:\d+$/);
}
async function check(preference,device,change=false) {
  if(change) {
    const response = await fetch(url+"/api/device",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(preference)});
    assert.ok(response.ok);
  }
  for(let i=0;i<150;i++) {
    const status = await (await fetch(url+"/api/device")).json();
    assert.equal(status.preference,preference);
    if(status.device!=="checking") {
      console.log(status);
      assert.equal(status.device,device);
      return;
    }
    await wait(250);
  }
  throw Error("GPU probe timed out");
}
async function test() {
  await start(true);
  await check("auto","cpu");
  await check("cpu","cpu",true);
  await start(false);
  await check("cpu","cpu");
  await check("gpu","gpu",true);
  await start(false);
  await check("gpu","gpu");
  await check("auto","gpu",true);
  await start(true);
  await check("auto","cpu");
  console.log("PASS automatic fallback, manual override and persistence");
}
test().catch(e=>{console.error(e);process.exitCode=1;}).finally(stop);
