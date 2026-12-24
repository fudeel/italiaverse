// The film: a list of scenes on the bars of the music, drawn one frame at a time.
//   film.seek(n) draws frame n. The same number always gives the same picture.
import {world,at,ROMA,NAPOLI,BOLOGNA,FIELD,HUES} from "./world.js";
import {INK,clamp,smooth,out,mix,line,caption,shade,sweep,fit,useFonts} from "./type.js";
import {burst,LIFE} from "./sparks.js";
import {hash} from "/camera.js";
import {color} from "/models.js";
import {icon} from "/kit.js";
import {FPS,BEAT,BAR,LENGTH,SCENES,FLIPS} from "./cut.js";

const query=new URLSearchParams(location.search),lang=query.get("lang")||"en",ratio=Number(query.get("ratio")||1);
const canvas=document.getElementById("film"),g=canvas.getContext("2d",{alpha:false});
canvas.width=Math.round(1920*ratio);
canvas.height=Math.round(1080*ratio);

const [stage,words]=await Promise.all([
  world(document.createElement("canvas")),
  fetch("/texts/"+lang+".json").then(r=>{if(!r.ok)throw Error("There is no text file for "+lang);return r.json()}),
  ...[["Cinzel","/cin.ttf","400 900"],["DM Sans","/dm.ttf","100 1000"]].map(async([name,url,weight])=>document.fonts.add(await new FontFace(name,`url(${url})`,{weight}).load()))
]);
if(words.fonts)useFonts(words.fonts);
document.documentElement.lang=lang;
const count=n=>n.toLocaleString(words.locale||lang);
const glyph=name=>new Path2D(icon(name).match(/ d="([^"]*)"/)[1]);

// ---- Pictures -------------------------------------------------------------------------------

// The map of the game under the camera of the film.
const pane=stage.canvas;
function map(f,alpha=1) {
  stage.draw({hour:13,tint:.4,borders:1,sx:.5,sy:.5,yaw:0,tilt:44,...f},1920,1080,ratio);
  g.globalAlpha=alpha;
  g.drawImage(pane,0,0,1920,1080);
  g.globalAlpha=1;
}
// A camera that moves between two places, closing in evenly on the way.
const camera=(a,b,k)=>({x:mix(a[0],b[0],k),z:mix(a[1],b[1],k),zoom:Math.exp(mix(Math.log(a[2]),Math.log(b[2]),k)),yaw:mix(a[3],b[3],k),tilt:mix(a[4],b[4],k)});

// Pictures filmed in the running game, kept for as long as they are needed.
const reel=new Map();
const frame=(take,n)=>{
  const key=take+"/"+String(n).padStart(4,"0");
  if(!reel.has(key))reel.set(key,fetch("/footage/"+key+".jpg").then(r=>{if(!r.ok)throw Error("Not filmed yet: "+key);return r.blob()}).then(createImageBitmap));
  return reel.get(key);
};
let shot;
function footage(f) {
  // The picture lands with a small push on the first beat.
  const k=1+.035*(1-out(f/40));
  g.drawImage(shot,960-960*k,540-540*k,1920*k,1080*k);
}

// ---- Scenes ---------------------------------------------------------------------------------

const rounds=[18,19,14,15,8,4,2,0,11];
const share=stage.home.reduce((a,r)=>(a[r]=(a[r]||0)+1,a),[]);
const name=r=>stage.names[r].split("/")[0].replace("Valle d'Aosta","Valle d’Aosta");
const gold=[1,.72,.20];
const wordmark=(x,y,size,k,options={})=>{
  const word="ItaliaVersalis",style={face:"head",weight:700,space:.01},big=fit(g,word,size,1680,style);
  return line(g,word,x,y,big,{...style,by:"letter",align:"center",color:i=>i<6?INK.foam:"#ffd77f",k,rise:.35,...options});
};
const flash=(k,color="#fff6dc")=>{if(k>0){g.globalAlpha=clamp(k);g.fillStyle=color;g.fillRect(0,0,1920,1080);g.globalAlpha=1}};

