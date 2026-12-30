// Films the game itself. A recorded page keeps the clock of the film instead of the clock of
// the computer: every timer, animation and frame waits until the crew moves time on. So a take
// looks the same on every computer, however slowly it is filmed.
const CLOCK=`(()=>{
  const real={now:performance.now.bind(performance),raf:requestAnimationFrame.bind(window),
    after:setTimeout.bind(window),every:setInterval.bind(window),stop:clearTimeout.bind(window),date:Date.now.bind(Date)};
  let frozen=false,now=0,start=0,day=0,next=1e6,frames=new Map(),timers=new Map();
  const seen=new WeakMap();
  performance.now=()=>frozen?now:real.now();
  Date.now=()=>frozen?day+(now-start):real.date();
  window.requestAnimationFrame=f=>{
    if(!frozen)return real.raf(t=>window.__crew.frozen?frames.set(next++,f):f(t));
    frames.set(next,f);
    return next++;
  };
  const cancel=window.cancelAnimationFrame.bind(window);
  window.cancelAnimationFrame=id=>frames.delete(id)||cancel(id);
  window.setTimeout=(f,ms=0,...a)=>{
    if(!frozen||typeof f!=="function")return real.after(f,ms,...a);
    timers.set(next,{at:now+ms,run:()=>f(...a)});
    return next++;
  };
  // The page asks the host for news now and then. While filming, the crew brings the news.
  window.setInterval=(f,ms,...a)=>real.every(()=>{if(!frozen)f(...a)},ms);
  window.clearTimeout=id=>{timers.delete(id);real.stop(id)};
  window.__crew={
    get frozen(){return frozen},
    freeze(){frozen=true;now=start=real.now();day=real.date()},
    tick(ms) {
      now+=ms;
      for(const [id,t] of [...timers])if(t.at<=now){timers.delete(id);t.run()}
      const due=[...frames.values()];
      frames.clear();
      for(const f of due)f(now);
      for(const a of document.getAnimations()) {
        if(!seen.has(a)){seen.set(a,now-ms);a.pause()}
        const end=a.effect?.getComputedTiming().endTime??0,at=now-seen.get(a);
        if(at>=end)a.finish();else a.currentTime=at;
      }
    }
  };
})()`;

// The pointer of the player. Screenshots leave out the real one.
const POINTER=`(()=>{
  const box=document.createElement("div");
  box.id="crew-pointer";
  box.innerHTML='<i></i><svg viewBox="0 0 28 34" width="34" height="41"><path d="M3 2 3 26 9.500 20.500 13.500 30.500 18 28.600 14 19 22.500 18.500Z" fill="#fff" stroke="#0b1d2c" stroke-width="2.200" stroke-linejoin="round"/></svg>';
  box.style.cssText="position:fixed;left:0;top:0;z-index:2147483647;pointer-events:none;opacity:0;filter:drop-shadow(0 3px 5px #0009)";
  const ring=box.firstChild;
  ring.style.cssText="position:absolute;left:-27px;top:-27px;width:60px;height:60px;border-radius:50%;border:4px solid #ffd57a;opacity:0;box-sizing:border-box";
  document.body.append(box);
  __crew.point=(x,y,show,press)=>{
    box.style.transform="translate("+x+"px,"+y+"px)";
    box.style.opacity=show;
    ring.style.opacity=press>0?1-press:0;
    ring.style.transform="scale("+(.3+.9*press)+")";
  };
})()`;

