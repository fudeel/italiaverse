// Paints the ground of the 2D map, one square piece at a time: the sea, the land and who holds
// it, mountains, rivers, woods and fields, roads and borders. It runs in a worker where the
// browser can draw in one, so the map keeps moving under the fingers while it paints.
// web/ground.js says what there is to paint and puts the pieces on the page.

// Fill or stroke, how strong it is in the Region view and how strong in the others. Those compare
// the colors of the provinces, so the ground steps back there. `px` is a width in pixels at any
// zoom, `width` one in map units.
const INKS={
  wheat:{fill:"#f0d479",alpha:.62,other:0},grass:{fill:"#b4d670",alpha:.55,other:0},soil:{fill:"#c2925f",alpha:.55,other:0},
  furrow:{stroke:"#4a3a1c",width:.16,alpha:.28,other:0},vine:{stroke:"#3f7a3c",width:.34,dash:[.34,.2],alpha:1,other:0},
  slope:{fill:"#fff6d8",alpha:.3,other:.06},shade:{fill:"#13242c",alpha:.42,other:.2},
  rock:{fill:"#a3adb0",alpha:1,other:.45},cliff:{fill:"#5d6b76",alpha:1,other:.2},snow:{fill:"#fbfdff",alpha:1,other:.45},
  wood:{fill:"#2a5f43",alpha:1,other:.45},leaf:{fill:"#4c8c57",alpha:1,other:.45},
  wall:{fill:"#f7ead0",alpha:1,other:.45},roof:{fill:"#cc5f3d",alpha:1,other:.45},smoke:{fill:"#e9eef0",alpha:.8,other:.8},
  wave:{stroke:"#a9dcec",px:1.2,alpha:.42,other:.42},
  height:{fill:"#1b2a20",alpha:.09,other:.06}
};
const SEA="#195579",SHALLOWS=["#1f6690","#2a7ba3","#3b95b6","#63b7c9"];
const REGION="3";

// The frame of an outline: left, top, right and bottom. Its numbers are pairs of places.
function frame(d) {
  const box=[Infinity,Infinity,-Infinity,-Infinity],numbers=/-?\d+(?:\.\d+)?/g;
  for(let x,y;(x=numbers.exec(d))&&(y=numbers.exec(d));) {
    const u=+x[0],v=+y[0];
    if(u<box[0])box[0]=u;
    if(v<box[1])box[1]=v;
    if(u>box[2])box[2]=u;
    if(v>box[3])box[3]=v;
  }
  return box;
}
const meet=(a,b)=>a[0]<b[2]&&a[2]>b[0]&&a[1]<b[3]&&a[3]>b[1];
const around=(a,b)=>a?[Math.min(a[0],b[0]),Math.min(a[1],b[1]),Math.max(a[2],b[2]),Math.max(a[3],b[3])]:b;
const outline=d=>({box:frame(d),path:new Path2D(d)});
// A line of many runs, so that a piece only draws its own.
const runs=d=>(d.match(/M[^M]+/g)||[]).map(d=>({...outline(d),d}));

