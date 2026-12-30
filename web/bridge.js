// Browser ABI. Rust builds the interface, interprets inputs and owns the camera.
import { startScene } from "./scene.js";
import { startGround } from "./ground.js";
import { holdButton } from "./hold.js";
import * as loading from "./loading.js";
import { fullScreen } from "./full.js";
import { startCoach } from "./coach.js";
import { t, number, language, switcher } from "./text.js";
const meshes = new Map();
const el = id => document.getElementById(id);
const utf8 = new TextDecoder(), encoder = new TextEncoder();
let drag=null,moved=false;
// The flat map glides under the fingers, and Rust has not drawn it again since.
let adrift=false;
// A long press on a button that sends something. The page stays as it is meanwhile.
let holding=()=>false;
// A list that moves under a finger or a wheel keeps its place in the page. Drawing it again would
// take it from under the finger, and the swipe would end there.
let finger=null,rolled=-1e9;
const rolling=()=>!!finger?.isConnected||performance.now()-rolled<250;
let wasm, busy = false, pending, previous = "", timer;
const string = (p,n) => utf8.decode(new Uint8Array(wasm.memory.buffer,p,n));
const portal = location.pathname === "/game/play";
document.body.classList.toggle("live-game",portal);
const params = new URLSearchParams(location.search), campaign = params.get("id");
// A tutorial instead of a game. Its scene belongs to the account, and it ends with a card.
let lesson = params.get("lesson"), over = false, sent = false;
// The two windows behind the top bar: the tokens and the account.
const menu = el("campaign-menu"), account = el("account-menu");
const reading = () => menu.open || account.open;
let wallet, balance = 0, counted = false;
// Rust draws the bar and does not know the balance of the account.
const purse = () => { if (counted && el("coin-count")) el("coin-count").textContent = number(balance); };
const nonce = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), b=>b.toString(16).padStart(2,"0")).join("");
// Only the isolated simulator uses a local browser token.
const player = portal ? null : (() => {
  const key = "risorgimento-player";
  let token = localStorage.getItem(key);
  if (!/^[0-9a-f]{32}$/.test(token||"")) {
    token = nonce();
    localStorage.setItem(key, token);
  }
  return token;
})();
function send(text, x=0, y=0, z=0) {
  const b = encoder.encode(text);
  const p = wasm.allocate(b.length);
  new Uint8Array(wasm.memory.buffer,p,b.length).set(b);
  wasm.event(p,b.length,x,y,z);
}
function notify(text,time=3800) {
  el("toast").textContent = text;
  clearTimeout(timer);
  timer = setTimeout(()=>el("toast").textContent="",time);
}
fullScreen(el("full"),el("full-hint"),notify);
// `extra` is something to buy with tokens, or how a tutorial begins.
async function request(body, extra) {
  // The scene of a tutorial that ended is gone. Only another one can begin.
  if (over && !extra) return;
  if (busy) {
    if (extra) return false;
    if (body && !pending) pending = body;
    else if (body) notify(t("play.please_wait_current_request"));
    return;
  }
  busy = true;
  sent = !!body;
  try {
    const response = portal ? await fetch(lesson?"/api/lesson":extra?"/api/spend":body?"/api/order":"/api/state", {
      method:"POST",headers:{"Content-Type":"application/json"},
      body: JSON.stringify({...(lesson?{lesson}:{id:campaign}),command:body?JSON.parse(body):undefined,...extra})
    }) : await fetch(body?"/api/command":"/api/game",body?{method:"POST",body,headers:{"Content-Type":"application/json","X-Player":player}}:{headers:{"X-Player":player}});
    let result, news;
    if (portal) {
      if (response.status===401) return location.replace("/game/login?next="+encodeURIComponent(location.pathname+location.search));
      if (response.status===404) return location.replace("/game");
      const data=await response.json();
      if (!response.ok) {
        if (menu.open) el("boost-result").textContent=data.error;
        else notify(data.error);
        return false;
      }
      result=data.state;
      // A payment that took its time, or a gift, comes in while the player is here.
      if (counted && !lesson && !body && !extra && data.balance>balance) notify(t("play.tokens_arrived",number(data.balance-balance)),8000);
      balance=data.balance;
      counted=true;
      news=data.lesson;
    } else result=await response.text();
    // The simulation belongs to the administrators.
    if (!portal && response.status===403) return location.replace("/admin?next=simulation");
    // It asks a new browser to pick a region first.
    if (!portal && !body && response.status===401) {
      if (previous!==result) send("lobby:"+result);
      previous = result;
      return;
    }
    if (!response.ok) return notify(result);
    if (!body && !extra && !news?.done && (drag || adrift || holding() || rolling() || document.querySelector("button:active, input:active, select:focus"))) return;
    sent = false;
    if (news) {
      send("lesson:"+JSON.stringify(news));
      over = news.done;
    }
    if (body || news?.fresh || previous!==result) send((body?"ok:":"state:")+result);
    previous = result;
    purse();
    return true;
  } catch(e) {
    console.error(e);
    if (menu.open) el("boost-result").textContent=t("play.connection_interrupted_check_balance");
    else notify(t("play.connection_interrupted_check_game"));
  }
  finally {
    busy = sent = false;
    if (pending) {
      const next=pending;
      pending=undefined;
      request(next);
    }
  }
}
const store = () => "/game/credits"+(lesson?"":"?game="+encodeURIComponent(campaign));
function accountMenu() {
  el("account-name").textContent=wallet.user.name;
  el("account-email").textContent=wallet.user.email;
  el("account-store").href=store();
  el("manage-game").href="/game/manage?id="+encodeURIComponent(campaign);
  el("manage-world").href="/admin#game/"+encodeURIComponent(campaign);
  el("manage-game").hidden=!!lesson;
  el("manage-world").hidden=!wallet.admin||!!lesson;
}
function walletMenu() {
  el("coin-balance").textContent=number(balance);
  el("wallet-info").textContent=lesson?t("tutorial.menu_note"):wallet.mode==="local"?t("play.test_tokens_note"):wallet.mode==="test"?t("play.stripe_tokens_note"):t("play.tokens_note");
  el("buy-coins").href=store();
  el("boost-list").replaceChildren();
  for (const boost of lesson?[]:wallet.boosts) {
    const button=document.createElement("button");
    const award=boost.tokens ? t("play.award_tokens",number(boost.tokens)) : boost.gold ? t("play.award_gold",number(boost.gold)) : t("play.award_influence",number(boost.power));
    button.textContent=t("play.costs",award,number(boost.cost));
    button.disabled=boost.cost>balance;
    let order;
    button.onclick=async()=>{
      if (!order) {
        el("boost-result").textContent="";
        order={boost:boost.code,nonce:nonce()};
        button.textContent=t("play.confirm_award",award,number(boost.cost));
        el("boost-list").replaceChildren(button);
        const cancel=document.createElement("button");
        cancel.textContent=t("word.cancel");
        cancel.onclick=walletMenu;
        el("boost-list").append(cancel);
        return;
      }
      button.disabled=true;
      if (await request(undefined,order)) {
        el("boost-result").textContent=t("play.award_added",award);
        walletMenu();
      } else button.disabled=false;
    };
    el("boost-list").append(button);
  }
}
const host = {
  mesh(p,n,angle,ptr,count) {
    meshes.set(string(p,n),{angle,vertices:new Float32Array(wasm.memory.buffer,ptr,count).slice()});
  },
  html(p,n,q,m) {
    const node=el(string(p,n));
    if(!node)return;
    const markup=string(q,m);
    if(node._html===markup && node.id!=="overlay")return;
    node._html=markup;
    if(node.id==="overlay" && m && !node.firstChild) el("toast").textContent="";
    const top=node.scrollTop;
    // Keep keyboard focus in the camp while timers and resource totals refresh.
    const active=document.activeElement || document.body;
    const field=node.contains(active) && active.dataset.live;
    const action=node.contains(active) && active.dataset.action;

    // What the player unfolded stays unfolded.
    const unfolded = new Set(Array.from(node.querySelectorAll("details[open]"), d=>d.closest("article")?.querySelector("header")?.textContent+d.firstElementChild.textContent));
    const offsets = Array.from(node.querySelectorAll("[data-scroll]"), e=>[e.id,e.scrollTop,e.scrollLeft]);
    // Preserve unsent quantities and text across server clock updates.
    const drafts = new Map(Array.from(node.querySelectorAll("form.operations"), f=>[f.id,new FormData(f)]));
    const focused = active.form?.classList.contains("operations") && node.contains(active) ? [active.form.id,active.name,active.selectionStart] : null;
    // Ease between the server's last two positions. Pausing and changing the camera snap to the map.
    const camera=node.id==="movement" && el("atlas").getAttribute("viewBox")+el("plane").getAttribute("transform");
    const moving="[data-vehicle],[data-travel]";
    const identity=e=>e.dataset.vehicle||e.dataset.travel;
    const rigs=camera && camera===node._camera && document.body.dataset.view!=="2d" && !matchMedia("(prefers-reduced-motion: reduce)").matches
      ? new Map(Array.from(node.querySelectorAll(moving),e=>[identity(e),e.getAttribute("transform")])) : null;
    if(camera)node._camera=camera;
    node.innerHTML=markup;
    if(unfolded.size) for(const d of node.querySelectorAll("details"))
      if(unfolded.has(d.closest("article")?.querySelector("header")?.textContent+d.firstElementChild.textContent))d.open=true;
    if(rigs?.size) for(const unit of node.querySelectorAll(moving)){
      const from=rigs.get(identity(unit)),to=unit.getAttribute("transform");
      if(unit.dataset.running!=="true"||!from||from===to)continue;
      const coords=t=>t.slice(10,t.indexOf(")")).split(" ").map(Number);
      const [x,y]=coords(from),[u,v]=coords(to);
      if(Math.hypot(u-x,v-y)<45)
        unit.animate([{translate:(x-u)+"px "+(y-v)+"px"},{translate:"0px 0px"}],{duration:390,easing:"linear"});
    }
    for(const f of node.querySelectorAll("form.operations")) {
      const draft=drafts.get(f.id);
      if(!draft) continue;
      // The game itself remembers the choices that it draws again for.
      for(const input of f.elements) if(input.name && input.type!=="hidden" && !input.dataset.change && draft.has(input.name)){
        input.value=draft.get(input.name);
        // A price above the maximum stays, so that the form refuses it instead of paying it all.
        if(input.type==="number"&&input.max&&!("exact" in input.dataset)&&Number(input.value)>Number(input.max))input.value=input.max;
      }
    }
    // A number cannot tell where its cursor was. Writing it again puts the cursor at the end.
    const type=input=>{
      input?.focus({preventScroll:true});
      if(input?.type!=="number")return;
      const text=input.value;
      input.value="";
      input.value=text;
    };
    if(focused) {
      const input=el(focused[0])?.elements.namedItem(focused[1]);
      type(input);
      if(input && focused[2]!=null)input.setSelectionRange(focused[2],focused[2]);
    }
    if(field) type(node.querySelector('[data-live="'+CSS.escape(field)+'"]'));
    if(action) node.querySelector(`button[data-action="${CSS.escape(action)}"]`)?.focus({preventScroll:true});
    if(node.id==="bar") purse();
    node.querySelectorAll("[data-language]").forEach(switcher);
    for (const [name,y,x] of offsets) el(name)?.scrollTo(x,y);
    node.scrollTop=top;
  },
  attr(p,n,q,m,v,k) {
    const node=el(string(p,n)), key=string(q,m), value=string(v,k);
    if(node.getAttribute(key)!==value)node.setAttribute(key,value);
  },
  post(p,n) { request(string(p,n)); },
  alert(p,n) { notify(string(p,n)); }
};
try {
  if(portal){
    wallet=await fetch("/api/session").then(r=>r.json());
    if(!wallet.user) location.replace("/game/login?next="+encodeURIComponent(location.pathname+location.search));
    if(!campaign&&!lesson) location.replace("/game");
    switcher(el("language"));
    for(const box of [menu,account]) {
      box.querySelector(".leave").onclick=()=>box.close();
      box.onclick=e=>{if(e.target===box)box.close()};
    }
    el("sign-out").onclick=async()=>{
      const answer=await fetch("/api/logout",{method:"POST",headers:{"Content-Type":"application/json"},body:"{}"}).catch(()=>null);
      if(!answer?.ok)return notify(t("play.connection_interrupted_check_game"));
      sessionStorage.removeItem("iv-return-game");
      location.replace("/");
    };
  }
  // The player's choice of 3D or 2D. The client asks for neither models nor images of the 3D
  // world while the map is flat, so it has to know first.
  const VIEW="risorgimento-view";
  let view=null;
  try{view=localStorage.getItem(VIEW)}catch{}
  if(view!=="2d")view="3d";
  // The steps of the loading screen and where each one ends on the bar. 3D takes the second half.
  const steps=view==="2d"?3:4,[fetched,drawn,opened]=view==="2d"?[.55,.85,.96]:[.3,.45,.52];
  loading.step(t("play.loading_files"),.03,400,"1 / "+steps);
  // The ground of the 3D world comes with the rest. The scene finds it in the browser's cache.
  const [client,land,towns,ground]=loading.files(["/game.wasm","/api/map","/api/comuni",...view==="2d"?[]:["/landscape.png"]],fetched);
  ground?.catch(()=>{});
  // Municipalities are optional: the map keeps its generated areas without them.
  const comuni=towns.then(r=>r.ok?r.text():"").catch(()=>"");
  const [module,geo,catalog]=await Promise.all([WebAssembly.instantiateStreaming(client,{host}),land.then(r=>r.text()),fetch("/catalog.json",{cache:"no-store"}).then(r=>r.text())]);
  wasm=module.instance.exports;
  const borders=await comuni;
  await loading.step(t("play.loading_italy"),drawn,4000,"2 / "+steps);
  const resize=()=>send("resize",el("stage").clientWidth,el("stage").clientHeight);
  // First of all, so that no text is read in another language.
  send("language:"+language+":"+el("words").textContent);
  send("view:"+view);send("catalog:"+catalog);send("geo:"+geo);
  // Before the scene starts, so it reads the local areas in their final shape.
  if(borders)send("comuni:"+borders);
  if(portal)send("portal"); resize();
  await loading.step(t("play.loading_game"),opened,2000,"3 / "+steps);
  await request(undefined,lesson&&{start:"open"});
  // A painted relief stands in for the 3D world where the browser cannot draw it. It is the
  // largest file of the game, so nobody else asks for it.
  const paint=()=>{
    const relief=el("relief");
    if(relief&&view==="3d"&&!el("stage").dataset.scene)relief.setAttribute("href",relief.dataset.src);
  };
  new MutationObserver(paint).observe(el("stage"),{attributes:true,attributeFilter:["data-scene"]});
  let scene,floor,raised=false;
  // Draws the map in the chosen view. The 3D world starts when it is first wanted, and the
  // loading screen stays until it is there.
  const raise=async first=>{
    const fresh=view==="3d"&&!raised,words=t("play.loading_3d");
    if(fresh){
      raised=true;
      await (first?loading.step(words,.97,9000,"4 / 4"):loading.open(words,9000));
    }
    if(!first)send("view:"+view);
    if(view==="2d")await (floor??=startGround());
    if(fresh){
      scene=await startScene(meshes);
      await scene?.shown;
    }
    if(fresh||!scene)paint();
    if(fresh||first)loading.done();
  };
  raise(true);
  // Avoid replacing a pressed button before its click event is delivered.
  document.addEventListener("touchstart",e=>{finger=el("map").contains(e.target)?null:e.target},{passive:true});
  for(const end of ["touchend","touchcancel"])document.addEventListener(end,()=>{finger=null},{passive:true});
  document.addEventListener("scroll",()=>{rolled=performance.now()},{capture:true,passive:true});
  setInterval(()=>{if(!document.hidden && !over && !drag && !adrift && !holding() && !rolling() && !reading() && !document.querySelector("button:active,input:active")) request();},400);
  new ResizeObserver(resize).observe(el("stage"));
  // On a small screen the notes and the balance stand on top of the views, never over them.
  const views=el("minimap");
  new ResizeObserver(()=>document.documentElement.style.setProperty("--views",views.offsetHeight+"px")).observe(views);
  const submit=form=>send("form:"+JSON.stringify(Object.fromEntries(new FormData(form))));
  document.addEventListener("submit",e=>{
    e.preventDefault();
    submit(e.target);
  });
  holding=holdButton(()=>el("overlay").querySelector("button[data-hold]"),submit,notify);
  document.addEventListener("input",e=>{
    if(e.target.id==="search"){
      const query=e.target.value.trim().toLocaleLowerCase();
      const rows=el("overlay").querySelectorAll(".row");
      let hits=0;
      for(const row of rows){row.hidden=!row.textContent.toLocaleLowerCase().includes(query);if(!row.hidden)hits++}
      el("noresult").hidden=hits>0;
    }
    if(e.target.dataset.live && !(e.target.type==="number"&&e.target.value===""))send(e.target.dataset.live+":"+e.target.value);
    if(e.target.dataset.group){
      const f=e.target.form;
      send(e.target.dataset.group+":"+JSON.stringify(Array.from(f.querySelectorAll("[data-group]"),field=>Number(field.value))));
    }
  });
  document.addEventListener("change",e=>{
    if(e.target.dataset.change)send(e.target.dataset.change+":"+e.target.value);
    if(e.target.type==="number"&&e.target.dataset.live&&e.target.value==="")send(e.target.dataset.live+":0");
    if(e.target.matches("select"))e.target.blur();
  });
  const narrow=matchMedia("(max-width: 950px), (pointer:coarse) and (max-width: 1366px), (max-height: 540px)");
  const sheet=el("orders"),body=document.body;
  const toggles={tools:"tools-toggle",view:"view-toggle",province:"region-toggle"};
  function drawer(next=""){
    for(const [key,control] of Object.entries(toggles)){
      const open=key===next;
      el(control).setAttribute("aria-expanded",String(open));
      body.classList.toggle(key+"-open",open);
    }
    sheet.hidden=true;
  }
  for(const [key,control] of Object.entries(toggles)){
    el(control).onclick=()=>drawer(body.classList.contains(key+"-open")?"":key);
  }
  el("panel-close").onclick=()=>{drawer();send("deselect")};
  narrow.addEventListener("change",()=>drawer());
  if(lesson)startCoach(send,narrow,()=>sent||!!pending);
  // Another tutorial, or the same one again, in the page that is already open.
  async function learn(code){
    drawer();
    lesson=code;
    history.replaceState(null,"","?lesson="+encodeURIComponent(code));
    while(await request(undefined,{start:"again"})===false&&busy)await new Promise(done=>setTimeout(done,60));
  }
  document.addEventListener("keydown",e=>{
    if(e.key==="Escape"&&!sheet.hidden){e.preventDefault();sheet.hidden=true;return}
    if(e.key==="Escape"&&body.matches(".tools-open,.view-open,.province-open")&&!el("overlay").firstChild){
      e.preventDefault();if(body.classList.contains("province-open"))send("deselect");drawer();return;
    }
    if(reading())return;
    if(e.target.matches("input,select,textarea,summary") && e.key!=="Escape")return;
    if(e.key===" "&&e.target.closest("button")&&e.target.matches(":focus-visible"))return;
    // A focused button answers Enter itself.
    if(e.key==="Enter"&&e.target.closest("button"))return;
    if(e.ctrlKey||e.metaKey||e.altKey)return;
    const key=e.key.length===1?e.key.toLowerCase():e.key;
    if(e.repeat&&!["+","=","-","q","e"].includes(key))return;
    if(key==="t"&&el("terrain").offsetWidth)return el("terrain").click();
    if(["Escape","Enter"," ","+","=","-","Home","1","2","3","4","5","6","a","b","c","d","f","g","h","n","l","m","s","v","w","?","q","e","r"].includes(key)){e.preventDefault();send("key:"+key);}
  });
  const map=el("map"),stage=el("stage");
  // Borders move step by step while land changes hands. Rust says when they have arrived.
  let growing=0;
  new MutationObserver(()=>{
    clearInterval(growing);
    if(stage.dataset.growing==="true")growing=setInterval(()=>{if(!drag&&!adrift)send("grow")},150);
  }).observe(stage,{attributes:true,attributeFilter:["data-growing"]});
  el("terrain").addEventListener("click",()=>{
    const natural=stage.dataset.natural!=="true";
    stage.dataset.natural=natural;
    el("terrain").setAttribute("aria-pressed",natural);
  });
  // Rain, snow, fog and clouds cost a small device the most, so they have a switch of their own
  // in the Weather view and the browser remembers it.
  const SKY="risorgimento-weather",sky=el("sky-toggle");
  const showSky=on=>{
    stage.dataset.sky=on?"on":"off";
    sky.setAttribute("aria-checked",on);
  };
  let saved=null;
  try{saved=localStorage.getItem(SKY)}catch{}
  showSky(saved!=="off");
  sky.addEventListener("click",()=>{
    const on=stage.dataset.sky==="off";
    showSky(on);
    notify(on?t("play.3d_weather"):t("play.3d_weather_off_still"));
    try{localStorage.setItem(SKY,on?"on":"off")}catch{}
  });
  const showView=()=>{
    for(const b of el("view-switch").querySelectorAll("button"))b.setAttribute("aria-pressed",b.dataset.view===view);
  };
  showView();
  el("view-switch").addEventListener("click",e=>{
    const next=e.target.closest("button")?.dataset.view;
    if(!next||next===view)return;
    view=next;
    showView();
    raise();
    notify(view==="2d"?t("play.2d_on"):t("play.3d_on"));
    try{localStorage.setItem(VIEW,view)}catch{}
  });
  const orient=()=>{
    const pitch=Math.asin(Number(stage.dataset.pitch))*180/Math.PI;
    const angle=Math.round((360-Number(stage.dataset.bearing))%360)%360;
    el("orientation").textContent=t("play.tilt",angle,Math.round(pitch));
  };
  new MutationObserver(orient).observe(stage,{attributes:true,attributeFilter:["data-bearing","data-pitch"]});
  orient();
  const point=e=>{
    const rect=map.getBoundingClientRect();
    return [(e.clientX-rect.left)*100/rect.width,(e.clientY-rect.top)*100/rect.height];
  };
  // Marker centers share the labels group's projection in both flat and tilted views.
  const siteGhost=el("site-ghost"), tip=el("place-tip");
  const placing=()=>!!body.dataset.placement;
  let snapped=null, lastPointer=null, points=null;
  function intersections(){
    if(points)return points;
    const labels=el("labels"), matrix=labels?.getScreenCTM();
    if(!matrix)return [];
    points=Array.from(labels.querySelectorAll(".junction"),element=>{
      const pos=element.transform.baseVal.getItem(0).matrix;
      const {x,y}=new DOMPoint(pos.e,pos.f).matrixTransform(matrix);
      return {element,x,y,id:element.dataset.drop.slice(5),valid:element.dataset.site==="true"};
    });
    return points;
  }
  function nearest(e,build=false){
    let best=null, limit=build?(e.pointerType==="touch"?44:30):(e.pointerType==="touch"?21:15);
    for(const p of intersections()){
      if(build&&!p.valid)continue;
      const d=Math.hypot(p.x-e.clientX,p.y-e.clientY);
      if(d<limit){best=p;limit=d}
    }
    return best;
  }
  function showSite(e){
    lastPointer={clientX:e.clientX,clientY:e.clientY,pointerType:e.pointerType};
    snapped=nearest(e,true);
    const x=snapped?.x??e.clientX,y=snapped?.y??e.clientY;
    siteGhost.style.transform="translate("+x+"px,"+y+"px)";
    siteGhost.classList.toggle("snapped",!!snapped);
    tip.textContent=snapped?t("play.hold_to_build",snapped.element.querySelector("title").textContent):t("play.hold_highlighted_intersection");
  }
  function place(){
    if(!placing()||!snapped)return;
    const id=snapped.id;
    send("place-at:"+id);
    if(narrow.matches&&body.dataset.inspector==="open")drawer("province");
  }
  new MutationObserver(()=>{
    points=null;snapped=null;lastPointer=null;
    if(placing()){
      drawer();
      const b=map.getBoundingClientRect();
      siteGhost.style.transform="translate("+(b.left+b.width/2)+"px,"+(b.top+b.height/2)+"px)";
      siteGhost.classList.remove("snapped");
      tip.textContent=t("play.hold_highlighted_intersection");
    }
  }).observe(body,{attributes:true,attributeFilter:["data-placement"]});
  const refreshNodes=()=>{
    points=null;
    if(placing()&&lastPointer)showSite(lastPointer);
  };
  new MutationObserver(refreshNodes).observe(el("labels"),{childList:true});
  for(const [id,...marks] of [["atlas","viewBox"],["board","style"]])new MutationObserver(refreshNodes).observe(el(id),{attributes:true,attributeFilter:marks});
  window.addEventListener("resize",refreshNodes);
  function landing(e){
    const hit=document.elementFromPoint(e.clientX,e.clientY);
    const direct=hit?.closest("[data-drop]");
    if(!map.contains(hit)||direct?.classList.contains("town"))return direct;
    if(body.dataset.armed)return nearest(e)?.element||direct;
    return direct;
  }
  const touches=new Map();
  let pointer="mouse";
  const ring=el("hold-progress");
  let hold,ripe=null;
  const cancelHold=()=>{clearTimeout(hold);ripe=null;ring.setAttribute("hidden","")};
  // The orders of a place, beside the pointer. On a small window they come up from the bottom.
  function orders(target,x,y){
    cancelHold();
    if(!target)return;
    drawer();
    send("orders:"+target);
    if(!sheet.firstChild)return;
    sheet.hidden=false;
    const clamp=(v,room)=>Math.max(8,Math.min(v,room-8));
    sheet.style.left=clamp(x+14,innerWidth-sheet.offsetWidth)+"px";
    sheet.style.top=clamp(y-30,innerHeight-sheet.offsetHeight)+"px";
    sheet.querySelector(".orders button:not(:disabled)")?.focus({preventScroll:true});
  }
  // The views of the region and of the troops. Nothing on their map answers a click: a long press
  // selects, and it chooses where the selected troops go.
  const firm=()=>/^[35]$/.test(body.dataset.mode);
  // What a long press at this point sends once its ring is full. Selected troops get the orders of
  // the place. A marker names its own answer in `data-hold`, and in the firm views anything else
  // does what a click does in the others.
  function wish(e){
    const target=troopsAt(e)||e.target,marker=target.closest("[data-hold]");
    if(!firm())return marker?.dataset.hold;
    const drop=body.dataset.armed&&!marker?.closest('#movement [data-side="ours"]')&&landing(e)?.dataset.drop;
    if(drop)return "orders:"+drop;
    // The answer closest to the pointer counts, a building before its intersection.
    const action=target.closest("[data-action]");
    return marker&&(!action||action.contains(marker))?marker.dataset.hold:action?.dataset.action;
  }
  function grant(key,e){
    if(key.startsWith("orders:"))return orders(key.slice(7),e.clientX,e.clientY);
    drawer();
    send(key);
    settle(key);
  }
  // On a small window the panel lies over the map. It opens for a place and closes for an order,
  // but the market and the people, the border or the spy of a province stay open: another often
  // follows.
  function settle(key,fromPanel=false){
    if(!narrow.matches||fromPanel&&key.startsWith("act:")&&el("panel").querySelector(".eco"))return;
    if(body.dataset.inspector!=="open")drawer();
    else if(el("overlay").firstChild||/^(whole|halt|(soldiers|station|portion|column|siege|with|sortie|attack-now|move-now|divert|half-now|enough-now|unstep|muster|act(?!:\{"(Care|Border|PostSpy|Refocus|RecallSpy)")):)/.test(key)||fromPanel&&key.startsWith("go:")) drawer();
    else if(/^(cancel-placement$|home$|yard$|pick:|node:|inspect-node:|site-details:|quick:|marketplace|go:|track:|guard:|plot:|campgo|hands:|services:|develop:|trade:|sell:|bring:|trade-food:|stockroom:|building:worksite:)/.test(key))drawer("province");
  }
  // Fills the ring under a pressed pointer, then calls `done`. Moving or letting go stops it.
  function startHold(e,done){
    if(!sheet.hidden || el("overlay").firstChild || reading())return;
    const x=e.clientX,y=e.clientY;
    cancelHold();
    ring.style.left=x+"px";ring.style.top=y+"px";
    const delay=480;
    ring.removeAttribute("hidden");
    ring.getAnimations({subtree:true}).forEach(a=>a.cancel());
    ring.querySelector("circle").animate([{strokeDashoffset:100},{strokeDashoffset:0}],{duration:delay,fill:"forwards"});
    const fill=()=>{
      cancelHold();
      if(!drag||drag.id!==e.pointerId||moved)return;
      moved=true;release();
      done();
    };
    hold=setTimeout(fill,delay);
    // While a slow computer draws, the timer comes late. The time of the press itself decides.
    ripe=up=>{if(up.timeStamp-e.timeStamp>=delay)fill()};
  }
  map.addEventListener("pointerleave",cancelHold);
  function pinch(){
    const [a,b]=touches.values(),rect=map.getBoundingClientRect();
    return {x:(a.x+b.x)*.5-rect.left,y:(a.y+b.y)*.5-rect.top,
      distance:Math.max(8,Math.hypot(b.x-a.x,b.y-a.y))};
  }
  // The camera moves once per frame, however often the fingers report.
  let turn=0,tilt=0,right=0,down=0,scheduled=0;
  const follow=()=>{if(!scheduled)scheduled=requestAnimationFrame(cameraFrame)};
  function cameraFrame(){
    scheduled=0;
    if(turn||tilt)send("orbit",turn,tilt);
    if(right||down)slide(right,down);
    turn=tilt=right=down=0;
    if(drag?.type==="pinch"&&touches.size>1){
      const next=pinch();
      slide(next.x-drag.x,next.y-drag.y);
      send("pinch",next.x,next.y,next.distance/drag.distance);
      Object.assign(drag,next);
    }
  }
  // While the flat map moves, the browser only moves the picture of it. A moment after the last
  // movement Rust draws the names in their own size again. A click that ends a touch comes first,
  // so its target is still there.
  const flat=()=>stage.dataset.tilt==="false";
  let resting=0,gliding=0,trail=[];
  function drift(){
    if(!flat())return;
    adrift=true;
    clearTimeout(resting);
    resting=setTimeout(()=>{
      if(drag||gliding)return drift();
      adrift=false;
      send("rest");
    },140);
  }
  function slide(x,y){send("pan",x,y);drift()}
  // The flat map runs on for a moment after a quick swipe.
  const still=matchMedia("(prefers-reduced-motion: reduce)");
  function glide(){
    const last=trail.at(-1),from=trail.find(a=>last.time-a.time<90);
    const time=last?last.time-from.time:0;
    if(!flat()||still.matches||time<12||performance.now()-last.time>60)return;
    let x=(last.x-from.x)/time,y=(last.y-from.y)/time,then=performance.now();
    if(Math.hypot(x,y)<.25)return;
    const run=now=>{
      const dt=Math.min(50,Math.max(0,now-then)),slower=Math.exp(-dt/300);
      then=now;
      slide(x*dt,y*dt);
      x*=slower;y*=slower;
      gliding=Math.hypot(x,y)>.03?requestAnimationFrame(run):0;
    };
    gliding=requestAnimationFrame(run);
  }
  function release(){
    if(scheduled){cancelAnimationFrame(scheduled);cameraFrame()}
    drag=null;
    delete stage.dataset.orbit;
  }
  // Whether this press only closed the list of orders.
  let shut=false;
  document.addEventListener("pointerdown",e=>{
    // A touch stops a map that still runs on, and does nothing else.
    const caught=gliding;
    cancelAnimationFrame(gliding);
    gliding=0;
    trail=[];
    cancelHold();
    peek();
    // A press on the map beside the orders only closes them.
    shut=!sheet.hidden&&!sheet.contains(e.target);
    if(shut){
      sheet.hidden=true;
      if(map.contains(e.target)){moved=true;return}
    }
    pointer=e.pointerType;
    if(!e.target.closest("#rail,#dock,.map-toggle")&&body.matches(".tools-open,.view-open"))drawer();

    if(e.pointerType==="touch"&&map.contains(e.target)){
      touches.set(e.pointerId,{x:e.clientX,y:e.clientY});
      if(touches.size===2){
        release();
        drag={type:"pinch",...pinch()};
        moved=true;
        return;
      }
    }
    if(drag)return;
    const orbit=stage.dataset.tilt==="true" && (e.target.closest("#compass") ||
      (map.contains(e.target) && (e.shiftKey || e.button===1)));
    if(e.button!==0&&!(orbit&&e.button===1))return;
    moved=!!caught&&map.contains(e.target);
    if(!stage.contains(e.target))return;
    if(orbit){e.preventDefault();stage.dataset.orbit="true"}
    const type=orbit?"orbit":!map.contains(e.target)?null:placing()?"site":"pan";
    if(type)drag={type,x:e.clientX,y:e.clientY,startX:e.clientX,startY:e.clientY,id:e.pointerId};
    if(type&&!orbit&&map.contains(e.target)&&touches.size<2){
      // A building goes up where the finger or the mouse stays until the ring is full.
      if(placing()){showSite(e);if(snapped)startHold(e,place);return;}
      const key=!caught&&wish(e);
      if(key)startHold(e,()=>grant(key,e));
    }
  });
  // Troops light up under the pointer and a little before it reaches them. A long press then
  // selects them, so nobody has to hit the small figures themselves.
  const TROOPS=["army","column","siege","raid"].map(k=>`.town[data-peek^="${k}:"]`).join();
  const REACH=22;
  let camps=null,near=null;
  function troops(){
    return camps??=Array.from(document.querySelectorAll(TROOPS),marker=>{
      const plate=marker.getBoundingClientRect(),box=scene?.extent(marker);
      return {marker,left:Math.min(plate.left,box?.left??Infinity),right:Math.max(plate.right,box?.right??-Infinity),
        top:Math.min(plate.top,box?.top??Infinity),bottom:Math.max(plate.bottom,box?.bottom??-Infinity)};
    });
  }
  function troopsAt(e,reach=REACH){
    if(!map.contains(e.target)||placing())return null;
    const direct=e.target.closest(".town");
    // A building at the feet of the troops is still a building.
    if(e.target.closest('[data-peek^="site:"]'))return null;
    if(direct?.matches(TROOPS))return direct;
    // Figures that stand before a city win over the picture of the city, not over its name or a site.
    if(direct&&!e.target.matches("[data-action^=pick] .model"))return null;
    if(direct)reach=Math.min(reach,8);
    // Selected troops march to the place that was clicked, not to the nearest camp.
    if(body.dataset.armed)return null;
    let best=null,limit=Infinity;
    for(const c of troops()){
      const gap=Math.hypot(Math.max(0,c.left-e.clientX,e.clientX-c.right),Math.max(0,c.top-e.clientY,e.clientY-c.bottom));
      const score=gap*100+Math.hypot((c.left+c.right)/2-e.clientX,(c.top+c.bottom)/2-e.clientY);
      if(gap<=reach&&score<limit){best=c.marker;limit=score}
    }
    return best;
  }
  // Whatever a press would select lights up: troops, a building, a city or an intersection,
  // each in a color of its own.
  function light(marker){
    if(near===marker)return;
    near?.classList.remove("near");
    marker?.classList.add("near");
    near=marker;
    map.classList.toggle("on-marker",!!marker);
  }
  // Every update draws the markers again. The one that was lit stays lit.
  const relight=()=>{
    camps=null;
    if(!near||near.isConnected)return;
    const key=near.dataset.peek;
    near=null;
    light(map.querySelector(`[data-peek="${key}"]`));
  };
  for(const layer of ["labels","movement"])new MutationObserver(relight).observe(el(layer),{childList:true});
  for(const [id,...marks] of [["atlas","viewBox"],["board","style"]])new MutationObserver(()=>{camps=null}).observe(el(id),{attributes:true,attributeFilter:marks});
  new MutationObserver(()=>{camps=null}).observe(stage,{attributes:true,attributeFilter:["data-bearing","data-pitch","data-scene"]});
  // The note beside the pointer says where troops are going and what a building makes.
  const note=el("peek");
  let peeked="",hushed=null;
  // A building of the 3D scene. It has no marker, so the scene finds it by its place.
  function building(e){
    if(body.dataset.mode!=="1"||placing()||!map.contains(e.target)||e.target.closest(".town"))return null;
    const box=stage.getBoundingClientRect();
    const found=scene?.locate(e.clientX-box.left,e.clientY-box.top,pointer==="touch"?18:9);
    if(!found||found.key.includes(":"))return found;
    // Fields and factories belong to the province they stand in.
    const land=e.target.closest("#provinces [data-action]");
    return land&&{...found,key:found.key+":"+land.dataset.action.slice(5)};
  }
  function peek(e){
    const camp=e?troopsAt(e):null;
    const marker=camp||(e&&map.contains(e.target)&&!placing()?e.target.closest("[data-peek]"):null);
    light(marker);
    const found=e&&!marker?building(e):null,key=found?.key||marker?.dataset.peek||"";
    if(key!==peeked){
      peeked=key;
      scene?.mark(found);
      send("peek:"+key);
      // The browser's own tooltip of the land would cover the note.
      if(hushed)hushed.textContent=hushed._text;
      hushed=found&&e.target.querySelector("title");
      if(hushed){hushed._text=hushed.textContent;hushed.textContent=""}
    }
    if(!key)return;
    // Keep the note off the road it talks about.
    const {clientX:x,clientY:y}=e,w=note.offsetWidth,h=note.offsetHeight;
    const goal=el("route").querySelector(".endpoint")?.getBoundingClientRect();
    const left=goal?goal.x+goal.width/2>x&&x-w>22:x+w>innerWidth-26;
    const above=goal?goal.y+goal.height/2>y&&y-h>80:y+h>innerHeight-28;
    note.style.transform="translate("+(left?x-w-16:x+18)+"px,"+(above?y-h-16:y+20)+"px)";
  }
  map.addEventListener("pointerleave",()=>peek());
  // Moving an unpressed pointer can only preview a route or building.
  let aimed="";
  const hover=e=>{
    if(!sheet.hidden)return peek();
    peek(e);
    if(placing()){
      if(map.contains(e.target))showSite(e);
      return;
    }
    const army=body.dataset.armed;
    const aim=army?army+"|"+(landing(e)?.dataset.drop||""):"";
    if(aim!==aimed){aimed=aim;if(army)send("aim:"+aim);}
  };
  new MutationObserver(()=>{aimed=""}).observe(body,{attributes:true,attributeFilter:["data-armed"]});
  window.addEventListener("pointermove",e=>{
    if(touches.has(e.pointerId))touches.set(e.pointerId,{x:e.clientX,y:e.clientY});
    if(drag?.type==="pinch")return follow();
    if(!drag)return hover(e);
    if(e.pointerId!==drag.id)return;
    const dx=e.clientX-drag.x,dy=e.clientY-drag.y;
    // A finger never rests quite still.
    if(!moved&&Math.hypot(dx,dy)<(e.pointerType==="touch"?10:5))return;
    cancelHold();moved=true;drag.x=e.clientX;drag.y=e.clientY;
    if(drag.type==="orbit"){
      turn+=dx*.48;tilt+=dy*.28;
      return follow();
    }
    if(drag.type==="site"){
      slide(dx,dy);
      return showSite(e);
    }
    right+=dx;down+=dy;
    if(e.pointerType==="touch")trail.push({x:e.clientX,y:e.clientY,time:performance.now()});
    follow();
  });
  window.addEventListener("pointerup",e=>{
    ripe?.(e);
    cancelHold();touches.delete(e.pointerId);
    if(drag?.type==="pinch"){
      if(touches.size<2)release();
      else{if(scheduled){cancelAnimationFrame(scheduled);scheduled=0}Object.assign(drag,pinch())}
      return;
    }
    if(!drag||e.pointerId!==drag.id)return;
    if(drag.type==="site"){
      if(placing())showSite(e);
      moved=true;
      return release();
    }
    const swiped=drag.type==="pan"&&moved;
    release();
    if(swiped)glide();
  });
  for (const name of ["pointercancel","blur"]) window.addEventListener(name,()=>{cancelHold();touches.clear();release();moved=false;sheet.hidden=true});
  map.addEventListener("wheel",e=>{
    e.preventDefault();const rect=map.getBoundingClientRect();
    send("wheel",e.clientX-rect.left,e.clientY-rect.top,e.deltaY);
    drift();
  },{passive:false});
  // A right click lets go, one thing at a time like Escape: the list of orders, the order in
  // review, then the selection. The native long-press menu stays closed.
  map.addEventListener("contextmenu",e=>{
    e.preventDefault();
    cancelHold();
    if(pointer!=="touch"&&!shut)send("key:Escape");
  });
  document.addEventListener("click",e=>{
    const door=portal&&e.target.closest("[data-portal]")?.dataset.portal;
    if(door==="store")return location.assign(store());
    if(door==="account"){accountMenu();return account.showModal()}
    if(door) {
      el("boost-result").textContent="";
      walletMenu();
      return menu.showModal();
    }
    if(moved&&e.detail){moved=false;return}
    const course=e.target.closest("[data-lesson]");
    if(course)return learn(course.dataset.lesson);
    let action=e.target.closest("[data-action]");
    if(map.contains(e.target)){
      if(placing())return;
      if(firm()&&e.detail){
        // The press was too short. Say what it takes, where something would have answered.
        const key=e.target.closest(".town")||troopsAt(e)||body.dataset.armed?wish(e):null;
        if(key)notify(t(body.dataset.armed?"play.hold_to_order":"play.hold_to_select"));
        return;
      }
      const camp=e.target.closest(TROOPS)?null:troopsAt(e);
      const found=camp?null:building(e);
      scene?.mark(found,true);
      if(found) {
        drawer();
        send("building:"+found.key);
        // A farm or a mine opens its whole province.
        if(narrow.matches&&found.key.startsWith("worksite:"))drawer("province");
        return;
      }
      if(camp)action=camp.querySelector('[data-action^="station:"]')||camp;
    }
    if(e.target.closest("[data-close-orders]")){sheet.hidden=true;return}
    if(action&&!action.disabled){
      const key=action.dataset.action;
      // One list of orders leads to another in the same place.
      if(key.startsWith("orders:")){
        orders(key.slice(7),parseFloat(sheet.style.left)-14,parseFloat(sheet.style.top)+30);
        return;
      }
      if(el("coach").contains(action))return send(key);
      const fromPanel=el("panel").contains(action);
      if(!fromPanel&&!el("dock").contains(action))drawer();
      send(key,...point(e));
      settle(key,fromPanel);
    }
    else if(e.target===el("overlay"))send("key:Escape");
    else if(map.contains(e.target)){drawer();send("deselect")}
  });
} catch(e) {loading.fail();console.error(e);}
