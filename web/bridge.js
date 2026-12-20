// Browser ABI only. Rust builds the interface, interprets inputs and owns the camera.
const el = id => document.getElementById(id);
const utf8 = new TextDecoder(), encoder = new TextEncoder();
let drag=null,moved=false;
let wasm, busy = false, pending, previous = "", timer;
const string = (p,n) => utf8.decode(new Uint8Array(wasm.memory.buffer,p,n));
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
async function request(body) {
  if (busy) {
    if (body && !pending) pending = body;
    else if (body) notify("Please wait for the current request.");
    return;
  }
  busy = true;
  try {
    const response = await fetch(body?"/api/command":"/api/game",body?{method:"POST",body,headers:{"Content-Type":"application/json"}}:{});
    const result = await response.text();
    if (!response.ok) return notify(result);
    if (!body && (drag || document.querySelector("button:active, #panel input:active"))) return;
    if (body || previous!==result) send((body?"ok:":"state:")+result);
    previous = result;
  } catch(e) { console.error(e); notify("Connection interrupted. Check the local game server."); }
  finally {
    busy = false;
    if (pending) {
      const next=pending;
      pending=undefined;
      request(next);
    }
  }
}
const host = {
  html(p,n,q,m) {
    const node=el(string(p,n));
    if(!node)return;
    const markup=string(q,m);
    if(node._html===markup&&!['panel','overlay'].includes(node.id))return;
    node._html=markup;
    if(node.id==="overlay" && m && !node.firstChild) el("toast").textContent="";
    const top=node.scrollTop;
    // Keep keyboard focus in the camp while timers and resource totals refresh.
    const active=document.activeElement;
    const field=node.contains(active) && active.dataset.live;
    const action=node.contains(active) && active.dataset.action;
    const offsets = Array.from(node.querySelectorAll("[data-scroll]"), e=>[e.id,e.scrollTop,e.scrollLeft]);
    const old=node.id==="field"&&node.querySelector("[data-town]")&&Array.from(node.querySelectorAll(".resource,.posted"));
    // Ease between the server's last two positions. Pausing and changing the camera snap to the map.
    const rigs=node.id==="movement" && !matchMedia("(prefers-reduced-motion: reduce)").matches
      ? new Map(Array.from(node.querySelectorAll("[data-vehicle]"),e=>[e.dataset.vehicle,e.getAttribute("transform")])) : null;
    node.innerHTML=markup;
    if(rigs?.size) for(const unit of node.querySelectorAll('[data-vehicle][data-running="true"]')){
      const from=rigs.get(unit.dataset.vehicle),to=unit.getAttribute("transform");
      if(!from||from===to)continue;
      const coords=t=>t.slice(10,-1).split(" ").map(Number);
      const [x,y]=coords(from),[u,v]=coords(to);
      if(Math.hypot(u-x,v-y)<45)
        unit.animate([{transform:"translate("+x+"px,"+y+"px)"},{transform:"translate("+u+"px,"+v+"px)"}],{duration:390,easing:"linear"});
    }
    if(old && node.querySelector("[data-town]") && old[0]?.parentNode.querySelector("[data-town]").dataset.town===node.querySelector("[data-town]").dataset.town && !matchMedia("(prefers-reduced-motion: reduce)").matches){
      const sites=Array.from(node.querySelectorAll(".resource"));
      const from=sites.findIndex((n,i)=>+n.dataset.count < +old[i].dataset.count);
      const to=sites.findIndex((n,i)=>+n.dataset.count > +old[i].dataset.count);
      const walk=(a,b,actor)=>{
        const x=a.offsetLeft-b.offsetLeft,y=a.offsetTop-b.offsetTop;
        actor?.animate([{translate:x+"px "+y+"px"},{translate:(x/2)+"px "+(y/2-14)+"px"},{translate:"0px 0px"}],{duration:540,easing:"ease-in-out"});
      };
      if(from>=0&&to>=0)walk(sites[from],sites[to],sites[to].querySelector(".mini:last-of-type"));
      const post=node.querySelector(".posted"),previous=old.find(n=>n.matches(".posted"));
      if(post && (!previous||post.style.cssText!==previous.style.cssText)) {
        const source=previous?{offsetLeft:parseFloat(previous.style.left)*post.parentNode.clientWidth/100,offsetTop:parseFloat(previous.style.top)*post.parentNode.clientHeight/100}:node.querySelector(".squad");
        if(source)walk(source,post,post);
      }
    }
    if(field) node.querySelector('[data-live="'+CSS.escape(field)+'"]')?.focus({preventScroll:true});
    if(action) node.querySelector(`button[data-action="${CSS.escape(action)}"]`)?.focus({preventScroll:true});
    for (const [name,y,x] of offsets) el(name)?.scrollTo(x,y);
    node.scrollTop=top;
  },
  attr(p,n,q,m,v,k) { el(string(p,n)).setAttribute(string(q,m),string(v,k)); },
  post(p,n) { request(string(p,n)); },
  alert(p,n) { notify(string(p,n)); }
};
try {
  const [module,geo]=await Promise.all([WebAssembly.instantiateStreaming(fetch("/game.wasm"),{host}),fetch("/api/map").then(r=>r.text())]);
  wasm=module.instance.exports;
  const resize=()=>send("resize",el("stage").clientWidth,el("stage").clientHeight);
  send("geo:"+geo); resize();
  await request();
  el("load").remove();
  // Avoid replacing a pressed button before its click event is delivered.
  setInterval(()=>{if(!document.hidden && !drag && !document.querySelector("button:active,#panel input:active")) request();},400);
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
    if(e.target.dataset.live)send(e.target.dataset.live+":"+e.target.value);
    if(e.target.dataset.group){
      const f=e.target.form;
      send(e.target.dataset.group+":"+JSON.stringify(Array.from(f.querySelectorAll("[data-group]"),field=>Number(field.value))));
    }
  });
  document.addEventListener("change",e=>{if(e.target.dataset.change) send(e.target.dataset.change+":"+e.target.value);});
  document.addEventListener("keydown",e=>{
    if(e.target.matches("input,select,textarea,summary") && e.key!=="Escape")return;
    if(e.key===" "&&e.target.closest("button")&&e.target.matches(":focus-visible"))return;
    // A focused button answers Enter itself.
    if(e.key==="Enter"&&e.target.closest("button"))return;
    if(e.ctrlKey||e.metaKey||e.altKey)return;
    const key=e.key.length===1?e.key.toLowerCase():e.key;
    if(e.repeat&&!["+","=","-"].includes(key))return;
    if(["Escape","Enter"," ","+","=","-","Home","1","2","3","4","a","f","h","n","l","?"].includes(key)){e.preventDefault();send("key:"+key);}
  });
  const map=el("map"),stage=el("stage"),ghost=el("dragghost"),box=el("box");
  const point=e=>{
    const rect=(el("ground")||map).getBoundingClientRect();
    return [(e.clientX-rect.left)*100/rect.width,(e.clientY-rect.top)*100/rect.height];
  };
  const landing=e=>document.elementFromPoint(e.clientX,e.clientY)?.closest("[data-drop]");
  function release(){
    if(drag?.aim)send("aim:");
    drag=null;
    ghost.style.display=box.style.display="none";
    document.querySelectorAll(".landing").forEach(n=>n.classList.remove("landing"));
  }
  document.addEventListener("pointerdown",e=>{
    if(drag||e.button!==0)return;
    moved=false;
    const token=e.target.closest("[data-drag]");
    const ground=e.target.closest("#ground");
    if(!stage.contains(e.target)&&!token)return;
    const type=token&&!token.disabled?token.dataset.drag:map.contains(e.target)?"pan":ground&&e.target===ground?"box":null;
    if(type)drag={type,x:e.clientX,y:e.clientY,startX:e.clientX,startY:e.clientY,id:e.pointerId};
  });
  const bounds=e=>({x:Math.min(drag.startX,e.clientX),y:Math.min(drag.startY,e.clientY),w:Math.abs(drag.startX-e.clientX),h:Math.abs(drag.startY-e.clientY)});
  // A selected army previews the road to the province under the pointer.
  let aimed="";
  const hover=e=>{
    const army=document.body.dataset.armed;
    const aim=army?e.target.closest?.("[data-drop^='pick:']")?.dataset.drop||"":"";
    if(aim!==aimed){aimed=aim;if(army)send("aim:"+army+"|"+aim);}
  };
  window.addEventListener("pointermove",e=>{
    if(!drag)return hover(e);
    if(e.pointerId!==drag.id)return;
    const dx=e.clientX-drag.x,dy=e.clientY-drag.y;
    if(!moved&&Math.hypot(dx,dy)<5)return;
    moved=true;drag.x=e.clientX;drag.y=e.clientY;
    if(drag.type==="pan")return send("pan",dx,dy);
    if(drag.type==="box"){
      const {x,y,w,h}=bounds(e);
      box.style.cssText="display:block;left:"+x+"px;top:"+y+"px;width:"+w+"px;height:"+h+"px";return;
    }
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
    if(!drag||e.pointerId!==drag.id)return;
    if(moved&&drag.type==="box"){
      const {x,y,w,h}=bounds(e);let mask=0;
      for(const token of document.querySelectorAll(".squad")){
        const r=token.getBoundingClientRect();
        if(x<r.right&&x+w>r.left&&y<r.bottom&&y+h>r.top)mask|=1<<Number(token.dataset.action.split(":")[1]);
      }
      if(mask)send("box:"+mask);
    }else if(moved&&drag.type!=="pan"){
      const dest=landing(e);
      if(dest)send("drop:"+drag.type+"|"+dest.dataset.drop,...point(e));
      else notify("Drop on a province or a work site.");
    }
    release();
  });
  for (const name of ["pointercancel","blur"]) window.addEventListener(name,()=>{release();moved=false});
  map.addEventListener("wheel",e=>{
    e.preventDefault();const rect=map.getBoundingClientRect();
    send("wheel",e.clientX-rect.left,e.clientY-rect.top,e.deltaY);
  },{passive:false});
  stage.addEventListener("contextmenu",e=>{
    if(document.body.dataset.mode!=="3")return;
    e.preventDefault();
    const dest=landing(e);
    if(dest)send(dest.dataset.drop,...point(e));
  });
  document.addEventListener("click",e=>{
    if(moved&&e.detail){moved=false;return}
    const action=e.target.closest("[data-action]");
    if(action&&!action.disabled)send(action.dataset.action,...point(e));
    else if(e.target===el("overlay"))send("key:Escape");
  });
} catch(e) {el("load").textContent="Unable to load the campaign. Restart the Rust server and reload.";console.error(e);}
