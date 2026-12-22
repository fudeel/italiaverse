// Browser ABI. Rust builds the interface, interprets inputs and owns the camera.
import { startScene } from "./scene.js";
const meshes = new Map();
const el = id => document.getElementById(id);
const utf8 = new TextDecoder(), encoder = new TextEncoder();
let drag=null,moved=false;
let wasm, busy = false, pending, previous = "", timer;
const string = (p,n) => utf8.decode(new Uint8Array(wasm.memory.buffer,p,n));
const portal = location.pathname === "/game/play";
document.body.classList.toggle("live-game",portal);
const campaign = new URLSearchParams(location.search).get("id");
const menu = el("campaign-menu");
let wallet, balance = 0;
const nonce = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), b=>b.toString(16).padStart(2,"0")).join("");
// Only the isolated simulator uses a local browser token.
const player = portal ? null : (() => {
  const key = "italiaversalis-player";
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
function notify(text) {
  el("toast").textContent = text;
  clearTimeout(timer);
  timer = setTimeout(()=>el("toast").textContent="",3800);
}
async function request(body, boost) {
  if (busy) {
    if (boost) return false;
    if (body && !pending) pending = body;
    else if (body) notify("Please wait for the current request.");
    return;
  }
  busy = true;
  try {
    const response = portal ? await fetch(boost?"/api/spend":body?"/api/order":"/api/state", {
      method:"POST",headers:{"Content-Type":"application/json"},
      body: JSON.stringify({id:campaign,command:body?JSON.parse(body):undefined,...boost})
    }) : await fetch(body?"/api/command":"/api/game",body?{method:"POST",body,headers:{"Content-Type":"application/json","X-Player":player}}:{headers:{"X-Player":player}});
    let result;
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
      balance=data.balance;
    } else result=await response.text();
    // An online game asks a new browser to pick a free region first.
    if (!portal && !body && response.status===401) {
      if (previous!==result) send("lobby:"+result);
      previous = result;
      return;
    }
    if (!response.ok) return notify(result);
    if (!body && !boost && (drag || document.querySelector("button:active, input:active, select:focus"))) return;
    if (body || previous!==result) send((body?"ok:":"state:")+result);
    previous = result;
    if (portal && el("coin-count")) el("coin-count").textContent=balance;
    return true;
  } catch(e) {
    console.error(e);
    if (menu.open) el("boost-result").textContent="Connection interrupted. Check your balance before retrying.";
    else notify("Connection interrupted. Check the game server.");
  }
  finally {
    busy = false;
    if (pending) {
      const next=pending;
      pending=undefined;
      request(next);
    }
  }
}
function walletMenu() {
  el("coin-balance").textContent=balance;
  el("wallet-info").textContent=wallet.mode==="disabled" ? "Payments are unavailable." :
    (wallet.mode==="live"?"":wallet.mode==="local"?"Simulated coins. ":"Stripe test coins. ")+
    "Boosts apply immediately to your region in this campaign. Other players can see them in history.";
  el("buy-coins").href="/game/credits?game="+encodeURIComponent(campaign);
  el("boost-list").replaceChildren();
  for (const boost of wallet.boosts) {
    const button=document.createElement("button");
    const award=boost.tokens ? "+"+boost.tokens+" campaign tokens" : boost.gold ? "+"+boost.gold+" gold" : "+"+boost.power+" influence";
    button.textContent=award+" · "+boost.cost+" coins";
    button.disabled=boost.cost>balance;
    let order;
    button.onclick=async()=>{
      if (!order) {
        el("boost-result").textContent="";
        order={boost:boost.code,nonce:nonce()};
        button.textContent="Confirm "+award+" for "+boost.cost+" coins";
        el("boost-list").replaceChildren(button);
        const cancel=document.createElement("button");
        cancel.textContent="Cancel";
        cancel.onclick=walletMenu;
        el("boost-list").append(cancel);
        return;
      }
      button.disabled=true;
      if (await request(undefined,order)) {
        el("boost-result").textContent=award+" added to your region.";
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

    const offsets = Array.from(node.querySelectorAll("[data-scroll]"), e=>[e.id,e.scrollTop,e.scrollLeft]);
    // Preserve unsent quantities and text across server clock updates.
    const drafts = new Map(Array.from(node.querySelectorAll("form.operations"), f=>[f.id,new FormData(f)]));
    const focused = active.form?.classList.contains("operations") && node.contains(active) ? [active.form.id,active.name,active.selectionStart] : null;
    // Ease between the server's last two positions. Pausing and changing the camera snap to the map.
    const camera=node.id==="movement" && el("atlas").getAttribute("viewBox")+el("plane").getAttribute("transform");
    const moving="[data-vehicle],[data-travel]";
    const identity=e=>e.dataset.vehicle||e.dataset.travel;
    const rigs=camera && camera===node._camera && !matchMedia("(prefers-reduced-motion: reduce)").matches
      ? new Map(Array.from(node.querySelectorAll(moving),e=>[identity(e),e.getAttribute("transform")])) : null;
    if(camera)node._camera=camera;
    node.innerHTML=markup;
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
      for(const input of f.elements) if(input.name && input.type!=="hidden" && draft.has(input.name)){
        input.value=draft.get(input.name);
        if(input.type==="number"&&input.max&&Number(input.value)>Number(input.max))input.value=input.max;
      }
    }
    if(focused) {
      const input=el(focused[0])?.elements.namedItem(focused[1]);
      input?.focus({preventScroll:true});
      if(input && focused[2]!=null)input.setSelectionRange(focused[2],focused[2]);
    }
    if(field) node.querySelector('[data-live="'+CSS.escape(field)+'"]')?.focus({preventScroll:true});
    if(action) node.querySelector(`button[data-action="${CSS.escape(action)}"]`)?.focus({preventScroll:true});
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
    if(!campaign) location.replace("/game");
    el("leave-menu").onclick=()=>menu.close();
    menu.onclick=e=>{if(e.target===menu)menu.close()};
  }
  const [module,geo,catalog]=await Promise.all([WebAssembly.instantiateStreaming(fetch("/game.wasm"),{host}),fetch("/api/map").then(r=>r.text()),fetch("/catalog.json",{cache:"no-store"}).then(r=>r.text())]);
  wasm=module.instance.exports;
  const resize=()=>send("resize",el("stage").clientWidth,el("stage").clientHeight);
  send("catalog:"+catalog);send("geo:"+geo); if(portal)send("portal"); resize();
  await request();
  startScene(meshes);
  el("load").remove();
  // Avoid replacing a pressed button before its click event is delivered.
  setInterval(()=>{if(!document.hidden && !drag && !menu.open && !document.querySelector("button:active,input:active")) request();},400);
  new ResizeObserver(resize).observe(el("stage"));
  document.addEventListener("submit",e=>{
    e.preventDefault();
    send("form:"+JSON.stringify(Object.fromEntries(new FormData(e.target))));
  });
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
  const wheel=el("radial"),body=document.body;
  const toggles={tools:"tools-toggle",players:"players-toggle",province:"region-toggle"};
  function drawer(next=""){
    for(const [key,control] of Object.entries(toggles)){
      const open=key===next;
      el(control).setAttribute("aria-expanded",String(open));
      body.classList.toggle(key+"-open",open);
    }
    wheel.hidden=true;
  }
  for(const [key,control] of Object.entries(toggles)){
    el(control).onclick=()=>drawer(body.classList.contains(key+"-open")?"":key);
  }
  el("panel-close").onclick=()=>{drawer();send("deselect")};
  narrow.addEventListener("change",()=>drawer());
  document.addEventListener("keydown",e=>{
    if(e.key==="Escape"&&(!wheel.hidden||body.matches(".tools-open,.players-open,.province-open")&&!el("overlay").firstChild)){
      e.preventDefault();if(body.classList.contains("province-open"))send("deselect");drawer();return;
    }
    if(menu.open)return;
    if(e.target.matches("input,select,textarea,summary") && e.key!=="Escape")return;
    if(e.key===" "&&e.target.closest("button")&&e.target.matches(":focus-visible"))return;
    // A focused button answers Enter itself.
    if(e.key==="Enter"&&e.target.closest("button"))return;
    if(e.ctrlKey||e.metaKey||e.altKey)return;
    const key=e.key.length===1?e.key.toLowerCase():e.key;
    if(e.repeat&&!["+","=","-","q","e"].includes(key))return;
    if(key==="t"&&el("terrain").offsetWidth)return el("terrain").click();
    if(["Escape","Enter"," ","+","=","-","Home","1","2","3","4","a","b","d","f","g","h","n","l","v","w","?","q","e","r"].includes(key)){e.preventDefault();send("key:"+key);}
  });
  const map=el("map"),stage=el("stage"),ghost=el("dragghost"),box=el("box");
  el("terrain").addEventListener("click",()=>{
    const natural=stage.dataset.natural!=="true";
    stage.dataset.natural=natural;
    el("terrain").setAttribute("aria-pressed",natural);
  });
  const orient=()=>{
    const pitch=Math.asin(Number(stage.dataset.pitch))*180/Math.PI;
    const angle=Math.round((360-Number(stage.dataset.bearing))%360)%360;
    el("orientation").textContent=angle+"° · "+Math.round(pitch)+"° tilt";
  };
  new MutationObserver(orient).observe(stage,{attributes:true,attributeFilter:["data-bearing","data-pitch"]});
  orient();
  const point=e=>{
    const rect=map.getBoundingClientRect();
    return [(e.clientX-rect.left)*100/rect.width,(e.clientY-rect.top)*100/rect.height];
  };
  const landing=e=>document.elementFromPoint(e.clientX,e.clientY)?.closest("[data-drop]");
  const touches=new Map();
  const ring=el("hold-progress");
  let hold,hoverTarget="",hoverX=0,hoverY=0;
  const cancelHold=()=>{clearTimeout(hold);ring.setAttribute("hidden","");hoverTarget=""};
  function orders(target,x,y){
    cancelHold();
    if(!target)return;
    drawer();
    send("radial:"+target);
    if(!wheel.firstChild)return;
    const clamp=(v,lo,hi)=>Math.max(lo,Math.min(v,hi));
    wheel.style.left=clamp(x,120,innerWidth-120)+"px";
    wheel.style.top=clamp(y,116,innerHeight-172)+"px";
    wheel.hidden=false;
  }
  function startHold(e,target,press){
    if(!target || !wheel.hidden || el("overlay").firstChild || menu.open)return;
    const x=e.clientX,y=e.clientY;
    cancelHold();
    hoverTarget=target;hoverX=x;hoverY=y;
    ring.style.left=x+"px";ring.style.top=y+"px";
    const delay=press?480:700;
    ring.removeAttribute("hidden");
    ring.getAnimations({subtree:true}).forEach(a=>a.cancel());
    ring.querySelector("circle").animate([{strokeDashoffset:100},{strokeDashoffset:0}],{duration:delay,fill:"forwards"});
    hold=setTimeout(()=>{
      if(press){
        if(!drag||moved)return cancelHold();
        moved=true;release();
      }
      orders(target,x,y);
    },delay);
  }
  map.addEventListener("pointerleave",()=>{if(!drag)cancelHold()});
  function pinch(){
    const [a,b]=touches.values(),rect=map.getBoundingClientRect();
    return {x:(a.x+b.x)*.5-rect.left,y:(a.y+b.y)*.5-rect.top,
      distance:Math.max(8,Math.hypot(b.x-a.x,b.y-a.y))};
  }
  // Orbit can regenerate all city labels. Coalesce high-rate pointer input.
  let turn=0,tilt=0,scheduled=0;
  function orbitFrame(){
    scheduled=0;
    if(turn||tilt)send("orbit",turn,tilt);
    turn=tilt=0;
  }
  function release(){
    if(scheduled){cancelAnimationFrame(scheduled);orbitFrame()}
    if(drag?.aim)send("aim:");
    drag=null;
    delete stage.dataset.orbit;
    ghost.style.display=box.style.display="none";
    document.querySelectorAll(".landing").forEach(n=>n.classList.remove("landing"));
  }
  document.addEventListener("pointerdown",e=>{
    cancelHold();
    if(!wheel.hidden&&!wheel.contains(e.target))wheel.hidden=true;
    if(!e.target.closest("#launch,#ribbon,.map-toggle")&&body.matches(".players-open,.tools-open"))drawer();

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
    moved=false;
    const token=e.target.closest("[data-drag]");
    if(!stage.contains(e.target)&&!token)return;
    if(orbit){e.preventDefault();stage.dataset.orbit="true"}
    const type=orbit?"orbit":token&&!token.disabled?token.dataset.drag:map.contains(e.target)?"pan":null;
    if(type)drag={type,x:e.clientX,y:e.clientY,startX:e.clientX,startY:e.clientY,id:e.pointerId};
    if(type&&!orbit&&map.contains(e.target)&&touches.size<2){
      startHold(e,e.target.closest("[data-drop]")?.dataset.drop,true);
    }
  });
  // A selected army previews the road to the province under the pointer.
  let aimed="";
  const hover=e=>{
    const army=document.body.dataset.armed;
    const aim=army?e.target.closest?.("[data-drop^='pick:']")?.dataset.drop||"":"";
    if(aim!==aimed){aimed=aim;if(army)send("aim:"+army+"|"+aim);}
  };
  window.addEventListener("pointermove",e=>{
    if(touches.has(e.pointerId))touches.set(e.pointerId,{x:e.clientX,y:e.clientY});
    if(drag?.type==="pinch"){
      const next=pinch();
      send("pan",next.x-drag.x,next.y-drag.y);
      send("pinch",next.x,next.y,next.distance/drag.distance);
      Object.assign(drag,next);
      return;
    }
    if(!drag){
      if(e.pointerType==="mouse" && wheel.hidden){
        const target=map.contains(e.target)&&e.target.closest("[data-drop]")?.dataset.drop;
        if(!target)cancelHold();
        else if(target!==hoverTarget||Math.hypot(e.clientX-hoverX,e.clientY-hoverY)>6)startHold(e,target,false);
      }
      return hover(e);
    }
    if(e.pointerId!==drag.id)return;
    const dx=e.clientX-drag.x,dy=e.clientY-drag.y;
    if(!moved&&Math.hypot(dx,dy)<5)return;
    cancelHold();moved=true;drag.x=e.clientX;drag.y=e.clientY;
    if(drag.type==="orbit"){
      turn+=dx*.48;tilt+=dy*.28;
      if(!scheduled)scheduled=requestAnimationFrame(orbitFrame);
      return;
    }
    if(drag.type==="pan")return send("pan",dx,dy);
    const workers=/^(group|hands)/.test(drag.type);
    ghost.textContent=workers?"Send workers":"Send troops";
    ghost.style.cssText="display:block;left:"+(e.clientX+12)+"px;top:"+(e.clientY+12)+"px";
    const target=landing(e);
    document.querySelectorAll(".landing").forEach(n=>{if(n!==target)n.classList.remove("landing")});
    target?.classList.add("landing");
    // Troops preview the best permitted road to the province under the pointer.
    if(/^(soldiers|unit|posted)/.test(drag.type)){
      const aim=target?.dataset.drop||"";
      if(aim!==drag.aim){drag.aim=aim;send("aim:"+drag.type+"|"+aim);}
    }
  });
  window.addEventListener("pointerup",e=>{
    cancelHold();touches.delete(e.pointerId);
    if(drag?.type==="pinch"){
      if(touches.size<2)release();
      else Object.assign(drag,pinch());
      return;
    }
    if(!drag||e.pointerId!==drag.id)return;
    if(moved&&drag.type!=="pan"&&drag.type!=="orbit"){
      const dest=landing(e);
      if(dest)send("drop:"+drag.type+"|"+dest.dataset.drop,...point(e));
      else notify("Drop on a province or a work site.");
    }
    release();
  });
  for (const name of ["pointercancel","blur"]) window.addEventListener(name,()=>{cancelHold();touches.clear();release();moved=false;wheel.hidden=true});
  map.addEventListener("wheel",e=>{
    e.preventDefault();const rect=map.getBoundingClientRect();
    send("wheel",e.clientX-rect.left,e.clientY-rect.top,e.deltaY);
  },{passive:false});
  stage.addEventListener("contextmenu",e=>{
    if(!map.contains(e.target))return;
    if(e.pointerType==="touch"||touches.size){e.preventDefault();return;}
    e.preventDefault();
    const dest=landing(e);
    if(dest)orders(dest.dataset.drop,e.clientX,e.clientY);
  });
  document.addEventListener("click",e=>{
    if (portal && e.target.closest("[data-portal]")) {
      el("boost-result").textContent="";
      walletMenu();
      menu.showModal();
      return;
    }
    if(moved&&e.detail){moved=false;return}
    const action=e.target.closest("[data-action]");
    if(e.target.closest("[data-close-wheel]")){wheel.hidden=true;return}
    if(action&&!action.disabled){
      const key=action.dataset.action;
      const fromPanel=el("panel").contains(action);
      if(fromPanel && key.startsWith("mode:") && key.slice(5)===body.dataset.mode)return;

      if(!fromPanel)drawer();
      send(key,...point(e));
      if(narrow.matches){
        if(body.dataset.inspector!=="open")drawer();
        else if(el("overlay").firstChild||key==="whole"||key.startsWith("soldiers:")||key.startsWith("portion:")||fromPanel&&key.startsWith("go:")) drawer();
        else if(/^(home$|pick:|node:|inspect-node:|quick:|marketplace|go:|track:|guard:|plot:|campgo|hands:|services:|develop:)/.test(key))drawer("province");
      }
    }
    else if(e.target===el("overlay"))send("key:Escape");
    else if(map.contains(e.target)){drawer();send("deselect")}
  });
} catch(e) {el("load").textContent="Unable to load the campaign. Restart the Rust server and reload.";console.error(e);}
