// The button that sends a message: a full press by pointer or Enter, and nothing for less.
import assert from "node:assert/strict";
import {holdButton} from "../web/hold.js";

const listeners={},timers=new Map(),sent=[],words=[];
let now=0;
const on=(name,fn)=>(listeners[name]??=[]).push(fn);
globalThis.document={addEventListener:on};
globalThis.window={addEventListener:on};
globalThis.setTimeout=(fn,delay)=>{timers.set(fn,now+delay);return fn};
globalThis.clearTimeout=fn=>timers.delete(fn);
function wait(ms){
  now+=ms;
  for(const [fn,at] of timers)if(at<=now){timers.delete(fn);fn()}
}
const field={required:true,value:""};
const form={elements:[field],reportValidity:()=>!!field.value};
const fills=[];
const button={
  form,disabled:false,isConnected:true,dataset:{hold:"5000",early:"Too short"},
  classList:{add(){},remove(){}},setPointerCapture(){},
  querySelector:()=>({animate:(frames,{duration})=>{fills.push(duration);return {cancel(){}}}}),
  closest:()=>button,
};
const text={closest:()=>null};
let shown=button;
const holding=holdButton(()=>shown,f=>sent.push(f),w=>words.push(w));
function fire(name,event={}){
  const e={target:text,button:0,pointerId:1,stopped:false,preventDefault(){this.stopped=true},stopPropagation(){},...event};
  for(const fn of listeners[name])fn(e);
  return e.stopped;
}
const down=()=>fire("pointerdown",{target:button}),up=()=>fire("pointerup",{target:button});
const enter=(event={})=>fire("keydown",{key:"Enter",...event}),lift=()=>fire("keyup",{key:"Enter"});

// Without words there is nothing to hold.
field.value="  \n ";
down();
assert.equal(holding(),false);
field.value=" Ciao ";
down();
assert.equal(field.value,"Ciao");
assert.equal(holding(),true);
wait(4990);up();
assert.deepEqual([sent.length,words.pop(),holding(),timers.size],[0,"Too short",false,0]);
down();wait(5000);
assert.deepEqual([sent.pop(),holding()],[form,false]);
up();
assert.equal(words.length,0);
// Enter in the text field: the repeats of a held key change nothing, not even after sending.
assert.equal(enter(),true);
for(let k=0;k<9;k++){wait(500);assert.equal(enter({repeat:true}),true)}
assert.equal(sent.length,0);
wait(500);
assert.equal(sent.length,1);
enter({repeat:true});wait(9000);lift();
assert.equal(sent.length,1);
sent.length=0;
enter();wait(3000);lift();
assert.equal(words.pop(),"Too short");
// A word being composed, another button, Escape, another window and another screen.
enter({isComposing:true});
assert.equal(holding(),false);
assert.equal(enter({target:{closest:()=>({})}}),false);
assert.equal(holding(),false);
for(const [name,event] of [["keydown",{key:"Escape"}],["blur"]]){enter();fire(name,event);wait(6000)}
enter();button.isConnected=false;wait(6000);lift();button.isConnected=true;
button.disabled=true;down();wait(6000);up();button.disabled=false;
shown=null;
assert.equal(enter(),false);
wait(6000);
assert.equal(sent.length,0);
assert.ok(fills.every(time=>time===5000));
console.log("Passed long presses by pointer and Enter, early release, repeats and interruptions.");