export function brush() {
  // The ground never changes. `land` is the game on it, and `shapes` holds the outlines of the
  // provinces and the local areas by their ids.
  let ground=null;
  const land={},shapes=new Map();
  let lit=[],dark=[],rims=[],inner=[],mode=REGION,faint=false;

  // The land in or out of sight: whole provinces in one outline, then parts of a province.
  function sight(list) {
    const whole={path:new Path2D(),box:null},parts=new Map();
    for(const [id,province] of list) {
      const shape=shapes.get(id);
      if(!shape)continue;
      if(province&&!parts.has(province))parts.set(province,{path:new Path2D(),box:shapes.get(province).box,clip:shapes.get(province).path});
      const part=province?parts.get(province):whole;
      part.path.addPath(shape.path);
      if(!province)part.box=around(part.box,shape.box);
    }
    return [...whole.box?[whole]:[],...parts.values()];
  }
  // The frame around everything that came or went between two lists.
  function changed(before=[],after=[],box) {
    const old=new Set(before.map(String)),now=new Set(after.map(String));
    let area=null;
    for(const [a,b] of [[before,now],[after,old]])
      for(const item of a)if(!b.has(String(item)))area=around(area,box(item));
    return area;
  }
  const whole=[-Infinity,-Infinity,Infinity,Infinity];

  // Takes what is new and answers with the part of the map that looks different now.
  function learn(news) {
    let area=null;
    const touch=box=>{if(box)area=around(area,box)};
    if(news.shapes) {
      for(const [id,d] of news.shapes)shapes.set(id,outline(d));
      touch(whole);
    }
    if(news.ground) {
      const {shallows,globe,rose,abroad,heights,rivers,far,near,close}=news.ground;
      const signs=list=>list.map(({frame,inks})=>({box:frame,inks:inks.map(([ink,d])=>[ink,new Path2D(d)])}));
      ground={shallows:shallows.map(band=>band.map(outline)),globe:new Path2D(globe),rose:rose.map(d=>new Path2D(d)),
        abroad:abroad.map(outline),heights:heights.map(band=>band.map(outline)),rivers:rivers.map(outline),
        far:signs(far),near:signs(near),close:signs(close)};
      touch(whole);
    }
    const of=item=>shapes.get(item[0])?.box??frame(item[0]);
    for(const key of ["provinces","passage","occupied","veil"])if(news[key])touch(changed(land[key],news[key],of));
    if(news.borders) {
      const lines=news.borders.map(([d,...look])=>({look,runs:runs(d)}));
      const list=all=>all.flatMap(line=>line.runs.map(run=>[run.d,line.look,run.box]));
      touch(changed(list(rims),list(lines),run=>run[2].map((v,k)=>v+(k<2?-8:8))));
      rims=lines;
    }
    if(news.outlines!=null) {
      inner=runs(news.outlines);
      touch(whole);
    }
    if(news.roads)news={...news,roads:{bed:runs(news.roads.bed),lanes:runs(news.roads.lanes),buoys:runs(news.roads.buoys)}};
    if(news.look) {
      [mode,faint]=news.look;
      touch(whole);
    }
    Object.assign(land,news);
    if(news.veil||news.shapes)dark=sight(land.veil||[]);
    if(news.seen||news.shapes)lit=sight(land.seen||[]);
    return area;
  }

  // Draws the piece whose corner on the map is x and y. `scale` is its pixels per map unit, `zoom`
  // the same in the pixels of the page, which are larger on a sharp screen.
  function paint(ctx,{x,y,w,h,scale,zoom,detail}) {
    ctx.setTransform(1,0,0,1,0,0);
    ctx.globalAlpha=1;
    ctx.fillStyle=SEA;
    ctx.fillRect(0,0,ctx.canvas.width,ctx.canvas.height);
    if(!ground)return;
    ctx.setTransform(scale,0,0,scale,-x*scale,-y*scale);
    ctx.lineJoin=ctx.lineCap="round";
    // Lines reach a little out of their frames.
    const view=[x-6/zoom,y-6/zoom,x+w+6/zoom,y+h+6/zoom],region=mode===REGION;
    const here=list=>list.filter(a=>meet(a.box,view));
    const fill=(path,hue,alpha=1,rule="nonzero")=>{ctx.globalAlpha=alpha;ctx.fillStyle=hue;ctx.fill(path,rule)};
    const stroke=(path,hue,width,alpha=1)=>{ctx.globalAlpha=alpha;ctx.strokeStyle=hue;ctx.lineWidth=width;ctx.stroke(path)};
    // Shapes of one color in one go, so that nothing is darker where two of them meet.
    const join=list=>{
      if(list.length===1)return list[0].path;
      const all=new Path2D();
      for(const a of list)all.addPath(a.path);
      return all;
    };
    const within=(clip,draw)=>{ctx.save();ctx.clip(clip,"evenodd");draw();ctx.restore()};
    // Slanted stripes, 5 map units apart.
    const hatch=(path,clip,hue)=>within(clip,()=>within(path,()=>{
      ctx.rotate(Math.PI/4);
      const u=(x+y)*Math.SQRT1_2,v=(y-x)*Math.SQRT1_2,reach=(w+h)*Math.SQRT1_2;
      ctx.globalAlpha=.75;
      ctx.fillStyle=hue;
      for(let k=Math.floor(u/5)*5;k<u+reach;k+=5)ctx.fillRect(k,v-w,.9,reach+w);
    }));

    ground.shallows.forEach((band,k)=>{const all=here(band);if(all.length)fill(join(all),SHALLOWS[k])});
    stroke(ground.globe,"#d5f0f7",1/zoom,.09);
    fill(ground.rose[0],"#8fb9cc");
    fill(ground.rose[1],"#164a6c");
    stroke(ground.rose[2],"#5f93ad",1);
    const abroad=here(ground.abroad);
    if(abroad.length) {
      const soil=ctx.createLinearGradient(0,380,0,640),all=join(abroad);
      soil.addColorStop(0,"#637d72");
      soil.addColorStop(1,"#9a8f6c");
      fill(all,soil);
      stroke(all,"#a9c8b9",1/zoom);
    }
    const lands=(land.provinces||[]).map(([id,hue])=>({...shapes.get(id),hue})).filter(a=>a.box&&meet(a.box,view));
    // A tracked delivery stands out from the land, and so does the water in some views.
    const strength=faint?.49:/[015]/.test(mode)?.68:1;
    for(const a of lands)fill(a.path,a.hue,strength,"evenodd");
    if(lands.length)stroke(join(lands),"#0c3341",.85/zoom,strength);

    const draw=(ink,path)=>{
      const {fill:hue,stroke:line,width,px,dash,alpha,other}=INKS[ink],strength=region?alpha:other;
      if(!strength)return;
      if(hue)return fill(path,hue,strength);
      if(dash)ctx.setLineDash(dash);
      ctx.lineCap=dash||px?"round":"butt";
      stroke(path,line,width??px/zoom,strength);
      ctx.lineCap="round";
      if(dash)ctx.setLineDash([]);
    };
    for(const band of ground.heights){const all=here(band);if(all.length)draw("height",join(all))}
    const rivers=here(ground.rivers);
    if(rivers.length){const all=join(rivers);fill(all,"#6cc0de");stroke(all,"#6cc0de",1/zoom)}
    for(const level of detail>1?["near","close"]:detail?["near"]:["far"])
      for(const part of here(ground[level]))for(const [ink,path] of part.inks)draw(ink,path);

    for(const [id,province] of land.passage||[]) {
      const area=shapes.get(id);
      if(area&&meet(area.box,view))hatch(area.path,shapes.get(province).path,"#7dffc4");
    }
    for(const [shape,province,hue,kind] of land.occupied||[]) {
      const area=kind==="gain"?outline(shape):shapes.get(shape);
      if(!area||!meet(area.box,view))continue;
      const border=shapes.get(province).path;
      if(kind==="seized")hatch(area.path,border,"#fff3d6");
      else within(border,()=>{
        fill(area.path,hue,{gain:.85,contested:.22}[kind]??.5,"evenodd");
        if(kind==="contested")stroke(area.path,hue,.32);
      });
    }
    if(detail) {
      const all=here(inner);
      if(all.length)stroke(join(all),"#f6e3b8",1.1/zoom,.7);
      if(land.roads) {
        const {bed,lanes,buoys}=land.roads,roads=here(bed);
        if(roads.length) {
          const road=join(roads);
          for(const part of here(lit)) {
            const both=()=>{stroke(road,"#0b2233",2.6/zoom,.6);stroke(road,"#f3dfae",1.1/zoom,.6)};
            if(part.clip)within(part.clip,()=>within(part.path,both));
            else within(part.path,both);
          }
        }
        const marks=here(buoys),ways=here(lanes);
        if(marks.length)stroke(join(marks),"#ffd98a",5/zoom,.6);
        if(ways.length)stroke(join(ways),"#9fdcff",1/zoom,.2);
      }
    }
    for(const part of here(dark)) {
      const shade=()=>fill(part.path,"#12293a",.46,part.clip?"nonzero":"evenodd");
      if(part.clip)within(part.clip,shade);
      else shade();
    }
    // From afar the borders would hide the regions they part.
    rims.forEach(({look:[hue,width],runs},k)=>{
      const all=here(runs);
      if(all.length)stroke(join(all),hue,(region&&!detail&&k>1?k%2?1.9:4:width)/zoom);
    });
  }
  return {learn,paint};
}

