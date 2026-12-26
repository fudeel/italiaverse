// Exercise a private copy of the exact portable build. Never point at a real account DB.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {copyFileSync,existsSync,mkdtempSync,readdirSync,rmSync} from "node:fs";
import {get} from "node:http";
import {createServer} from "node:net";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {setTimeout as delay} from "node:timers/promises";
import {randomBytes} from "node:crypto";

const dir=mkdtempSync(join(tmpdir(),"iv-accounts-"));
const exe=process.platform==="win32"?"Garibaldi.exe":"Garibaldi";
const file=join(dir,exe);
const socket=createServer().listen(0,"127.0.0.1");
await once(socket,"listening");
const port=socket.address().port;
socket.close();
await once(socket,"close");
const url="http://127.0.0.1:"+port;
let server,said="";
async function start(extra={},...args){
  said="";
  server=spawn(file,["--no-open","--port",String(port),...args],{cwd:dir,windowsHide:true,env:{
    ...process.env,IV_DATABASE_PATH:"test.sqlite3",IV_PUBLIC_URL:"",STRIPE_SECRET_KEY:"",STRIPE_WEBHOOK_SECRET:"",...extra
  }});
  for(const s of [server.stdout,server.stderr])s.on("data",b=>said+=b);
  for(let i=0;i<120;i++){
    if(server.exitCode!==null)throw Error("Server failed to start. "+said);
    if(await fetch(url+"/api/session").catch(()=>null))return;
    await delay(50);
  }
  throw Error("Server startup timed out");
}
async function stop(){
  if(server?.exitCode===null){const exit=once(server,"exit");server.kill();await exit;}
}
function client(){
  let cookie="";
  return async function call(path,body,status=200,headers={}){
    const res=await fetch(url+"/api/"+path,{
      method:body?"POST":"GET",body:JSON.stringify(body),
      headers:{Cookie:cookie,"Content-Type":"application/json",...headers}
    });
    const data=await res.json();
    assert.equal(res.status,status,path+" "+JSON.stringify(data).slice(0,120));
    const set=res.headers.get("set-cookie");
    if(set){
      assert.match(set,/HttpOnly; SameSite=Lax/);
      cookie=set.split(";")[0];
    }
    return data;
  };
}
// The commands of the server file, such as the one for a new password.
async function command(args,typed="",extra={}) {
  const cli=spawn(file,args,{cwd:dir,windowsHide:true,env:{...process.env,IV_DATABASE_PATH:"test.sqlite3",IV_PUBLIC_URL:"",...extra}});
  let text="";
  for(const s of [cli.stdout,cli.stderr])s.on("data",b=>text+=b);
  cli.stdin.end(typed);
  const [code]=await once(cli,"close");
  return {code,text};
}
// Ask for a page under another name than the one the server knows itself by.
const named=Host=>new Promise((done,fail)=>get(url+"/admin",{headers:{Host}},res=>{res.resume();done(res.statusCode)}).on("error",fail));
const nonce=()=>randomBytes(16).toString("hex");
const a=client(),b=client(),c=client(),second=client(),chief=client();
const credentials={name:"Giulia",email:"giulia@test.invalid",password:"sample password 123"};
try {
  copyFileSync(process.env.IV_TEST_HOST||join("target","release",exe),file);
  await start();
  // The administration opens at /admin, and the test game has its own address.
  assert.match(await (await fetch(url+"/admin")).text(),/manage.js/);
  assert.match(await (await fetch(url+"/admin/game-simulation")).text(),/bridge.js/);
  const old=await fetch(url+"/admin/manage",{redirect:"manual"});
  assert.deepEqual([old.status,old.headers.get("location")],[308,"/admin"]);
  // Every file that the pages, their styles and their modules name is in the executable.
  const pages={"/":/home.js/,"/game":/portal.js/,"/game/credits":/portal.js/,"/game/account":/portal.js/,"/admin":/manage.js/};
  const files=new Set();
  for(const [path,script] of Object.entries(pages)) {
    const page=await (await fetch(url+path)).text();
    assert.match(page,script);
    for(const [,name] of page.matchAll(/(?:src|href)="(\/[^"]*\.\w+)"/g))files.add(name);
  }
  for(const name of files) {
    const res=await fetch(url+name);
    assert.equal(res.status,200,name);
    if(!/\.(css|js)$/.test(name))continue;
    const text=await res.text();
    for(const [,next] of text.matchAll(/(?:url\(|from |import\(|Worker\()["']?([./]*\/[\w/-]+\.\w+)/g))files.add(new URL(next,url+name).pathname);
  }
  for(const name of ["/flight.js","/models.js","/kit.js","/poster.webp","/night.webp"])assert(files.has(name),name);
  // Each page has the texts of its scripts, in the language of the browser or the one picked before.
  for(const [path,scripts] of Object.entries({"/":["home","kit","text"],"/game":["portal","atlas","kit","text"],"/admin":["manage","atlas","kit","text"]})) {
    const used=new Set();
    for(const name of scripts) {
      const code=await (await fetch(`${url}${name==="manage"?"/admin":""}/${name}.js`)).text();
      for(const [,key] of code.matchAll(/"([a-z_]+\.[a-z_0-9]*[a-z0-9])"/g))used.add(key);
      for(const [,key] of code.matchAll(/count\("([a-z_]+)"/g))used.add("count."+key);
    }
    assert(used.size>15,path);
    for(const [headers,code,gold] of [[{"Accept-Language":"it-IT,it;q=0.9,en;q=0.5"},"it","Oro"],[{"Accept-Language":"it",Cookie:"language=en"},"en","Gold"],[{},"en","Gold"]]) {
      const res=await fetch(url+path,{headers}),page=await res.text();
      assert.equal(res.headers.get("content-language"),code);
      assert.match(res.headers.get("vary"),/Accept-Language, Cookie/);
      assert(page.includes(`<html lang="${code}"`)&&!page.includes("{{"),path);
      const words=JSON.parse(page.match(/ id="words">(.*?)<\/script>/s)[1]);
      assert.equal(words.word.gold,gold);
      for(const key of used)assert(words[key.split(".")[0]]?.[key.split(".")[1]]!==undefined,path+" has no "+key);
    }
  }
  assert.equal((await a("session")).mode,"local");
  await a("games",undefined,401);
  assert.equal((await a("games",undefined,401,{"Accept-Language":"it"})).error,"Accedi per continuare.");
  await a("register",credentials,403,{Origin:"https://other.invalid"});
  await a("register",{...credentials,password:"short"},422);
  await a("register",credentials);
  await second("register",{...credentials,email:"GIULIA@test.invalid"},409);
  await second("login",{...credentials,password:"invalid login"},401);
  await second("login",credentials);
  await b("register",{...credentials,name:"Simone",email:"b@test.invalid"});
  await c("register",{...credentials,name:"Lucia",email:"c@test.invalid"});
  assert.equal((await a("session")).user.name,"Giulia");
  // The first administrator is there from the start. Everybody else is a normal player,
  // on this computer too, and has neither the administration nor the test game.
  assert.match(said,/WARNING: the administrator still has the first password/);
  await chief("login",{email:"admin",password:"Admin"},401);
  assert.equal((await chief("login",{email:"admin",password:"admin"})).admin,true);
  let boss=await chief("session");
  assert.deepEqual([boss.admin,boss.first_password],[true,true]);
  const player=await a("session");
  assert.deepEqual([player.admin,player.first_password],[false,false]);
  await a("admin",{op:"overview"},403);
  await client()("admin",{op:"overview"},401);
  assert.equal((await fetch(url+"/api/game",{headers:{"X-Player":"test-browser"}})).status,403);
  await a("create",{title:"Invalid",region:22},422);
  const {id}=await a("create",{title:"Friends",region:11,shared:true});
  const solo=await a("create",{title:"Solo",region:11});
  const games=await second("games");
  assert.equal(games.length,2);
  assert.equal(games.find(g=>g.id===solo.id).invite,null);
  const {invite}=games.find(g=>g.id===id);
  await b("state",{id},404);
  assert.ok(!(await b("invite",{invite})).free.includes(11));
  await b("join",{invite,region:11},409);
  await b("join",{invite,region:2});
  await c("join",{invite,region:2},409);
  assert.equal((await b("games"))[0].invite,null);
  await b("order",{id,command:{Speed:5}},403);
  await a("order",{id,command:{Reset:3}},403);
  await a("order",{id,command:{Switch:7}},403);
  await a("order",{id,command:{Funds:{region:11,gold:9999,power:333}}},403);
  const read=async(who,id)=>JSON.parse((await who("state",{id})).state);
  const opening=await read(a,id);
  assert.equal(opening.region,11);
  assert.equal((await read(b,id)).region,2);
  assert.equal(opening.speed,1);
  for(const command of [{Advance:30},{Speed:0},{Speed:5},"Next","FreePlay",{AwaitShipment:1},{VictoryFocus:null}]){
    await a("order",{id,command},403);
  }
  await delay(1050);
  assert.ok((await read(b,id)).now>opening.now);
  assert.ok((await read(a,solo.id)).now>0);
  await b("archive",{id,archived:true});
  assert.equal((await b("games"))[0].archived,true);
  assert.equal((await a("games")).find(g=>g.id===id).archived,false);
  await b("archive",{id,archived:false});
  await a("archive",{id,archived:true});
  await b("state",{id});
  await a("archive",{id,archived:false});
  await a("spend",{id,nonce:nonce(),boost:"gold"},422);
  const purchase={pack:"pocket",nonce:nonce(),coins:900000,cents:1};
  await Promise.all([a("checkout",purchase),second("checkout",purchase)]);
  assert.equal((await a("wallet")).balance,100);
  assert.equal((await b("wallet")).balance,0);
  const spend={id,boost:"gold",nonce:nonce(),region:2};
  await Promise.all([a("spend",spend),second("spend",spend)]);
  assert.equal((await a("wallet")).balance,50);
  assert.equal((await read(a,id)).regions[11].gold,2950);
  assert.equal((await read(b,id)).regions[2].gold,2450);
  assert.equal((await read(a,solo.id)).regions[11].gold,2450);
  await a("spend",{id,boost:"power",nonce:nonce()});
  await a("spend",{id,boost:"power",nonce:nonce()},422);
  assert.equal((await a("wallet")).balance,20);
  assert.equal((await a("wallet")).entries.length,3);
  assert.equal((await read(a,id)).regions[11].power,145);
  // One message to a player, paid with gold. The next one waits for the answer.
  const letter=(to,text)=>({id,command:{Message:{to,text}}});
  const words="Peace on our border? <b>Giulia</b>";
  const before=(await read(a,id)).regions[11].gold;
  await a("order",letter(2,words));
  assert.match((await a("order",letter(2,"Hello?"),422)).error,/Simone/);
  await a("order",letter(5,"A computer"),422);
  assert.equal((await read(a,id)).regions[11].gold,before-50);
  assert.equal((await read(b,id)).messages[0].text,words);
  await b("order",{id,command:{ReadMessages:11}});
  // A deal for a player costs gold too, and takes a few words along.
  const deal=note=>({id,command:{Propose:{to:2,pledges:["Access"],note}}});
  await a("order",deal("x".repeat(301)),422);
  await a("order",deal(" Allies?\n<i>Giulia</i> "));
  assert.equal((await read(a,id)).regions[11].gold,before-100);
  const [asked]=(await read(b,id)).diplomacy.proposals;
  assert.equal(asked.offer.note,"Allies? <i>Giulia</i>");
  await b("order",{id,command:{Answer:[asked.id,false]}});
  const atExit=(await read(a,id)).now;
  await stop();
  await delay(1150);
  await start({STRIPE_SECRET_KEY:"incomplete"});
  assert.equal((await a("session")).mode,"disabled");
  await a("checkout",purchase,503);
  await stop();
  await start();
  assert.equal((await read(a,id)).speed,1);
  assert.ok((await read(a,id)).now>atExit);
  // Conversations and whose turn it is are saved with the game.
  assert.equal((await read(a,id)).messages[0].text,words);
  await a("order",letter(2,"Hello?"),422);
  await b("order",letter(11,"Yes"));
  await a("order",letter(2,"Good"));
  assert.equal((await a("wallet")).balance,20);
  // The host of a game manages it. Guests see their own side of it and can leave.
  const room=await a("room",{id});
  assert.equal(room.host,true);
  assert.equal(room.players.length,2);
  assert.ok(!JSON.stringify(room.players).includes("test.invalid")&&!("id" in room.players[0]));
  assert.equal((await b("room",{id})).invite,null);
  assert.equal((await b("room",{id})).region,2);
  await c("room",{id},404);
  await b("manage",{id,op:"pace",pace:0},403);
  await a("manage",{id,op:"pace",pace:3},422);
  await a("manage",{id,op:"pace",pace:0});
  const halted=(await read(b,id)).now;
  await delay(1100);
  assert.equal((await read(b,id)).now,halted);
  assert.equal((await read(b,id)).speed,0);
  await a("manage",{id,op:"pace",pace:10});
  await delay(1100);
  const quick=(await read(b,id)).now-halted;
  assert.ok(quick>=10&&quick<=30,"Ten minutes a second, without the time spent paused: "+quick);
  await a("manage",{id,op:"pace",pace:1});
  await a("manage",{id,op:"rename",title:"Old friends"});
  await a("manage",{id,op:"revoke"});
  await c("invite",{invite},404);
  const fresh=(await a("manage",{id,op:"invite"})).invite;
  await c("join",{invite:fresh,region:4});
  assert.equal((await read(b,id)).messages.length,3);
  assert.equal((await read(c,id)).messages,undefined);
  await a("manage",{id,op:"remove",region:11},422);
  await a("manage",{id,op:"remove",region:4});
  await c("state",{id},404);
  await a("manage",{id,op:"leave"},422);
  await a("manage",{id,op:"delete"},422);
  await a("manage",{id,op:"transfer",region:2});
  await a("manage",{id,op:"pace",pace:1},403);
  await b("manage",{id,op:"transfer",region:11});
  await a("manage",{id,op:"close"});
  await b("state",{id},404);
  await a("manage",{id,op:"reopen"});
  await b("state",{id});

  const admin=(op,v={},status)=>chief("admin",{op,...v},status);
  const data=await admin("users");
  assert.equal(data.total,4);
  assert.equal((await admin("games")).total,2);
  assert.ok(!JSON.stringify(data).includes("_hash"));
  const lucia=data.users.find(u=>u.name==="Lucia").id;
  const giulia=data.users.find(u=>u.name==="Giulia").id;
  assert.equal((await admin("users",{search:"LUC"})).users[0].id,lucia);
  assert.equal((await admin("users",{search:"%"})).total,0);
  const {user}=await admin("register",{...credentials,email:"new@test.invalid"});
  await admin("profile",{user,email:"updated@test.invalid",name:"Maria"});
  const game=await admin("create",{user,title:"Roster test",region:7});
  await admin("assign",{user:lucia,...game,region:1});
  assert.equal((await read(c,game.id)).region,1);
  await admin("assign",{user:lucia,...game,region:7},422);
  assert.equal((await read(c,game.id)).region,1);
  await admin("assign",{user:lucia,...game,region:3});
  await admin("remove",{user,...game},422);
  await admin("transfer",{user:lucia,...game});
  await admin("remove",{user,...game});
  const after=await read(c,game.id);
  assert.equal(after.players.length,1);
  assert.equal(after.region,3);
  assert.equal(after.players[0].host,true);

  // The world of a campaign: everything a region owns, and only valid values.
  const world=await admin("game",game);
  assert.equal(world.regions.length,20);
  assert.equal(world.provinces.length,110);
  const holdings={...world.regions[3].holdings,gold:7777,tokens:55};
  await admin("world",{...game,order:{Region:[3,holdings]}});
  assert.equal((await read(c,game.id)).regions[3].gold,7777);
  await admin("world",{...game,order:{Region:[3,{...holdings,gold:-1}]}},422);
  await admin("world",{...game,order:{Region:[3,{gold:1}]}},422);
  const town=world.provinces.findIndex(p=>p.home===8);
  const estate={...world.provinces[town].estate,owner:3,army:[20,2,0,0,0],market:true};
  await admin("world",{...game,order:{Province:[town,estate]}});
  const taken=(await read(c,game.id)).provinces[town];
  assert.equal(taken.owner,3);
  assert.equal(taken.troops,22);
  await admin("world",{...game,order:{Gift:[[3],{gold:223}]}});
  assert.equal((await read(c,game.id)).regions[3].gold,8000);
  await admin("world",{...game,order:{Notice:[[3],"Hello <b>"]}},422);
  await admin("skip",{...game,hours:24});
  assert.ok((await read(c,game.id)).now>=1440+480);
  await c("order",{...game,command:{Steward:{Gift:[[3],{gold:5}]}}},403);

  // Tokens: gifts, corrections, refunds and the switches of the store.
  await admin("tokens",{user:lucia,amount:80,reason:"Welcome"});
  await admin("tokens",{user:lucia,amount:-90},422);
  await admin("tokens",{user:lucia,amount:-30});
  assert.equal((await c("wallet")).balance,50);
  const paid=(await a("wallet")).entries.find(e=>e.purchase);
  await admin("refund",{purchase:paid.purchase});
  await admin("refund",{purchase:paid.purchase},422);
  assert.equal((await a("wallet")).balance,-80);
  assert.equal((await a("wallet")).entries.find(e=>e.purchase).refunded,true);
  await a("spend",{id,boost:"tokens",nonce:nonce()},422);
  await admin("save-settings",{store:false,signups:false,notice:"Back at noon"});
  await a("checkout",{pack:"pocket",nonce:nonce()},503);
  await client()("register",{...credentials,email:"late@test.invalid"},403);
  assert.equal((await b("session")).notice,"Back at noon");
  await admin("save-settings",{store:true,signups:true,notice:""});
  assert.equal((await admin("overview")).players,5);
  assert.ok((await admin("log")).length>20);

  // Only administrators open public games. They choose the speed, what every region starts
  // with and the rules. Players find them on their page and never run them.
  const {setup}=await admin("choices");
  const open={title:"Winter League",about:"A slow game for everybody",pace:12/60,places:2,boosts:false,joining:true,
    setup:{...setup,gold:4000,power:60,tokens:7,goods:setup.goods.map((n,i)=>i<3?n:33),army:[8,2,0],workers:6,season:30,rules:{...setup.rules,revenue_pct:150}}};
  await a("admin",{op:"publish",...open},403);
  await a("create",{title:"Not public",region:5,public:true,places:20,about:"",setup:open.setup,pace:0});
  assert.deepEqual(await a("public"),[]);
  await client()("public",undefined,401);
  for(const wrong of [{places:0},{places:21},{pace:3},{title:""},{setup:{...open.setup,gold:-1}},{setup:{...open.setup,workers:0}},{setup:null}])
    await admin("publish",{...open,...wrong},422);
  const league=await admin("publish",open);
  const [offer]=await b("public");
  assert.deepEqual([offer.id,offer.title,offer.places,offer.players,offer.open,offer.joined,offer.boosts,offer.pace],
    [league.id,"Winter League",2,0,true,false,false,.2]);
  assert.equal((await b("invite",{game:league.id})).free.length,20);
  await b("invite",{game:id},404);
  await b("join",{game:id,region:9},404);
  await b("join",{game:league.id,region:9});
  const fair=await read(b,league.id);
  const stock=fair.network.regions[9];
  assert.deepEqual([fair.regions[9].gold,fair.regions[9].power,stock.tokens],[4000,60,7]);
  assert.deepEqual(stock.reserve.slice(3),[33,33,33,33,33]);
  const own=fair.provinces.map((p,i)=>i).filter(i=>fair.provinces[i].owner===9);
  assert.equal(own.reduce((n,i)=>n+fair.provinces[i].troops,0),10);
  assert.equal(own.reduce((n,i)=>n+fair.camps[i].workers,0),6);
  assert.equal((await admin("game",league)).rules.revenue_pct,150);
  assert.equal(fair.players[0].host,false);
  const seat=await b("room",{id:league.id});
  assert.deepEqual([seat.public,seat.host,seat.invite],[true,false,null]);
  for(const op of [{op:"pace",pace:10},{op:"invite"},{op:"rename",title:"Mine"},{op:"close"},{op:"delete"}])
    await b("manage",{id:league.id,...op},403);
  await admin("tokens",{user:data.users.find(u=>u.name==="Simone").id,amount:100});
  assert.match((await b("spend",{id:league.id,boost:"gold",nonce:nonce()},422)).error,/token/i);
  assert.equal((await b("wallet")).balance,100);
  await a("join",{game:league.id,region:9},409);
  await a("join",{game:league.id,region:0});
  assert.equal((await c("public"))[0].open,false);
  assert.match((await c("join",{game:league.id,region:1},409)).error,/no more players/);
  await admin("listing",{...league,about:"Room for more",places:20,boosts:true,joining:false});
  assert.match((await c("join",{game:league.id,region:1},409)).error,/no more players/);
  await admin("listing",{...league,about:"Room for more",places:20,boosts:true,joining:true});
  await c("join",{game:league.id,region:1});
  await b("spend",{id:league.id,boost:"gold",nonce:nonce()});
  await b("manage",{id:league.id,op:"leave"});
  await b("state",{id:league.id},404);
  // A slow clock moves less than one game minute a second. The administrator can always
  // speed it up, stop it or skip ahead.
  const slow=(await read(a,league.id)).now;
  await delay(1500);
  assert.ok((await read(a,league.id)).now-slow<=1);
  await admin("pace",{...league,pace:10});
  await delay(1100);
  assert.ok((await read(a,league.id)).now-slow>=10);
  await admin("skip",{...league,hours:24});
  await admin("pace",{...league,pace:0});
  const rest=(await read(a,league.id)).now;
  assert.ok(rest-slow>=1450);
  await delay(300);
  assert.equal((await read(a,league.id)).now,rest);
  await admin("close",league);
  assert.deepEqual(await c("public"),[]);

  await admin("close",game);
  await c("state",game,404);
  await admin("reopen",game);
  await c("state",game);
  await admin("suspend",{user:lucia});
  await c("games",undefined,401);
  await c("login",{...credentials,email:"c@test.invalid"},401);
  await admin("resume",{user:lucia});
  await c("login",{...credentials,email:"c@test.invalid"});
  // An administrator works on everything except their own role.
  await admin("promote",{user:lucia});
  assert.equal((await c("session")).admin,true);
  await c("admin",{op:"overview"});
  await c("admin",{op:"demote",user:lucia},422);
  await c("admin",{op:"pace",...game,pace:0});
  await admin("demote",{user:lucia});
  await c("admin",{op:"overview"},403);
  await chief("delete-account",{current:"admin"},422);
  // A deleted account leaves its games to the others and its wallet to the books.
  await c("delete-account",{current:"wrong password"},422);
  await c("delete-account",{current:credentials.password});
  await c("games",undefined,401);
  await c("login",{...credentials,email:"c@test.invalid"},401);
  await admin("game",game,404);
  await admin("user",{user:lucia},404);
  await admin("user",{user:giulia});
  await admin("logout",{user:giulia});
  await a("games",undefined,401);
  await a("login",credentials);
  const reset=await admin("recovery",{user});
  await c("recover",{...credentials,email:"updated@test.invalid",code:reset.code});
  assert.equal((await c("session")).user.name,"Maria");
  await a("profile",{...credentials,name:"Giulia R",current:credentials.password});
  assert.equal((await read(b,id)).players[0].name,"Giulia R");
  await a("password",{current:credentials.password,password:"a new passphrase"});
  await second("games",undefined,401);
  const {code}=await a("recovery-code",{current:"a new passphrase"});
  await second("recover",{...credentials,code});
  await a("games",undefined,401);
  await a("recover",{...credentials,code},401);
  await second("logout",{});
  await second("games",undefined,401);
  // The first password stays until somebody changes it, and nothing ever brings it back.
  await stop();
  await start();
  assert.match(said,/first password/);
  await client()("login",{email:"admin",password:"admin"});
  await chief("password",{current:"admin",password:"short"},422);
  await chief("password",{current:"admin",password:"the first of my own"});
  boss=await chief("session");
  assert.deepEqual([boss.admin,boss.first_password],[true,false]);
  await stop();
  await start();
  assert.doesNotMatch(said,/first password/);
  await client()("login",{email:"admin",password:"admin"},401);
  await client()("login",{email:"admin",password:"the first of my own"});
  // A copy of the database, a mistake, and the copy put back.
  await admin("backup");
  assert.ok((await admin("server")).copies.length>=2);
  let done=await command(["--backup"]);
  assert.equal(done.code,0,done.text);
  const copies=()=>readdirSync(join(dir,"backups")).filter(n=>/^test-\d{4}-\d\d-\d\d-\d{6}\.sqlite3$/.test(n)).sort();
  const copy=join("backups",copies().at(-1));
  await admin("close",{id});
  await admin("discard",{id});
  await stop();
  done=await command(["--password","admin"],"short\n");
  assert.equal(done.code,1,done.text);
  done=await command(["--password","nobody"],"a long enough password\n");
  assert.equal(done.code,1,done.text);
  done=await command(["--password","admin"],"set on the server\n");
  assert.equal(done.code,0,done.text);
  await start();
  await client()("login",{email:"admin",password:"the first of my own"},401);
  await chief("session");
  await chief("login",{email:"admin",password:"set on the server"});
  await b("state",{id},404);
  await stop();
  done=await command(["--restore","Garibaldi-missing.sqlite3"]);
  assert.equal(done.code,1,done.text);
  done=await command(["--restore",copy]);
  assert.equal(done.code,0,done.text);
  await start();
  await b("state",{id});
  await chief("login",{email:"admin",password:"the first of my own"});
  assert.ok(existsSync(join(dir,"test.sqlite3")));
  await stop();

  // A server that others reach: any name and port in front of it, the same rules.
  await start();
  assert.equal(await named("play.example.test"),403);
  await stop();
  await start({},"--online");
  assert.equal(await named("play.example.test"),200);
  await client()("admin",{op:"overview"},401);
  await b("session");
  await b("admin",{op:"overview"},403);
  await stop();
  const origin=url.replace("http:","https:");
  await start({IV_PUBLIC_URL:origin});
  assert.equal((await a("session")).mode,"disabled");
  assert.equal(await named("play.example.test"),403);
  assert.equal((await fetch(url+"/api/game")).status,403);
  await client()("admin",{op:"overview"},401,{Origin:origin});
  const login=await fetch(url+"/api/login",{
    method:"POST",headers:{Origin:origin,"Content-Type":"application/json"},body:JSON.stringify(credentials)
  });
  assert.equal(login.status,200);
  assert.match(login.headers.get("set-cookie"),/^__Host-iv=.*HttpOnly; SameSite=Lax; Secure/);
  const appoint=async email=>(await command(["--admin",email],"",{IV_PUBLIC_URL:origin})).code;
  const signed={Cookie:login.headers.get("set-cookie").split(";")[0],Origin:origin,"Content-Type":"application/json"};
  const ask=()=>fetch(url+"/api/admin",{method:"POST",headers:signed,body:JSON.stringify({op:"overview"})});
  assert.equal((await ask()).status,403);
  assert.equal(await appoint("nobody@test.invalid"),1);
  assert.equal(await appoint(credentials.email),0);
  assert.equal((await ask()).status,200);
  console.log("Passed authentication, campaign isolation, invitations, messages, wallet, concurrency, restart, recovery, game settings, administration, public games, passwords and backups.");
}catch(e) {
  console.error(said);
  throw e;
}finally{
  await stop();
  // Only the folder that this test made for itself.
  rmSync(dir,{recursive:true,force:true});
}
