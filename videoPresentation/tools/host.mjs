// Runs a copy of the game inside the work folder, with saves of its own. The game, its saves
// and the copy the user may be playing are never touched.
import {spawn} from "node:child_process";
import {copyFileSync,existsSync,mkdirSync,readFileSync,rmSync,writeFileSync} from "node:fs";
import {join} from "node:path";
import {wait} from "./browser.mjs";

// The copy has no keys, and it asks nobody for the weather: it never leaves this computer.
const ALONE={IV_DATABASE_PATH:"",IV_PUBLIC_URL:"",IV_ADMIN_EMAIL:"",IV_WEATHER_URL:"http://127.0.0.1:9",
  STRIPE_SECRET_KEY:"",STRIPE_WEBHOOK_SECRET:"",FIREBASE_KEY:"",FIREBASE_PRIVATE_KEY:""};

// A virus scanner may hold a new file for a moment. Then the same step works a little later.
async function patient(step,tries=40) {
  for(;;await wait(250))try{return step()}catch(error){if(!tries--)throw error}
}

export const program=root=>join(root,process.platform==="win32"?"risorgimento.exe":"risorgimento");
export async function host(root,work,port,name="host") {
  const folder=join(work,name),source=program(root),save=join(folder,"saves","admin.json");
  if(!existsSync(source))throw Error("Build the game first: "+source+" is missing.");
  await patient(()=>rmSync(join(folder,"saves"),{recursive:true,force:true}));
  mkdirSync(folder,{recursive:true});
  const file=join(folder,process.platform==="win32"?"film-host.exe":"film-host"),url="http://127.0.0.1:"+port;
  await patient(()=>copyFileSync(source,file));
  let child;
  const start=async()=>{
    child=await patient(()=>spawn(file,["--no-open","--port",String(port)],{cwd:folder,windowsHide:true,stdio:"ignore",env:{...process.env,...ALONE}}));
    for(let i=0;;i++) {
      if(child.exitCode!==null)throw Error("The game host stopped. Is port "+port+" free?");
      if(await fetch(url+"/regions.js").then(r=>r.ok,()=>false))return;
      if(i>200)throw Error("The game host did not answer");
      await wait(100);
    }
  };
  await start();
  return {url,
    // The campaign of the simulation as the game saved it, and a start from such a save.
    saved:()=>patient(()=>readFileSync(save,"utf8")),
    async resume(text) {
      if(child.exitCode===null&&child.signalCode===null) {
        const over=new Promise(done=>child.once("exit",done));
        child.kill();
        await over;
      }
      await patient(()=>writeFileSync(save,text));
      await start();
    },
    close(){child.kill()}};
}
