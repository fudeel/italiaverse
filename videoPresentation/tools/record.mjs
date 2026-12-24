// Films the takes, several at a time. Each crew has its own browser and its own copy of the game.
//   node tools/record.mjs                      all takes
//   node tools/record.mjs --takes zoom,attack  some of them
//   node tools/record.mjs --only 0,128         single frames, for a quick look
import {mkdirSync,rmSync,writeFileSync} from "node:fs";
import {dirname,join,resolve} from "node:path";
import {fileURLToPath} from "node:url";
import {browser,wait} from "./browser.mjs";
import {host} from "./host.mjs";
import {camera} from "./crew.mjs";
import {TAKES,record} from "./takes.mjs";

const folder=resolve(dirname(fileURLToPath(import.meta.url)),".."),work=join(folder,"work");
export const film=async({takes=TAKES.map(t=>t.name),only,scale=4/3,workers=3,port=17700}={})=>{
  const list=TAKES.filter(t=>takes.includes(t.name)).sort((a,b)=>b.bars-a.bars);
  const queue=[...list],failed=[];
  await Promise.all(Array.from({length:Math.min(workers,list.length)},async(_,n)=>{
    const game=await host(resolve(folder,".."),work,port+n,"set"+n),b=await browser(work,"crew"+n);
    try {
      for(let take;take=queue.shift();) {
        const into=join(work,only?"stills":"footage",take.name),began=Date.now();
        try {
          if(!only)rmSync(into,{recursive:true,force:true});
          mkdirSync(into,{recursive:true});
          const crew=await camera(b,game.url,{scale});
          if(!await crew.page.eval("!document.querySelector('[data-action^=\"join:\"]')")){await crew.send("join:11");await crew.settle()}
          await record(crew,take,(i,data)=>writeFileSync(join(into,String(i).padStart(4,"0")+".jpg"),data),{only});
          await crew.page.cdp("Page.close").catch(()=>{});
          if(crew.page.errors.length)console.log(take.name,"said:",crew.page.errors.slice(0,3).join("\n"));
          console.log("Filmed "+take.name+" in "+Math.round((Date.now()-began)/1000)+" s");
        } catch(error){failed.push(take.name);console.error(take.name+" failed: "+error.stack)}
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
