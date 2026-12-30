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
assert.ok(places.volcanoes.length > 0);
assert.ok(JSON.parse(attributes.get("world.data-rivers")).every(r => r.points.length === r.width.length));
assert.equal(attributes.get("world.data-towns").split(",").length, 110);
for (const name of ["pine","pine-far","oak","olive","cypress","crops","house","house-far","palazzo","church","colosseum",
  "volcano","site0","site1","site2","site3","site4","site5","site6","site7","cloud","sail","car","gull","puff","spark","mbanner","mring","mfarm","mforest","mquarry","msoldier",
  "mcavalry","mcannon","mranger","mamphibian","mrome","mbarricade","mtrap","mport","mruins","msiegeship","mship","buoy","mfountain","mworks","myacht","mhotair","rig0","rig1","rig2","rig3","rig4"]) {
  assert.ok(meshes.has(name), name+" missing");
}
// Every view darkens the land out of sight in the same way. Only the Region view hides its towns.
send("mode:3");
const [veil, seen] = [markup.get("veil"), markup.get("seen")];
assert.ok(veil.includes("<use") && seen.includes("<use"));
assert.doesNotMatch(markup.get("labels"),/unseen/);
for (const mode of [0,1,2,3,4,5]) {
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
  send("view:2d");
  assert.equal(attributes.get("stage.data-pitch"),"1");
  samePoint(center(),focus);
  // Nothing turns the flat map.
  send("orbit",40,20);
  assert.equal(attributes.get("stage.data-bearing"),"0");
  assert.equal(attributes.get("stage.data-pitch"),"1");
  send("view:3d");
  send("north");
  assert.equal(attributes.get("stage.data-bearing"),"0");
  samePoint(center(),focus);
}
send("pinch",600,400,1.3);
samePoint(center(),focus);
// The 2D view swaps every picture for a flat sign under the same id, and brings no images along.
const ids=key=>[...markup.get(key).matchAll(/id="((?:m|rig)[^"]+)"/g)].map(m=>m[1]).sort();
const rendered=ids("figures");
assert.ok(rendered.length>40);
assert.match(markup.get("figures"),/<image/);
assert.match(markup.get("base"),/relief\.png/);
send("view:2d");
assert.equal(attributes.get("game.data-view"),"2d");
const flat=new Set(ids("figures"));
for(const id of rendered)assert.ok(flat.has(id),id+" has no flat sign");
for(const key of ["figures","base","chart","puffs"])assert.doesNotMatch(markup.get(key),/<image|\.png|data:/);
// It has its own ground for web/brush.js: water, mountains and, for each zoom, the signs on it.
const ground=JSON.parse(markup.get("chart"));
assert.equal(markup.get("base"),"");
assert.deepEqual([ground.shallows.length,ground.heights.length,ground.rose.length],[4,4,3]);
for(const d of [ground.shallows,ground.heights,ground.rivers,ground.abroad,ground.rose,ground.globe].flat(2))assert.match(d,/^M-?[\d.]+ ?/);
const inks=new Set(["far","near","close"].flatMap(zoom=>ground[zoom].flatMap(part=>part.inks.map(([ink])=>ink))));
for(const ink of ["rock","snow","slope","wood","wheat","wave"])assert.ok(inks.has(ink),ink);
assert.doesNotMatch(markup.get("chart"),/NaN|Infinity|null/);
// The brush knows every ink, and every sign lies within the frame of its part.
const brush=readFileSync("web/brush.js","utf8");
for(const ink of inks)assert.match(brush,new RegExp(`\\b${ink}:\\{(fill|stroke)`));
for(const {frame:[l,t,r,b],inks} of ground.near)for(const [,d] of inks)
  for(const [,x,y] of d.matchAll(/M(-?[\d.]+) (-?[\d.]+)/g))assert.ok(+x>=l&&+x<=r&&+y>=t&&+y<=b,"A sign outside its part");
