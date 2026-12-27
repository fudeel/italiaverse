// GPU presentation only. The client supplies geometry, projected anchors, towns,
// labels, hit regions, route legs, effects and camera state from Rust.
import {program,hash,smooth} from "./camera.js";
import {objectVertex,objectFragment,makeModels,shadowMap,daylight,muster,ring,color,GLOW} from "./models.js";
import {landscape,ground,water,territory} from "./terrain.js";
import {ribbons,polylines,ease,STYLE} from "./ribbons.js";
import {industry,plant,settle} from "./scatter.js";
import {particles,smoke,fire,wildlife,mist,shower} from "./life.js";

const el=id=>document.getElementById(id);
const reduced=matchMedia("(prefers-reduced-motion: reduce)");
const rad=Math.PI/180;

// The lines of troops on their way, from the quiet to the urgent.
const WAYS=["moves","sieges","attacks","threats"];
function viewState(stage) {
  const {x,y,width}=el("atlas").viewBox.baseVal;
  const w=stage.clientWidth,h=stage.clientHeight;
  const zoom=w/width;
  const pitch=Number(stage.dataset.pitch);
  const yaw=Number(stage.dataset.bearing)*rad;
  return {w,h,zoom,pitch,yaw,c:Math.cos(yaw),s:Math.sin(yaw),left:x,top:y,
    fx:el("map").dataset.fx==="on",follow:stage.dataset.follow==="true",
    natural:stage.dataset.natural==="true",strategic:document.body.dataset.mode,
    // Clouds, rain, snow and fog are drawn in the Weather view only.
    sky:document.body.dataset.mode==="4"&&stage.dataset.sky!=="off"};
}

