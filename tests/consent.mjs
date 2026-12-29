// The notice about cookies: nothing that needs a yes starts without one.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";

const words={...JSON.parse(readFileSync(new URL("../languages/it.json",import.meta.url),"utf8")),languages:{en:"English",it:"Italiano"}};
// The page as far as the notice needs it: one box with its buttons.
let box=null;
const node=()=>({
  set innerHTML(html){this.html=html;this.buttons=[...html.matchAll(/<button class="([^"]*)" data-yes="(1?)"/g)].map(([,look,yes])=>({look,dataset:{yes}}))},
  querySelectorAll(){return this.buttons},remove(){box=null},offsetHeight:90,
});
const stored=new Map();
globalThis.localStorage={getItem:k=>stored.get(k)??null,setItem:(k,v)=>stored.set(k,v)};
globalThis.matchMedia=()=>({matches:false});
globalThis.document={
  getElementById:()=>({textContent:JSON.stringify(words)}),documentElement:{lang:"it"},createElement:node,
  querySelector:s=>s===".cookies"?box:null,
  body:{append:b=>box=b,style:{setProperty(){},removeProperty(){}}},
};
let reloads=0;
globalThis.location={reload:()=>reloads++};
const {EXTRAS,allowed,ask,consent}=await import("../web/consent.js");
const day=864e5,started=[];
const service=id=>({id,name:id,start:()=>started.push(id)});
const [no,yes,close]=[0,1,2];
const visit=(extras,button)=>{box=null;started.length=0;consent(extras);if(button!==undefined)box.buttons[button].onclick();return [...started]};

// risorgimento needs no consent today. The notice says so, asks nothing and stays closed.
assert.deepEqual(EXTRAS,[]);
consent();
assert.equal(box.buttons.length,1);
assert.ok(box.html.includes(words.pages.cookies_only)&&box.html.includes('href="/privacy#cookies"'));
box.buttons[0].onclick();
assert.equal(box,null);
visit([]);
assert.equal(box,null);

// A new service asks again, also those who closed the notice before. The two answers look alike.
const list=[service("statistics")];
assert.deepEqual(visit(list),[],"nothing starts before the answer");
assert.equal(box.buttons.length,3);
assert.equal(box.buttons[no].look,box.buttons[yes].look);
assert.deepEqual(visit(list,close),[],"closing is no yes");
assert.deepEqual(visit(list),[]);
assert.equal(box,null,"the answer counts on the next visit");
stored.clear();
assert.deepEqual(visit(list,no),[]);
assert.deepEqual(visit(list),[]);
stored.clear();
assert.deepEqual(visit(list,yes),["statistics"]);
assert.deepEqual(visit(list),["statistics"]);
assert.equal(box,null);
// A yes covers the services it was about and no others.
assert.deepEqual(visit([...list,service("adverts")]),[]);
assert.ok(box);
// Taking a yes back loads the page again, without the service.
ask(list,true);
box.buttons[no].onclick();
assert.equal(reloads,1);
assert.deepEqual(visit(list),[]);

// The answer lasts six months, and a broken one is none.
const answer=JSON.stringify({at:0,asked:["statistics"],yes:["statistics"]});
assert.deepEqual(allowed(answer,list,182*day),list);
assert.equal(allowed(answer,list,184*day),null);
for(const text of [null,"","{}","[]","null",'{"at":0}'])assert.equal(allowed(text,list,1),null);
console.log("Passed the notice about cookies: no answer, no, yes, a new service, a change of mind and six months.");
