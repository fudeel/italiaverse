// The loading screen: the bar follows the files as they arrive, and a failed start says so.
import assert from "node:assert/strict";

const node=(more={})=>({style:{},textContent:"",hidden:false,getBoundingClientRect(){},...more});
const bar=node(),text=node(),place=node(),retry=node({hidden:true}),words=node({textContent:JSON.stringify({
  language:{locale:"en"},languages:{},play:{did_not_load:"It did not load."}})});
const classes=new Set(),there={load:false};
const load=node({
  classList:{add:c=>classes.add(c),remove:c=>classes.delete(c),contains:c=>classes.has(c)},
  querySelector:s=>s==="i"?bar:retry,querySelectorAll:()=>[text,place],remove(){there.load=false},
});
there.load=true;
globalThis.document={documentElement:{lang:"en"},getElementById:id=>id==="load"?load:words,
  body:{append(){there.load=true}}};
globalThis.requestAnimationFrame=fn=>setTimeout(fn);
const wait=ms=>new Promise(done=>setTimeout(done,ms));
const part=()=>Number(bar.style.transform.match(/scaleX\((.*)\)/)[1]);

// Two files of 100 and 300 bytes. The bar waits until the size of both is known.
const doors={};
globalThis.fetch=async name=>{
  const size={"/a":100,"/b":300}[name];
  const body=new ReadableStream({start(c){doors[name]=c}});
  if(name==="/b")await wait(20);
  return new Response(body,{headers:size?{"X-Size":String(size)}:{}});
};
const loading=await import("../web/loading.js");
await loading.step("Files",.1,10,"1 / 2");
assert.deepEqual([text.textContent,place.textContent,part()],["Files","1 / 2",.1]);
const answers=loading.files(["/a","/b"],.4);
const first=answers[0].then(r=>r.text());
doors["/a"].enqueue(new Uint8Array(100).fill(65));
doors["/a"].close();
assert.equal((await first).length,100,"The game reads the whole file itself");
assert.equal(part(),.1);
await wait(40);
doors["/b"].enqueue(new Uint8Array(100));
await wait(5);
assert.ok(Math.abs(part()-.2)<1e-9,"Half of the bytes are half of the step");
doors["/b"].enqueue(new Uint8Array(200));
doors["/b"].close();
assert.equal((await (await answers[1]).arrayBuffer()).byteLength,300);
await wait(5);
assert.ok(Math.abs(part()-.4)<1e-9);

// A proxy may drop the size. The files still arrive and the bar stays inside its step.
const [bare]=loading.files(["/c"],.6);
await wait(1);
doors["/c"].enqueue(new Uint8Array(50));
doors["/c"].close();
assert.equal((await (await bare).arrayBuffer()).byteLength,50);
await wait(5);
assert.ok(part()<=.6);

loading.done();
assert.equal(part(),1);
// The 3D world was asked for again before the screen had faded away.
await loading.open("3D",10);
await wait(500);
assert.ok(there.load&&!classes.has("done"));
loading.done();
await wait(500);
assert.ok(!there.load);
loading.fail();
assert.ok(there.load&&classes.has("failed")&&!retry.hidden);
assert.equal(text.textContent,"It did not load.");
console.log("Loading screen passed");
