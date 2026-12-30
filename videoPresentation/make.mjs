// Makes the film from nothing: films the game, plays the music, draws every picture and writes
// the video into output/. Node 22 or newer and Chrome or Edge are all it needs.
//   node make.mjs                 the film in English, 2560 by 1440
//   node make.mjs --lang it       the same film with the words of texts/it.json
//   node make.mjs --size 1080     a lighter file (720, 1080, 1440 or 2160)
//   node make.mjs --stills        one picture of every scene, to check a language quickly
//   node make.mjs --keep          use the filmed pictures although the game has changed
//   node make.mjs --fresh         film the game again in any case
import {existsSync,readFileSync} from "node:fs";
import {dirname,join} from "node:path";
import {fileURLToPath} from "node:url";
import {TAKES} from "./tools/takes.mjs";
import {current,film,filmed,version} from "./tools/record.mjs";
import {compose} from "./music/score.js";
import {render,stills,SIZES} from "./tools/render.mjs";
import {check} from "./tools/check.mjs";

const folder=dirname(fileURLToPath(import.meta.url));
const has=name=>process.argv.includes("--"+name),arg=(name,usual)=>{const i=process.argv.indexOf("--"+name);return i<0?usual:process.argv[i+1]};
const lang=arg("lang","en"),size=Number(arg("size",1440)),workers=Number(arg("workers",3));

// A language is complete when it has the same words in the same places as the English one.
const shape=(value,path="")=>value&&typeof value==="object"?Object.entries(value).flatMap(([k,v])=>shape(v,path?path+"."+k:k)):[path];
function words() {
  const read=name=>JSON.parse(readFileSync(join(folder,"texts",name+".json"),"utf8")),mine=new Set(shape(read(lang)).map(p=>p.replace(/^fonts\..*/,"fonts")));
  const missing=shape(read("en")).filter(p=>!mine.has(p));
  if(missing.length)throw Error(`texts/${lang}.json still needs: ${missing.join(", ")}`);
}

try {
  if(!existsSync(join(folder,"texts",lang+".json")))throw Error(`There is no texts/${lang}.json yet. Copy texts/en.json and translate it.`);
  if(!SIZES[size])throw Error("Choose --size "+Object.keys(SIZES).join(", "));
  words();
  const now=version(),old=TAKES.filter(take=>filmed(take)&&!current(take,now));
  const takes=TAKES.filter(take=>has("fresh")||!filmed(take)||!has("keep")&&old.includes(take)).map(take=>take.name);
  if(old.length&&!has("fresh")&&!has("keep"))console.log("The game has changed since it was filmed.");
  if(takes.length){console.log("Filming the game, which takes some minutes: "+takes.join(", "));await film({takes,workers})}
  if(has("stills"))await stills(folder,{lang});
  else {
    console.log("Playing the music");
    await compose(join(folder,"work","music","score.wav"));
    console.log("Drawing the film");
    const file=await render(folder,{lang,size,workers}),seen=await check(folder,file,{lang});
    const worst=Math.min(...seen.pictures.map(p=>p.quality)),late=Math.max(...seen.sound.lags.map(Math.abs))/48;
    console.log(`Checked: ${seen.width} by ${seen.height}, ${seen.seconds.toFixed(1)} s, pictures within ${worst} dB of the original, sound within ${late.toFixed(1)} ms`);
    if(worst<(size<1080?23:27)||late>15)throw Error("The video does not match the film");
  }
} catch(error){console.error(error.message);process.exitCode=1}
process.exit();