// A point in the air over the capital of a region.
const above=(r,up)=>{const [x,y]=stage.spot(stage.seat[r].x,stage.seat[r].z);return [x,y-up]};
// Shells all over the country, two or three on every beat after the last region has joined.
const revel=(f,strength)=>{
  for(let k=Math.max(0,Math.floor((f-LIFE*FPS)/12));k*12<=f+30;k++) {
    const r=Math.floor(hash(k,5)*20),[x,y]=above(r,60+hash(k,6)*170);
    burst(g,x+(hash(k,7)-.5)*160,y,(f-k*12)/FPS,90+hash(k,8)*110,k*1.9+.3,strength);
  }
};

const draw={
  // Night over Italy, and the first light of the day.
  dawn(f,n,t) {
    const u=f/n,k=smooth(0,1,u)*.55+u*.45;
    map({t,...camera([44,34,2.05,-20,36],[22,66,1.16,-4,46],k),hour:mix(3.2,6.9,smooth(.30,1,u)),dark:1-smooth(.45,1,u),tint:mix(.12,.32,u),borders:smooth(.35,.7,u),lanes:false,
      acts:{night:1-smooth(.62,.92,u)}});
    shade(g,{all:.30-.10*u});
    const [a,b,c]=words.opening,line3=(text,from,to,size)=>{
      const q=f-from;
      if(q<0||f>to)return;
      const big=fit(g,text,size,1600,{weight:600,space:.03});
      line(g,text,960,575,big,{align:"center",weight:600,space:.03,k:i=>(q-i*7)/34,gone:clamp(1-(to-f)/16),shadow:.9});
    };
    line3(a,48,BAR+BEAT*2,118);
    line3(b,BAR+BEAT*2,BAR*2+BEAT*3,118);
    line3(c,BAR*2+BEAT*3,n+30,118);
    flash(1-f/70,"#01090f");
  },
  // The name of the game over Rome in the morning.
  title(f,n,t) {
    const u=f/n;
    map({t,...camera([ROMA[0]-4,ROMA[1]+7,15,-30,32],[ROMA[0]-4,ROMA[1]+1,8.8,-24,36],out(u*.72)),sy:mix(.44,.40,u),hour:mix(8.4,10,u),tint:.10,borders:.5,lanes:false});
    shade(g,{below:.75,all:.06});
    wordmark(960,800,200,i=>(f-i*2.2)/34);
    const text=words.tagline,size=fit(g,text,50,1500,{face:"body",weight:500});
    line(g,text,960,912,size,{face:"body",weight:500,align:"center",k:i=>(f-BEAT*2-i*3)/28,color:INK.foam,shadow:.9});
    const w=out((f-BEAT*1.5)/40)*420;
    g.fillStyle=INK.gold;
    g.fillRect(960-w/2,846,w,4);
    flash(1-f/26);
  },
  // One region on every beat, ending at home in Lazio.
  pick(f,n,t) {
    const i=Math.min(rounds.length-1,Math.floor(f/BEAT)),r=rounds[i],q=f-i*BEAT,last=i===rounds.length-1,push=last?smooth(0,1,q/(BEAT*4)):0;
    map({t,...camera([22,62,1.13,-3,47],[2,4,3.4,-7,43],push),sx:.61,sy:mix(.5,.54,push),hour:11.5,tint:.75,bold:1,lanes:false,region:r,dim:mix(.30,.55,smooth(0,8,q)),
      banners:[[r,smooth(2,14,q)*mix(2.5,3.3,push)*(1+.25*Math.sin(clamp((q-6)/18)*Math.PI))]]});
    shade(g,{left:.95,width:1150});
    const rule=out(f/26)*96;
    g.fillStyle=INK.gold;
    g.fillRect(120,400,rule,5);
    const size=fit(g,words.pick,58,760,{face:"body",weight:500});
    line(g,words.pick,120,480,size,{face:"body",weight:500,color:INK.mist,k:j=>(f-4-j*4)/22});
    const big=fit(g,name(r),128,800,{weight:700});
    line(g,name(r),116,612,big,{color:last?INK.gold:INK.foam,k:()=>q/(last?26:13),rise:.3});
  },
  // From the whole country down to one city, in the game itself.
  zoom(f) {
    footage(f);
    shade(g,{left:.35,corner:.85,width:1100});
    words.zoom.forEach(({number,label},i)=>{
      const from=i?BAR+BEAT*2:BEAT,to=i?BAR*3:BAR+BEAT*2,q=f-from;
      if(q<0||f>to)return;
      const gone=clamp(1-(to-f)/12)*(i?0:1),value=Math.round(number*out(q/54));
      line(g,count(value),116,842,190,{color:INK.gold,k:()=>q/20,rise:.25,gone});
      const size=fit(g,label,54,1000,{face:"body",weight:600});
      line(g,label,122,924,size,{face:"body",weight:600,k:j=>(q-8-j*4)/22,gone});
    });
  },
  trade(f,n,t) {
    const u=f/n;
    map({t,...camera([BOLOGNA[0]-5,BOLOGNA[1]+4,12.5,-26,36],[BOLOGNA[0]+3,BOLOGNA[1]-1,10.4,-10,40],smooth(0,1,u)*.5+u*.5),sx:.58,sy:.47,hour:15.2,tint:.12,borders:.4,acts:{trade:1}});
    shade(g,{left:.3,corner:.95,width:1050});
    caption(g,words.trade,f,n-f);
  },
  economy(f,n){footage(f);shade(g,{left:.25,corner:1,width:1050});caption(g,words.economy,f,n-f,{room:860,size:80})},
  research(f,n){footage(f);shade(g,{left:1,width:900});caption(g,words.research,f,n-f,{x:90,room:560,bottom:690,size:78})},
  hearts(f,n){footage(f);shade(g,{left:.25,corner:1,width:1050});caption(g,words.hearts,f,n-f)},
  weather(f,n){footage(f);shade(g,{left:.2,corner:1,width:1100});caption(g,words.weather,f,n-f)},
  sight(f,n){footage(f);shade(g,{left:.2,corner:1,width:1050});caption(g,words.sight,f,n-f)},
  attack(f,n){footage(f);shade(g,{left:.3,corner:1,width:860});caption(g,words.attack,f,n-f,{x:90,room:610,size:78})},
  war(f,n,t) {
    const u=f/n;
    map({t,...camera([FIELD[0]-3,FIELD[1]+1,24,44,30],[FIELD[0]-1,FIELD[1],19,26,34],smooth(0,1,u)*.5+u*.5),sx:.56,sy:.46,hour:17.6,tint:.10,borders:.6,winter:.25,acts:{war:1}});
    shade(g,{left:.25,corner:1,width:1050});
    caption(g,words.war,f,n-f);
  },
  sea(f,n,t) {
    const u=f/n;
    map({t,...camera([NAPOLI[0]-3,NAPOLI[1]+12,25,16,30],[NAPOLI[0]-1,NAPOLI[1]+10,21,2,34],smooth(0,1,u)*.5+u*.5),sx:.60,sy:.50,hour:18.9,tint:.10,borders:.5,salvo:1,sail:f/FPS,acts:{sea:1}});
    shade(g,{left:.2,corner:.95,width:1100});
    caption(g,words.sea,f,n-f);
  },
  friends(f,n,t) {
    const u=f/n;
    map({t,...camera([22,30,1.62,-12,38],[24,52,1.36,-4,43],u),sx:.62,hour:22.5,dark:.15,tint:.8,bold:1,lanes:false,borders:1,acts:{night:1},
      banners:HUES.map((_,r)=>[r,smooth(0,14,f-8-r*3)*1.35])});
    shade(g,{left:.5,corner:.8,width:1100});
    caption(g,words.friends,f,n-f,{room:760});
  },
  // Nine ways to win, one on every half beat.
  ways(f,n,t) {
    map({t,...camera([24,52,1.36,-4,43],[24,56,1.28,0,45],f/n),sx:mix(.62,.5,smooth(0,40,f)),hour:22.5,dark:.8,tint:.8,bold:1,lanes:false,borders:1,acts:{night:1}});
    shade(g,{all:mix(.25,.58,smooth(0,24,f))});
    const {title,names}=words.ways,size=fit(g,title,96,1600,{weight:700});
    line(g,title,960,250,size,{align:"center",k:i=>(f-2-i*5)/24});
    const w=out((f-8)/30)*240;
    g.fillStyle=INK.gold;
    g.fillRect(960-w/2,290,w,4);
    names.forEach((label,i)=>{
      const q=f-BEAT-i*BEAT/2;
      if(q<0)return;
      const e=out(q/22),x=960+(i%3-1)*520,y=430+Math.floor(i/3)*205,hot=smooth(26,0,q);
      g.save();
      g.globalAlpha=clamp(q/8);
      g.translate(x,y+(1-e)*30);
      g.fillStyle=`rgba(6,42,60,${.80})`;
      g.strokeStyle=hot>0?`rgba(255,213,122,${.35+.65*hot})`:"rgba(255,213,122,.35)";
      g.lineWidth=2;
      g.beginPath();
      g.roundRect(-235,-78,470,156,22);
      g.fill();
      g.stroke();
      g.save();
      g.translate(-198,-34);
      g.scale(2.85,2.85);
      g.lineWidth=1.7;
      g.lineCap=g.lineJoin="round";
      g.strokeStyle=INK.gold;
      g.stroke(glyphs[i]);
      g.restore();
      g.restore();
      const text=fit(g,label,40,300,{face:"body",weight:650});
      line(g,label,x-104,y+14+(1-e)*30,text,{face:"body",weight:650,k:()=>q/12,rise:0,shadow:.3});
    });
  },
  // Region after region takes the color of Lazio until none is left.
  unite(f,n,t) {
    const u=f/n,done=FLIPS.map(([,at])=>smooth(0,18,f-at)),turned=r=>done[FLIPS.findIndex(([q])=>q===r)];
    const all=smooth(0,30,f-FLIPS.at(-1)[1]);
    map({t,...camera([10,30,1.42,-9,43],[28,62,1.17,2,48],smooth(0,1,u)*.6+u*.4),sx:.62,sy:.5,hour:mix(10,18.6,u),tint:.95,bold:1,borders:1-.85*all,lanes:false,
      change:r=>[gold,turned(r)],
      halo:all,
      banners:FLIPS.map(([r,when])=>[r,smooth(0,14,f-when)*1.55*(1+.6*Math.sin(clamp((f-when)/22)*Math.PI)),color(HUES[11])])});
    shade(g,{left:.9,width:1100});
    for(const [i,[r,when]] of FLIPS.entries())if(i)burst(g,...above(r,95),(f-when)/FPS,mix(120,150,u),i*3.7);
    if(f>=FLIPS.at(-1)[1])revel(f-FLIPS.at(-1)[1],1);
    let held=0;
    FLIPS.forEach(([r],i)=>held+=share[r]*(i?out((f-FLIPS[i][1])/16):1));
    held=Math.round(held);
    const hit=FLIPS.reduce((a,[,at])=>f>=at?Math.max(a,1-(f-at)/16):a,0);
    const big=230*(1+.05*Math.max(0,hit)),w=line(g,count(held),114,600,big,{color:INK.gold,k:()=>f/18,rise:.2});
    line(g,"/"+count(110),128+w,600,84,{color:INK.mist,k:()=>(f-6)/18,rise:.2});
    const size=fit(g,words.united,44,760,{face:"body",weight:600});
    line(g,words.united,122,682,size,{face:"body",weight:600,k:i=>(f-8-i*4)/22});
    g.save();
    g.globalAlpha=out((f-10)/20);
    g.fillStyle="rgba(207,228,234,.22)";
    g.beginPath();g.roundRect(122,724,620,12,6);g.fill();
    g.clip();
    const part=620*held/110,flag=g.createLinearGradient(122,0,742,0);
    for(const [at,color] of [[0,"#2fae72"],[.36,"#2fae72"],[.4,INK.foam],[.62,INK.foam],[.66,"#ec5f55"],[1,"#ec5f55"]])flag.addColorStop(at,color);
    g.fillStyle=flag;
    g.fillRect(122,724,part,12);
    g.restore();
    flash(.75*(1-(f-FLIPS.at(-1)[1])/34)*(f>=FLIPS.at(-1)[1]),"#fff1c4");
  },
  // The question, and the name again.
  question(f,n,t) {
    const u=f/n;
    map({t,...camera([28,62,1.17,2,48],[21,58,1.30,7,46],smooth(0,1,u*.9)),hour:mix(18.6,20.0,smooth(0,.35,u)),tint:.95,bold:1,borders:.15,lanes:false,sx:mix(.62,.5,smooth(0,60,f)),
      change:()=>[gold,1],halo:1});
    shade(g,{left:.9*(1-smooth(0,50,f)),width:1100});
    shade(g,{all:.50*smooth(0,60,f)});
    revel(f+BAR*4-FLIPS.at(-1)[1],1-.55*smooth(30,90,f)-.45*smooth(n-120,n-40,f));
    const [a,b]=words.question,late=BAR+BEAT*2,up=smooth(late,late+44,f)*120;
    const first=fit(g,a,120,1500,{weight:600}),second=fit(g,b,214,1640,{weight:800});
    line(g,a,960,430-up,first,{align:"center",weight:600,k:i=>(f-20-i*9)/30,shadow:.9});
    line(g,b,960,640-up,second,{align:"center",weight:800,color:INK.gold,k:i=>(f-46-i*16)/36,shadow:.9});
    const w=out((f-late)/40)*360;
    g.globalAlpha=.8;
    g.fillStyle=INK.mist;
    g.fillRect(960-w/2,618,w,2);
    g.globalAlpha=1;
    wordmark(960,732,92,i=>(f-late-6-i*1.6)/28,{shadow:.9});
    const invite=[words.invite,words.site].filter(Boolean).join("  ·  "),size=fit(g,invite,38,1500,{face:"body",weight:500});
    line(g,invite,960,806,size,{face:"body",weight:500,align:"center",color:INK.mist,k:i=>(f-late-34-i*3)/26,shadow:.9});
    flash(1-(n-f)/50,"#01090f");
  }
};
const glyphs=["hands","goods","star","heart","flask","people","swords","flag","trophy"].map(glyph);

