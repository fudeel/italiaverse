// A headless Chrome steered over its own debugging protocol. No packages are needed: Node
// brings the WebSocket and Windows brings the browser.
import {spawn} from "node:child_process";
import {existsSync,mkdirSync,rmSync} from "node:fs";
import {join} from "node:path";

export const wait=ms=>new Promise(done=>setTimeout(done,ms));
const PLACES=[process.env.CHROME,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/google-chrome","/usr/bin/chromium","/opt/pw-browsers/chromium",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"];

// Every browser gets a profile of its own inside the work folder, never the one of the user.
export async function browser(work,name="film",flags=[]) {
  const path=PLACES.find(p=>p&&existsSync(p));
  if(!path)throw Error("Chrome or Edge is needed. Set CHROME to its path.");
  const profile=join(work,"profile-"+name);
  rmSync(profile,{recursive:true,force:true,maxRetries:5,retryDelay:200});
  mkdirSync(profile,{recursive:true});
  const child=spawn(path,["--headless=new","--remote-debugging-port=0","--user-data-dir="+profile,
    "--no-first-run","--no-default-browser-check","--disable-background-networking","--disable-sync",
    "--disable-extensions","--disable-component-update","--mute-audio","--hide-scrollbars",
    "--disable-background-timer-throttling","--disable-renderer-backgrounding","--disable-backgrounding-occluded-windows",
    "--ignore-gpu-blocklist","--force-color-profile=srgb","--autoplay-policy=no-user-gesture-required",
    ...(process.platform==="linux"?["--no-sandbox"]:[]),...flags,"about:blank"],{windowsHide:true,stdio:["ignore","ignore","pipe"]});
  const address=await new Promise((done,fail)=>{
    let text="";
    child.stderr.on("data",data=>{
      text+=data;
      const found=text.match(/DevTools listening on (ws:\S+)/);
      if(found)done(found[1]);
    });
    child.on("exit",code=>fail(Error("The browser closed ("+code+")\n"+text)));
    setTimeout(()=>fail(Error("The browser did not start\n"+text)),30000);
  });
  const socket=new WebSocket(address);
  await new Promise((done,fail)=>{socket.onopen=done;socket.onerror=fail});
  let next=1;
  const jobs=new Map(),ears=new Set();
  socket.onmessage=({data})=>{
    const m=JSON.parse(data);
    if(m.id){
      const job=jobs.get(m.id);
      jobs.delete(m.id);
      m.error?job.fail(Error(job.method+": "+m.error.message)):job.done(m.result);
    } else for(const ear of ears)ear(m);
  };
  socket.onclose=()=>{for(const job of jobs.values())job.fail(Error("The browser closed during "+job.method));jobs.clear()};
  const call=(method,params={},sessionId)=>new Promise((done,fail)=>{
    const id=next++;
    jobs.set(id,{done,fail,method});
    socket.send(JSON.stringify({id,method,params,sessionId}));
  });

  async function page({width=1920,height=1080,scale=1}={}) {
    const {targetId}=await call("Target.createTarget",{url:"about:blank"});
    const {sessionId}=await call("Target.attachToTarget",{targetId,flatten:true});
    const cdp=(method,params)=>call(method,params,sessionId);
    const on=(event,then)=>ears.add(m=>{if(m.sessionId===sessionId&&m.method===event)then(m.params)});
    const errors=[];
    let broken;
    on("Runtime.exceptionThrown",({exceptionDetails:d})=>{broken??=d.exception?.description||d.text;errors.push(d.exception?.description||d.text)});
    on("Runtime.consoleAPICalled",m=>{if(m.type==="error"||m.type==="warning")errors.push(m.args.map(a=>a.value??a.description).join(" "))});
    await Promise.all([cdp("Runtime.enable"),cdp("Page.enable"),
      cdp("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:scale,mobile:false})]);
    return {cdp,on,errors,
      async eval(expression) {
        const r=await cdp("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true,userGesture:true});
        if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);
        return r.result.value;
      },
      // `strict` gives up at the first error of the page, instead of waiting for nothing.
      async until(expression,limit=60000,strict=false) {
        for(const end=Date.now()+limit;Date.now()<end;await wait(50)) {
          if(await this.eval(expression))return;
          if(strict&&broken)throw Error(broken);
        }
        throw Error("Waited too long for "+expression+"\n"+errors.join("\n"));
      },
      go(url){return cdp("Page.navigate",{url})},
      async shot(options={}) {
        const {data}=await cdp("Page.captureScreenshot",{format:"png",optimizeForSpeed:true,...options});
        return Buffer.from(data,"base64");
      }
    };
  }
  return {page,close(){socket.close();child.kill();}};
}
