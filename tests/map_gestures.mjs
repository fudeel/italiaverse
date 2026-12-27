// Exercise the pointer handlers with a deterministic clock and a projected SVG marker.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const nodes = new Map(), timers = new Map(), sent = [], moves = [];
let frames = [], clock = 0;
const frame = () => { const now=frames; frames=[]; clock+=16; now.forEach(fn=>fn(clock)) };
function el(id) {
  if (!nodes.has(id)) nodes.set(id, {
    dataset: {}, style: {}, hidden: true, listeners: {}, observers: {},
    classList: { contains: () => false, remove(){}, toggle(){}, add(){} },
    addEventListener(name, fn) { this.listeners[name]=fn },
    contains(target) { return target===this || target?.onMap && (id==="map" || id==="stage") },
    setAttribute(key) { this[key]=true }, removeAttribute(key) { this[key]=false },
    matches: () => false, closest: () => null, getAnimations: () => [],
    offsetWidth: 330, offsetHeight: 260,
    querySelector: () => ({animate(){},focus(){},textContent:"Junction",getBoundingClientRect:()=>({x:0,y:0,width:20,height:20})}),
    querySelectorAll: () => [],
    getBoundingClientRect: () => ({left:0,top:0,width:400,height:400}),
  });
  return nodes.get(id);
}
const document=el("document"), window=el("window"), body=el("game"), sheet=el("orders");
const land=el("land"), ring=el("hold-progress"), labels=el("labels");
land.onMap=true;
land.dataset.drop=land.dataset.action="pick:7";
land.closest=k=>["[data-action]","[data-drop]"].includes(k)?land:null;
document.elementFromPoint=()=>land;
const marker = (id,x,valid) => ({
  dataset:{drop:"node:"+id,action:"node:"+id,site:String(valid)},
  transform:{baseVal:{getItem:()=>({matrix:{e:x,f:90}})}},
  querySelector:()=>({textContent:"site "+id}),
  classList:{add(){},remove(){}},
});
labels.querySelectorAll=()=>[marker(1,111,false),marker(2,100,true)];
labels.getScreenCTM=()=>({dx:100,dy:110});
// A stand-in for the 3D scene. It finds one well and some fields.
let spot=null;
const marks=[], scene={ locate:()=>spot, extent:()=>null, mark:(found,pin)=>marks.push([found?.key,!!pin]) };
const code=readFileSync(new URL("../web/bridge.js",import.meta.url),"utf8");
runInNewContext(code.slice(code.indexOf('  const map=el("map")'),code.lastIndexOf('} catch(e) {loading.fail')),{
  el, body, window, document, sheet, scene, view:"3d", raise(){}, portal:false, menu:{}, narrow:{matches:false}, t:key=>key,
  innerWidth:400, innerHeight:400, drag:null, moved:false, drawer(){},
  setTimeout(fn,delay){ timers.set(fn,delay); return fn },
  clearTimeout(fn){ timers.delete(fn) },
  requestAnimationFrame(fn){ frames.push(fn); return fn },
  cancelAnimationFrame(fn){ frames=frames.filter(f=>f!==fn) },
  matchMedia:()=>({matches:false}), performance:{now:()=>clock}, adrift:false,
  send(key,...at){ moves.push([key,...at]); sent.push(key); if(key.startsWith("orders:"))sheet.firstChild=true },
  DOMPoint:class {
    constructor(x,y){this.x=x;this.y=y}
    matrixTransform(m){return {x:this.x+m.dx,y:this.y+m.dy}}
  },
  MutationObserver:class {
    constructor(fn){this.fn=fn}
    observe(node,options){node.observers[options.attributeFilter?.[0]??"children"]=this.fn}
  }
});
function pointer(type,x=200,pointerType="mouse") {
  const event={clientX:x,clientY:200,pointerId:1,button:0,pointerType,target:land,detail:1};
  (window.listeners[type]??document.listeners[type])(event);
}
for (const device of ["touch","mouse"]) {
  pointer("pointermove",150,device);
  assert.equal(timers.size,0);
  assert.equal(ring.hidden,true);
  body.dataset.armed="";
  pointer("pointerdown",150,device);
  assert.equal(ring.hidden,true);
  assert.equal(timers.size,0);
  pointer("pointerup",150,device);
  body.dataset.armed="soldiers:5";
  pointer("pointerdown",150,device);
  assert.equal(ring.hidden,false);
  pointer("pointerup",150,device);
  assert.equal(ring.hidden,true);
  assert.equal(timers.size,0);
  pointer("pointerdown",150,device);
  pointer("pointermove",165,device);
  assert.equal(timers.size,0);
  pointer("pointerup",165,device);
  assert.equal(sent.filter(s=>s.startsWith("orders:")).length,0);
  pointer("pointerdown",150,device);
  const [[fire,delay]] = timers;
  assert.equal(delay,480);
  fire();
  pointer("pointerup",150,device);
  pointer("click",150,device);
  assert.equal(sent.pop(),"orders:pick:7");
  assert.equal(sheet.hidden,false);
  sheet.hidden=true;
  body.dataset.armed="";
  land.dataset.drop="node:42";
  land.dataset.orders="false";
  pointer("pointerdown",150,device);
  assert.equal(timers.size,0);
  pointer("pointerup",150,device);
  land.dataset.orders="true";
  pointer("pointerdown",150,device);
  assert.equal(timers.size,1);
  [...timers.keys()][0]();
  pointer("pointerup",150,device);
  assert.equal(sent.pop(),"orders:node:42");
  sheet.hidden=true;
  land.dataset.drop="pick:7";
  delete land.dataset.orders;
}
body.dataset.placement="warehouse";
body.observers["data-placement"]();
const ghost=el("site-ghost"), tip=el("place-tip");
assert.equal(tip.textContent,"play.hold_highlighted_intersection");
pointer("pointermove",211);
assert.equal(ghost.style.transform,"translate(200px,200px)");
assert.equal(tip.textContent,"play.hold_to_build");
pointer("pointermove",245);
assert.equal(ghost.style.transform,"translate(245px,200px)");
// Only a long press puts the building there. A finger finds the intersection from further away.
for (const [device,x] of [["mouse",211],["touch",239]]) {
  sent.length=0;
  pointer("pointerdown",x,device);
  assert.equal(ring.hidden,false);
  pointer("pointerup",x,device);
  pointer("click",x,device);
  assert.equal(timers.size,0);
  pointer("pointerdown",x,device);
  pointer("pointermove",x+9,device);
  pointer("pointerup",x+9,device);
  assert.equal(timers.size,0);
  assert.ok(!sent.some(key=>key.startsWith("place-at:")));
  pointer("pointerdown",x,device);
  const [[build,delay]]=timers;
  assert.equal(delay,480);
  timers.delete(build);
  build();
  assert.equal(ring.hidden,true);
  pointer("pointerup",x,device);
  pointer("click",x,device);
  assert.equal(sent.pop(),"place-at:2");
}
// Away from the highlighted intersections there is nothing to hold.
pointer("pointerdown",300);
assert.equal(timers.size,0);
pointer("pointerup",300);
pointer("click",300);
frames=[];
sent.length=0;
body.dataset.placement="";
body.observers["data-placement"]();
body.dataset.armed="soldiers:5";
pointer("pointermove",197);
assert.equal(sent.pop(),"aim:soldiers:5|node:2");
pointer("pointerdown",197);
pointer("pointerup",197);
pointer("click",197);
assert.equal(sent.pop(),"node:2");
pointer("pointermove",150);
assert.equal(sent.pop(),"aim:soldiers:5|pick:7");
assert.equal(timers.size,0);
// A right click commands the selection. A long press on a touch screen does not.
const menu=()=>el("map").listeners.contextmenu({preventDefault(){},clientX:197,clientY:200,target:land});
body.dataset.inspector="units";
menu();
assert.equal(sent.pop(),"command:node:2");
pointer("pointerdown",150,"touch");
pointer("pointerup",150,"touch");
const before=sent.length;
menu();
assert.equal(sent.length,before);
// A marching column can be dragged to another place.
body.dataset.armed="column:9";
land.closest=k=>k==="[data-drag]"?{dataset:{drag:"column:9"}}:["[data-action]","[data-drop]"].includes(k)?land:null;
pointer("pointerdown",150);
pointer("pointermove",197);
assert.equal(sent.pop(),"aim:column:9|node:2");
pointer("pointerup",197);
assert.ok(sent.includes("drop:column:9|node:2"));
// Troops under the pointer say where they are going, once for each marker.
body.dataset.armed="";
const lit=new Set(), glow={add:c=>lit.add(c),remove:c=>lit.delete(c)};
const column={dataset:{peek:"column:9"},classList:glow};
land.closest=k=>k==="[data-peek]"?column:["[data-action]","[data-drop]"].includes(k)?land:null;
sent.length=0;
pointer("pointermove",150);
pointer("pointermove",152);
assert.deepEqual(sent,["peek:column:9"]);
// Whatever a click would select is lit, not only troops.
assert.ok(lit.has("near"));
el("map").listeners.pointerleave();
assert.equal(sent.pop(),"peek:");
assert.ok(!lit.has("near"));
// Buildings of the scene answer in the Economy view only.
land.closest=k=>["[data-action]","[data-drop]","#provinces [data-action]"].includes(k)?land:null;
land.querySelector=()=>null;
const click=()=>{pointer("pointerdown",150);pointer("pointerup",150);pointer("click",150)};
for (const [mode,key,reply] of [["1","worksite:3","worksite:3"],["1","farms","farms:7"],["0","worksite:3",null],["3","worksite:3",null]]) {
  body.dataset.mode=mode;
  spot={key};
  sent.length=marks.length=0;
  pointer("pointermove",150);
  click();
  if(reply) {
    assert.ok(sent.includes("peek:"+reply));
    assert.equal(sent.pop(),"building:"+reply);
    assert.deepEqual(marks.at(-1),[reply,true]);
  } else assert.equal(sent.pop(),"pick:7");
}
// Troops light up a little before the pointer reaches them, and a click there selects them.
body.dataset.mode="3";
spot=null;
const camp={
  dataset:{peek:"army:5",action:"soldiers:5",drag:"soldiers:5"}, isConnected:true,
  classList:glow,
  matches:k=>k==="[data-drag]", querySelector:()=>null,
  getBoundingClientRect:()=>({left:300,top:150,right:350,bottom:210}),
};
document.querySelectorAll=k=>k.includes("army:")?[camp]:[];
el("labels").observers.children();
for (const [x,near] of [[270,false],[288,true],[320,true],[362,true],[380,false]]) {
  pointer("pointermove",x);
  assert.equal(lit.has("near"),near,"troops at "+x);
}
const press=x=>{sent.length=0;pointer("pointerdown",x);pointer("pointerup",x);pointer("click",x);return sent.at(-1)};
assert.equal(press(288),"soldiers:5");
assert.equal(press(270),"pick:7");
// The orders of a place stay until somebody presses beside them. That press does nothing else.
body.dataset.armed="soldiers:9";
pointer("pointerdown",150);
[...timers.keys()][0]();
pointer("pointerup",150);
pointer("click",150);
assert.equal(sheet.hidden,false);
sent.length=0;
pointer("pointerdown",150);
assert.equal(sheet.hidden,true);
assert.equal(timers.size,0);
pointer("pointerup",150);
pointer("click",150);
assert.deepEqual(sent.filter(s=>!/^(aim|peek):/.test(s)),[]);
body.dataset.armed="";
// The picture of a city lets the troops before it through. Its name does not.
const city={matches:()=>false};
land.closest=k=>k===".town"?city:["[data-action]","[data-drop]"].includes(k)?land:null;
land.matches=k=>k.includes(".model");
assert.equal(press(320),"soldiers:5");
assert.equal(press(285),"pick:7");
land.matches=()=>false;
assert.equal(press(320),"pick:7");
// Troops that are already selected march to the place under the pointer.
land.closest=k=>["[data-action]","[data-drop]"].includes(k)?land:null;
body.dataset.armed="soldiers:9";
assert.equal(press(320),"pick:7");
pointer("pointermove",320);
assert.equal(lit.has("near"),false);
body.dataset.armed="";
// The map moves once per frame, however often the pointer reports.
const steps=()=>moves.filter(([key])=>["pan","pinch","rest"].includes(key));
const swipe=(from,to,wait=10)=>{
  moves.length=0;
  pointer("pointerdown",from,"touch");
  for(let k=1;k<=6;k++){clock+=wait;pointer("pointermove",from+(to-from)*k/6,"touch")}
};
el("stage").dataset.tilt="true";
swipe(200,260);
assert.deepEqual(steps(),[]);
frame();
assert.deepEqual(steps(),[["pan",60,0]]);
pointer("pointerup",260,"touch");
assert.deepEqual([frames.length,timers.size],[0,0]);
// The flat map runs on after a swipe, slower and slower, and is drawn again once it stands.
el("stage").dataset.tilt="false";
swipe(200,260);
pointer("pointerup",260,"touch");
for(let k=0;frames.length;k++){assert.ok(k<200,"The map never stops");frame()}
const way=steps().slice(1).map(([,x])=>x);
assert.ok(way.length>20&&way.every((x,k)=>x>=0&&(k<2||x<=way[k-1])),"A smooth end");
assert.deepEqual([...timers.values()],[140]);
const draw=()=>{const [fn]=timers.keys();timers.delete(fn);fn()};
draw();
assert.deepEqual(steps().at(-1),["rest"]);
assert.equal(timers.size,0);
pointer("click",260,"touch");
// A touch catches it and does nothing else.
swipe(200,260);
pointer("pointerup",260,"touch");
frame();frame();
pointer("click",260,"touch");
sent.length=0;
pointer("pointerdown",150,"touch");
assert.equal(frames.length,0);
pointer("pointerup",150,"touch");
pointer("click",150,"touch");
assert.ok(!sent.some(key=>/^(pick|deselect)/.test(key)),"The touch that stops the map is not a click");
draw();
// A finger that rests before it leaves lets the map stay where it is.
swipe(200,260);
clock+=200;
pointer("pointerup",260,"touch");
assert.equal(frames.length,0);
draw();
pointer("click",260,"touch");
console.log("Hold, orders of a place, pan cancellation, placement, troop snapping, right click, column drag, buildings and nearby troops passed.");
