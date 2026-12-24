// Opens a finished video in a browser and compares it with the film: size, length, pictures
// at many places and the sound.
import {basename,resolve,dirname} from "node:path";
import {fileURLToPath} from "node:url";
import {studio} from "./render.mjs";
import {LENGTH} from "../film/cut.js";

export async function check(folder,file,{lang="en",from=0,to=LENGTH,samples=18}={}) {
  return studio(folder,async({url,open})=>{
    const page=await (await open("check")).page({width:800,height:450});
    await page.go(`${url}/film/?still=1&lang=${lang}&ratio=1`);
    await page.until("window.ready",60000);
    const found=await page.eval(`(async()=>{
      const v=document.createElement("video"),src="/output/${basename(file)}",data=await (await fetch(src)).blob(),sheet=document.getElementById("film");
      const once=(target,name)=>new Promise((done,fail)=>{target.addEventListener(name,done,{once:true});v.addEventListener("error",()=>fail(Error("The video does not play: "+v.error?.message)),{once:true})});
      v.muted=true;v.src=URL.createObjectURL(data);
      await once(v,"loadeddata");
      const c=new OffscreenCanvas(1920,1080),g=c.getContext("2d",{willReadFrequently:true}),pictures=[];
      const look=source=>{g.drawImage(source,0,0,1920,1080);return g.getImageData(0,0,1920,1080).data};
      for(let i=0;i<${samples};i++) {
        const n=${from}+2*Math.round((i+.5)/${samples}*(${to-from})/2);
        v.currentTime=(n-${from}+.5)/60;
        await once(v,"seeked");
        const a=look(v);
        await window.film.seek(n);
        const b=look(sheet);
        let sum=0,shift=0;
        for(let k=0;k<a.length;k+=4)for(let j=0;j<3;j++){const d=a[k+j]-b[k+j];sum+=d*d;shift+=d}
        pictures.push({n,quality:+(10*Math.log10(65025/(sum/(a.length*.75)))).toFixed(1),shift:+(shift/(a.length*.75)).toFixed(2)});
      }
      const hall=new OfflineAudioContext(2,1,48000),[x,y]=await Promise.all([data.arrayBuffer(),fetch("/music/score.wav").then(r=>r.arrayBuffer())].map(async q=>(await hall.decodeAudioData(await q))));
      const p=x.getChannelData(0),q=y.getChannelData(0),lags=[];
      for(const at of [2,20,40,60,80].map(s=>s*48000).filter(s=>s+30000<Math.min(p.length,q.length))) {
        let best=-1,lag=0;
        for(let l=-3000;l<=3000;l++){let e=0;for(let k=0;k<9000;k+=3)e+=p[at+k+l]*q[at+k];if(e>best){best=e;lag=l}}
        lags.push(lag);
      }
      return {width:v.videoWidth,height:v.videoHeight,seconds:v.duration,megabytes:+(data.size/1e6).toFixed(1),pictures,sound:{seconds:x.duration,lags}};
    })()`);
    if(page.errors.length)found.errors=page.errors.slice(0,5);
    return found;
  });
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  const [,,file,lang,from,to]=process.argv,found=await check(resolve(dirname(fileURLToPath(import.meta.url)),".."),file,{lang,from:Number(from||0),to:Number(to||LENGTH)});
  console.log(JSON.stringify(found,null,1).replace(/\{\s+"n": (\d+),\s+"quality": ([\d.]+),\s+"shift": ([-\d.]+)\s+\}/g,'{"n": $1, "quality": $2, "shift": $3}'));
  process.exit();
}
