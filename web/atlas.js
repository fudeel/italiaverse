// Flat maps of Italy, drawn from the same file as the borders of the game: small ones for the
// pages that list or manage games, and a picker for devices that cannot show the 3D map.
import {HUES} from "./regions.js";
import {t} from "./text.js";

const project=(x,y)=>[(x-12.5)*75,(42-y)*100];
let atlas;
export function geography() {
  return atlas??=fetch("/api/map").then(r=>r.json()).then(({transform:{scale,translate},arcs,objects})=>{
    const lines=arcs.map(points=>{
      let x=0,y=0;
      return points.map(([dx,dy])=>project((x+=dx)*scale[0]+translate[0],(y+=dy)*scale[1]+translate[1]));
    });
    const sides=lines.map(()=>[]);
    const provinces=objects.provinces.geometries.map((g,id)=>{
      const box=[1e9,1e9,-1e9,-1e9];
      const d=(g.type==="Polygon"?g.arcs:g.arcs.flat()).map(ring=>"M"+ring.flatMap(n=>{
        const i=n<0?~n:n;
        sides[i].push(id);
        for(const [x,y] of lines[i]){box[0]=Math.min(box[0],x);box[1]=Math.min(box[1],y);box[2]=Math.max(box[2],x);box[3]=Math.max(box[3],y)}
        return n<0?[...lines[i]].reverse():lines[i];
      }).map(([x,y])=>x.toFixed(1)+" "+y.toFixed(1)).join("L")+"Z").join("");
      return {name:g.properties.prov_name,code:g.properties.prov_acr,region:g.properties.reg_istat_code_num-1,box,shape:new Path2D(d),d};
    });
    const strokes=lines.map(run=>new Path2D("M"+run.map(p=>p.join(" ")).join("L")));
    return {provinces,strokes,sides};
  });
}

// Who holds what, on a canvas that fills `node`. `mine` gets a golden border and, unless
// `whole` asks for the country, the middle of the picture. Returns a test for a point.
export async function draw(node,owners,{mine=-1,whole=false,pick=-1,hues=HUES}={}) {
  const {provinces,strokes,sides}=await geography();
  let canvas=node.querySelector("canvas");
  if(!canvas){canvas=document.createElement("canvas");canvas.className="mini";node.prepend(canvas)}
  let frame=()=>{};
  const paint=()=>{
    const w=canvas.clientWidth,h=canvas.clientHeight,ratio=Math.min(2,devicePixelRatio);
    if(!w||!h)return;
    canvas.width=w*ratio;
    canvas.height=h*ratio;
    let box=[-440,-505,452,655];
    const own=provinces.filter((_,i)=>owners[i]===mine);
    if(!whole&&own.length)box=own.reduce((b,p)=>[Math.min(b[0],p.box[0]),Math.min(b[1],p.box[1]),Math.max(b[2],p.box[2]),Math.max(b[3],p.box[3])],[1e9,1e9,-1e9,-1e9]);
    const pad=whole?1.06:1.5,least=whole?0:330;
    const zoom=Math.min(w/Math.max(least*w/h,(box[2]-box[0])*pad),h/Math.max(least,(box[3]-box[1])*pad));
    const x=w/2-(box[0]+box[2])/2*zoom,y=h/2-(box[1]+box[3])/2*zoom;
    frame=(px,py)=>[(px-x)/zoom,(py-y)/zoom];
    const ctx=canvas.getContext("2d"),px=1/zoom;
    ctx.setTransform(zoom*ratio,0,0,zoom*ratio,x*ratio,y*ratio);
    ctx.lineJoin=ctx.lineCap="round";
    const coast=strokes.filter((_,i)=>sides[i].length===1);
    // Shallow water around the coast, as on the big map.
    for(const [width,ink] of [[22,"#3fc3d21f"],[12,"#55d3dc33"],[5,"#9af0ee5c"]]) {
      ctx.lineWidth=width*Math.max(px,.35);
      ctx.strokeStyle=ink;
      coast.forEach(p=>ctx.stroke(p));
    }
    provinces.forEach((p,i)=>{
      ctx.fillStyle=ctx.strokeStyle=hues[owners[i]]||"#8fa7ab";
      ctx.lineWidth=.6*px;
      ctx.globalAlpha=mine<0||owners[i]===mine?1:.62;
      ctx.fill(p.shape);
      ctx.stroke(p.shape);
    });
    ctx.globalAlpha=1;
    const stroke=(test,width,ink)=>{
      ctx.lineWidth=width*px;
      ctx.strokeStyle=ink;
      strokes.forEach((p,i)=>test(sides[i])&&ctx.stroke(p));
    };
    stroke(s=>s.length>1&&owners[s[0]]===owners[s[1]],.7,"#0c3f5547");
    stroke(s=>s.length>1&&owners[s[0]]!==owners[s[1]],1.5,"#fffdf0c9");
    const edge=s=>s.some(i=>owners[i]===mine)&&(s.length===1||s.some(i=>owners[i]!==mine));
    if(mine>=0){stroke(edge,5,"#06293ab3");stroke(edge,2.6,"#ffd766")}
    if(pick>=0){stroke(s=>s.includes(pick),6,"#06293ab3");stroke(s=>s.includes(pick),3,"#fff")}
  };
  paint();
  const watch=new ResizeObserver(paint);
  watch.observe(canvas);
  const test=canvas.getContext("2d");
  return {
    set(next){if("owners" in next)owners=next.owners;if("mine" in next)mine=next.mine;if("pick" in next)pick=next.pick;paint()},
    // The province under a point of the page, or -1.
    at(event) {
      const r=canvas.getBoundingClientRect(),[x,y]=frame(event.clientX-r.left,event.clientY-r.top);
      test.save();
      test.resetTransform();
      const found=provinces.findIndex(p=>test.isPointInPath(p.shape,x,y));
      test.restore();
      return found;
    }
  };
}

// The regions as shapes to click.
export async function regions(node,names,select,free) {
  const {provinces}=await geography();
  node.insertAdjacentHTML("afterbegin",`<svg viewBox="-480 -540 980 1230" role="group" aria-label="${t("pages.map_label")}">${names.map((name,r)=>
    `<path data-region="${r}" class="${free.includes(r)?"":"taken"}" fill="${HUES[r]}" d="${provinces.filter(p=>p.region===r).map(p=>p.d).join("")}"><title>${name}</title></path>`).join("")}</svg>`);
  node.querySelectorAll("path").forEach(p=>p.onclick=()=>select(+p.dataset.region));
}
