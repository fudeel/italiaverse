// Full screen: the first press brings it, the button turns it on and off for the next start too,
// and an iPhone, which has none for pages, gets the way over the home screen.
import assert from "node:assert/strict";

const WORDS={full_screen:"Full",full_screen_leave:"Leave",full_screen_tap:"Tap",full_screen_click:"Click",full_screen_iphone:"Share"};
const json=JSON.stringify({language:{locale:"en"},languages:{},play:WORDS});
const map={closest:()=>null},link={closest:()=>link};
const store=new Map();
Object.defineProperty(globalThis,"localStorage",{value:{getItem:k=>store.get(k)??null,setItem:(k,v)=>store.set(k,v)}});
let device,element,listeners,asked,refuse;
globalThis.document={
  getElementById:()=>({textContent:json}),
  documentElement:{lang:"en",classList:{toggle:(name,on)=>{device.classes[name]=on}},
    requestFullscreen(options){
      asked.push(options);
      if(refuse)return Promise.reject(TypeError("No press"));
      element=this;fire("fullscreenchange");return Promise.resolve();
    }},
  get fullscreenEnabled(){return device.able},
  get fullscreenElement(){return element},
  exitFullscreen(){element=null;fire("fullscreenchange")},
  addEventListener:(name,fn)=>(listeners[name]??=[]).push(fn),
};
globalThis.matchMedia=query=>({matches:query.includes("display-mode")?!!device.icon:!!device.touch,addEventListener(){}});
function fire(name,event={}){for(const fn of listeners[name]??[])fn({target:map,button:0,...event})}
const {fullScreen}=await import("../web/full.js");

// One start of the game on a device. `press` is a tap with everything the browser sends for it.
function start(about){
  device={classes:{},...about};element=null;listeners={};asked=[];refuse=false;
  const nav={maxTouchPoints:device.touch?5:0,keyboard:{lock:keys=>{device.locked=keys;return Promise.resolve()}}};
  if(device.apple)nav.standalone=!!device.icon;
  Object.defineProperty(globalThis,"navigator",{value:nav,configurable:true});
  const said=[],line={textContent:""},hint={hidden:true,lastElementChild:line};
  const button={hidden:true,contains:target=>target===button,closest:()=>null,setAttribute(key,value){this[key]=value},addEventListener(name,fn){this[name]=fn}};
  fullScreen(button,hint,(text,time)=>said.push([text,time]));
  const press=(target=map,more)=>{fire("pointerup",{target,...more});fire("click",{target,...more});if(target===button)button.click()};
  return {button,hint,line,said,press};
}

// A phone with Android: a hint, then the first tap anywhere.
let g=start({able:true,touch:true});
assert.deepEqual([g.hint.hidden,g.line.textContent,g.button.hidden,g.button.title],[false,"Tap",false,"Full"]);
g.press();
assert.deepEqual([!!element,asked,g.hint.hidden,g.button["aria-pressed"],g.button.title],[true,[{navigationUI:"hide"}],true,true,"Leave"]);
assert.deepEqual(device.locked,["Escape"]);
// Whoever leaves with a gesture of the phone is not brought back by the next tap.
document.exitFullscreen();
g.press();
assert.deepEqual([element,asked.length,store.size],[null,1,0]);

// The button decides for the next start too, and its own press never does both.
g=start({able:true,touch:true});
g.press();g.press(g.button);
assert.deepEqual([element,store.get("risorgimento-full")],[null,"off"]);
g=start({able:true,touch:true});
g.press();
assert.deepEqual([element,g.hint.hidden,g.button.title],[null,true,"Full"]);
g.press(g.button);
assert.deepEqual([!!element,store.get("risorgimento-full")],[true,"on"]);

// A press that the browser refuses leaves it to the next. Links and right clicks do not count.
g=start({able:true});
assert.equal(g.line.textContent,"Click");
g.press(link);g.press(map,{button:2});
assert.equal(asked.length,0);
refuse=true;g.press();
assert.equal(element,null);
refuse=false;g.press();
assert.ok(element);

// An iPad has full screen, with a button of Safari in the corner that the page has to clear.
g=start({able:true,touch:true,apple:true});
g.press();
assert.equal(device.classes["apple-full"],true);
document.exitFullscreen();
assert.equal(device.classes["apple-full"],false);

// An iPhone has none. The hint and the button explain the icon, and from the icon both are gone.
g=start({touch:true,apple:true});
assert.deepEqual([g.hint.hidden,g.line.textContent,g.button.hidden],[false,"Share",false]);
g.press();g.press(g.button);
assert.deepEqual([asked.length,g.said],[0,[["Share",9000]]]);
g=start({touch:true,apple:true,icon:true});
assert.deepEqual([g.hint.hidden,g.button.hidden],[true,true]);
g=start({able:true,touch:true,icon:true});
g.press();
assert.deepEqual([g.hint.hidden,g.button.hidden,asked.length],[true,true,0]);
// Any other browser without it shows nothing that would not work.
g=start({touch:true});
assert.deepEqual([g.hint.hidden,g.button.hidden],[true,true]);