// ---- The cut --------------------------------------------------------------------------------

const film={
  fps:FPS,length:LENGTH,words,
  async seek(n) {
    const i=SCENES.findIndex(s=>n<s.to),scene=SCENES[i<0?SCENES.length-1:i],f=n-scene.from,long=scene.to-scene.from;
    if(scene.take) {
      // Read a few pictures ahead and let the old ones go.
      for(let k=0;k<6&&f+k<long;k++)frame(scene.name,f+k).catch(()=>{});
      shot=await frame(scene.name,f);
      for(const [key,old] of reel){const [take,m]=key.split("/");if(take!==scene.name||Number(m)<f){reel.delete(key);old.then(b=>b!==shot&&b.close(),()=>{})}}
    }
    g.setTransform(ratio,0,0,ratio,0,0);
    g.imageSmoothingQuality="high";
    g.globalAlpha=1;
    draw[scene.name](f,long,n/FPS);
    const next=SCENES.find(s=>s.sweep&&Math.abs(n-s.from)<18);
    if(next)sweep(g,(n-next.from)/18);
  }
};
window.film=film;

// Opened as a page, the film plays by itself with its music.
if(!query.has("still")) {
  const music=new Audio("/music/score.wav"),bar=document.getElementById("bar");
  let busy=false;
  document.body.classList.add("player");
  bar.max=LENGTH;
  const tick=async()=>{
    if(!busy){busy=true;const n=Math.min(LENGTH-1,Math.floor(music.currentTime*FPS));bar.value=n;await film.seek(n).catch(console.error);busy=false}
    requestAnimationFrame(tick);
  };
  bar.oninput=()=>music.currentTime=bar.value/FPS;
  canvas.onclick=()=>music.paused?music.play():music.pause();
  tick();
}
window.ready=true;