// Pieces keep a readable size far out and grow gently as the camera comes closer.
const stature=(m,zoom)=>.925*Math.hypot(m.a,m.b)*(.62+.26*smooth(.6,1.6,zoom)+.11*Math.min(5,Math.max(0,zoom-1.6)));
// The box a group of figures fills on the screen. They stand wider than their marker.
function extent(marker,view) {
  const use=marker.querySelector("use.model:not(.aide)"),m=use?.getScreenCTM();
  if(!m)return null;
  const k=stature(m,view.zoom),lean=Math.sqrt(1-view.pitch**2),y=m.f;
  if(!/^#m(soldier|rival|cavalry|cannon|ranger|amphibian)$/.test(use.getAttribute("href")))
    return {left:m.e-44*k,right:m.e+44*k,top:y-62*k*lean,bottom:y+16*k};
  const battle=marker.dataset.battle==="true",wide=marker.dataset.battle?1.2:1;
  return {left:m.e-76*k*wide,right:m.e+(battle?190:72)*k*wide,top:y-(58*view.pitch+58*lean)*k*wide,bottom:y+44*view.pitch*k*wide};
}

// Read the Rust layout only when it changes. Invisible SVG instances keep
// their original pointer targets, titles and keyboard semantics.
function anchors(view,meshes) {
  const {w,h,yaw,fx,follow,zoom}=view;
  const items=[];
  const root=el("stage").getBoundingClientRect();
  for(const use of document.querySelectorAll("#labels use, #movement use:not(.aide), #scenery use")) {
    if(use.closest("#scenery")&&!fx)continue;
    if(use.closest('[data-action^="hands:"]'))continue;
    const key=use.getAttribute("href").slice(1).split("-")[0];
    // Towns stand on the ground at their own size. Their label models are the flat map's.
    if(/^m(rome|town|suburb)$/.test(key))continue;
    const mesh=meshes.get(key);
    if(!mesh)continue;
    const matrix=use.getScreenCTM();
    if(!matrix)continue;
    const x=matrix.e-root.left,y=matrix.f-root.top;
    if(x < -140 || x > w+140 || y < -140 || y > h+140)continue;
    const size=stature(matrix,zoom);
    if(!size)continue;
    const heading=use.hasAttribute("data-azimuth");
    const vehicle=use.closest("[data-vehicle],[data-travel]");
    const battle=use.closest("[data-battle]");
    items.push({key,x,y,size,vehicle,battle,element:use,marker:use.closest(".town"),
      angle:heading?Number(use.dataset.azimuth):mesh.angle+yaw,
      hue:color(use.dataset.hue),
      army:use.dataset.army?.split(" ").map(Number),
      troop:/^m(soldier|rival|cavalry|cannon|ranger|amphibian)$/.test(key),
      seed:tag(use),
      animated:vehicle?.dataset.running==="true",
      chosen:!!use.closest(".chosen,[aria-pressed=true]"),
      side:use.closest("[data-side]")?.dataset.side,
      muted:follow&&!!use.closest("#labels")});
  }
  return items;
}
// A steady number for each marker, so figures keep their pose between updates.
function tag(use) {
  const name=use.closest("[data-vehicle],[data-travel],[data-drop],[data-action]")?.outerHTML.slice(0,90)||"";
  let h=7;
  for(let i=0;i<name.length;i++)h=Math.imul(h,31)+name.charCodeAt(i)|0;
  return hash(h,5);
}
function renderer(gl,meshes,image,quality) {
  const map=landscape(image);
  const land=ground(gl,map),sea=water(gl),lines=ribbons(gl),claims=territory(gl,el);
  const object=program(gl,objectVertex,objectFragment);
  const models=makeModels(gl,meshes),pieces=models.batch(),flock=models.batch(),halo=models.batch(),rim=models.batch();
  // An outline follows the figures, not their dust, fire or the ring at their feet. The broad one
  // is for whatever lies under the pointer or is selected, the thin one for the sides of all others.
  const outline=(batch,hue)=>({add(name,x,y,z,size,angle,more){if(!/^(puff|spark|mring)$/.test(name))batch.add(name,x,y,z,size,angle,{...more,hue})}});
  const cloud=particles(gl);
  let shadows=shadowMap(gl,quality.shadow);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
  gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL,gl.NONE);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,gl.RGB,gl.UNSIGNED_BYTE,image);
  for(const [k,v] of [[gl.TEXTURE_MAG_FILTER,gl.LINEAR],[gl.TEXTURE_MIN_FILTER,gl.LINEAR],
    [gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE]])gl.texParameteri(gl.TEXTURE_2D,k,v);

  const roads=polylines(document.querySelector("#roads path").getAttribute("d"));
  const streams=JSON.parse(el("world").dataset.rivers);
  const height=(x,z)=>Math.max(.02,map.height(x,z));
  lines.set("rivers",streams.map(r=>r.points),height,{style:STYLE.river,width:1.3,pixels:.8,widths:streams.map(r=>r.width)});
  lines.set("roads",roads,height,{style:STYLE.road,width:.80,pixels:.6,ink:[1,1,1,.9]});
  const lanes=polylines(document.querySelector("#roads path:last-child").getAttribute("d"));
  lines.set("lanes",lanes,()=>.02,{style:STYLE.lane,width:.10,pixels:1.15,ink:[.80,.95,1,.62],step:400});
  const places=JSON.parse(el("world").dataset.places);
  const {trees,clear}=plant(map,roads,streams,places);
  let hearths=[],lamps=[];
  const life=wildlife(map,roads,lanes,places.buoys,trees.filter(a=>a.smoke),()=>hearths);
  let towns,built,wild,works,borders,inner,chosen,cargo,marches;
  // Buildings of the game among the scenery, the one under the pointer and the one on the card.
  let yards=[],homes=[],over=null,pinned=null;

  // Frontiers, the selected province and cargo routes change with the game, not the camera.
  function outlines(view) {
    const bold=view.strategic==="3",rim=bold+el("borders")._html;
    if(borders!==rim) {
      borders=rim;
      const of=rank=>Array.from(el("borders").children).filter(p=>p.dataset.rank===rank).flatMap(p=>polylines(p.getAttribute("d")));
      // The Region view draws them broad and bright over a dark casing.
      const others=bold?of("1").map(run=>ease(run,.7)):of("1"),own=bold?of("2").map(run=>ease(run,.7)):of("2");
      const stroke=(width,pixels,ink)=>({style:STYLE.region,width,pixels,ink,step:1.5});
      lines.set("casing",bold?others:[],height,stroke(1.05,5.2,[.02,.05,.08,.9]));
      lines.set("rampart",bold?own:[],height,stroke(1.25,6.4,[.02,.05,.08,.9]));
      lines.set("frontiers",others,height,bold?stroke(.62,3.1,[1,.98,.92,1])
        :{style:STYLE.frontier,width:.42,pixels:1.5,ink:[.96,.95,.86,.80]});
      lines.set("own",own,height,bold?stroke(.80,4.1,[1,.83,.32,1])
        :{style:STYLE.own,width:.62,pixels:2.3,ink:[1,.93,.66,.96]});
    }
    // Thin lines between the provinces of one government.
    if(inner!==el("outlines")._html) {
      inner=el("outlines")._html;
      lines.set("provinces",polylines(el("outlines").firstChild?.getAttribute("d")),height,
        {style:STYLE.province,width:.10,pixels:2,ink:[1,.96,.82,.85],step:1.5});
    }
    if(chosen!==el("selection")._html) {
      chosen=el("selection")._html;
      const use=el("selection").querySelector('use[stroke="#ffffff"]');
      lines.set("selected",use?polylines(el(use.getAttribute("href").slice(1)).getAttribute("d")):[],height,
        {style:STYLE.selected,width:.7,pixels:2.9,ink:[1,1,1,1]});
    }
    // Rust draws routes on the tilted plane. Lay them back on the ground.
    const {c,s,pitch}=view;
    const flat=([x,y])=>{y/=pitch;return [x*c+y*s,y*c-x*s]};
    const lanes=Array.from(document.querySelectorAll("#movement .lane, #labels .lane"));
    const orders=lanes.map(p=>p.outerHTML).join()+view.yaw+view.pitch;
    if(marches!==orders) {
      marches=orders;
      for(const [name,hue] of [["attacks","#ff9d2e"],["moves","#3fe07c"],["envoys","#9ff6fc"],["crews","#a9f9b9"],["sieges","#ffd38a"],["threats","#ff6b6b"],["rivals","#cfd8e0"]])
        lines.set(name,lanes.filter(p=>p.getAttribute("stroke")===hue).flatMap(p=>polylines(p.getAttribute("d")).map(run=>run.map(flat))),height,
          WAYS.includes(name)?{style:STYLE.march,width:.6,pixels:4.8,ink:[...color(hue),1]}:
            {style:STYLE.cargo,width:.55,pixels:3.4,ink:[...color(hue),1]});
    }
    const stamp=el("commerce")._html+view.yaw+view.pitch;
    if(cargo!==stamp) {
      cargo=stamp;
      lines.set("cargo",Array.from(el("commerce").children).filter(p=>p.localName==="path"&&p.hasAttribute("d")&&!p.hasAttribute("transform"))
        .flatMap(p=>polylines(p.getAttribute("d")).map(run=>run.map(flat))),height,
        {style:STYLE.cargo,width:.4,pixels:2.2,ink:[.62,1,.93,.95]});
    }
  }

  let view,items,air,clock,last=0;
  // The building drawn nearest to a point of the stage. Rust knows what it makes.
  function locate(px,py,slack) {
    const {left,top,pitch,zoom,c,s}=view,lean=Math.sqrt(1-pitch*pitch);
    let best=null,limit=1;
    // Distance to the line from the foot of a building to its roof.
    const nearer=(x,y,tall,room)=>{
      const d=Math.hypot(x-px,Math.max(0,py-y,y-tall*lean-py))/Math.max(slack,room);
      return d<limit&&(limit=d,true);
    };
    for(const list of [yards,homes])for(const a of list)
      if((a.lift||0)<=zoom&&!claims.dark(a.x,a.z)&&nearer((a.x*c-a.z*s-left)*zoom,((a.x*s+a.z*c)*pitch-top-a.y*lean)*zoom,models.tall(a.type)*zoom*.8,a.room*zoom))best=a;
    // A house stands for its whole town.
    const town=best&&/^town:/.test(best.key)&&places.towns[best.key.slice(5)];
    return town?{key:best.key,x:town.x,z:town.z,room:town.r}:best;
  }
  return {locate,extent:marker=>view?extent(marker,view):null,
  mark(spot,pin){if(pin)pinned=spot;else over=spot},
  resize(next){shadows.free();shadows=shadowMap(gl,next.shadow)},draw(now,dirty) {
    const stage=el("stage"),canvas=gl.canvas;
    if(dirty) {
      view=viewState(stage);
      // Ground height in pixels under a point of the view.
      view.rise=(x,z)=>{
        const {c,s,left,top,pitch,zoom}=view;
        const u=x/zoom+left,v=z/zoom+top/pitch;
        return height(u*c+v*s,v*c-u*s)*zoom;
      };
      items=anchors(view,meshes);
      air=mist(view,el);
      claims.update();
      outlines(view);
      // Farms, mines and plants stand on the map of the Economy view.
      const goods=view.strategic==="1"&&canvas.dataset.sites||"[]";
      if(works!==goods) {
        works=goods;
        wild?.free();
        // Woods and fields make room for the sites of the provinces.
        const sites=industry(JSON.parse(works),places,map,clear);
        const cells=new Set(sites.flatMap(s=>[-1,0,1].flatMap(i=>[-1,0,1].map(j=>(Math.round(s.x/4)+i)+","+(Math.round(s.z/4)+j)))));
        const open=a=>!cells.has(Math.round(a.x/4)+","+Math.round(a.z/4))||a.smoke||sites.every(s=>Math.hypot(a.x-s.x,a.z-s.z)>3.2);
        const all=trees.filter(open).concat(sites);
        wild=models.fixed(all);
        yards=all.filter(a=>a.key);
      }
      if(built!==canvas.dataset.towns) {
        built=canvas.dataset.towns;
        towns?.free();
        const streets=settle(places,built,map,clear);
        towns=models.fixed(streets);
        hearths=streets.filter(h=>h.type==="house"&&h.seed<.28).map(h=>{
          // The chimney's place on the roof, turned with the house.
          const c=Math.cos(h.angle),s=Math.sin(h.angle);
          return {x:h.x,z:h.z,seed:h.seed,fx:.46*c+.32*s,fz:.46*s-.32*c};
        });
        lamps=streets.filter(h=>h.lift===0);
        homes=streets.filter(h=>h.key);
      }
    }
    const {w,h,left,top,pitch,zoom,c,s,fx}=view;
    const animated=fx&&!reduced.matches;
    const t=animated?now*.001:12;
    const ratio=Math.min(devicePixelRatio,quality.ratio,Math.sqrt(quality.pixels/(w*h)));
    const width=Math.round(w*ratio),tall=Math.round(h*ratio);
    if(canvas.width!==width||canvas.height!==tall) {
      canvas.width=width;
      canvas.height=tall;
    }
    // The light follows the clock without racing at high game speeds.
    const target=Number(el("weather").dataset.clock??720)/60,elapsed=Math.min(.1,(now-last)*.001);
    last=now;
    clock??=target;
    const gap=((target-clock)%24+36)%24-12;
    clock=animated?(clock+Math.sign(gap)*Math.min(Math.abs(gap),elapsed*Math.max(1.2,Math.abs(gap)*.8))+24)%24:target;
    const sky_=daylight(fx?clock:11,view.yaw);
    const season=Number(el("weather").dataset.winter??0);
    const reach=[w,h/pitch,Math.max(60,20*zoom),Math.max(190,44*zoom)];
    const activate=shader=>{
      gl.useProgram(shader.id);
      gl.uniform2f(shader.viewport,w,h);
      gl.uniform2f(shader.slope,pitch,Math.sqrt(1-pitch*pitch));
      gl.uniform2f(shader.turn,c,s);
      gl.uniform3f(shader.frame,left,top,zoom);
      gl.uniform1f(shader.time,t);
      gl.uniform1f(shader.night,sky_.night);
      gl.uniform1f(shader.winter,season);
      gl.uniform3fv(shader.sun,sky_.sun);
      gl.uniform3fv(shader.sunlight,sky_.sunlight);
      gl.uniform3fv(shader.skylight,sky_.skylight);
      gl.uniform4f(shader.reach,...reach);
      gl.uniform1i(shader.shade,3);
      if(shader.tint){gl.uniform1i(shader.tint,2);gl.uniform1i(shader.frontier,5);gl.uniform1f(shader.calm,/[34]/.test(view.strategic)?0:1);gl.uniform1f(shader.bold,view.strategic==="3"&&!view.natural?1:0);gl.uniform1f(shader.dusk,view.natural?0:1);gl.uniform1f(shader.overcast,view.sky?1:0);gl.uniform4f(shader.tintFrame,...claims.box)}
      if(shader.veil){gl.uniform1i(shader.veil,6);gl.uniform4f(shader.veilFrame,...claims.box)}
      if(shader.politics)gl.uniform1f(shader.politics,view.natural?.0:({3:.86,4:1.5})[view.strategic]||1);
    };

    const root=stage.getBoundingClientRect(),points=[];
    for(const a of items) {
      if(a.animated) {
        const m=a.element.getScreenCTM();
        if(m){a.x=m.e-root.left;a.y=m.f-root.top}
      }
      // Troops under the pointer, or near it, grow a little and get a broad outline.
      const near=a.element.closest(".near"),troops=/^(army|column|siege|raid):/.test(near?.dataset.peek);
      a.hot=!near||a.troop&&!troops?null:a.side||(troops?"other":"place");
      muster(pieces,points,a,t,view,animated);
      const strong=a.hot||a.chosen&&a.side,ink=GLOW[strong||a.side];
      if(ink)muster(outline(strong?halo:rim,ink),[],a,t,view,animated);
    }
    if(fx) {
      life(flock,points,view,t,sky_.night,claims.dark);
      for(const bank of air.banks)for(let i=0;i<14;i++) {
        const phase=bank.seed+i*2.4;
        points.push(bank.x+(i-7)*14+26*Math.sin(t*.12+phase*.06),18+10*Math.sin(phase+t*.16),bank.y/pitch+30*Math.cos(phase),
          80+34*Math.cos(phase),...bank.hue,bank.alpha);
      }
      for(const cell of air.showers)shower(points,cell,t,view);
      for(const {x,y,seed} of air.embers) {
        const k=Math.min(1.6,.35+zoom*.16);
        smoke(pieces,[x,1,y/pitch],t,{count:5,rise:58*k,size:8*k,drift:22*k,spread:4*k,speed:.12,seed});
        fire(pieces,[x,0,y/pitch],t,4*k,seed);
      }
      // Lamplight gathers over the towns after dark, and every house lights its door.
      const lamp=(p,y,out,size,alpha)=>{
        const x=(p.x*c-p.z*s-left)*zoom,z=(p.x*s+p.z*c-top/pitch)*zoom+out;
        if(x>-90&&x<w+90&&z>-90&&z<h/pitch+90)points.push(x,y*zoom,z,size,1,.72,.32,alpha*sky_.night);
      };
      if(sky_.night>.2) {
        for(const town of places.towns)if(!claims.dark(town.x,town.z))lamp(town,2,0,town.r*zoom*(town.capital?4.2:3.2),.26);
        if(zoom>1.3)for(const house of lamps)if(!claims.dark(house.x,house.z))lamp(house,.6,.9*zoom,(1.5+1.3*house.seed)*zoom,.85);
      }
    }
    if(stage.dataset.building!=="true")pinned=null;
    for(const [spot,ink] of [[over,.6],[pinned,1]]) {
      if(!spot?.room||ink<.9&&spot.key===pinned?.key)continue;
      const x=(spot.x*c-spot.z*s-left)*zoom,z=(spot.x*s+spot.z*c-top/pitch)*zoom;
      ring(points,x,z,Math.max(20,spot.room*1.35*zoom),t,view,ink);
    }
    pieces.upload();
    flock.upload();
    halo.upload();
    rim.upload();

    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    // Shadows first: everything that stands on the ground, seen from the sun.
    gl.bindFramebuffer(gl.FRAMEBUFFER,shadows.target);
    gl.viewport(0,0,shadows.size,shadows.size);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(1.5,3);
    // The map cannot be read while it is being written.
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
    const borderlines=["casing","rampart","frontiers","own"],bold=view.strategic==="3";
    lines.draw(["lanes","rivers","provinces","roads",...(bold?[]:borderlines),...(view.follow?[]:["selected"]),"cargo","crews","rivals","envoys"]);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    activate(object);
    gl.uniform1i(object.shadow,0);
    gl.uniform1i(object.hidden,0);
    wild.draw(object,view);
    towns.draw(object,view);
    // Woods and hills never hide where a region ends, and troops stand in front of it.
    if(bold) {
      activate(lines.shader);
      gl.enable(gl.BLEND);
      gl.depthMask(false);
      lines.draw(borderlines);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      activate(object);
    }
    // Nor do they hide where troops are bound.
    activate(lines.shader);
    gl.enable(gl.BLEND);
    gl.depthMask(false);
    lines.draw(WAYS);
    gl.disable(gl.BLEND);
    activate(object);
    gl.disable(gl.DEPTH_TEST);
    gl.uniform1i(object.outline,1);
    for(const [batch,steps,width] of [[rim,8,2.6],[halo,12,4.4]])for(let i=0;i<steps;i++) {
      const turn=i*2*Math.PI/steps;
      gl.uniform2f(object.nudge,width*Math.cos(turn),width*Math.sin(turn));
      batch.draw(object);
    }
    gl.uniform2f(object.nudge,0,0);
    gl.uniform1i(object.outline,0);
    gl.depthMask(true);
    gl.enable(gl.DEPTH_TEST);
    // Pieces behind a ridge or a wood still show as a pale outline.
    gl.enable(gl.BLEND);
    gl.depthFunc(gl.GREATER);
    gl.depthMask(false);
    gl.uniform1i(object.hidden,1);
    pieces.draw(object);
    gl.uniform1i(object.hidden,0);
    gl.depthFunc(gl.LESS);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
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
    return animated;
  }};
}

