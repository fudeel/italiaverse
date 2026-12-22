// Exercise the real packaged host and Wasm UI in a private, disposable campaign.
// Build the release wasm and portable binary first, as in update.ps1.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {copyFileSync, mkdtempSync, rmdirSync, rmSync} from "node:fs";
import {createServer} from "node:net";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {setTimeout as delay} from "node:timers/promises";

const exe = process.platform === "win32" ? "italiaversalis.exe" : "italiaversalis";
const dir = mkdtempSync(join(tmpdir(), "italia-victory-"));
const hostPath = join(dir, exe);
const socket = createServer().listen(0, "127.0.0.1");
await once(socket, "listening");
const port = socket.address().port;
socket.close();
await once(socket, "close");

let server, wasm, submitted;
const html = new Map();
const decode = (ptr, len) => Buffer.from(wasm.memory.buffer, ptr, len).toString();
const host = {
  html(p, n, q, m) { html.set(decode(p, n), decode(q, m)); },
  post(p, n) { submitted = JSON.parse(decode(p, n)); },
  attr() {}, mesh() {}, alert() {}
};
function send(event) {
  const bytes = Buffer.from(event), ptr = wasm.allocate(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  wasm.event(ptr, bytes.length, 1200, 800, 0);
}
function action(event) {
  submitted = null;
  send(event);
  assert.ok(submitted, "No command from " + event);
  return submitted;
}
const url = "http://127.0.0.1:" + port;
const headers = {"Content-Type": "application/json", "X-Player": "victory-test-host"};
async function start() {
  server = spawn(hostPath, ["--no-open", "--port", String(port)], {cwd: dir, windowsHide: true,
    env:{...process.env, IV_DATABASE_PATH:"saves/italia.sqlite3", IV_PUBLIC_URL:"", STRIPE_SECRET_KEY:"", STRIPE_WEBHOOK_SECRET:""}});
  for (let i=0; i<100; i++) {
    if (server.exitCode !== null) throw Error("Isolated game did not start");
    if (await fetch(url, {method: "GET"}).catch(() => null)) return;
    await delay(50);
  }
  throw Error("Host timed out");
}
async function stop() {
  if (server?.exitCode === null) {
    const exit = once(server, "exit");
    server.kill();
    await exit;
  }
}
async function state(cmd) {
  const response = await fetch(url + (cmd ? "/api/command" : "/api/game"), {
    headers, method: cmd ? "POST" : "GET", body: JSON.stringify(cmd)
  });
  const data = await response.text();
  assert.ok(response.ok, data.slice(0, 100));
  send((cmd ? "ok:" : "state:") + data);
  return JSON.parse(data);
}
const overlay = () => html.get("overlay");
try {
  copyFileSync(join("target", "release", exe), hostPath);
  await start();
  const binary = await (await fetch(url + "/game.wasm")).arrayBuffer();
  wasm = (await WebAssembly.instantiate(binary, {host})).instance.exports;
  send("geo:" + await (await fetch(url + "/api/map")).text());
  send("resize");
  const lobby = await fetch(url + "/api/game", {headers});
  assert.equal(lobby.status, 401);
  send("lobby:" + await lobby.text());
  assert.equal(overlay().match(/data-action='join:/g).length, 20);
  assert.match(overlay(), /15 level 1 troops and 12 workers/);
  send("name:Marco");
  const opening = await state(action("join:11"));
  assert.equal(opening.players[0].host, true);
  assert.equal(opening.players[0].name, "Marco");
  const guestHeaders = {...headers, "X-Player":"victory-test-guest"};
  const guest = async cmd => fetch(url + "/api/command", {
    method: "POST", headers: guestHeaders, body: JSON.stringify(cmd)
  });
  const seats = await (await fetch(url + "/api/game", {headers: guestHeaders})).json();
  assert.equal(seats.regions[11].free, false);
  assert.equal(seats.regions[11].player, "Marco");
  assert.equal((await guest({Join: {region: 11, name: "Guest"}})).status, 409);
  assert.match(html.get("launch"), /open:victory/);
  send("key:w");
  assert.match(overlay(), /open:victory/);
  send("key:v");
  assert.equal(overlay().match(/<article class='goal-card/g).length, 9);
  assert.match(overlay(), /1 Jan 2027/);
  send("open:objectives");
  assert.match(overlay(), /All nine paths/);
  await state(action('form:{"form":"objectives","path":"5"}'));
  assert.equal(overlay().match(/<article class='goal-card/g).length, 2);
  assert.match(overlay(), /No deadline/);
  send("open:objectives");
  await state(action('form:{"form":"objectives","path":"0"}'));
  assert.match(overlay(), /World score/);
  assert.doesNotMatch(overlay(), /data-action="fund-science"/);
  const science = () => overlay().split("class='goal-card research'")[1].split("</article>")[0];
  const target = science().match(/data-action='develop:(\d+)'/)[1];
  send("develop:" + target);
  assert.match(html.get("panel"), /Market hall/);
  await state(action("market"));
  send("key:v");
  assert.equal(science().match(/data-action='services:(\d+)'/)[1], target);
  send("services:" + target);
  assert.match(html.get("panel"), /Public fountains/);
  await state(action("water"));
  await state({Advance: 720});
  for (const [i, nights] of [2,3,4].entries()) {
    send("key:v");
    assert.match(overlay(), /data-action="fund-science"/);
    await state(action("fund-science"));
    assert.match(overlay(), /Funded/);
    const jump = overlay().match(/data-action='(jump:\d+)'/)[1];
    await state(action(jump));
    assert.match(overlay(), /Funded · 1/);
    const g = await state({Advance: (nights-1) * 1440});
    assert.equal(g.victory.progress[11].research.completed, i+1);
  }
  assert.match(overlay(), /Lazio wins/);
  assert.match(overlay(), /Scientific breakthrough/);
  assert.match(overlay(), /10 Jan 2026/);
  assert.match(html.get("action"), /open:result/);
  const guestState = await (await guest({Join: {region: 9, name: "Guest"}})).json();
  send("state:" + JSON.stringify(guestState));
  assert.match(overlay(), /Final results/);
  assert.doesNotMatch(overlay(), /data-action="free-play"/);
  assert.equal((await guest("FreePlay")).status, 403);
  await state();
  send("key:Escape");
  send("key: ");
  assert.match(overlay(), /Continue in free play/);
  await stop();
  await start();
  // Neither player has connected since restart. Offline seats still belong to them.
  const newBrowser = {...headers, "X-Player":"victory-test-newcomer"};
  const reserved = await (await fetch(url + "/api/game", {headers:newBrowser})).json();
  assert.equal(reserved.regions[11].free, false);
  assert.equal(reserved.regions[9].free, false);
  assert.equal((await guest({Switch:11})).status, 409);
  const saved = await state();
  assert.equal(saved.now, 9*1440);
  assert.equal(saved.speed, 0);
  assert.equal(saved.victory.result.wins[0].path, "Science");
  await state(action("free-play"));
  const continued = await state({Advance: 1440});
  assert.equal(continued.now, 10*1440);
  assert.deepEqual(continued.victory.result, saved.victory.result);
  send("key:v");
  assert.match(overlay(), /Free play is active/);
  send("open:confirm");
  assert.match(overlay(), /Starting region/);
  const reset = await state(action('form:{"form":"reset","owner":"1"}'));
  assert.equal(reset.region, 1);
  assert.equal(reset.players.length, 1);
  assert.equal(reset.players[0].name, "Marco");
  const aosta = reset.provinces.findIndex(p => p.owner === 1);
  assert.equal(reset.provinces[aosta].troops, 15);
  assert.deepEqual(reset.camps[aosta].army, [5, 5, 5]);
  assert.equal(reset.camps[aosta].workers, 12);
  assert.deepEqual(reset.levels[1], [1, 1, 1]);
  assert.equal((await guest({Join: {region: 9, name:"Guest"}})).status, 200);
  assert.equal((await guest({Reset:11})).status, 403);
  assert.equal((await guest({Switch:2})).status, 200);
  const switched = await (await fetch(url + "/api/game", {headers:newBrowser})).json();
  assert.equal(switched.regions[9].free, true);
  assert.equal(switched.regions[2].free, false);
  assert.equal(reset.victory.result, null);
  assert.equal(reset.victory.progress[11].research.completed, 0);
  // Run the same WASM client as a campaign owner. No clock path should submit anything.
  wasm = (await WebAssembly.instantiate(binary,{host})).instance.exports;
  send("geo:"+await (await fetch(url+"/api/map")).text());
  send("portal");send("resize");send("state:"+JSON.stringify({...reset,speed:1}));
  assert.match(html.get("bar"),/Live/);
  assert.doesNotMatch(html.get("bar"),/open:time|open:admin|[Rr]eputation/);
  assert.equal(html.get("action"),"");
  submitted=null;
  for(const key of ["key: ","key:n","play","next","jump:200","speed:50","finish","arrive:1","open:time"])send(key);
  assert.equal(submitted,null);
  const foreign=reset.provinces.findIndex(p=>p.owner===11);
  send("mode:0");send("pick:"+foreign);
  assert.match(html.get("panel"),/relation-card/);
  assert.match(html.get("panel"),/peer:11/);
  assert.match(html.get("panel"),/deal:11/);
  assert.doesNotMatch(html.get("panel"),/Neighbors|Local areas/);
  send("open:ledger");assert.match(overlay(),/Projected gold/);
  send("open:government");assert.match(overlay(),/Fill your slots/);
  send("open:");send("mode:3");send("soldiers:"+aosta);send("radial:"+foreign);
  assert.match(html.get("radial"),/class='move'[^>]*disabled/);
  assert.match(html.get("radial"),/class='attack' data-action='pick:\d+' >Attack/);
  send("radial:"+aosta);
  assert.match(html.get("radial"),/class='attack'[^>]*disabled/);
  console.log("Passed simulator victory, live clock restrictions, regional panels, reform, ledger and troop menus.");
} finally {
  await stop();
  for (const file of ["admin.json", "players.json", "admin.json.tmp", "italia.sqlite3", "italia.sqlite3-shm", "italia.sqlite3-wal"]) {
    rmSync(join(dir, "saves", file), {force:true});
  }
  rmSync(hostPath, {force:true});
  try { rmdirSync(join(dir, "saves")); } catch (e) { if (e.code !== "ENOENT") throw e; }
  rmdirSync(dir);
}
