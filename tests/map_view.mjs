// Run after building the release WebAssembly library. No browser, server,
// campaign file or JavaScript dependencies are needed for these checks.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const markup = new Map(), attributes = new Map(), meshes = new Set();
const decode = (ptr, len) => Buffer.from(wasm.memory.buffer, ptr, len).toString();
const host = {
  html(p, n, q, m) { markup.set(decode(p, n), decode(q, m)); },
  attr(p, n, q, m, v, k) { attributes.set(decode(p, n)+"."+decode(q, m), decode(v, k)); },
  mesh(p, n, angle, ptr, count) {
    const name = decode(p, n);
    assert.ok(count > 0 && count % 12 === 0, name+" needs complete triangles");
    assert.ok(Number.isFinite(angle));
    assert.ok(new Float32Array(wasm.memory.buffer, ptr, count).every(Number.isFinite), name);
    meshes.add(name);
  },
  post() { assert.fail("Camera controls must never submit a game command"); },
  alert() {}
};
const binary = readFileSync("target/wasm32-unknown-unknown/release/versalis.wasm");
const {instance: {exports: wasm}} = await WebAssembly.instantiate(binary, {host});
function send(action, x=0, y=0, z=0) {
  const bytes = Buffer.from(action), ptr = wasm.allocate(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  wasm.event(ptr, bytes.length, x, y, z);
}
function center() {
  const [x,y,w,h] = attributes.get("atlas.viewBox").split(" ").map(Number);
  const a = Number(attributes.get("stage.data-bearing"))*Math.PI/180;
  const px = x+w/2, py = (y+h/2)/Number(attributes.get("stage.data-pitch"));
  return [px*Math.cos(a)+py*Math.sin(a), py*Math.cos(a)-px*Math.sin(a)];
}
function samePoint([x,y], [u,v]) {
  assert.ok(Math.hypot(x-u,y-v) < .001, "Camera drifted away from its map anchor");
}

send("geo:"+readFileSync("data/italy.topo.json","utf8"));
send("resize", 1200, 800);
send("mode:0");
send("pan", 110, -230);
const focus = center();
const roads = markup.get("map").match(/id="roads">(.+?)<\/g>/)[1];
// Six sea links between provinces and eighteen ferries to the islands of a province.
assert.equal((roads.split("<path").at(-1).match(/M/g)||[]).length, 24);
// Comune borders and the roads between comuni, one path per province.
for (const layer of ["districts","lanes"]) {
  const paths = markup.get("map").match(new RegExp(`id="${layer}">(.+?)</g>`))[1].split("<path").length-1;
  assert.ok(paths > 100 && paths <= 110, layer);
}
assert.equal((markup.get("provinces").match(/data-drop="pick:/g)||[]).length, 110);
// The build grid preview, the structures and the mask of what the player sees have layers.
for (const id of ["ghost","works","veil"]) assert.ok(markup.get("map").includes(`id="${id}"`), id);
for (const name of ["roads","grove","hamlet","crops","mfarm","mforest","mquarry","msoldier",
  "mcavalry","mcannon","mrome","mworks","myacht","mhotair","rig0","rig1","rig2","rig3","rig4",
  "mwatch","mwall","mrampart","mrampartd","mscaffold","mfooting"]) {
  assert.ok(meshes.has(name), name+" missing");
}
for (const mode of [0,1,2,3]) {
  send("mode:"+mode);
  samePoint(center(),focus);
  for (const [yaw,pitch] of [[85,12],[155,55],[-60,-80],[179,8]]) {
    send("orbit", yaw, pitch);
    samePoint(center(),focus);
    assert.equal(attributes.get("atlas.viewBox"),attributes.get("weather.viewBox"));
    assert.doesNotMatch(markup.get("labels"),/NaN|Infinity/);
    assert.ok(markup.get("map").includes(roads));
  }
  send("tilt");
  assert.equal(attributes.get("stage.data-pitch"),"1");
  samePoint(center(),focus);
  send("tilt");
  send("north");
  assert.equal(attributes.get("stage.data-bearing"),"0");
  samePoint(center(),focus);
}
send("pinch",600,400,1.3);
samePoint(center(),focus);
// Zoom far enough to read the comuni, then back out.
for (let i=0;i<40;i++) send("in");
assert.equal(attributes.get("stage.data-detail"),"3");
const [,,width] = attributes.get("atlas.viewBox").split(" ").map(Number);
assert.ok(Math.abs(1200/width-60) < .01, "deepest zoom");
samePoint(center(),focus);
for (let i=0;i<40;i++) send("out");
assert.equal(attributes.get("stage.data-detail"),"0");
console.log("Passed geometry, projection, layer switching, reset, pinch and zoom checks.");
