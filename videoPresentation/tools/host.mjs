// Runs a copy of the game inside the work folder, with saves of its own. The game, its saves
// and the copy the user may be playing are never touched.
import {spawn} from "node:child_process";
import {copyFileSync,existsSync,mkdirSync,rmSync} from "node:fs";
import {join} from "node:path";
import {wait} from "./browser.mjs";

export async function host(root,work,port,name="host") {
  const windows=process.platform==="win32",folder=join(work,name);
  const source=join(root,windows?"ItaliaVersalis.exe":"ItaliaVersalis");
  if(!existsSync(source))throw Error("Build the game first: "+source+" is missing.");
  rmSync(join(folder,"saves"),{recursive:true,force:true});
  mkdirSync(folder,{recursive:true});
  const file=join(folder,windows?"film-host.exe":"film-host");
  copyFileSync(source,file);
  const child=spawn(file,["--no-open","--port",String(port)],{cwd:folder,windowsHide:true,stdio:"ignore",
    env:{...process.env,IV_DATABASE_PATH:"",IV_PUBLIC_URL:"",STRIPE_SECRET_KEY:"",STRIPE_WEBHOOK_SECRET:""}});
  const url="http://127.0.0.1:"+port;
  for(let i=0;;i++) {
    if(child.exitCode!==null)throw Error("The game host stopped. Is port "+port+" free?");
    if(await fetch(url+"/regions.js").then(r=>r.ok,()=>false))break;
    if(i>200)throw Error("The game host did not answer");
    await wait(100);
  }
  return {url,close(){child.kill()}};
}
