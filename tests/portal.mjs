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
const exe=process.platform==="win32"?"italiaversalis.exe":"italiaversalis";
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
  for(const path of ["/","/game","/game/credits","/game/account"])assert.match(await (await fetch(url+path)).text(),/portal.js/);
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
  assert.equal((await a("wallet")).balance,20);
  assert.equal((await fetch(url+"/admin/manage")).status,200);
  assert.equal((await fetch(url+"/api/admin",{method:"POST",headers:{"X-Forwarded-For":"127.0.0.1"}})).status,403);
  const admin=(op,v={},status)=>a("admin",{op,...v},status);
  const data=await admin("list");
  assert.equal(data.users.length,3);
  assert.equal(data.games.length,2);
  assert.ok(!JSON.stringify(data).includes("_hash"));
  const lucia=data.users.find(u=>u.name==="Lucia").id;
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
  await admin("close",{user:lucia,...game});
  await c("state",game,404);
  await admin("reopen",{user:lucia,...game});
  await c("state",game);
  await admin("suspend",{user:lucia});
  await c("games",undefined,401);
  await c("login",{...credentials,email:"c@test.invalid"},401);
  await admin("resume",{user:lucia});
  await c("login",{...credentials,email:"c@test.invalid"});
  await admin("logout",{user:lucia});
  await c("games",undefined,401);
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
  for(const path of ["/admin","/admin/manage","/api/admin","/api/game","/api/command"])assert.equal((await fetch(url+path)).status,403);
  const login=await fetch(url+"/api/login",{
    method:"POST",headers:{Origin:origin,"Content-Type":"application/json"},body:JSON.stringify(credentials)
  });
  assert.equal(login.status,200);
  assert.match(login.headers.get("set-cookie"),/^__Host-iv=.*HttpOnly; SameSite=Lax; Secure/);
  console.log("Passed authentication, campaign isolation, invitations, wallet, concurrency, restart and recovery.");
}finally{
  await stop();
  for(const name of ["test.sqlite3","test.sqlite3-wal","test.sqlite3-shm",exe])rmSync(join(dir,name),{force:true});
  try{rmdirSync(join(dir,"saves"));}catch(e){if(e.code!=="ENOENT")throw e;}
  rmdirSync(dir);
}