// Under the fingers the flat map only moves. The map and its names are drawn once it rests.
send("rest");
const still=()=>[attributes.get("atlas.viewBox"),markup.get("labels")];
const [frame,letters]=still(),[x0,y0,z0]=attributes.get("board.data-laid").split(" ").map(Number);
assert.equal(attributes.get("board.style"),"");
send("pan",60,-40);
send("pinch",600,400,1.25);
assert.deepEqual(still(),[frame,letters]);
const [x1,y1,z1]=attributes.get("board.data-camera").split(" ").map(Number);
const [,tx,ty,k]=attributes.get("board.style").match(/^transform:translate\((.+)px,(.+)px\) scale\((.+)\)$/).map(Number);
// A place drawn in the old frame and moved by the board lies where the camera sees it.
for(const [x,y] of [[0,0],[1200,800]]) {
  assert.ok(Math.abs((x/z0+x0-x1)*z1-(x*k+tx))<.05&&Math.abs((y/z0+y0-y1)*z1-(y*k+ty))<.05);
}
send("rest");
assert.equal(attributes.get("board.style"),"");
assert.notEqual(attributes.get("atlas.viewBox"),frame);
assert.notEqual(markup.get("labels"),letters);
assert.equal(attributes.get("board.data-laid"),[x1,y1,z1].join(" "));
// A long way is drawn again before the edge of the finished picture comes into view.
const moved=attributes.get("atlas.viewBox");
send("pan",200,0);
assert.equal(attributes.get("atlas.viewBox"),moved);
send("pan",200,0);
assert.notEqual(attributes.get("atlas.viewBox"),moved);
// Back again, a quarter further at this zoom.
send("pan",-475,50);
send("pinch",600,400,1/1.25);
send("rest");
samePoint(center(),focus);
send("view:3d");
assert.equal(attributes.get("game.data-view"),"3d");
assert.equal(markup.get("chart"),"");
assert.match(markup.get("base"),/relief\.png/);
assert.deepEqual(ids("figures"),rendered);
samePoint(center(),focus);
// Comuni arrive after the map. Every local area is redrawn from them and every province finds
// where it works, but only the provinces can be chosen.
assert.equal(attributes.get("world.data-sites"),undefined);
send("comuni:"+readFileSync("data/comuni.topo.json","utf8"));
assert.doesNotMatch(markup.get("shapes"),/NaN|Infinity/);
const sites=JSON.parse(attributes.get("world.data-sites"));
// What other regions make is their secret, so only the player's own sites are there.
const own=5;
assert.ok(sites.length > own*2 && sites.length <= own*5, sites.length+" production sites");
assert.equal(new Set(sites.map(s=>s[3])).size,sites.length);
assert.ok(new Set(sites.map(s=>s[2])).size > 1 && sites.every(s=>s[2]>=0&&s[2]<8));
for (let i = 0; i < 12; i++) send("pinch",600,400,2);
assert.equal(attributes.get("stage.data-detail"),"2");
// Over Rome, which lies at the origin of the projection, a tenth of a degree south of 42°.
const [vx,vy,vw,vh] = attributes.get("atlas.viewBox").split(" ").map(Number), z = 1200/vw;
send("pan", (vx+vw/2)*z, (vy+vh/2-10*Number(attributes.get("stage.data-pitch")))*z);
send("pinch",600,400,1);
assert.doesNotMatch(markup.get("map")+markup.get("areanames"),/comune|Roma Nord/);
send("mode:1");
const signs=markup.get("labels").match(/<g class="town worksite"[^>]*>/g)||[];
assert.ok(signs.length > 0, "no production sites near Rome");
for (const sign of signs) assert.match(sign,/data-action="building:worksite:\d+" data-drop="pick:\d+" data-peek="worksite:\d+"/);
// They belong to the economy, so no other view has them.
for (const mode of [0,2,3,4,5]) {
  send("mode:"+mode);
  assert.doesNotMatch(markup.get("labels"),/worksite/);
}
send("mode:1");
assert.doesNotMatch(markup.get("labels"),/NaN|Infinity/);
send("mode:3");
assert.equal(attributes.get("stage.data-growing"),"false");
console.log("Passed geometry, projection, layer switching, reset, pinch and production site checks.");
