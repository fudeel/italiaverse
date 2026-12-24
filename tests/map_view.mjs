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
    assert.ok(count > 0 && count % 24 === 0, name+" needs complete triangles");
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
// The last line holds the sea lanes, and the scene sets a buoy where they cross.
const chart = JSON.parse(readFileSync("data/sea.json","utf8"));
assert.equal((roads.split("<path").at(-1).match(/M/g)||[]).length, chart.lanes.length);
// The landing page, the region picker and the film take their roads and lanes from here.
assert.ok(roads.match(/id="roadbed"[^>]* d="([^"]*)"/)[1].length > 10000);
assert.equal(roads.match(/d="([^"]*)" stroke="#9fdcff"/)[1].match(/M/g).length, chart.lanes.length);
assert.equal((markup.get("provinces").match(/data-drop="pick:/g)||[]).length, 110);
// Every place, river and shore the scene builds on is published with the map.
const places = JSON.parse(attributes.get("world.data-places"));
assert.equal(places.towns.length, 110);
assert.equal(places.buoys.length, chart.crossings.length);
assert.ok(places.sites.length > 100 && places.volcanoes.length > 0);
assert.ok(JSON.parse(attributes.get("world.data-rivers")).every(r => r.points.length === r.width.length));
assert.equal(attributes.get("world.data-towns").split(",").length, 110);
for (const name of ["pine","pine-far","oak","olive","cypress","crops","house","house-far","palazzo","church","colosseum",
  "volcano","site1","cloud","sail","car","gull","puff","spark","mbanner","mring","mfarm","mforest","mquarry","msoldier",
  "mcavalry","mcannon","mranger","mamphibian","mrome","mbarricade","mtrap","mport","mruins","msiegeship","mship","buoy","mfountain","mworks","myacht","mhotair","rig0","rig1","rig2","rig3","rig4"]) {
  assert.ok(meshes.has(name), name+" missing");
}
// Every view darkens the land out of sight in the same way. Only the Region view hides its towns.
send("mode:3");
const [veil, seen] = [markup.get("veil"), markup.get("seen")];
assert.ok(veil.includes("<use") && seen.includes("<use"));
assert.doesNotMatch(markup.get("labels"),/unseen/);
for (const mode of [0,1,2,3,4]) {
  send("mode:"+mode);
  assert.equal(markup.get("veil"),veil);
  assert.equal(markup.get("seen"),seen);
  const dim = (markup.get("labels").match(/class="town unseen"/g)||[]).length;
  assert.ok(mode===3 ? dim===0 : dim>0, dim+" dimmed towns in view "+mode);
  assert.match(markup.get("map"),/id="roadway" clip-path="url\(#seen\)"/);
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
// Comuni arrive after the map. Each one is a target, and every local area is redrawn from them.
send("comuni:"+readFileSync("data/comuni.topo.json","utf8"));
assert.equal((markup.get("comuni").match(/data-peek="comune:/g)||[]).length, 7896);
assert.equal((markup.get("comuni").match(/data-drop="pick:/g)||[]).length, 7896);
assert.doesNotMatch(markup.get("shapes"),/NaN|Infinity/);
assert.equal(markup.get("townlines"), "");
for (let i = 0; i < 12; i++) send("pinch",600,400,2);
assert.equal(attributes.get("stage.data-detail"),"3");
// Over Rome, which lies at the origin of the projection, a tenth of a degree south of 42°.
const [vx,vy,vw,vh] = attributes.get("atlas.viewBox").split(" ").map(Number), z = 1200/vw;
send("pan", (vx+vw/2)*z, (vy+vh/2-10*Number(attributes.get("stage.data-pitch")))*z);
send("pinch",600,400,1);
assert.match(markup.get("townlines"),/^<path d="M/);
const comuni = (markup.get("areanames").match(/class="comune"/g)||[]).length;
assert.ok(comuni > 20 && comuni <= 500, comuni+" comune names");
assert.match(markup.get("areanames"),/class="comune"[^>]*>Roma</);
assert.doesNotMatch(markup.get("areanames"),/NaN|Infinity/);
assert.equal(attributes.get("stage.data-growing"),"false");
console.log("Passed geometry, projection, layer switching, reset, pinch and comune checks.");
