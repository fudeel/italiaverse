// Draws the film and writes the video. The film is cut into pieces, one for each browser, and
// joined again: every piece starts with a full picture, so no seam can be seen.
import {mkdirSync,readFileSync,readdirSync,writeFileSync,rmSync} from "node:fs";
import {join,resolve} from "node:path";
import {browser,wait} from "./browser.mjs";
import {host} from "./host.mjs";
import {serve} from "./serve.mjs";
import {mp4} from "./mp4.mjs";
import {LENGTH,SCENES} from "../film/cut.js";

// The smallest one has half the pictures and stays below 20 MB, to send it in a message.
export const SIZES={720:{ratio:2/3,bitrate:1.5e6,skip:2,sound:128000},1080:{ratio:1,bitrate:11e6},1440:{ratio:4/3,bitrate:24e6},2160:{ratio:2,bitrate:45e6}};

export async function studio(folder,then) {
  const work=join(folder,"work"),mine="-"+process.pid,game=await host(resolve(folder,".."),work,20000+process.pid%20000,"studio"+mine),room=await serve(folder,game.url),open=[];
  try {
    return await then({url:room.url,work,async open(name){const b=await browser(work,name+mine);open.push(b);return b}});
  } finally {
    for(const b of open)b.close();
    room.close();
    game.close();
    // Everything this run made for itself goes away again.
    await wait(600);
    for(const name of readdirSync(work))if(name.endsWith(mine))rmSync(join(work,name),{recursive:true,force:true,maxRetries:10,retryDelay:300});
  }
}
const load=async(b,url)=>{
  const page=await b.page({width:800,height:450});
  await page.go(url);
  await page.until("window.ready",90000,true).catch(e=>{throw Error("The film did not open. "+e.message)});
  return page;
};
const read=file=>{const b=readFileSync(file),n=b.readUInt32BE(0);return {...JSON.parse(b.toString("utf8",4,4+n)),data:b.subarray(4+n)}};

export async function render(folder,{lang="en",size=1440,workers=3,from=0,to=LENGTH,hardware,bitrate,name}={}) {
  const {ratio,bitrate:usual,skip=1,sound:voice}=SIZES[size],words=JSON.parse(readFileSync(join(folder,"texts",lang+".json"),"utf8"));
  // Pieces of whole seconds.
  const pieces=[],step=Math.ceil((to-from)/workers/60)*60;
  for(let at=from;at<to;at+=step)pieces.push([at,Math.min(to,at+step)]);
  return studio(folder,async({url,work,open})=>{
    const began=Date.now(),done=pieces.map(()=>0);
    const show=setInterval(()=>console.log(`  ${Math.round(100*done.reduce((a,b)=>a+b,0)/(to-from))}% after ${Math.round((Date.now()-began)/1000)} s`),15000);
    try {
      await Promise.all(pieces.map(async([a,b],i)=>{
        const page=await load(await open("press"+i),`${url}/film/?still=1&lang=${lang}&ratio=${ratio}`);
        const count=setInterval(()=>page.eval("window.printed||0").then(n=>done[i]=n,()=>{}),3000);
        try {
          await page.eval(`import("/film/press.js").then(p=>p.pictures(film,document.getElementById("film"),${JSON.stringify({name:`${lang}-${size}-${i}-${process.pid}.bin`,from:a,to:b,bitrate:bitrate||usual,skip,hardware})}))`);
          if(i===0)await page.eval(`import("/film/press.js").then(p=>p.music({name:"${lang}-${size}-music-${process.pid}.bin",url:"/music/score.wav",bitrate:${voice||192000}}))`);
        } finally {clearInterval(count)}
        done[i]=b-a;
        if(page.errors.length)console.log(page.errors.slice(0,3).join("\n"));
      }));
    } finally {clearInterval(show)}
    const parts=pieces.map((_,i)=>read(join(work,"parts",`${lang}-${size}-${i}-${process.pid}.bin`))),sound=read(join(work,"parts",`${lang}-${size}-music-${process.pid}.bin`));
    if(parts.some(p=>p.setup.join()!==parts[0].setup.join()))throw Error("The pieces of the film do not fit together");
    const video={...parts[0],sizes:parts.flatMap(p=>p.sizes),keys:[],data:Buffer.concat(parts.map(p=>p.data))};
    let at=0;
    for(const p of parts){video.keys.push(...p.keys.map(k=>k+at));at+=p.sizes.length}
    mkdirSync(join(folder,"output"),{recursive:true});
    const file=join(folder,"output",name||`risorgimento-${lang}-${size}p.mp4`),bytes=mp4({video,audio:sound,lead:sound.lead,title:"risorgimento: "+words.question.join(" ")});
    writeFileSync(file,bytes);
    for(const i of [...pieces.keys(),"music"])rmSync(join(work,"parts",`${lang}-${size}-${i}-${process.pid}.bin`));
    console.log(`${file}\n  ${((to-from)/60).toFixed(1)} s, ${(bytes.length/1e6).toFixed(0)} MB, drawn in ${Math.round((Date.now()-began)/1000)} s`);
    return file;
  });
}

// One picture from the middle of every scene, to check a new language in seconds.
export async function stills(folder,{lang="en",frames=SCENES.map(q=>Math.min(q.to-24,q.from+Math.round((q.to-q.from)*.72)))}={}) {
  return studio(folder,async({url,open})=>{
    const b=await open("stills"),page=await load(b,`${url}/film/?still=1&lang=${lang}&ratio=1`),into=join(folder,"output","stills-"+lang);
    mkdirSync(into,{recursive:true});
    for(const n of frames) {
      const data=await page.eval(`film.seek(${n}).then(()=>document.getElementById("film").toDataURL("image/jpeg",.9))`);
      writeFileSync(join(into,String(n).padStart(4,"0")+".jpg"),Buffer.from(data.split(",")[1],"base64"));
    }
    console.log(`${frames.length} pictures in ${into}`);
    return into;
  });
}
