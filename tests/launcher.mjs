// Test the packaged desktop launcher without using any player saves.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {copyFileSync,mkdtempSync,readFileSync,rmSync,rmdirSync} from "node:fs";
import {createServer} from "node:net";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {setTimeout as delay} from "node:timers/promises";

const dir=mkdtempSync(join(tmpdir(),"iv-launch-"));
const name=process.platform==="win32"?"italiaversalis.exe":"italiaversalis";
const file=join(dir,name);
const reserved=createServer();
const children=new Set();
function launch(...args){
  const child=spawn(file,["--no-open",...args],{cwd:dir,windowsHide:true,env:{
    ...process.env,IV_PUBLIC_URL:"",IV_DATABASE_PATH:"test.sqlite3",
    STRIPE_SECRET_KEY:"",STRIPE_WEBHOOK_SECRET:""
  }});
  children.add(child);
  child.output="";
  for(const s of [child.stdout,child.stderr])s.on("data",b=>child.output+=b);
  child.done=once(child,"close").then(([code])=>{children.delete(child);return code});
  return child;
}
async function ready(server){
  for(let n=0;n<150;n++){
    if(server.exitCode!==null)throw Error(server.output);
    if(server.output.includes("player portal at")){
      const port=Number(readFileSync(join(dir,"saves","local-host.port"),"utf8"));
      if(port>0)return port;
    }
    await delay(50);
  }
  throw Error("Launcher timed out. "+server.output);
}
try{
  copyFileSync(join("target","release",name),file);
  try{
    await once(reserved.listen(8080,"127.0.0.1"),"listening");
  }catch(e){
    if(!["EADDRINUSE","EACCES"].includes(e.code))throw e;
  }
  const first=launch();
  const port=await ready(first);
  assert.notEqual(port,8080);
  const url="http://127.0.0.1:"+port;
  for(const page of ["/","/game","/admin","/admin/manage","/api/session"]){
    assert.equal((await fetch(url+page)).status,200,page);
  }
  const second=launch();
  assert.equal(await second.done,0);
  assert.ok(second.output.includes("already running at "+url),second.output);
  const explicit=launch("--port",String(port));
  assert.notEqual(await explicit.done,0);
  assert.match(explicit.output,/Cannot listen/);
  first.kill();
  await first.done;
  if(reserved.listening)await new Promise(r=>reserved.close(r));
  const restart=launch();
  const next=await ready(restart);
  assert.equal((await fetch("http://127.0.0.1:"+next+"/game")).status,200);
  console.log("Passed busy port fallback, repeat launch, explicit port and restart.");
}finally{
  if(reserved.listening)reserved.close();
  for(const child of children){child.kill();await child.done}
  for(const f of ["test.sqlite3","test.sqlite3-wal","test.sqlite3-shm",name,"saves/local-host.lock","saves/local-host.port"]){
    rmSync(join(dir,f),{force:true});
  }
  rmdirSync(join(dir,"saves"));
  rmdirSync(dir);
}