export async function startScene(meshes) {
  const stage=el("stage"),canvas=el("world");
  // Settles with the first frame, or without one where the scene cannot be drawn.
  let settle;
  const shown=new Promise(done=>{settle=done});
  const fallback=()=>{delete stage.dataset.scene;settle()};
  try {
    const gl=canvas.getContext("webgl2",{alpha:false,antialias:true,powerPreference:"high-performance"});
    if(!gl)return;
    const image=new Image();
    image.src="/landscape.png";
    await image.decode();
    // Slower computers step down once or twice instead of dropping frames.
    const steps=[{ratio:1.75,pixels:3200000,shadow:2048,wait:0},{ratio:1.25,pixels:1900000,shadow:1536,wait:0},{ratio:1,pixels:1100000,shadow:1024,wait:30}];
    const quality={...steps[0]};
    let level=0,slow=0,frames=0;
    let scene=renderer(gl,meshes,image,quality);
    let dirty=true,queued=false,last=-Infinity;
    function schedule() {
      if(queued||document.hidden||gl.isContextLost())return;
      queued=true;
      requestAnimationFrame(frame);
    }
    function refresh(){dirty=true;schedule()}
    function frame(now) {
      queued=false;
      if(gl.isContextLost()||document.hidden)return;
      if(stage.dataset.tilt!=="true") {
        fallback();
        return;
      }
      if(!dirty&&now-last<quality.wait)return schedule();
      const elapsed=now-last;
      if(elapsed<400&&++frames>40) {
        slow+=(elapsed>(quality.wait||16)+13?1:-1);
        slow=Math.max(0,slow);
        if(slow>50&&level<2) {
          Object.assign(quality,steps[++level]);
          scene.resize(quality);
          slow=frames=0;
        }
      }
      try {
        const more=scene.draw(now,dirty);
        if(dirty&&gl.getError()!==gl.NO_ERROR)throw Error("Unable to draw the terrain");
        stage.dataset.scene="live";
        settle();
        dirty=false;
        last=now;
        if(more)schedule();
      } catch(error) {
        fallback();
        console.warn("Using the atlas renderer",error);
      }
    }
    new MutationObserver(refresh).observe(el("map"),{childList:true,subtree:true,attributes:true,attributeFilter:["viewBox","data-fx","data-clock","data-fog"]});
    new MutationObserver(refresh).observe(stage,{attributes:true,attributeFilter:["data-tilt","data-bearing","data-pitch","data-follow","data-natural","data-building","data-sky"]});
    new MutationObserver(refresh).observe(canvas,{attributes:true,attributeFilter:["data-towns","data-sites"]});
    new ResizeObserver(refresh).observe(stage);
    reduced.addEventListener("change",refresh);
    document.addEventListener("visibilitychange",refresh);
    canvas.addEventListener("webglcontextlost",event=>{event.preventDefault();fallback()});
    canvas.addEventListener("webglcontextrestored",()=>{
      scene=renderer(gl,meshes,image,quality);
      refresh();
    });
    schedule();
    return {
      shown,
      // Only what the player can see answers the pointer.
      locate:(x,y,slack)=>stage.dataset.scene==="live"?scene.locate(x,y,slack):null,
      mark(spot,pin){scene.mark(spot,pin);schedule()},
      extent:marker=>stage.dataset.scene==="live"?scene.extent(marker):null
    };
  } catch(error) {
    fallback();
    console.warn("Using the atlas renderer",error);
  }
}
