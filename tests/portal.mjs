// Exercise a private copy of the exact portable build. Never point at a real account DB.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {copyFileSync,mkdtempSync,rmSync,rmdirSync} from "node:fs";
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
let server;
async function start(extra={}){
  server=spawn(file,["--no-open","--port",String(port)],{cwd:dir,windowsHide:true,env:{
    ...process.env,IV_DATABASE_PATH:"test.sqlite3",IV_PUBLIC_URL:"",STRIPE_SECRET_KEY:"",STRIPE_WEBHOOK_SECRET:"",...extra
  }});
  server.stderr.pipe(process.stderr);
  for(let i=0;i<120;i++){
    if(server.exitCode!==null)throw Error("Server failed to start");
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
const nonce=()=>randomBytes(16).toString("hex");
const a=client(),b=client(),c=client(),second=client();
const credentials={name:"Giulia",email:"giulia@test.invalid",password:"sample password 123"};
try {
  copyFileSync(join("target","release",exe),file);
  await start();
  assert.match(await (await fetch(url+"/admin")).text(),/bridge.js/);
  assert.equal((await fetch(url+"/admin",{headers:{"X-Forwarded-For":"127.0.0.1"}})).status,403);
  // Every file that the pages, their styles and their modules name is in the executable.
  const pages={"/":/home.js/,"/game":/portal.js/,"/game/credits":/portal.js/,"/game/account":/portal.js/,"/admin/manage":/manage.js/};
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
  assert.equal((await a("session")).mode,"local");
  await a("games",undefined,401);
  await a("register",credentials,403,{Origin:"https://other.invalid"});
  await a("register",{...credentials,password:"short"},422);
  await a("register",credentials);
  await second("register",{...credentials,email:"GIULIA@test.invalid"},409);
  await second("login",{...credentials,password:"invalid login"},401);
  await second("login",credentials);
  await b("register",{...credentials,name:"Simone",email:"b@test.invalid"});
  await c("register",{...credentials,name:"Lucia",email:"c@test.invalid"});
  assert.equal((await a("session")).user.name,"Giulia");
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

  assert.equal((await fetch(url+"/admin/manage")).status,200);
  // Without the direct line to this computer, the administration needs the role.
  await a("admin",{op:"overview"},403,{"X-Forwarded-For":"127.0.0.1"});
  await client()("admin",{op:"overview"},401,{"X-Forwarded-For":"127.0.0.1"});
  const admin=(op,v={},status)=>a("admin",{op,...v},status);
  const data=await admin("users");
  assert.equal(data.total,3);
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
  assert.equal((await admin("overview")).players,4);
  assert.ok((await admin("log")).length>20);

  await admin("close",game);
  await c("state",game,404);
  await admin("reopen",game);
  await c("state",game);
  await admin("suspend",{user:lucia});
  await c("games",undefined,401);
  await c("login",{...credentials,email:"c@test.invalid"},401);
  await admin("resume",{user:lucia});
  await c("login",{...credentials,email:"c@test.invalid"});
  // An administrator works from any computer, but not on their own role.
  await admin("promote",{user:lucia});
  const away={"X-Forwarded-For":"203.0.113.7"};
  assert.equal((await c("session",undefined,200,away)).admin,true);
  await c("admin",{op:"overview"},200,away);
  await c("admin",{op:"demote",user:lucia},422,away);
  await c("admin",{op:"pace",...game,pace:0},200,away);
  await admin("demote",{user:lucia});
  await c("admin",{op:"overview"},403,away);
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
  await stop();
  const origin=url.replace("http:","https:");
  await start({IV_PUBLIC_URL:origin});
  assert.equal((await a("session")).mode,"disabled");
  for(const path of ["/admin","/api/game","/api/command"])assert.equal((await fetch(url+path)).status,403);
  // The host's own computer has no special rights on a public server, only its administrators.
  await client()("admin",{op:"overview"},401,{Origin:origin});
  const login=await fetch(url+"/api/login",{
    method:"POST",headers:{Origin:origin,"Content-Type":"application/json"},body:JSON.stringify(credentials)
  });
  assert.equal(login.status,200);
  assert.match(login.headers.get("set-cookie"),/^__Host-iv=.*HttpOnly; SameSite=Lax; Secure/);
  const appoint=async email=>{
    const cli=spawn(file,["--admin",email],{cwd:dir,windowsHide:true,stdio:"ignore",env:{...process.env,IV_DATABASE_PATH:"test.sqlite3",IV_PUBLIC_URL:origin}});
    return (await once(cli,"exit"))[0];
  };
  const signed={Cookie:login.headers.get("set-cookie").split(";")[0],Origin:origin,"Content-Type":"application/json"};
  const ask=()=>fetch(url+"/api/admin",{method:"POST",headers:signed,body:JSON.stringify({op:"overview"})});
  assert.equal((await ask()).status,403);
  assert.equal(await appoint("nobody@test.invalid"),1);
  assert.equal(await appoint(credentials.email),0);
  assert.equal((await ask()).status,200);
  console.log("Passed authentication, campaign isolation, invitations, messages, wallet, concurrency, restart, recovery, game settings and administration.");
}finally{
  await stop();
  for(const name of ["test.sqlite3","test.sqlite3-wal","test.sqlite3-shm",exe])rmSync(join(dir,name),{force:true});
  try{rmdirSync(join(dir,"saves"));}catch(e){if(e.code!=="ENOENT")throw e;}
  rmdirSync(dir);
}
