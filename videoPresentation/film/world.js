// The stage of the film: the 3D map of the game under a free camera. The land, the models,
// the light and the shaders are imported from the game as it is, so the film ages with it.
// Nothing here keeps time. Every frame is drawn from the numbers it is given.
import {program,hash,smooth} from "/camera.js";
import {objectVertex,objectFragment,makeModels,shadowMap,daylight,muster,color} from "/models.js";
import {landscape,ground,water} from "/terrain.js";
import {ribbons,polylines,ease,STYLE} from "/ribbons.js";
import {plant,settle} from "/scatter.js";
import {particles,wildlife,wake,trail,smoke} from "/life.js";
import {HUES,SEATS} from "/regions.js";

export {HUES,SEATS,smooth,hash};
const RAD=Math.PI/180;
export const at=(lat,lon)=>[(lon-12.5)*75,(42-lat)*100];
export const ROMA=at(41.89,12.48),NAPOLI=at(40.85,14.27),BOLOGNA=at(44.49,11.34),AQUILA=at(42.35,13.40),TERAMO=at(42.66,13.70);
// Open ground under the Gran Sasso, wide enough for two armies.
export const FIELD=[90,-78];

// Starts the client of the game without its interface, for its map and its meshes.
async function engine() {
  const meshes=new Map(),facts={};
  let wasm;
  const text=(p,n)=>new TextDecoder().decode(new Uint8Array(wasm.memory.buffer,p,n));
  const host={
    mesh(p,n,angle,ptr,count){meshes.set(text(p,n),{angle,vertices:new Float32Array(wasm.memory.buffer,ptr,count).slice()})},
    html(p,n,q,m){facts[text(p,n)]=text(q,m)},
    attr(p,n,q,m,v,k){facts[text(p,n)+"."+text(q,m)]=text(v,k)},
    post(){},alert(){}
  };
  const get=url=>fetch(url).then(r=>{if(!r.ok)throw Error(url);return r});
  const [module,geo,catalog,image]=await Promise.all([
    WebAssembly.instantiateStreaming(get("/game.wasm"),{host}),
    get("/api/map").then(r=>r.text()),get("/catalog.json").then(r=>r.text()),
    get("/landscape.png").then(r=>r.blob()).then(b=>createImageBitmap(b,{colorSpaceConversion:"none",premultiplyAlpha:"none"}))
  ]);
  wasm=module.instance.exports;
  for(const message of ["catalog:"+catalog,"geo:"+geo]) {
    const bytes=new TextEncoder().encode(message),ptr=wasm.allocate(bytes.length);
    new Uint8Array(wasm.memory.buffer,ptr,bytes.length).set(bytes);
    wasm.event(ptr,bytes.length,0,0,0);
  }
  const line=id=>facts.map.match(new RegExp('id="'+id+'"[^>]* d="([^"]*)"'))[1];
  return {meshes,image,topo:JSON.parse(geo),places:JSON.parse(facts["world.data-places"]),
    streams:JSON.parse(facts["world.data-rivers"]),roads:polylines(line("roadbed")),
    lanes:polylines(facts.map.match(/d="([^"]*)" stroke="#9fdcff"/)?.[1])};
}

// Outlines of the regions from the map file of the game.
function atlas({transform:{scale,translate},arcs,objects}) {
  const lines=arcs.map(points=>{
    let x=0,y=0;
    return points.map(([dx,dy])=>[((x+=dx)*scale[0]+translate[0]-12.5)*75,(42-((y+=dy)*scale[1]+translate[1]))*100]);
  });
  const sides=arcs.map(()=>new Set()),uses=arcs.map(()=>0),home=[],land=Array.from({length:20},()=>new Path2D());
  const boxes=Array.from({length:20},()=>[1e9,1e9,-1e9,-1e9]),names=[];
  for(const g of objects.provinces.geometries) {
    const r=g.properties.reg_istat_code_num-1;
    home.push(r);
    names[r]=g.properties.reg_name;
    for(const ring of g.type==="Polygon"?g.arcs:g.arcs.flat()) {
      let first=true;
      for(const n of ring) {
        const i=n<0?~n:n;
        sides[i].add(r);
        uses[i]++;
        for(const [x,z] of n<0?[...lines[i]].reverse():lines[i]) {
          first?land[r].moveTo(x,z):land[r].lineTo(x,z);
          first=false;
          const b=boxes[r];
          if(ring.length>1||lines[i].length>60){b[0]=Math.min(b[0],x);b[1]=Math.min(b[1],z);b[2]=Math.max(b[2],x);b[3]=Math.max(b[3],z)}
        }
      }
      land[r].closePath();
    }
  }
  return {land,home,boxes,names,
    borders:lines.filter((_,i)=>sides[i].size>1),
    coast:lines.filter((_,i)=>sides[i].size===1&&uses[i]===1),
    outline:r=>lines.filter((_,i)=>sides[i].has(r)&&(sides[i].size>1||uses[i]===1))};
}

// The colors of the governments seen from above, a glow along the borders and the shade over
// everything but one region. The film can also give each region a new color.
function claims(gl,map) {
  const box=[-460,-520,930,1190];
  const make=(unit,scale)=>{
    const canvas=Object.assign(document.createElement("canvas"),{width:Math.round(box[2]*scale),height:Math.round(box[3]*scale)});
    gl.activeTexture(unit);
    gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
    for(const [k,v] of [[gl.TEXTURE_MIN_FILTER,gl.LINEAR],[gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE]])gl.texParameteri(gl.TEXTURE_2D,k,v);
    gl.activeTexture(gl.TEXTURE0);
    const ctx=canvas.getContext("2d");
    ctx.setTransform(scale,0,0,scale,-box[0]*scale,-box[1]*scale);
    ctx.lineJoin=ctx.lineCap="round";
    return ctx;
  };
  const tint=make(gl.TEXTURE2,2),glow=make(gl.TEXTURE5,1),veil=make(gl.TEXTURE6,.5);
  const send=(unit,ctx,inner,format)=>{
    gl.activeTexture(unit);
    gl.texImage2D(gl.TEXTURE_2D,0,inner,format,gl.UNSIGNED_BYTE,ctx.canvas);
    gl.activeTexture(gl.TEXTURE0);
  };
  const css=v=>"rgb("+v.map(c=>Math.round(Math.max(0,Math.min(1,c))*255)).join()+")";
  const hues=HUES.map(color);
  let painted,faded,veiled;
  return {box,
    // `change(r)` answers [color, share] for a region that is on its way to a new color.
    paint(change) {
      const now=hues.map((hue,r)=>{
        const [to,k]=change?.(r)||[hue,0];
        return css(hue.map((v,i)=>v+(to[i]-v)*k));
      }),key=now.join();
      if(key===painted)return;
      painted=key;
      tint.fillStyle="#8a8f7c";
      tint.fillRect(...box);
      tint.lineWidth=1.4;
      map.land.forEach((path,r)=>{
        tint.fillStyle=tint.strokeStyle=now[r];
        tint.fill(path,"evenodd");
        tint.stroke(path);
      });
      send(gl.TEXTURE2,tint,gl.RGB,gl.RGB);
    },
    glow(level) {
      const key=Math.round(level*32);
      if(key===faded)return;
      faded=key;
      glow.globalCompositeOperation="source-over";
      glow.globalAlpha=1;
      glow.fillRect(...box);
      glow.globalCompositeOperation="lighter";
      glow.globalAlpha=.17*level;
      glow.strokeStyle="#fff";
      const path=new Path2D();
      for(const run of map.borders)run.forEach(([x,z],i)=>i?path.lineTo(x,z):path.moveTo(x,z));
      for(const width of [8,5,2.4]){glow.lineWidth=width;glow.stroke(path)}
      send(gl.TEXTURE5,glow,gl.R8,gl.RED);
    },
    dim(region,level) {
      const key=region+","+Math.round(level*48);
      if(veiled===key)return;
      veiled=key;
      const v=Math.round(level*255);
      veil.fillStyle=`rgb(${v},${v},${v})`;
      veil.fillRect(...box);
      if(region>=0) {
        veil.fillStyle=veil.strokeStyle="#000";
        veil.lineWidth=3;
        veil.fill(map.land[region],"evenodd");
        veil.stroke(map.land[region]);
      }
      send(gl.TEXTURE6,veil,gl.R8,gl.RED);
    }
  };
}

// The shortest way over the roads of the game.
function journeys(roads) {
  const key=([x,z])=>Math.round(x*4)+","+Math.round(z*4),nodes=new Map();
  for(const [a,b] of roads)for(const [p,q] of [[a,b],[b,a]]) {
    if(!nodes.has(key(p)))nodes.set(key(p),{p,ways:[]});
    nodes.get(key(p)).ways.push(q);
  }
  const all=[...nodes.values()];
  const near=([x,z])=>all.reduce((a,b)=>Math.hypot(b.p[0]-x,b.p[1]-z)<Math.hypot(a.p[0]-x,a.p[1]-z)?b:a).p;
  return (...stops)=>{
    const path=[];
    for(let i=1;i<stops.length;i++) {
      const from=near(stops[i-1]),to=near(stops[i]);
      const cost=new Map([[key(from),0]]),back=new Map(),open=[from];
      while(open.length) {
        const here=open.splice(open.reduce((m,p,k)=>cost.get(key(p))<cost.get(key(open[m]))?k:m,0),1)[0];
        if(key(here)===key(to))break;
        for(const next of nodes.get(key(here)).ways) {
          const c=cost.get(key(here))+Math.hypot(next[0]-here[0],next[1]-here[1]);
          if(c<(cost.get(key(next))??1e9)){cost.set(key(next),c);back.set(key(next),here);open.push(next)}
        }
      }
      const leg=[to];
      while(back.has(key(leg[0]))&&key(leg[0])!==key(from))leg.unshift(back.get(key(leg[0])));
      path.push(...leg.slice(path.length?1:0));
    }
    const lengths=[0];
    for(let i=1;i<path.length;i++)lengths.push(lengths[i-1]+Math.hypot(path[i][0]-path[i-1][0],path[i][1]-path[i-1][1]));
    return {path,total:lengths.at(-1),at(d) {
      let k=1;
      while(k<lengths.length-1&&lengths[k]<d)k++;
      const [x,z]=path[k-1],[u,v]=path[k],f=Math.max(0,Math.min(1,(d-lengths[k-1])/(lengths[k]-lengths[k-1]||1)));
      return {x:x+(u-x)*f,z:z+(v-z)*f,angle:Math.atan2(v-z,u-x)};
    }};
  };
}

export async function world(canvas) {
  const gl=canvas.getContext("webgl2",{alpha:false,antialias:true,preserveDrawingBuffer:true,powerPreference:"high-performance"});
  if(!gl)throw Error("The film needs WebGL 2");
  const {meshes,image,topo,places,streams,roads,lanes}=await engine();
  const map=landscape(image),borders=atlas(topo),land=ground(gl,map),sea=water(gl),lines=ribbons(gl),claim=claims(gl,borders);
  const object=program(gl,objectVertex,objectFragment),models=makeModels(gl,meshes);
  const pieces=models.batch(),flock=models.batch(),cloud=particles(gl);
  const shadows=shadowMap(gl,4096);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
  gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL,gl.NONE);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,gl.RGB,gl.UNSIGNED_BYTE,image);
  for(const [k,v] of [[gl.TEXTURE_MAG_FILTER,gl.LINEAR],[gl.TEXTURE_MIN_FILTER,gl.LINEAR],
    [gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE]])gl.texParameteri(gl.TEXTURE_2D,k,v);
  const height=(x,z)=>Math.max(.02,map.height(x,z));
  lines.set("rivers",streams.map(r=>r.points),height,{style:STYLE.river,width:1.3,pixels:.8,widths:streams.map(r=>r.width)});
  lines.set("roads",roads,height,{style:STYLE.road,width:.80,pixels:.6,ink:[1,1,1,.9]});
  lines.set("lanes",lanes,()=>.02,{style:STYLE.lane,width:.10,pixels:1.15,ink:[.80,.95,1,.62],step:400});
  const {trees,clear}=plant(map,roads,streams,places);
  const wild=models.fixed(trees);
  const streets=settle(places,places.towns.map(t=>t.capital?9:5).join(),map,clear),towns=models.fixed(streets);
  const lamps=streets.filter(h=>h.lift===0);
  const hearths=streets.filter(h=>h.type==="house"&&h.seed<.28).map(h=>{
    const c=Math.cos(h.angle),s=Math.sin(h.angle);
    return {x:h.x,z:h.z,seed:h.seed,fx:.46*c+.32*s,fz:.46*s-.32*c};
  });
  const life=wildlife(map,roads,lanes,places.buoys,trees.filter(a=>a.smoke),()=>hearths);
  const seats=places.towns.filter(t=>t.capital),seat=HUES.map((_,r)=>seats.find(q=>borders.home[places.towns.indexOf(q)]===r));
  const smoothed=borders.borders.map(run=>ease(run,.7)),shore=borders.coast.filter(run=>run.length>3).map(run=>ease(run,.7));

  // Trade between the great cities, for the scene at night.
  const city=([x,z])=>seats.reduce((a,b)=>Math.hypot(b.x-x,b.z-z)<Math.hypot(a.x-x,a.z-z)?b:a);
  const cities=[at(45.07,7.69),at(45.46,9.19),at(45.44,12.34),at(43.77,11.25),ROMA,NAPOLI,at(41.12,16.87),at(38.12,13.36),at(39.22,9.12)].map(city);
  const deals=[[0,1],[1,2],[1,3],[2,3],[3,4],[4,5],[5,6],[5,7],[4,8],[7,8],[2,6]].map(([a,b],i)=>{
    const [p,q]=[cities[a],cities[b]],bend=(i%2?1:-1)*.16,run=[];
    for(let k=0;k<=36;k++) {
      const u=k/36,w=4*u*(1-u)*bend;
      run.push([p.x+(q.x-p.x)*u-(q.z-p.z)*w,p.z+(q.z-p.z)*u+(q.x-p.x)*w]);
    }
    return run;
  });

  const route=journeys(roads);
  const convoys=[
    [route(at(44.80,10.33),at(44.65,10.93),BOLOGNA,at(44.29,11.88)),"rig1",3.2],[route(at(44.84,11.62),BOLOGNA,at(43.93,10.92)),"rig0",2.6],
    [route(at(44.29,11.88),BOLOGNA,at(44.65,10.93),at(45.16,10.79)),"rig2",2.9],[route(BOLOGNA,at(44.42,12.20)),"rig3",2.3]
  ];
  const columns=[
    [route(at(42.40,12.86),AQUILA,TERAMO),[14,4,2,0,0],HUES[11],0],[route(at(43.11,12.39),at(42.85,13.58)),[8,0,3,4,0],HUES[11],.45],
    [route(at(42.46,14.21),TERAMO),[9,3,0,0,0],HUES[12],.2]
  ];
  const inks={};
  // Set the strength of a set of lines without building them again.
  const ribbon=(name,runs,options,alpha)=>{
    const key=Math.round(alpha*40);
    if(inks[name]===key)return;
    inks[name]=key;
    lines.set(name,key?runs():[],height,{...options,ink:[...options.ink.slice(0,3),options.ink[3]*key/40]});
  };
  let outlined,seen;

  return {canvas,places,
    // Where a place on the map was in the last picture, in points of a frame `w` wide.
    spot(x,z,up=0) {
      const {c,s,left,top,pitch,zoom}=seen;
      return [(x*c-z*s-left)*zoom,((x*s+z*c)*pitch-top)*zoom-(height(x,z)+up)*Math.sqrt(1-pitch*pitch)*zoom];
    },
    seat,names:borders.names,boxes:borders.boxes,home:borders.home,
    // `f` holds the camera (x, z, zoom, yaw, tilt, sx, sy), the light (hour, winter), the colors
    // (tint, borders, halo, region, dim, change) and how much of each act is on stage, from 0 to 1.
    draw(f,w,h,ratio) {
      const {t}=f,on=act=>f.acts?.[act]??0;
      const pitch=Math.sin(f.tilt*RAD),yaw=f.yaw*RAD,c=Math.cos(yaw),s=Math.sin(yaw),zoom=f.zoom*w/1920;
      const view={w,h,zoom,pitch,yaw,c,s,left:f.x*c-f.z*s-w*f.sx/zoom,top:(f.x*s+f.z*c)*pitch-h*f.sy/zoom,natural:true,sky:true};
      seen=view;
      const {left,top}=view;
      view.rise=(x,z)=>{
        const u=x/zoom+left,v=z/zoom+top/pitch;
        return height(u*c+v*s,v*c-u*s)*zoom;
      };
      const width=Math.round(w*ratio),tall=Math.round(h*ratio);
      if(canvas.width!==width||canvas.height!==tall){canvas.width=width;canvas.height=tall}
      const sky=daylight(f.hour,yaw),bold=f.bold??0,shadow=1-.55*(f.dark??0)*sky.night;
      claim.paint(f.change);
      claim.glow(f.borders??1);
      claim.dim(f.region??-1,f.dim??0);
      ribbon("frontiers",()=>smoothed,{style:STYLE.region,width:.42,pixels:1.5,ink:[1,.98,.90,.75]},f.borders??1);
      if(on("night")>.02)ribbon("deals",()=>deals,{style:STYLE.cargo,width:.6,pixels:2.5,ink:[1,.86,.50,.95]},on("night"));
      if(f.region>=0&&outlined!==f.region) {
        outlined=f.region;
        const run=borders.outline(f.region).map(line=>ease(line,.7));
        lines.set("own",run,height,{style:STYLE.region,width:.8,pixels:3.2,ink:[1,.86,.42,1]});
        lines.set("casing",run,height,{style:STYLE.region,width:1.1,pixels:5.2,ink:[.03,.12,.16,.7]});
      }
      ribbon("halo",()=>shore,{style:STYLE.region,width:.5,pixels:2.6,ink:[1,.80,.36,1]},f.halo??0);
      const activate=shader=>{
        gl.useProgram(shader.id);
        gl.uniform2f(shader.viewport,w,h);
        gl.uniform2f(shader.slope,pitch,Math.sqrt(1-pitch*pitch));
        gl.uniform2f(shader.turn,c,s);
        gl.uniform3f(shader.frame,left,top,zoom);
        gl.uniform1f(shader.time,t);
        gl.uniform1f(shader.night,sky.night);
        gl.uniform1f(shader.winter,f.winter??0);
        gl.uniform3fv(shader.sun,sky.sun);
        gl.uniform3fv(shader.sunlight,Array.from(sky.sunlight,v=>v*shadow));
        gl.uniform3fv(shader.skylight,Array.from(sky.skylight,v=>v*shadow));
        gl.uniform4f(shader.reach,w,h/pitch,Math.max(60,20*zoom),Math.max(190,44*zoom));
        gl.uniform1i(shader.shade,3);
        if(shader.tint){gl.uniform1i(shader.tint,2);gl.uniform1i(shader.frontier,5);gl.uniform1f(shader.calm,f.calm??0);gl.uniform1f(shader.bold,bold);gl.uniform4f(shader.tintFrame,...claim.box)}
        if(shader.veil){gl.uniform1i(shader.veil,6);gl.uniform4f(shader.veilFrame,...claim.box)}
        if(shader.dusk)gl.uniform1f(shader.dusk,bold);
        if(shader.overcast)gl.uniform1f(shader.overcast,1);
        if(shader.politics)gl.uniform1f(shader.politics,f.tint??.4);
      };
      const points=[],flat=(x,z)=>[(x*c-z*s-left)*zoom,(x*s+z*c-top/pitch)*zoom];
      const near=(x,z,m=160)=>{const [u,v]=flat(x,z);return u>-m&&u<w+m&&v*pitch>-m&&v*pitch<h+m};
      // A marker as the map of the game knows it, so troops fight and march the same way.
      const marker=(key,x,z,size,angle,more)=>{
        const [u,v]=flat(x,z);
        muster(pieces,points,{key,x:u,y:v*pitch,size,angle:angle+yaw,seed:.3,animated:false,troop:/^m(soldier|cavalry|cannon|ranger)$/.test(key),
          element:{classList:{contains:()=>false},dataset:{}},hue:color(more.dye??HUES[11]),...more},t,view,true);
      };
      life(flock,points,view,t,sky.night,()=>false);
      if(on("trade")>0)for(const [road,rig,speed] of convoys)for(let i=0;i<3;i++) {
        const d=(t*speed+i*road.total/3)%road.total,{x,z,angle}=road.at(d);
        if(!near(x,z))continue;
        const [u,v]=flat(x,z),size=.078*zoom*on("trade");
        pieces.add(rig,u,height(x,z)*zoom,v,size,angle+yaw,{seed:i*.3,hue:color(HUES[7])});
        trail(pieces,u,v,angle+yaw,size,t);
      }
      if(on("war")>0) {
        const size=.058*zoom*on("war");
        for(const [road,army,dye,phase] of columns) {
          const goal=road.total-5.5,d=(t*1.15+phase*goal)%(goal+4),{x,z,angle}=road.at(Math.min(d,goal));
          marker("msoldier",x,z,size,angle,{army,dye,vehicle:true,animated:d<goal,seed:phase+.2,element:{classList:{contains:()=>false},dataset:{hue:dye}}});
        }
        marker("msoldier",FIELD[0]-7,FIELD[1],size*1.5,0,{army:[20,5,3,0,0],dye:HUES[11],battle:{dataset:{battle:"true",foe:HUES[12]}},element:{classList:{contains:()=>false},dataset:{hue:HUES[11]}}});
      }
      // Siege ships in line before Napoli. `sail` counts the seconds they are under way.
      if(on("sea")>0)for(const [i,[dx,dz]] of [[-13,15.5],[-4.5,19],[5,15]].entries()) {
        const go=f.sail??0,x=NAPOLI[0]+dx+go*.55,z=NAPOLI[1]+dz-go*.10,angle=-.16+.05*Math.sin(t*.7+i);
        const [u,v]=flat(x,z),size=.074*zoom*on("sea"),bob=Math.sin(t*1.5+i)*size*1.6-.5*zoom;
        pieces.add("msiegeship",u,bob,v,size,angle+yaw,{seed:i*.2});
        wake(points,u,v,angle+yaw,size,t,1.3);
        if(!f.salvo)continue;
        // A broadside towards the harbor: flash, smoke and the shells on their way.
        const pulse=go*.56+[.05,.42,.72][i],beat=pulse%1,gun=[u+10*size,34*size,v-8*size];
        if(beat<.09)pieces.add("spark",...gun,26*size*(1-beat*8),t,{hue:[1,.86,.45]});
        if(beat<.8)smoke(pieces,gun,t,{count:6,rise:52*size,size:17*size*(1-beat),drift:38*size,spread:7*size,speed:.5,from:[.75,.74,.72],to:[.93,.93,.92],seed:i*.3});
        const goal=flat(NAPOLI[0]-2+i*1.6,NAPOLI[1]+1.2);
        for(let k=0;k<16;k++) {
          const q=beat*1.6-k*.011;
          if(q>0&&q<1)points.push(u+(goal[0]-u)*q,34*size+Math.sin(Math.PI*q)*9*zoom,v+(goal[1]-v)*q,(9-k*.45)*zoom/7,1,.86,.5,.95-k*.055);
        }
        if(beat>.625&&pulse>.625) {
          const q=(beat-.625)/.375;
          for(let k=0;k<14;k++) {
            const b=k*.7+Math.floor(pulse),d=(4+34*Math.sqrt(q))*size*1.5;
            pieces.add(k%2?"puff":"spark",goal[0]+Math.cos(b)*d,(8+90*q-60*q*q)*size*1.5+zoom,goal[1]+Math.sin(b)*d*.7,(k%2?13:9)*(1-q)*size*1.5,b,{hue:k%2?[.35,.33,.33]:[1,.62,.2]});
          }
          points.push(goal[0],3*zoom,goal[1],150*size*(1-q),1,.70,.32,(1-q)**2);
        }
      }
      // Banners stand on the capitals: [region, size, color].
      for(const [r,k,dye] of f.banners||[]) {
        const town=seat[r];
        if(!town||k<=0)continue;
        const [u,v]=flat(town.x,town.z);
        pieces.add("mbanner",u,height(town.x,town.z)*zoom+6,v,k*w/1920,.12+yaw*.2,{hue:dye||color(HUES[r]),seed:.4+r*.05});
      }
      if(sky.night>.05) {
        const lamp=(q,y,out,size,alpha)=>{const [u,v]=flat(q.x,q.z);if(u>-90&&u<w+90&&v>-90&&v<h/pitch+90)points.push(u,y*zoom,v+out,size,1,.72,.32,alpha*sky.night)};
        const far=1-smooth(1.2,2.4,zoom);
        for(const town of places.towns) {
          lamp(town,2,0,Math.max(town.capital?46:26,town.r*zoom*(town.capital?4.2:3.2)),.26+.30*far);
          if(far>0)lamp(town,2,0,town.capital?15:9,far);
        }
        if(zoom>1.3)for(const house of lamps)lamp(house,.6,.9*zoom,(1.5+1.3*house.seed)*zoom,.85);
      }
      // Small lights run along every deal.
      if(on("night")>0)for(const [i,run] of deals.entries())for(let k=0;k<3;k++) {
        const u=((t*.07+i*.31+k/3)%1)*36,j=Math.min(35,Math.floor(u)),g=u-j,[a,b]=[run[j],run[j+1]],[x,z]=flat(a[0]+(b[0]-a[0])*g,a[1]+(b[1]-a[1])*g);
        points.push(x,15*zoom,z,13,1,.93,.66,on("night"));
      }
      pieces.upload();
      flock.upload();

      gl.enable(gl.DEPTH_TEST);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      gl.bindFramebuffer(gl.FRAMEBUFFER,shadows.target);
      gl.viewport(0,0,shadows.size,shadows.size);
      gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.POLYGON_OFFSET_FILL);
      gl.polygonOffset(1.5,3);
      activate(land.shader);
      gl.uniform1i(land.shader.shade,4);
      land.draw(view,true);
      activate(object);
      gl.uniform1i(object.shade,4);
      gl.uniform1i(object.shadow,1);
      wild.draw(object,view,true);
      towns.draw(object,view,true);
      pieces.draw(object);
      flock.draw(object);
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.bindFramebuffer(gl.FRAMEBUFFER,null);
      gl.viewport(0,0,width,tall);
      gl.clearColor(.04,.27,.40,1);
      gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
      activate(land.shader);
      land.draw(view);
      activate(sea.shader);
      gl.uniform1i(sea.shader.atlas,0);
      sea.draw(view);
      activate(lines.shader);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      lines.draw([...(f.lanes===false?[]:["lanes"]),"rivers","roads"]);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      activate(object);
      gl.uniform1i(object.shadow,0);
      gl.uniform1i(object.hidden,0);
      wild.draw(object,view);
      towns.draw(object,view);
      activate(lines.shader);
      gl.enable(gl.BLEND);
      gl.depthMask(false);
      lines.draw(["frontiers","halo"]);
      if(f.region>=0)lines.draw(["casing","own"]);
      if(on("night")>.02)lines.draw(["deals"]);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      activate(object);
      pieces.draw(object);
      flock.draw(object);
      if(points.length) {
        activate(cloud.shader);
        gl.enable(gl.BLEND);
        gl.depthMask(false);
        cloud.draw(points,ratio);
        gl.disable(gl.BLEND);
        gl.depthMask(true);
      }
      const error=gl.getError();
      if(error!==gl.NO_ERROR)throw Error("WebGL error "+error);
    }
  };
}
