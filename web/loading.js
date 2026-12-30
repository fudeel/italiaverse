// The loading screen of the game: what is going on now, and how far it is. The page itself stands
// still for seconds while it draws Italy and builds the 3D world. So everything that moves here is
// a CSS animation of `transform` or `opacity`, which the browser goes on with meanwhile.
import {t} from "./text.js";
const load=document.getElementById("load"),bar=load.querySelector("i");
const [text,place]=load.querySelectorAll("p span"),retry=load.querySelector("button");
retry.onclick=()=>location.reload();

// The bar goes to a part of its length from 0 to 1 and slows down on the way there.
function fill(part,time) {
  bar.style.transitionDuration=time+"ms";
  bar.style.transform="scaleX("+part+")";
}
// Give the browser the time to show a change before the page is busy.
const shown=()=>new Promise(done=>{
  requestAnimationFrame(()=>setTimeout(done));
  // A page in the background draws no frames.
  setTimeout(done,150);
});
// The next step: its text, the part of the bar at its end and the milliseconds a phone needs.
export function step(words,part,time,at="") {
  text.textContent=words;
  place.textContent=at;
  fill(part,time);
  return shown();
}
// Files count while they arrive. The host names their size unpacked, as the page sees them.
export function files(names,part) {
  const parts=names.map(()=>null);
  const show=()=>{
    if(parts.includes(null))return;
    const sum=key=>parts.reduce((n,p)=>n+p[key],0);
    fill(part*Math.min(1,sum("here")/sum("size")),250);
  };
  return names.map(async(name,k)=>{
    const response=await fetch(name),file={here:0,size:Number(response.headers.get("X-Size"))||1};
    parts[k]=file;
    // The game reads the answer itself. This copy is only for the bar.
    const copy=response.clone().body?.getReader();
    (async()=>{
      for(let next;copy&&!(next=await copy.read()).done;show())file.here+=next.value.length;
    })().catch(()=>{});
    return response;
  });
}
export function open(words,time) {
  load.classList.remove("done");
  bar.style.transitionDuration="0s";
  bar.style.transform="scaleX(0)";
  document.body.append(load);
  bar.getBoundingClientRect();
  return step(words,.95,time);
}
export function done() {
  fill(1,200);
  load.classList.add("done");
  setTimeout(()=>{if(load.classList.contains("done"))load.remove()},450);
}
export function fail() {
  load.classList.remove("done");
  load.classList.add("failed");
  text.textContent=t("play.did_not_load");
  place.textContent="";
  retry.hidden=false;
  document.body.append(load);
}