// Works through a list of pieces, the most urgent first. A new list takes the place of the old one.
export function easel(canvas,tell) {
  const {learn,paint}=brush();
  let list=[],busy=false,made=0,sent=[];
  const channel=new MessageChannel();
  // The next piece waits for whatever has arrived meanwhile.
  const next=()=>{if(!busy&&list.length){busy=true;channel.port2.postMessage(0)}};
  channel.port1.onmessage=()=>{
    busy=false;
    const piece=list.shift();
    if(!piece)return;
    const sheet=canvas(Math.round(piece.w*piece.scale),Math.round(piece.h*piece.scale));
    paint(sheet.getContext("2d",{alpha:false,willReadFrequently:true}),piece);
    sent.push([++made,piece.key]);
    tell({key:piece.key,sheet});
    next();
  };
  return ({news,pieces,got})=>{
    if(news) {
      const stale=learn(news);
      // Whatever is on its way shows the old land.
      if(stale){sent=[];tell({stale})}
    }
    if(pieces) {
      sent=sent.filter(([n])=>n>got);
      const coming=new Set(sent.map(([,key])=>key));
      list=pieces.filter(p=>!coming.has(p.key));
      next();
    }
  };
}

if(!self.document) {
  let sheet;
  const size=(w,h)=>{
    sheet??=new OffscreenCanvas(w,h);
    if(sheet.width!==w||sheet.height!==h){sheet.width=w;sheet.height=h}
    return sheet;
  };
  const work=easel(size,({key,sheet,stale})=>{
    if(stale)return self.postMessage({stale});
    const image=sheet.transferToImageBitmap();
    self.postMessage({key,image},[image]);
  });
  self.onmessage=({data})=>work(data);
}
