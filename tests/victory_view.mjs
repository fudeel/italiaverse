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
  server = spawn(hostPath, ["--no-open", "--port", String(port)], {cwd: dir, windowsHide: true});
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
  await state();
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
  const guest = async cmd => fetch(url + "/api/command", {
    method: "POST", headers: {...headers, "X-Player":"victory-test-guest"}, body: JSON.stringify(cmd)
  });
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
  const reset = await state(action("reset"));
  assert.equal(reset.victory.result, null);
  assert.equal(reset.victory.progress[11].research.completed, 0);
  console.log("Passed packaged victory screen, funding, end screen, restart, free play and reset.");
} finally {
  await stop();
  for (const file of ["admin.json", "players.json", "admin.json.tmp"]) {
    rmSync(join(dir, "saves", file), {force:true});
  }
  rmSync(hostPath, {force:true});
  try { rmdirSync(join(dir, "saves")); } catch (e) { if (e.code !== "ENOENT") throw e; }
  rmdirSync(dir);
}
