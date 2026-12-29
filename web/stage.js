// Puts the flight over Italy behind a page. The picture underneath stays until the first frame
// is ready, and for good on a device without WebGL 2, with data saving on or with the game in 2D.
import {calm} from "./kit.js";

export function raise(box,start,tell=()=>{}) {
  let canvas,steer,worker,size="",seen=true,wanted=true;
  const shape=()=>({w:box.clientWidth,h:box.clientHeight,dpr:devicePixelRatio});
  const rest={calm:calm.matches,light:matchMedia("(pointer: coarse)").matches||(navigator.hardwareConcurrency||8)<5};
  const answer=message=>{
    if(message.ready)requestAnimationFrame(()=>{box.classList.remove("still");box.classList.add("live")});
    if(message.fail) {
      console.warn("Map: "+message.fail);
      box.classList.remove("live");
      box.classList.add("still");
      if(message.still){worker?.terminate();worker=steer=null;canvas?.remove();return tell(message)}
      // A canvas that went to a worker cannot come back: start over on this thread, once.
      if(worker){worker.terminate();worker=null;canvas.remove();return begin(false)}
    }
    tell(message);
  };
  const add=()=>{canvas=document.createElement("canvas");box.append(canvas)};
  const memory={};
  async function here() {
    add();
    const {flight}=await import("./flight.js");
    steer=flight(canvas,{...start,...rest,...shape(),...memory},answer);
  }
  function there() {
    add();
    worker=new Worker("/flight.js",{type:"module"});
    worker.onmessage=({data})=>answer(data);
    worker.onerror=()=>answer({fail:"Worker"});
    const screen=canvas.transferControlToOffscreen();
    worker.postMessage({canvas:screen,start:{...start,...rest,...shape(),...memory}},[screen]);
    steer=message=>worker?.postMessage(message);
  }
  const send=message=>{
    const {point,click,...lasting}=message;
    Object.assign(memory,lasting);
    steer?.(message);
  };
  new ResizeObserver(()=>{
    const now=shape(),key=now.w+"x"+now.h+"@"+now.dpr;
    if(key!==size&&now.w){size=key;send(now)}
  }).observe(box);
  const run=()=>send({run:seen&&wanted});
  document.addEventListener("visibilitychange",()=>{seen=!document.hidden;run()});
  calm.addEventListener("change",()=>send({calm:calm.matches}));
  const begin=(threads=!!self.Worker)=>{
    if(navigator.connection?.saveData)return answer({fail:"Data saving",still:true});
    try{if(localStorage.getItem("risorgimento-view")==="2d")return answer({fail:"2D",still:true})}catch{}
    if(threads&&HTMLCanvasElement.prototype.transferControlToOffscreen)there();
    else here().catch(error=>answer({fail:String(error)}));
  };
  // The words of the page come first.
  if(document.readyState==="complete")begin();
  else addEventListener("load",()=>begin(),{once:true});
  return {send,rest(value){if(wanted===value){wanted=!value;run()}}};
}
