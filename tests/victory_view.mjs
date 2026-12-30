// Exercise the real packaged host and Wasm UI in a private, disposable campaign.
// Build the release wasm and portable binary first, as in update.ps1.
// The simulation is for administrators, so everybody in this test signs in as the first one.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {copyFileSync, mkdirSync, readFileSync, writeFileSync, mkdtempSync, rmSync} from "node:fs";
import {createServer} from "node:net";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {setTimeout as delay} from "node:timers/promises";

const exe = process.platform === "win32" ? "risorgimento.exe" : "risorgimento";
const dir = mkdtempSync(join(tmpdir(), "italia-victory-"));
const hostPath = join(dir, exe);
const socket = createServer().listen(0, "127.0.0.1");
await once(socket, "listening");
const port = socket.address().port;
socket.close();
await once(socket, "close");

let server, wasm, submitted;
const html = new Map(), attrs = new Map();
const decode = (ptr, len) => Buffer.from(wasm.memory.buffer, ptr, len).toString();
const host = {
  html(p, n, q, m) { html.set(decode(p, n), decode(q, m)); },
  post(p, n) { submitted = JSON.parse(decode(p, n)); },
  attr(p,n,q,m,v,k){attrs.set(decode(p,n)+"."+decode(q,m),decode(v,k));}, mesh() {}, alert() {}
};
function send(event,width=1200,height=800) {
  const bytes = Buffer.from(event), ptr = wasm.allocate(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  wasm.event(ptr, bytes.length, width, height, 0);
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
    env:{...process.env, IV_DATABASE_PATH:"saves/italia.sqlite3", IV_PUBLIC_URL:"", FIREBASE_KEY:"",FIREBASE_PRIVATE_KEY:"", STRIPE_SECRET_KEY:"", STRIPE_WEBHOOK_SECRET:""}});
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
async function sign(path, data) {
  const response = await fetch(url + "/api/" + path, {
    method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(data)
  });
  assert.equal(response.status, 200, path);
  return response.headers.get("set-cookie").split(";")[0];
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
// The red button of the order in review: Attack, or Attack anyway across closed land.
const confirmOrder = () => action(html.get("panel").match(/class='danger' data-action='(launch|trespass)'/)[1]);
try {
  copyFileSync(process.env.IV_TEST_HOST||join("target", "release", exe), hostPath);
  mkdirSync(join(dir,"data"));
  const prices = JSON.parse(readFileSync("data/prices.json","utf8"));
  const tree = JSON.parse(readFileSync("data/research.json","utf8"));
  tree.find(t=>t.id==="ballistics").name = "Custom Ballistics";
  writeFileSync(join(dir,"data","research.json"), JSON.stringify(tree));
  const conquest = JSON.parse(readFileSync("data/conquest.json","utf8"));
  conquest.full_happiness_pct=215;
  writeFileSync(join(dir,"data","conquest.json"),JSON.stringify(conquest));
  const politics = JSON.parse(readFileSync("data/politics.json","utf8"));
  politics.points=9;
  writeFileSync(join(dir,"data","politics.json"),JSON.stringify(politics));
  prices.starting_tokens = 57;
  prices.items.warehouse.gold = 213;
  writeFileSync(join(dir,"data","prices.json"), JSON.stringify(prices));
  await start();
  const catalog = await (await fetch(url+"/catalog.json")).text();
  assert.equal(JSON.parse(JSON.parse(catalog)[0]).starting_tokens,57);
  assert.equal(JSON.parse(JSON.parse(catalog)[2]).full_happiness_pct,215);
  assert.equal(JSON.parse(JSON.parse(catalog)[3]).points,9);
  const binary = await (await fetch(url + "/game.wasm")).arrayBuffer();
  wasm = (await WebAssembly.instantiate(binary, {host})).instance.exports;
  send("catalog:"+catalog);
  send("geo:" + await (await fetch(url + "/api/map")).text());
  send("resize");
  // Neither a visitor nor a player with an account gets into the simulation.
  const player = await sign("register", {name:"Player", email:"player@test.invalid", password:"sample password 123"});
  for (const Cookie of ["", player]) {
    assert.equal((await fetch(url + "/api/game", {headers: {...headers, Cookie}})).status, 403);
    assert.equal((await fetch(url + "/api/command", {
      method: "POST", headers: {...headers, Cookie}, body: '{"Join":{"region":3,"name":"Player"}}'
    })).status, 403);
  }
  headers.Cookie = await sign("login", {email:"admin", password:"admin"});
  const lobby = await fetch(url + "/api/game", {headers});
  assert.equal(lobby.status, 401);
  send("lobby:" + await lobby.text());
  assert.equal(overlay().match(/data-action='join:/g).length, 20);
  assert.match(overlay(), /15 level 1 troops and 12 workers/);
  send("name:Marco");
  const opening = await state(action("join:11"));
  assert.equal(opening.network.regions[11].tokens,57);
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
  // The clock obeys the administrator from the first moment. It stands until they start it.
  assert.equal(opening.speed, 0);
  assert.match(html.get("action"), /data-action='play'.+>Play</);
  assert.equal((await state(action("play"))).speed, 1);
  assert.match(html.get("action"), /data-action='play'.+>Pause</);
  for (const speed of [5, 20, 100]) {
    const running = await state(action("speed:" + speed));
    assert.equal(running.speed, speed);
    await delay(300);
    assert.ok((await state()).now > running.now, "The clock runs at " + speed);
  }
  assert.equal((await state(action("play"))).speed, 0);
  // The simulation starts on the date and the time in Italy, and a season is 365 days.
  const fresh = await state({Reset: 11});
  const date = (g, at=g.now) => new Date(Date.UTC(2026, 0, 1) + (g.epoch + at)*6e4);
  const shown = (g, at) => {
    const [d, m, y] = date(g, at).toUTCString().split(" ").slice(1);
    return `${+d} ${m} ${y}`;
  };
  const clock = new Intl.DateTimeFormat("sv", {timeZone:"Europe/Rome", dateStyle:"short", timeStyle:"short"});
  assert.ok(Math.abs(date(fresh) - Date.parse(clock.format() + "Z")) <= 6e4);
  assert.match(html.get("launch"), /open:victory/);
  send("key:w");
  assert.match(overlay(), /open:victory/);
  send("key:v");
  assert.equal(overlay().match(/<article class='goal-card/g).length, 9);
  assert.equal(fresh.victory.deadline, 365*1440);
  assert.ok(overlay().includes(shown(fresh, fresh.victory.deadline)), shown(fresh, fresh.victory.deadline));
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
  send("market");
  const openSites=()=>[...html.get("labels").matchAll(new RegExp('data-site="true" data-action="node:(\\d+)" data-drop="node:\\d+" data-province="'+target+'"','g'))].map(m=>m[1]);
  const civicSite=openSites()[0];
  const civicState=await state(action("place-at:"+civicSite));
  assert.equal(civicState.provinces[target].civic.sites[0],Number(civicSite));
  send("key:v");
  assert.equal(science().match(/data-action='services:(\d+)'/)[1], target);
  send("services:" + target);
  assert.match(html.get("panel"), /Public fountains/);
  send("water");
  // An intersection has room for one thing, so the fountains need another one.
  const waterSite=openSites()[0];
  assert.ok(waterSite&&!openSites().includes(civicSite));
  submitted=null;
  send("place-at:"+civicSite);
  assert.equal(submitted,null);
  const crowded=await fetch(url+"/api/command",{method:"POST",headers,body:JSON.stringify({Junction:{Civic:{area:Number(civicSite),kind:"Water"}}})});
  assert.equal(crowded.status,422);
  const waterState=await state(action("place-at:"+waterSite));
  assert.equal(waterState.provinces[target].civic.sites[1], Number(waterSite));
  await state({Advance: 720});
  let won;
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
    won = g;
  }
  // Half a day before the first of the nine nights passes midnight only from the afternoon on.
  assert.equal(won.now, (fresh.now < 720 ? 9 : 10) * 1440);
  assert.match(overlay(), /Lazio wins/);
  assert.match(overlay(), /Scientific breakthrough/);
  assert.ok(overlay().includes(shown(won)), shown(won));
  assert.match(html.get("action"), /open:result/);
  const guestState = await (await guest({Join: {region: 9, name: "Guest"}})).json();
  send("state:" + JSON.stringify(guestState));
  assert.match(overlay(), /Final results/);
  // Whoever is in the simulation runs it, also from a second browser.
  assert.equal(guestState.players.find(p => p.region === 9).host, true);
  assert.match(overlay(), /free-play/);
  await state();
  send("key:Escape");
  send("key: ");
  assert.match(overlay(), /Continue in free play/);
  await stop();
  await start();
  // Neither browser has connected since the restart, so another one may take over from them.
  const newBrowser = {...headers, "X-Player":"victory-test-newcomer"};
  const reserved = await (await fetch(url + "/api/game", {headers:newBrowser})).json();
  assert.deepEqual([reserved.regions[11].free, reserved.regions[11].player], [true, "Marco"]);
  assert.deepEqual([reserved.regions[9].free, reserved.regions[9].player], [true, "Guest"]);
  const saved = await state();
  assert.equal((await guest({Switch:11})).status, 409);
  assert.equal(saved.now, won.now);
  assert.equal(saved.speed, 0);
  assert.equal(saved.victory.result.wins[0].path, "Science");
  await state(action("free-play"));
  const continued = await state({Advance: 1440});
  assert.equal(continued.now, won.now+1440);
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
  assert.deepEqual(reset.camps[aosta].army, [5, 5, 5, 0, 0]);
  assert.equal(reset.camps[aosta].workers, 12);
  assert.deepEqual(reset.levels[1], [1, 1, 1]);
  assert.equal((await guest({Join: {region: 9, name:"Guest"}})).status, 200);
  // The second browser starts and stops the clock as well.
  assert.equal((await (await guest({Speed:5})).json()).speed, 5);
  assert.equal((await (await guest({Speed:0})).json()).speed, 0);
  assert.equal((await guest({Switch:2})).status, 200);
  const switched = await (await fetch(url + "/api/game", {headers:newBrowser})).json();
  assert.equal(switched.regions[9].free, true);
  assert.equal(switched.regions[2].free, false);
  assert.equal(reset.victory.result, null);
  assert.equal(reset.victory.progress[11].research.completed, 0);
  // Run real marketplace and coalition commands from the packaged interface.
  send("marketplace");send("goods:3");send("trade-side:2");
  assert.match(html.get("panel"),/class='operations post'/);
  const listed = await state(action('form:{"form":"post","good":"3","qty":"7","price":"42"}'));
  assert.equal(listed.network.regions[1].reserve[3],reset.network.regions[1].reserve[3]-7);
  const lot = listed.network.commerce.listings.find(l=>l.owner===1);
  const buyer = reset.provinces.findIndex(p=>p.owner===2);
  const purchase = {Trade:{Take:{province:buyer,listing:lot.id}}};
  const bought = await (await guest(purchase)).json();
  // The payment is there at once. The goods are on the road without another click.
  assert.equal(bought.network.commerce.loads[0].terms.qty,7);
  assert.equal((await guest(purchase)).status,422);
  const paid = await state();
  assert.equal(paid.regions[1].gold,listed.regions[1].gold+42);
  // A request for one player waits behind a number on the Market button of that player.
  const favour = {Trade:{Post:{province:buyer,wanted:true,good:4,qty:5,price:{good:null,amount:60},audience:{Player:1}}}};
  assert.equal((await guest(favour)).status,200);
  const asked = await state();
  send("marketplace");
  assert.match(html.get("panel"),/For you/);
  assert.match(html.get("panel"),/economy_tab:2' aria-pressed='true'/);
  assert.match(html.get("launch"),/badge'>1</);
  const helped = await state(action(html.get("panel").match(/data-action='(act:[^']+Take[^']+)'/)[1]));
  assert.equal(helped.regions[1].gold,asked.regions[1].gold+60);
  assert.equal(helped.network.regions[1].reserve[4],asked.network.regions[1].reserve[4]-5);
  assert.doesNotMatch(html.get("launch"),/badge'>1</);
  send("open:coalitions");
  const group = await state(action('form:{"form":"create-group","name":"Alps","open":"0","charter":"Transit"}'));
  const id = group.network.coalitions[0].id;
  const invite = overlay().match(/data-action='(act:[^']+)'[^>]*>Invite</)[1];
  await state(action(invite));
  const pending = await (await fetch(url+"/api/game",{headers:guestHeaders})).json();
  assert.deepEqual(pending.network.coalitions[0].invites,[2]);
  assert.equal((await guest({CoalitionOrder:{Respond:[id,true]}})).status,200);
  const team = await state();
  assert.deepEqual(team.network.coalitions[0].members,[1,2]);
  send("open:diplomacy");
  assert.match(overlay(),/Alps/);
  assert.doesNotMatch(overlay(),/Remove|Leave coalition|Invite<|Apply to join/);
  send("mode:3");send("pick:"+aosta);
  const site = html.get("panel").match(/data-action='(node:\d+)'/)[1];
  send(site);
  // Warehouses stand only in the main town. The rest of the road network keeps its own buildings.
  assert.doesNotMatch(html.get("panel"),/site:warehouse/);
  send("deselect");send("pick:"+aosta);
  assert.doesNotMatch(html.get("panel"),/place:warehouse/);
  submitted=null;
  send("place:barricade");
  assert.equal(submitted,null);
  assert.equal(attrs.get("game.data-placement"),"barricade");
  assert.match(html.get("ghost-model"),/mbarricade/);
  assert.ok(html.get("labels").includes('data-site="true" data-action="'+site+'"'));
  send("cancel-placement");
  assert.equal(attrs.get("game.data-placement"),"");
  assert.equal(submitted,null);
  const order = what => html.get("panel").match(new RegExp("data-action='(act:[^']+"+what+"[^']*)'"))[1];
  const build = action(order('"warehouse"'));
  const depot = build.Junction.Build[0];
  const built = await state(build);
  assert.equal(built.regions[1].gold,team.regions[1].gold-213);
  const stocked = await state(action(order("Rush")));
  assert.equal(stocked.network.nodes[depot].warehouse,true);
  // The warehouse stands on top of the exchange, with its trucks.
  send("mode:1");send("economy_tab:2");
  const trucks=()=>html.get("panel").match(/class='trucks'.*?<b>(\d+)<small>\/ (\d+)/s).slice(1).map(Number);
  assert.deepEqual(trucks(),[0,0]);
  await state(action(order('"truck"')));
  let ready = await state(action(order("Rush")));
  assert.equal(ready.network.nodes[depot].trucks,1);
  assert.deepEqual(trucks(),[1,1]);
  // With it a region swaps one good for another, and so does whoever answers.
  send("partner:5");
  assert.match(html.get("panel"),/class='operations swap'/);
  send("pick-good:0");send("swap-good:3");send("pick-good:1");send("swap-good:4");
  const swap=action('form:{"form":"swap","qty":"10","amount":"4"}').Trade.Post;
  assert.deepEqual(swap,{province:aosta,wanted:false,good:3,qty:10,price:{good:4,amount:4},audience:{Player:2}});
  const offered=await state({Trade:{Post:swap}});
  const proposal=offered.network.commerce.listings.at(-1).id;
  assert.equal((await guest({Trade:{Take:{province:buyer,listing:proposal}}})).status,422);
  const asGuest=async()=>send("state:"+await (await fetch(url+"/api/game",{headers:guestHeaders})).text());
  await asGuest();send("marketplace");
  assert.match(html.get("panel"),/For you.*Needs a warehouse/s);
  assert.equal((await guest(action(order('"warehouse"')))).status,200);
  await asGuest();send("marketplace");
  assert.equal((await guest(action(order("Rush")))).status,200);
  assert.equal((await guest({Trade:{Take:{province:buyer,listing:proposal}}})).status,200);
  ready=await state();
  assert.equal(ready.network.regions[1].reserve[4],offered.network.regions[1].reserve[4]+4);
  // The production page lists eight goods, and the headline names what the province develops.
  send("quick:stock:"+aosta);
  assert.equal(html.get("panel").match(/data-action='lens-goods:\d'/g).length,8);
  const headline=()=>html.get("panel").match(/class='develops'.*?<strong>(.*?)<\/strong>/s)[1];
  assert.equal(headline(),"Iron");
  assert.doesNotMatch(html.get("panel"),/class='goods lines'/);
  send("choose-product");
  // Eight goods to choose from. Aosta has iron, wood and gold, and what it lacks stays locked.
  const cards=()=>[...html.get("panel").match(/class='goods lines'.*?<h3>/s)[0].matchAll(/<button (.*?)>.*?<strong>(.*?)<\/strong>/gs)]
    .map(([,rules,name])=>({name,rules}));
  const chosen=()=>cards().filter(c=>c.rules.includes("aria-pressed='true'")).map(c=>c.name);
  assert.deepEqual(cards().map(c=>c.name),["Food","Wood","Stone","Iron","Oil","Gold bullion","Electronics","Silicon"]);
  assert.deepEqual(cards().filter(c=>c.rules.includes("disabled")).map(c=>c.name),["Oil","Electronics","Silicon"]);
  assert.deepEqual(chosen(),["Iron"]);
  const refusal=await fetch(url+"/api/command",{headers,method:"POST",body:JSON.stringify({Produce:[aosta,3]})});
  assert.equal(refusal.status,422);
  ready=await state(action(order('"Produce":\\['+aosta+",5")));
  assert.equal(ready.camps[aosta].product,5);
  // The list closes on the new headline, and the balance sheet marks the same good.
  assert.equal(headline(),"Gold bullion");
  assert.doesNotMatch(html.get("panel"),/class='goods lines'/);
  assert.match(html.get("panel"),/class='develops' data-waits='true'.*6h 00m/s);
  assert.match(html.get("panel"),/class='product' data-action='lens-goods:5'/);
  send("choose-product");assert.deepEqual(chosen(),["Gold bullion"]);send("choose-product");
  // The corner of the Economy map adds up the region. A good opens on the map and closes again.
  const tiles=()=>[...html.get("balance").matchAll(/data-action='lens-goods:(\d)' aria-pressed='(\w+)'.*?<strong>(.*?)<\/strong><b class='\w+'>(.*?)<i>/gs)].map(m=>m.slice(1));
  assert.equal(tiles().length,8);
  assert.deepEqual(tiles()[5],["5","false","Gold bullion","+48"]);
  send("lens-goods:5");
  assert.deepEqual(tiles()[5],["8","true","Gold bullion","+48"]);
  send("lens-goods:8");
  send("fold-balance");assert.equal(tiles().length,0);assert.match(html.get("balance"),/Profit and loss a day/);
  send("fold-balance");assert.equal(tiles().length,8);
  // An open good says where it comes from, with the ways to get more of it.
  send("lens-goods:1");
  assert.match(html.get("panel"),/class='ledger'.*data-action="trade:1".*data-action="sell:1"/s);
  send("sell:1");
  assert.match(html.get("panel"),/class='operations post'/);
  // Computer governments sell nothing: the market waits for a player.
  send("marketplace");send("trade-side:0");send("goods:1");
  assert.match(html.get("panel"),/No player sells it now/);
  const own=new Set(ready.players.map(p=>p.region));
  assert.ok(ready.network.commerce.listings.every(l=>own.has(l.owner)));
  assert.equal((await guest({Trade:{Post:{province:buyer,wanted:false,good:1,qty:60,price:{good:null,amount:55},audience:"Market"}}})).status,200);
  assert.equal((await guest({Trade:{Post:{province:buyer,wanted:false,good:1,qty:40,price:{good:null,amount:22},audience:"Market"}}})).status,200);
  ready=await state();
  // The market lists what others sell of a good, the cheapest first. A buyer only says how much.
  send("marketplace");send("trade-side:0");send("goods:1");
  assert.match(html.get("panel"),/<h1>Valle d.Aosta<\/h1>/);
  const offers=()=>[...html.get("panel").matchAll(/data-action='till:buy:(\d+)'/g)].map(m=>+m[1]);
  const wood=ready.network.commerce.listings.filter(l=>l.good===1).sort((a,b)=>a.price.amount/a.qty-b.price.amount/b.qty);
  assert.equal(wood.length,2);
  assert.deepEqual(offers(),wood.map(l=>l.id));
  const cheapest=wood.find(l=>l.id===offers()[0]);
  assert.doesNotMatch(html.get("panel"),/class='operations till'/);
  send("till:buy:"+cheapest.id);
  // The window shows what the number costs, and OK. Enter does the same.
  const pay=()=>action(html.get("till-out").match(/data-action='(act:[^']+)'/)[1]).Trade;
  send("till-qty:30");
  assert.ok(html.get("till-out").includes(">"+Math.ceil(cheapest.price.amount*30/cheapest.qty)+"<"));
  assert.deepEqual(pay().Buy,{listing:cheapest.id,province:aosta,qty:30});
  send("till:buy:"+cheapest.id);send("till-qty:30");
  assert.deepEqual(action('form:{"form":"till","qty":"30"}').Trade.Buy,{listing:cheapest.id,province:aosta,qty:30});
  send("till:buy:"+cheapest.id);send("till-qty:99999");
  assert.deepEqual(pay().Take,{listing:cheapest.id,province:aosta});
  // A sale has one form, and nothing next to it buys on its own.
  send("trade-side:2");
  assert.match(html.get("panel"),/class='operations post'/);
  assert.doesNotMatch(html.get("panel"),/"Exchange"/);
  // Goods move at once between own provinces only.
  const abroad={region:1,home:aosta,other:buyer,partner:2,good:1,amount:50,import:false};
  assert.equal((await fetch(url+"/api/command",{headers,method:"POST",body:JSON.stringify({Exchange:[abroad,0,false]})})).status,422);
  // The seller takes the offers back, and the market is empty again.
  for(const lot of wood)assert.equal((await guest({Trade:{Close:lot.id}})).status,200);
  ready=await state();
  // Goods go in and out of the warehouse from its card.
  send("economy_tab:2");send("shelf");send("till:shelf:1");send("till-qty:50");
  assert.deepEqual(pay().Store,{area:depot,good:1,qty:50,withdraw:false});
  send("shelf");send("trade-side:0");
  send("open:research");
  const investment=()=>Array.from(overlay().matchAll(/data-action='(act:[^']+ballistics[^']+)'/g),m=>m[1]);
  const first = await state(action(investment()[0]));
  assert.equal(first.network.regions[1].invested,62);
  assert.equal(first.network.regions[1].completed.length,0);
  const completed = await state(action(investment().at(-1)));
  assert.equal(completed.now,first.now);
  assert.deepEqual(completed.network.regions[1].completed,["ballistics"]);
  assert.equal(completed.network.regions[1].invested,250);
  send("mode:0");
  const spyTarget=reset.provinces.findIndex(p=>p.owner===11);
  send("pick:"+spyTarget);
  assert.match(html.get("panel"),/Send spy/);
  assert.deepEqual(completed.camps[spyTarget].army,[0,0,0,0,0]);
  // How people feel and live abroad, and what they make, is a secret until a spy tells it.
  {
    const life=g=>["happiness","jobs","wealth","taxes"].map(k=>g.provinces[spyTarget][k]);
    assert.deepEqual(life(completed),[0,0,0,0]);
    // The allies in the coalition tell each other.
    const known=completed.provinces.filter(p=>!p.veil),read=known.length;
    assert.deepEqual([...new Set(known.map(p=>p.owner))],[1,2]);
    send("mode:2");
    assert.match(html.get("panel"),/data-action=.open:espionage/);
    assert.doesNotMatch(html.get("panel"),/class='mood'|class='reasons'/);
    const badges=[...html.values()].join("").match(/class="unitcount"[^>]*>\d+%/g)||[];
    assert.ok(badges.length>0&&badges.length<=read);
    assert.equal(html.get("provinces").match(/fill="#4c6074"/g).length,completed.provinces.length-read);
    send("mode:1");
    assert.match(html.get("panel"),/data-action=.open:espionage/);
    assert.doesNotMatch(html.get("panel"),/class='sheet'|class='develops'|class='figures'/);
    assert.equal(html.get("provinces").match(/fill="#4c6074"/g).length,completed.provinces.length-read);
    send("open:rankings");
    // The rule of the score, then the treasuries of the two allies.
    assert.equal(overlay().match(/\d gold/g).length,3);
    send("open:");
  }
  send("mode:0");
  send("pick:"+spyTarget);
  send("open:espionage");
  // Every side a spy can watch and every mission shows its risk, and what research still locks
  // leads there.
  const risks=[...overlay().matchAll(/<strong class='(?:low|fair|high)'>(\d+)%/g)].map(m=>+m[1]);
  assert.equal(risks.length,8);
  assert.ok(risks.every((risk,k)=>!k||risk>risks[k-1]));
  assert.equal(overlay().match(/data-action='study:agents'/g).length,3);
  assert.match(overlay(),/2 spies free/);
  // One press sends a spy to stay, another turns it, and the screen follows at once.
  const press=(order,focus)=>state(action(overlay().match(`data-action='(act:{"${order}":\\[\\d+,"${focus}"\\]})'`)[1]));
  const dispatched=await press("PostSpy","Economy");
  assert.equal(dispatched.network.agents[0].target,spyTarget);
  assert.equal(dispatched.network.cipher,0);
  assert.match(overlay(),/Spy en route/);
  assert.doesNotMatch(overlay(),/class='findings'/);
  const reads=game=>!!game.books?.regions[11];
  assert.ok(!reads(dispatched));
  // Nobody is caught on the way.
  const economy=await state({Advance:120});
  assert.match(overlay(),/class='books'/);
  assert.ok(reads(economy));
  assert.ok(economy.books.provinces[spyTarget].made.some(n=>n>0));
  assert.deepEqual(economy.camps[spyTarget].army,[0,0,0,0,0]);
  const intel=await press("Refocus","Troops");
  assert.equal(intel.now,economy.now);
  assert.ok(!reads(intel));
  assert.ok(intel.camps[spyTarget].army.some(n=>n>0));
  assert.match(overlay(),/class='findings'.+class='roll'/);
  send("close");
  assert.match(html.get("panel"),/aria-pressed='true'[^>]*>.{0,200}Troops/);
  await state({RecallSpy:spyTarget});
  const later = await state({Advance:2880});
  assert.deepEqual(later.camps[spyTarget].army,[0,0,0,0,0]);
  assert.deepEqual(later.network.regions[1].completed,["ballistics"]);
  // Days later computer governments still offer nothing.
  assert.deepEqual(later.network.commerce.listings,[]);
  assert.ok(later.network.regions[1].reserve[3] >= ready.network.regions[1].reserve[3]);
  // Run the same WASM client as a campaign owner. No clock path should submit anything.
  wasm = (await WebAssembly.instantiate(binary,{host})).instance.exports;
  send("catalog:"+catalog);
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
  assert.equal(action("order:ad").Send.to,foreign);
  assert.equal(action("order:talk").Send.kind,"Diplomacy");
  assert.equal(action("order:aid").Send.kind,"Aid");
  assert.equal(overlay(),"");
  assert.doesNotMatch(html.get("launch"),/open:ledger|open:army|Forces/);
  assert.match(html.get("panel"),/class='passing negative'/);
  assert.doesNotMatch(html.get("panel"),/"Care"|class='gates'/);
  // An own province shows the trust of its people, its guard against spies and its border.
  const home=reset.provinces.findIndex(p=>p.owner===reset.region);
  send("pick:"+home);
  const orders=()=>[...html.get("panel").matchAll(/data-action='act:([^']+)'/g)].map(m=>JSON.parse(m[1]));
  assert.deepEqual(orders().flatMap(o=>o.Care?[o.Care]:[]),[[home,"Meeting"],[home,"Aid"],[home,"Guard"]]);
  assert.match(html.get("panel"),/Trust of the people<\/b><strong>0%/);
  assert.deepEqual(orders().flatMap(o=>o.Border?[o.Border.Set[2]]:[]),[true,false,null]);
  assert.match(html.get("panel"),/aria-pressed='true'>[^]*?<span>By treaty/);
  const trusted=await state({Care:[home,"Meeting"]});
  assert.equal(trusted.provinces[home].trust,10);
  assert.match(html.get("panel"),/<strong>10%<\/strong>/);
  assert.match(html.get("panel"),/<button type='button' class='deed'[^>]*disabled/);
  assert.equal((await state({Care:[home,"Guard"]})).provinces[home].guard,1);
  await state(orders().find(o=>o.Border?.Set[2]===false));
  assert.match(html.get("labels"),/href="#i-lock"/);
  // The list lets one region through and leaves the others where they are.
  assert.doesNotMatch(html.get("panel"),/class='nations'/);
  send("gates");
  const gate=()=>html.get("panel").match(/class='nations'>([^]*?)<\/div>/)[1];
  assert.equal(gate().match(/aria-pressed='false'/g).length,19);
  await state(JSON.parse(gate().match(/act:([^']+)'/)[1]));
  assert.equal(gate().match(/aria-pressed='true'/g).length,1);
  assert.match(html.get("labels"),/href="#i-unlock"/);
  send("gates");
  send("state:"+JSON.stringify({...reset,speed:1}));
  send("open:diplomacy");assert.match(overlay(),/Found a coalition/);
  assert.equal(overlay().match(/data-action='peer:/g).length,19);
  send("open:coalitions");assert.match(overlay(),/Make a coalition/);
  send("open:research");assert.match(overlay(),/gold invested/);
  assert.doesNotMatch(overlay(),/48h per project/);
  assert.match(overlay(),/Custom Ballistics/);
  // A project opens the branch it belongs to and links to the ones it needs.
  send("study:automation");
  assert.match(overlay(),/data-action='lab:1' aria-pressed='true'>Industry/);
  assert.match(overlay(),/class='lab-need' data-action='study:logistics'/);
  assert.doesNotMatch(overlay(),/InvestTech/);
  send("study:logistics");
  assert.match(overlay(),/data-action='lab:0' aria-pressed='true'>Army/);
  send("study:unit:0");assert.match(overlay(),/Level 1 of 3/);
  // One tap drafts a whole government. Nothing is sent before Apply.
  send("open:government");
  assert.match(overlay(),/<small>Form of government<\/small><b>Regional council/);
  assert.equal(overlay().match(/class='policy [a-z]+ vacant'/g).length,3);
  assert.doesNotMatch(overlay(),/data-action='reform'|Welfare/);
  submitted=null;
  send("plan:1");
  assert.equal(submitted,null);
  assert.match(overlay(),/data-action='plan:1' aria-pressed='true'/);
  assert.match(overlay(),/Apply · 100 influence/);
  assert.deepEqual(action("reform").Reform,["Junta",["Shock","Blitz","TaxReform","Conscription"]]);
  send("reform-reset");
  assert.doesNotMatch(overlay(),/data-action='reform'/);
  // Taking a policy out leaves its list on the slot that is empty now.
  send("plan:1");send("desk:2");send("card:8");
  assert.match(overlay(),/class='policy wildcard vacant' data-action='desk:4' aria-expanded='true'/);
  assert.match(overlay(),/Apply · 90 influence/);
  send("reform-reset");
  send("desk:1");
  assert.match(overlay(),/data-action='card:0'/);
  assert.doesNotMatch(overlay(),/data-action='card:5'|Welfare/);
  send("card:0");
  assert.deepEqual(action("reform").Reform,["Council",["TaxReform"]]);
  send("reform-reset");
  send("open:");send("mode:3");
  for (const [width,height] of [[1200,800],[390,844]]){
    send("resize",width,height);
    send("deselect");
    assert.equal(html.get("panel"),"");
    assert.equal(attrs.get("game.data-inspector"),"closed");
    send("orders:pick:"+aosta);
    assert.equal(html.get("orders"),"");
    send("pick:"+aosta);
    assert.match(html.get("panel"),/plots free/);
    const node=html.get("panel").match(/data-action='(node:\d+)'/)[1];
    // A long press on an intersection selects it and leads to what can be built there.
    send("orders:"+node);
    assert.equal(attrs.get("game.data-inspector"),"closed");
    assert.match(html.get("labels"),new RegExp('junction chosen"[^>]*data-action="'+node+'"'));
    const lead=html.get("orders").match(/data-action='(inspect-node:\d+)'[^]*<b>Build<\/b><small>\d+ buildings? possible now/)[1];
    for(const way of [lead,"yard"]) {
      send("orders:"+node);
      send(way);
      assert.equal(attrs.get("game.data-inspector"),"open");
      const list=html.get("panel");
      assert.ok(list.includes("id='junction-"+node.slice(5)+"'"),way);
      for(const work of ["barracks","motor_pool","arsenal","radar","bunker","barricade","trap","market_hall","fountains"])
        assert.ok(list.includes("data-action='site:"+work+"'"),work);
      assert.doesNotMatch(list,/data-action='(place|station):/);
    }
    // Without an intersection the same list comes first and the place on the map afterwards.
    send("deselect");
    send("yard");
    assert.match(html.get("panel"),/id='yard'.+data-action='place:radar' >/s);
    assert.match(html.get("lens"),/data-action='yard' aria-pressed='true'/);
    submitted=null;
    send("place:radar");
    assert.equal(attrs.get("game.data-inspector"),"closed");
    assert.equal(attrs.get("game.data-placement"),"radar");
    send("key:Escape");
    assert.equal(attrs.get("game.data-placement"),"");
    assert.match(html.get("panel"),/id='yard'/);
    assert.equal(submitted,null);
    send("mode:5");
    assert.doesNotMatch(html.get("lens"),/data-action='yard'/);
    send("mode:3");send("pick:"+aosta);
    const camera=attrs.get("atlas.viewBox");
    // The Region view builds. Workers are in the Economy view and the army in its own.
    assert.doesNotMatch(html.get("panel"),/data-action="(tab|hire|train)/);
    send("mode:1");send("economy_tab:3");
    assert.match(html.get("panel"),/Hire worker/);
    assert.equal(action("hire").Queue[1],"Hire");
    // Nobody hires for others.
    send("pick:"+foreign);
    assert.doesNotMatch(html.get("panel"),/economy_tab:3|Hire worker/);
    send("pick:"+aosta);
    send("mode:5");
    assert.doesNotMatch(html.get("panel"),/data-action="hire/);
    assert.ok(html.get("labels").includes('data-action="soldiers:'+aosta+'"'));
    send("tab:0");assert.match(html.get("panel"),/Train \+1/);
    send("tab:3");assert.match(html.get("panel"),/Infantry/);
    assert.equal(attrs.get("atlas.viewBox"),camera);
    send("soldiers:"+aosta);
    assert.equal(attrs.get("game.data-inspector"),"units");
    assert.match(html.get("panel"),/unit-step/);
    assert.doesNotMatch(html.get("panel"),/plots free/);
    send("choose:0:2");
    send("orders:"+foreign);
    const orders=html.get("orders");
    for(const what of ["Attack","Move here without attacking","Look at the city","Deselect the troops"])assert.ok(orders.includes("<b>"+what),what);
    const attack=orders.match(/class='attack' data-action='(attack-now:\d+)'/)[1];
    // An attack waits for one confirmation on the card of the same army.
    submitted=null;
    send(attack);
    assert.equal(submitted,null);
    assert.match(html.get("panel"),/This declares war on Lazio/);
    const order=confirmOrder().Junction.March;
    assert.deepEqual(order.army,[2,5,5,0,0]);
    assert.equal(order.attack,true);
    assert.equal(overlay(),"");
    // The same card sends them there without a fight. Closed land needs a word about that.
    const peaceful=html.get("panel").match(/class='secondary peaceful' data-action='(move-now:\d+)'/)[1];
    submitted=null;
    send(peaceful);
    assert.equal(submitted,null);
    assert.doesNotMatch(html.get("panel"),/declares war/);
    const walk=confirmOrder().Junction.March;
    assert.deepEqual([walk.to,walk.attack,walk.trespass],[order.to,false,true]);
    send("call-off");
    // Partners offer nothing but the move.
    const alone=await state(),league=structuredClone(alone);
    league.network.coalitions.push({id:9000,name:"League",charter:"",open:false,members:[alone.region,alone.provinces[foreign].owner],invites:[],applications:[]});
    send("state:"+JSON.stringify(league));
    send("orders:pick:"+foreign);
    assert.doesNotMatch(html.get("orders"),/attack-now:|without attacking/);
    assert.match(html.get("orders"),/<b>Move here</);
    // The land between them belongs to others, so the card asks about the road.
    send(html.get("orders").match(/class='move' data-action='(move-now:\d+)'/)[1]);
    assert.doesNotMatch(html.get("panel"),/declares war|move-now:/);
    const visit=confirmOrder().Junction.March;
    assert.deepEqual([visit.to,visit.attack],[order.to,false]);
    send("call-off");
    // Guests stand beside the troops of the holder and can be selected there.
    league.network.guests=[{region:alone.region,province:foreign,army:[3,0,0,0,0]}];
    send("state:"+JSON.stringify(league));
    assert.ok(html.get("labels").includes('data-action="soldiers:'+foreign+'" data-hold="soldiers:'+foreign+'" data-drop="pick:'+foreign+'"'));
    send("deselect");send("soldiers:"+foreign);
    assert.match(html.get("panel"),/3 of 3/);
    send("pick:"+aosta);
    assert.deepEqual(confirmOrder().Junction.March.army,[3,0,0,0,0]);
    send("call-off");
    send("state:"+JSON.stringify(alone));
    send("deselect");send("soldiers:"+aosta);send("choose:0:2");
    send("aim:soldiers:"+aosta+"|"+node);
    assert.ok(html.get("route").includes("data-destination='"+node.slice(5)+"'"));
    assert.match(html.get("route"),/tracked-path/);
    send("orders:"+node);
    assert.match(html.get("orders"),/data-action='half-now:\d+'/);
    const move=html.get("orders").match(/class='move' data-action='(move-now:\d+)'/)[1];
    const march=action(move).Junction.March;
    assert.equal(march.to,Number(node.slice(5)));
    for(let k=0;k<8;k++)send("in");
    // Every view hides the junctions out of sight.
    const junctions=new RegExp('data-drop="(node:\\d+)" data-province="'+foreign+'"');
    assert.doesNotMatch(html.get("labels"),junctions);
    assert.match(html.get("veil"),new RegExp('#p'+foreign+'"'));
    assert.doesNotMatch(html.get("veil"),new RegExp('#p'+aosta+'"'));
    const dark=html.get("veil");
    for(const mode of [0,1,2,3,4]){
      send("mode:"+mode);
      assert.doesNotMatch(html.get("labels"),junctions);
      assert.equal(html.get("veil"),dark);
    }
    // Empty intersections only show once there are troops to send.
    send("mode:5");send("deselect");
    assert.doesNotMatch(html.get("labels"),/data-drop="node:/);
    send("soldiers:"+aosta);
    assert.match(html.get("labels"),/data-drop="node:/);
    // An order can still go to one. Its number is read from a world where it is in sight.
    const now=await state(),near=structuredClone(now);
    near.provinces[foreign].owner=near.provinces[aosta].owner;
    send("state:"+JSON.stringify(near));
    const foreignJunction=html.get("labels").match(junctions)[1];
    send("state:"+JSON.stringify(now));
    assert.doesNotMatch(html.get("labels"),junctions);
    send("soldiers:"+aosta);send("choose:0:2");
    send("aim:soldiers:"+aosta+"|"+foreignJunction);
    assert.ok(html.get("route").includes("data-destination='"+foreignJunction.slice(5)+"'"));
    assert.doesNotMatch(html.get("route"),/to occupy|falls in|battle lost/);
    submitted=null;
    send(foreignJunction);
    assert.equal(submitted,null);
    const pointAttack=action("key:Enter").Junction.March;
    assert.equal(pointAttack.to,Number(foreignJunction.slice(5)));
    assert.equal(pointAttack.attack,true);
    send("mode:3");send("deselect");send("pick:"+aosta);
    submitted=null;
    send("build:3");
    assert.equal(submitted,null);
    assert.equal(attrs.get("game.data-placement"),"radar");
    assert.match(html.get("ghost-model"),/mtower/);
    const placement=action("place-at:"+node.slice(5)).Junction.Place;
    assert.equal(placement.area,Number(node.slice(5)));
    assert.equal(placement.kind,"Tower");
    send("deselect");send(node);
    assert.doesNotMatch(html.get("panel"),/site:warehouse/);
    assert.deepEqual(action("site:barricade").Junction.Build,[Number(node.slice(5)),"barricade"]);
    send("marketplace");send("goods:3");assert.match(html.get("panel"),/aria-pressed='true' title='Oil'/);
    assert.deepEqual(action('form:{"form":"post","good":"3","qty":"7","price":"42"}').Trade.Post,
      {province:aosta,wanted:false,good:3,qty:7,price:{good:null,amount:42},audience:"Market"});
    // A column on the road can be selected, redirected and called back.
    const marching=await state({Junction:{March:march}});
    const column=marching.orders.at(-1).id;
    send("mode:5");
    const [longPress,again]=["column:","orders:column:"].map(key=>'data-side="ours" data-action="column:'+column+'" data-hold="'+key+column+'"');
    assert.ok(html.get("movement").includes(longPress));
    // Its way is a dashed green line, also while nobody has selected it.
    const way=hue=>new RegExp('class=.march lane. d="[^"]+" stroke="'+hue+'" stroke-width="3" stroke-dasharray="9 8"');
    assert.match(html.get("movement"),way("#3fe07c"));
    assert.doesNotMatch(html.get("movement"),/class="tick"/);
    // A long press selects it. The place it is bound for stands out as the start of the next step,
    // and another long press on it offers to call it back.
    send("column:"+column);
    assert.ok(html.get("movement").includes(again));
    assert.match(html.get("movement"),/class="tick"/);
    assert.match(html.get("route"),/class="onward"/);
    send("orders:column:"+column);
    assert.match(html.get("orders"),/data-action='halt'/);
    send("key:Escape");send("key:Escape");
    assert.ok(html.get("movement").includes(longPress));
    assert.doesNotMatch(html.get("route"),/class="onward"/);
    // The pointer shows where the column is going.
    assert.ok(html.get("movement").includes('data-peek="column:'+column+'"'));
    send("peek:column:"+column);
    assert.match(html.get("peek"),/<b>Marching to .+<small>.+ left/);
    assert.match(html.get("route"),/tracked-path.+endpoint/);
    // The same goes for the columns of others, under the name of their region, and for crews.
    const own=marching.orders.at(-1), other=(own.region+1)%20;
    send("state:"+JSON.stringify({...marching,
      orders:[...marching.orders.slice(0,-1),{...own,region:other}],
      parties:[{from:aosta,to:own.to,region:marching.region,amount:2,start:marching.now,end:marching.now+90}]}));
    assert.match(html.get("peek"),/<small>[^<]+ · .+ left/);
    assert.match(html.get("route"),/tracked-path.+endpoint/);
    // Workers walk in the Economy view.
    send("mode:1");
    const crewKey=html.get("movement").match(/data-peek="(crew:[^"]+)"/)[1];
    send("peek:"+crewKey);
    assert.match(html.get("peek"),/Going to .+2 workers · 1h 30m left/);
    assert.match(html.get("route"),/tracked-path.+endpoint/);
    send("state:"+JSON.stringify(marching));
    send("peek:");
    assert.equal(html.get("peek"),"");
    assert.equal(html.get("route"),"");
    // Buildings say what they make, on both maps and with the numbers of the simulation.
    send("comuni:"+await (await fetch(url+"/api/comuni")).text());
    const {objects}=JSON.parse(readFileSync("data/comuni.topo.json","utf8"));
    const mine=JSON.parse(attrs.get("world.data-sites")).find(s=>objects.comuni.geometries[s[3]].properties.prov_acr==="AO")[3];
    const crew=marching.camps[aosta];
    const food=((36+12*(crew.assigned[0]+2*crew.fishing))*24).toLocaleString("en-US");
    send("mode:1");
    for(const [key,made] of [["town:"+aosta,"+"+food],["farms:"+aosta,"+"+food],["site:"+depot+":0","spaces free"]]) {
      send("peek:"+key);
      assert.ok(html.get("peek").includes(made),key);
      send("building:"+key);
      assert.equal(attrs.get("game.data-inspector"),"units");
      assert.ok(html.get("panel").includes(made),key);
    }
    send("pick:"+aosta);
    send("economy_tab:0");send("goods:0");
    assert.ok(html.get("panel").includes("+"+food));
    // A mine names its municipality and leads to the choice of goods for the whole province.
    send("mode:1");send("deselect");
    send("peek:worksite:"+mine);
    assert.match(html.get("peek"),/Gold mine in .+\+48/s);
    send("building:worksite:"+mine);
    assert.match(html.get("panel"),/<h1>Aosta<\/h1>.*class='develops'/s);
    // In the Region view a warehouse is a building. What lies in it is economy.
    send("mode:3");send("building:site:"+depot+":0");
    assert.match(html.get("panel"),/Warehouse/);
    assert.doesNotMatch(html.get("panel"),/spaces free|Open warehouse/);
    send("peek:nothing:1");
    assert.equal(html.get("peek"),"");
    // Every view shows its own subject and nothing of the others: on the map, around it and in
    // the panel of a province. This world has some of everything. The top bar alone always has
    // every figure of the region, the tokens with the Store and the account.
    const world=structuredClone(marching);
    world.camps[aosta].workers+=2;
    world.orders.push({...own,id:9001,kind:"Diplomacy",army:[0,0,0,0,0],men:0,trip:null,from:aosta,to:foreign});
    world.parties=[{from:aosta,to:own.to,region:marching.region,amount:2,start:marching.now,end:marching.now+90}];
    world.diplomacy.proposals.push({id:9002,from:11,offer:{to:marching.region},at:marching.now,until:marching.now+900});
    send("state:"+JSON.stringify(world));
    const subjects={
      3:/plots free|place:barricade/,
      5:/(soldiers|station):\d|Train \+|["']tab:[37]/,
      0:/class='leader|yield (war|calm)|relation-card|open:proposals|Diplomacy</,
      1:/hands:\d|crew:|worksite|economy_tab|lens-goods|todo/,
      2:/class='mood'|taxform|supply:\d|action='invest'/,
      4:/skybadge|sky-now|class='forecast'/,
    };
    const around=["labels","movement","showers","scenery","bar","ribbon","action","notes","balance","lens","panel"];
    for(const mode of [3,5,0,1,2,4]) {
      send("mode:"+mode);send("pick:"+aosta);
      const seen=around.map(id=>html.get(id)||"").join();
      const figures=["class='realm'","yield gold","yield influence","yield mind","yield troops","class='purse'","data-portal='tokens'","id='coin-count'","data-portal='store'","data-portal='account'"];
      assert.deepEqual(figures.filter(k=>!html.get("bar").includes(k)),[],"the bar in view "+mode);
      assert.equal(seen.includes('data-action="column:'+column+'"'),mode===5,"the column in view "+mode);
      for(const [view,mark] of Object.entries(subjects))
        assert.equal(seen.match(mark)?.[0]!==undefined,+view===mode,"view "+mode+": "+seen.match(mark)?.[0]+" of view "+view);
    }
    send("state:"+JSON.stringify(marching));
    send("mode:5");
    send("column:"+column);
    assert.equal(attrs.get("game.data-inspector"),"units");
    // Every place picked for a column is its next step. The steps it has go along.
    assert.equal(attrs.get("game.data-armed"),"next:"+column);
    const [id,steps]=action("pick:"+aosta).Then;
    assert.equal(id,column);
    assert.deepEqual(steps,[{to:depot,attack:false,trespass:false}]);
    const chained=await state({Then:[id,steps]});
    assert.deepEqual(chained.orders.at(-1).then,steps);
    assert.match(html.get("panel"),/<ol class='chain'>.*Then march to Aosta/s);
    assert.match(html.get("movement"),/class="step"/);
    send("orders:"+node);
    assert.match(html.get("orders"),/data-action='unstep:0'/);
    assert.deepEqual(action("unstep:0").Then,[column,[]]);
    await state({Then:[column,[]]});
    assert.doesNotMatch(html.get("panel"),/class='chain'/);
    // Or it leaves its road at once.
    send("steer");
    assert.equal(attrs.get("game.data-armed"),"column:"+column);
    assert.equal(action("pick:"+aosta).Redirect.id,column);
    submitted=null;
    send("pick:"+foreign);
    assert.equal(submitted,null);
    assert.equal(confirmOrder().Redirect.attack,true);
    send("key:Escape");
    assert.equal(attrs.get("game.data-armed"),"column:"+column);
    const recalled=await state(action("key:s"));
    assert.ok(recalled.orders.every(o=>o.id!==column));
    assert.deepEqual(recalled.camps[aosta].army,later.camps[aosta].army);
    send("deselect");
    assert.equal(attrs.get("game.data-armed"),"");
    // In a game from before an intersection had room for one thing alone, a barracks may share one
    // with a barricade.
    const campus=structuredClone(ready);
    const area=Number(site.slice(5));
    const camp=campus.camps[aosta];
    assert.equal(camp.plots[0].kind,"Barracks");
    camp.sites[0]=area;
    campus.network.nodes[area]={...campus.network.nodes[depot],warehouse:false,trucks:0,barricade:true};
    campus.regions[1].gold=5000;
    camp.stores=[5000,5000,5000];
    send("state:"+JSON.stringify({...campus,speed:1}));
    send("mode:3");send("deselect");
    // The marker as a whole answers only where there is room. This one answers on its shapes.
    const marker=html.get("labels").match(new RegExp('<g[^>]+data-drop="'+site+'"[^>]*>.*?<circle class="spot"[^>]*>'))[0];
    assert.doesNotMatch(marker.split(">")[0],/data-hold/);
    assert.equal(marker.split("data-hold='orders:"+site+"'").length,3);
    assert.match(html.get("labels"),/<g class="town junction[^>]+data-hold='orders:node:\d+'/);
    // A building of the player has a green outline and a list of its own. That of a stranger has
    // none, that of an ally a blue one and that of an enemy a red one.
    const barracks=()=>html.get("labels").match(new RegExp("<g[^>]+data-hold='orders:site:"+area+":0'[^>]+>"))[0];
    assert.match(barracks(),/data-side="ours"/);
    // Its people like the player enough to show what they built.
    const lost=campus.provinces.map((p,i)=>i===aosta?{...p,owner:8,influence:p.influence.map(()=>100)}:p);
    const bonds=[{a:1,b:8,kind:"Alliance",until:campus.now+9000}];
    const wars=[{attacker:8,defender:1,cause:"Surprise",since:campus.now,score:0}];
    for(const [side,ties] of [["",{}],["friend",{bonds}],["foe",{wars}]]){
      send("state:"+JSON.stringify({...campus,speed:1,provinces:lost,diplomacy:{...campus.diplomacy,bonds:[],wars:[],...ties}}));
      send(site);
      assert.match(barracks(),new RegExp('data-side="'+side+'"'));
    }
    send("deselect");
    send("state:"+JSON.stringify({...campus,speed:1}));
    // One list trains in a barracks and improves it, in the Region view and in the Troops view.
    // Nothing else can go up beside it.
    send("orders:"+site);
    const inRegion=html.get("orders");
    assert.match(inRegion,/Train Infantry/);
    assert.match(inRegion,/Upgrade/);
    assert.doesNotMatch(inRegion,/<b>Build<\/b>/);
    assert.equal(action(inRegion.match(/data-action='(act:[^']+Train[^']*)'/)[1]).Junction.Manage.area,area);
    // So does the page of the building.
    send(inRegion.match(/data-action='(site-details:[^']+)'/)[1]);
    assert.match(html.get("panel"),/data-action="train:0"/);
    assert.match(html.get("panel"),/data-action="improve:0"/);
    send("deselect");
    // A press on one of its buildings asks about that one.
    send("orders:site:"+area+":1");
    assert.match(html.get("orders"),/<b>Barricade<\/b>/);
    // The panel of the intersection offers nothing to build and clears what has no page.
    send("inspect-node:"+area);
    assert.doesNotMatch(html.get("panel"),/data-action='site:/);
    const clear=html.get("panel").match(/data-action="(act:[^"]+Demolish[^"]*)"/)[1].replaceAll("&quot;",'"');
    assert.equal(action(clear).Junction.Manage.site,"Barricade");
    send("deselect");
    // Others keep what they build to themselves. The player only looks.
    send("state:"+JSON.stringify({...campus,speed:1,provinces:campus.provinces.map((p,i)=>i===aosta?{...p,owner:2}:p)}));
    send("orders:"+site);
    assert.match(html.get("orders"),/data-action='building:site:\d+:0'/);
    assert.match(html.get("orders"),/disabled>.+<b>Build<\/b><small>Held by /);
    assert.doesNotMatch(html.get("orders"),/Demolish|Upgrade/);
    send("state:"+JSON.stringify({...campus,speed:1}));
    send("mode:5");
    send("orders:"+site);
    const sheet=html.get("orders");
    assert.match(sheet,/Train Infantry/);
    assert.match(sheet,/Upgrade/);
    const train=sheet.match(/data-action='(act:[^']+Train[^']*)'/)[1];
    const upgrade=sheet.match(/data-action='(act:[^']+Upgrade[^']*)'/)[1];
    assert.equal(action(train).Junction.Manage.area,area);
    assert.equal(action(upgrade).Junction.Manage.site.Plot[0],0);
    const next=sheet.match(/data-action='(orders:node:[^']+)'/)[1];
    send(next);
    assert.match(html.get("orders"),/Barricade/);
    const confirm=sheet.match(/data-action='(orders:confirm:[^']+)'/)[1];
    submitted=null;
    send(confirm);
    assert.equal(submitted,null);
    assert.match(html.get("orders"),/No refund/);
    assert.equal(action(html.get("orders").match(/data-action='(act:[^']+Demolish[^']*)'/)[1]).Junction.Manage.area,area);
    send("state:"+JSON.stringify({...reset,speed:1}));
    send("mode:3");
  }
  // Talents: a tap adds a point to the same draft, and nothing goes to the host before Apply.
  {
    const now=await state();
    const fresh=talents=>now.governments.map((v,i)=>i===now.region?{...v,talents,reset:0}:v);
    const later={...now,now:now.began+4*1440,governments:fresh([])};
    send("state:"+JSON.stringify(later));
    send("open:government");
    assert.match(overlay(),/data-action='plan:0'/);
    assert.match(overlay(),/data-action='wing:0'[^>]*>Government<b class='badge'>4<\/b>/);
    assert.match(overlay(),/4 of 9 points/);
    assert.equal(overlay().match(/data-action='talent:/g).length,28);
    submitted=null;
    for(const id of ["orators","orators","orators","voice"])send("talent:"+id);
    assert.equal(submitted,null);
    assert.match(overlay(),/Street orators 3\/3/);
    assert.match(overlay(),/Spend 6 points in the rows above first/);
    assert.deepEqual(action("reform").Talents,["orators","orators","orators"]);
    // A policy joins them, and one order sends both.
    send("desk:1");send("card:0");
    assert.match(overlay(),/Apply · 3 points · 10 influence/);
    assert.deepEqual(action("reform").Govern,["Council",["TaxReform"],["orators","orators","orators"]]);
    send("reform-reset");
    assert.doesNotMatch(overlay(),/data-action='reform'/);
    send("state:"+JSON.stringify({...later,governments:fresh(["orators"])}));
    send("wing:1");
    assert.match(overlay(),/Happy people/);
    send("wing:0");
    submitted=null;
    send("unlearn");
    assert.equal(submitted,null);
    assert.match(overlay(),/You start again from 0/);
    assert.equal(action("unlearn:1"),"ResetTalents");
    send("open:");
    send("state:"+JSON.stringify(now));
  }
  console.log("Passed multiplayer market, invitations, price overrides, funding, espionage, placement, junction preview, simulator victory, live clock and desktop and mobile-width controls.");
} finally {
  await stop();
  // Only the folder that this test made for itself.
  rmSync(dir, {recursive:true, force:true});
}