export async function camera(browser,url,{width=1920,height=1080,scale=1}={}) {
  const page=await browser.page({width,height,scale});
  const {cdp,on}=page;
  await cdp("Page.addScriptToEvaluateOnNewDocument",{source:CLOCK});
  // Two small changes on the way to the browser, never in the game: a line that hands the crew
  // the page's own messenger, and more pixels than a live game can afford.
  await cdp("Fetch.enable",{patterns:["*/bridge.js","*/scene.js"].map(urlPattern=>({urlPattern,requestStage:"Response"}))});
  let trouble;
  const lost=new Promise((_,fail)=>trouble=fail);
  lost.catch(()=>{});
  on("Fetch.requestPaused",m=>change(m).catch(trouble));
  const change=async m=>{
    const {body,base64Encoded}=await cdp("Fetch.getResponseBody",{requestId:m.requestId});
    let text=Buffer.from(body,base64Encoded?"base64":"utf8").toString();
    const edit=(from,to)=>{
      if(!text.includes(from))throw Error("The game changed. Look for this line in "+m.request.url+": "+from);
      text=text.replace(from,to);
    };
    if(m.request.url.endsWith("bridge.js")) {
      edit("function notify(","Object.assign(__crew,{send,busy:()=>busy,player:()=>player});\nfunction notify(");
      edit("{duration:390,","{duration:1,");
    } else edit("ratio:1.75,pixels:3200000,shadow:2048","ratio:2,pixels:8300000,shadow:4096");
    await cdp("Fetch.fulfillRequest",{requestId:m.requestId,responseCode:200,
      responseHeaders:[{name:"Content-Type",value:"text/javascript"}],body:Buffer.from(text).toString("base64")});
  };
  // The film shows the simulation, which opens for administrators. This copy of the game is new,
  // so its administrator still has the first password.
  await page.go(url+"/admin");
  const signed=await page.eval(`fetch("/api/login",{method:"POST",headers:{"Content-Type":"application/json"},
    body:'{"email":"admin","password":"admin"}'}).then(r=>r.ok)`);
  if(!signed)throw Error("The administrator could not sign in to the copy of the game");
  await page.go(url+"/admin/game-simulation");
  await Promise.race([page.until(`!document.querySelector("#load")&&!!window.__crew?.send`),lost]);
  await page.eval(POINTER);

  const crew={page,
    send:(message,x=0,y=0,z=0)=>page.eval(`__crew.send(${JSON.stringify(message)},${x},${y},${z})`),
    settle:()=>page.until("!__crew.busy()"),
    // An order to the host, as the page would send it, or as the page of another player would.
    async order(command,guest) {
      const text=await page.eval(`fetch("/api/command",{method:"POST",body:${JSON.stringify(JSON.stringify(command))},
        headers:{"Content-Type":"application/json","X-Player":${guest===undefined?"__crew.player()":`"film-guest-of-region-${guest}"`}}}).then(async r=>r.ok?"":r.status+" "+await r.text())`);
      if(text)throw Error(JSON.stringify(command).slice(0,120)+": "+text);
    },
    world:()=>page.eval(`fetch("/api/game",{headers:{"X-Player":__crew.player()}}).then(r=>r.json())`),
    // Let the page hear the news, as if the clock of the game were running.
    async news(minutes=0,speed=20) {
      await page.eval(`fetch(${minutes?'"/api/command"':'"/api/game"'},${minutes?`{method:"POST",body:'{"Advance":${minutes}}',headers:{"Content-Type":"application/json","X-Player":__crew.player()}}`
        :`{headers:{"X-Player":__crew.player()}}`}).then(async r=>{const s=await r.text();if(!r.ok)throw Error(s);__crew.send("state:"+s.replace(/"speed":\\d+/,'"speed":${speed}'))})`);
    },
    // Where an element is on the screen.
    spot:(selector,dx=.5,dy=.5)=>page.eval(`(()=>{const e=document.querySelector(${JSON.stringify(selector)});if(!e)return null;const r=e.getBoundingClientRect();return [r.x+r.width*${dx},r.y+r.height*${dy}]})()`),
    mouse:(type,x,y,more={})=>cdp("Input.dispatchMouseEvent",{type,x,y,...more}),
    press:(x,y)=>crew.mouse("mousePressed",x,y,{button:"left",clickCount:1}),
    lift:(x,y)=>crew.mouse("mouseReleased",x,y,{button:"left",clickCount:1}),
    write:text=>cdp("Input.insertText",{text})
  };
  return crew;
}
