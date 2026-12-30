// Films the takes, several at a time. Each crew has its own browser and its own copy of the game.
//   node tools/record.mjs                      all takes
//   node tools/record.mjs --takes zoom,attack  some of them
//   node tools/record.mjs --only 0,128         single frames, for a quick look
import {createHash} from "node:crypto";
import {existsSync,mkdirSync,readFileSync,readdirSync,rmSync,writeFileSync} from "node:fs";
import {dirname,join,resolve} from "node:path";
import {fileURLToPath} from "node:url";
import {browser,wait} from "./browser.mjs";
import {host,program} from "./host.mjs";
import {camera} from "./crew.mjs";
import {beginning} from "./campaign.mjs";
import {TAKES,record} from "./takes.mjs";

const folder=resolve(dirname(fileURLToPath(import.meta.url)),".."),work=join(folder,"work");
// A name for the game and for the way it is filmed. Other pictures come from another name.
const footage=name=>join(work,"footage",name),note=name=>footage(name)+".txt";
export const version=()=>{
  const all=createHash("sha256");
  for(const file of [program(resolve(folder,"..")),...["takes","campaign","crew"].map(name=>join(folder,"tools",name+".mjs"))])all.update(readFileSync(file));
  return all.digest("hex");
};
// Whether all pictures of a take are there, and whether they show this version.
export const filmed=take=>existsSync(footage(take.name))&&readdirSync(footage(take.name)).length===take.bars*128;
export const current=(take,name)=>existsSync(note(take.name))&&readFileSync(note(take.name),"utf8")===name;

export const film=async({takes=TAKES.map(t=>t.name),only,scale=4/3,workers=3,port=17700}={})=>{
  const list=TAKES.filter(t=>takes.includes(t.name)).sort((a,b)=>b.bars-a.bars);
  const queue=[...list],again=new Set(),failed=[],name=version();
  await Promise.all(Array.from({length:Math.min(workers,list.length)},async(_,n)=>{
    const game=await host(resolve(folder,".."),work,port+n,"set"+n),b=await browser(work,"crew"+n);
    try {
      const first=await camera(b,game.url),start=await beginning(first,game);
      await first.page.cdp("Page.close").catch(()=>{});
      for(let take;take=queue.shift();) {
        const into=join(work,only?"stills":"footage",take.name),began=Date.now();
        let crew;
        try {
          if(!only)for(const old of [into,note(take.name)])rmSync(old,{recursive:true,force:true});
          mkdirSync(into,{recursive:true});
          await game.resume(start);
          crew=await camera(b,game.url,{scale});
          await record(crew,take,(i,data)=>writeFileSync(join(into,String(i).padStart(4,"0")+".jpg"),data),{only});
          if(crew.page.errors.length)console.log(take.name,"said:",crew.page.errors.slice(0,3).join("\n"));
          if(!only)writeFileSync(note(take.name),name);
          console.log("Filmed "+take.name+" in "+Math.round((Date.now()-began)/1000)+" s");
        } catch(error) {
          // Once more, in case the computer was only busy with something else.
          if(!again.has(take)){again.add(take);queue.push(take);console.log("Filming "+take.name+" once more: "+error.message)}
          else{failed.push(take.name);console.error(take.name+" failed: "+error.stack)}
        } finally {await crew?.page.cdp("Page.close").catch(()=>{})}
      }
    } finally {b.close();game.close()}
  }));
  // Only the pictures stay.
  await wait(600);
  for(let n=0;n<workers;n++)for(const name of ["set"+n,"profile-crew"+n])rmSync(join(work,name),{recursive:true,force:true,maxRetries:10,retryDelay:300});
  if(failed.length)throw Error("Takes that failed: "+failed.join(", "));
};
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  const arg=name=>{const i=process.argv.indexOf("--"+name);return i<0?undefined:process.argv[i+1]};
  await film({takes:arg("takes")?.split(","),only:arg("only")?.split(",").map(Number),
    scale:Number(arg("scale")||4/3),workers:Number(arg("workers")||3)}).catch(error=>{console.error(error.message);process.exitCode=1});
  process.exit();
}
