// Puts the painted ground of the 2D map below the names and the troops. web/brush.js paints it
// in square pieces beside the page, and the browser only moves the finished pieces. So a drag or
// a pinch costs a phone next to nothing, whatever there is on the map.
import {easel} from "./brush.js";

const el=id=>document.getElementById(id);
const SIDE=512;       // of a piece, in pixels of the screen
const SHARP=2;        // more pixels than that nobody sees in a drawn ground
const COUNTRY={key:"country",x:-1000,y:-850,w:2000,h:1700,scale:.6,zoom:.6,detail:0};

export function startGround() {
  const stage=el("stage"),board=el("board"),paper=el("paper");
  // `shown` is the ground on the page. `coming` is the same for another zoom and takes its place
  // once it covers the stage. A sheet is a canvas on the page, `spare` ones wait for a new piece.
  let shown=null,coming=null,country=null,camera,laid,flat=false,made=0,w=0,h=0;
  const spare=[];
  let open;
  const first=new Promise(done=>{open=done});

  // A new piece is handed over without a copy where the browser can do that.
  const put=image=>{
    if(image instanceof HTMLCanvasElement)return image;
    const sheet=spare.pop()??document.createElement("canvas");
    sheet.width=image.width;
    sheet.height=image.height;
    sheet.getContext("bitmaprenderer").transferFromImageBitmap(image);
    return sheet;
  };
  const drop=piece=>{
    piece.next?.close?.();
    if(!piece.sheet)return;
    piece.sheet.remove();
    if(spare.length<12&&worker)spare.push(piece.sheet);
    // Safari keeps the memory of a canvas until its size is gone.
    else piece.sheet.width=piece.sheet.height=0;
  };
  const clear=level=>{
    level?.pieces.forEach(drop);
    level?.box.remove();
  };
  const place=(piece,image)=>{
    const old=piece.sheet;
    piece.sheet=put(image);
    piece.next=null;
    piece.stale=false;
    const {style}=piece.sheet;
    style.left=piece.left+"px";
    style.top=piece.top+"px";
    style.width=piece.wide+"px";
    style.height=piece.tall+"px";
    if(old)old.replaceWith(piece.sheet);
    else piece.box.append(piece.sheet);
    if(old)drop({sheet:old});
  };
  const level=(zoom,detail)=>{
    const ratio=Math.min(devicePixelRatio,SHARP),box=document.createElement("div");
    return {zoom,detail,ratio,side:Math.round(SIDE/ratio),box,pieces:new Map(),id:++made};
  };
  // Which pieces of a level the camera sees, with some room around it: the first and the last
  // column and row.
  function reach(at,room) {
    const {zoom,side}=at,k=zoom/camera.zoom;
    const span=(edge,size,limit)=>[Math.floor(Math.max(edge*zoom-room*k,-limit*zoom)/side),
      Math.ceil(Math.min(edge*zoom+(size+room)*k,limit*zoom)/side)];
    return [...span(camera.left,w,1000),...span(camera.top,h,850)];
  }
  // These pieces, from the middle of the stage outwards.
  function seen(at,room) {
    const {zoom,side}=at,[left,right,top,bottom]=reach(at,room),list=[];
    const [x,y]=[(camera.left+w/camera.zoom/2)*zoom/side-.5,(camera.top+h/camera.zoom/2)*zoom/side-.5];
    for(let j=top;j<bottom;j++)for(let i=left;i<right;i++)list.push([i,j,Math.hypot(i-x,j-y)]);
    return list.sort((a,b)=>a[2]-b[2]).map(([i,j])=>{
      const key=at.id+":"+i+":"+j;
      if(!at.pieces.has(key)) {
        // One pixel more than its side, so that no line of light shows between two pieces.
        const size=side+1;
        at.pieces.set(key,{key,box:at.box,left:i*side,top:j*side,wide:size,tall:size,stale:true,
          order:{key,x:i*side/zoom,y:j*side/zoom,w:size/zoom,h:size/zoom,scale:zoom*at.ratio,zoom,detail:at.detail}});
      }
      return at.pieces.get(key);
    });
  }
  // The levels hang on the board, which Rust moves with the camera.
  function hang() {
    for(const at of [country,shown,coming]) {
      if(!at)continue;
      const k=laid.zoom/at.zoom,snap=v=>k===1?Math.round(v*devicePixelRatio)/devicePixelRatio:v;
      at.box.style.transform=`translate(${snap(-laid.left*laid.zoom)}px,${snap(-laid.top*laid.zoom)}px) scale(${k})`;
    }
  }
  // The pieces that the brush still has to paint, and how many have come. It counts them too, so
  // it never paints one again that is on its way.
  let asked=[],got=0,view="";
  function ask() {
    if(!flat||!camera||!w)return;
    // A pinch keeps the pieces it has, larger or smaller, until it ends or goes too far.
    const last=coming??shown,resting=!board.style.transform;
    const far=last&&(camera.zoom/last.zoom>1.9||camera.zoom/last.zoom<.7);
    if(!last||far||resting&&(last.zoom!==camera.zoom||last.ratio!==Math.min(devicePixelRatio,SHARP))) {
      clear(coming);
      coming=null;
      if(shown?.zoom!==camera.zoom||shown.ratio!==Math.min(devicePixelRatio,SHARP)) {
        coming=level(camera.zoom,camera.detail);
        hang();
      }
    }
    const at=coming??shown,now=[at.id,...reach(at,0),...reach(at,at.side*.6)].join();
    if(now===view)return;
    view=now;
    const list=[],want=pieces=>{for(const p of pieces)if(p.stale&&!p.next)list.push(p.order)};
    want(seen(at,0));
    want(country.pieces.values());
    want(seen(at,at.side*.6));
    // What is far off the stage gives its canvas back.
    const near=new Set(seen(at,at.side*1.6).map(p=>p.key));
    for(const [key,piece] of at.pieces)if(!near.has(key)){drop(piece);at.pieces.delete(key)}
    const pieces=[...new Set(list)],keys=pieces.map(p=>p.key);
    if(keys.join()===asked.join())return;
    asked=keys;
    work({pieces,got});
  }
  function arrive({key,image,stale}) {
    if(stale) {
      // The land changed there. The old picture stays until all of the new one is ready.
      for(const at of [country,shown,coming])for(const p of at?.pieces.values()??[]) {
        const {x,y,w,h}=p.order;
        if(x<stale[2]&&x+w>stale[0]&&y<stale[3]&&y+h>stale[1]){p.stale=true;p.next?.close?.();p.next=null}
      }
      asked=[];
      view="";
      return ask();
    }
    got++;
    asked=asked.filter(k=>k!==key);
    const at=[country,shown,coming].find(at=>at?.pieces.has(key)),piece=at?.pieces.get(key);
    if(!piece||!flat)return image.close?.();
    if(at===country||!piece.sheet&&at===shown)place(piece,image);
    else piece.next=image;
    settle();
    ask();
  }
  // Shows what came in one go, so that the map never looks like a chessboard.
  function settle() {
    for(const at of [coming,shown]) {
      if(!at||seen(at,0).some(p=>p.stale&&!p.next))continue;
      for(const p of at.pieces.values())if(p.next)place(p,p.next);
      if(at===coming) {
        paper.append(at.box);
        clear(shown);
        shown=at;
        coming=null;
        view="";
        open();
      }
    }
  }

  // What Rust wrote for the map, of which only what changed goes to the brush.
  const sent={},known=new Map();
  const uses=(id,more=()=>[])=>Array.from(el(id).children,use=>[
    use.getAttribute("href")?.slice(1),use.getAttribute("clip-path")?.match(/#c(\d+)/)?.[1],...more(use)]);
  const provinced=list=>list.map(([id,p,...rest])=>[id,p&&"p"+p,...rest]);
  const READ={
    provinces:()=>Array.from(el("provinces").children,use=>[use.getAttribute("href").slice(1),use.getAttribute("fill")]),
    passage:()=>provinced(uses("passage")),
    veil:()=>provinced(uses("veil")),
    seen:()=>provinced(uses("seen")),
    occupied:()=>provinced(uses("occupied",use=>[use.getAttribute("fill"),
      use.classList.contains("gain")?"gain":use.classList.contains("contested")?"contested":use.getAttribute("fill").startsWith("url")?"seized":"taken"]))
      .map(([id,...rest],k)=>[id??el("occupied").children[k].getAttribute("d"),...rest]),
    outlines:()=>el("outlines").firstChild?.getAttribute("d")??"",
    borders:()=>Array.from(el("borders").children,line=>[line.getAttribute("d"),line.getAttribute("stroke"),+line.getAttribute("stroke-width")])
  };
  function read() {
    const chart=el("chart").textContent;
    // Rust empties the chart for the 3D view, and `change` may hear of that later.
    if(!flat||!chart)return;
    const news={},shapes=[];
    let any=false;
    const tell=(key,stamp,value)=>{if(sent[key]!==stamp){sent[key]=stamp;news[key]=value();any=true}};
    // The outlines of the local areas change once, when the municipalities arrive.
    if(sent.areas!==el("shapes")._html){sent.areas=el("shapes")._html;known.clear()}
    for(const key in READ)tell(key,el(key)._html??"",READ[key]);
    const need=id=>{
      if(!id||known.has(id))return;
      const node=el(id);
      if(node){known.set(id,true);shapes.push([id,node.getAttribute("d")])}
    };
    for(const key of ["provinces","passage","veil","seen","occupied"])for(const [id,province] of news[key]??[]) {
      if(/^[ap]\d+$/.test(id))need(id);
      if(/^p\d+$/.test(province))need(province);
    }
    if(shapes.length)news.shapes=shapes;
    tell("ground",el("chart")._html??"",()=>JSON.parse(chart));
    tell("roads",true,()=>{
      const [bed,,buoys,lanes]=Array.from(el("roads").children,path=>path.getAttribute("d"));
      return {bed,buoys,lanes};
    });
    const look=[document.body.dataset.mode,stage.dataset.follow==="true"];
    tell("look",look.join(),()=>look);
    if(any)work({news});
  }

  const numbers=key=>board.dataset[key].split(" ").map(Number);
  function look() {
    if(!flat)return;
    let left,top,zoom,detail;
    [left,top,zoom]=numbers("laid");
    if(laid?.left!==left||laid.top!==top||laid.zoom!==zoom){laid={left,top,zoom};hang()}
    [left,top,zoom,detail]=numbers("camera");
    camera={left,top,zoom,detail};
    ask();
  }
  function change() {
    const now=document.body.dataset.view==="2d";
    if(now===flat)return;
    flat=now;
    if(flat) {
      const box=document.createElement("div");
      paper.append(box);
      country={...COUNTRY,box,pieces:new Map([["country",{key:"country",box,left:-600,top:-510,wide:1200,tall:1020,stale:true,order:COUNTRY}]])};
      read();
      look();
    } else {
      // The 3D world needs the memory.
      for(const at of [country,shown,coming])clear(at);
      for(const sheet of spare.splice(0))sheet.width=sheet.height=0;
      country=shown=coming=null;
      asked=[];
      view="";
      work({pieces:[],got});
    }
  }

  let worker=null,work;
  const here=()=>{
    worker=null;
    const canvas=(width,height)=>Object.assign(document.createElement("canvas"),{width,height});
    work=easel(canvas,({key,sheet,stale})=>arrive({key,image:sheet,stale}));
  };
  if(self.Worker&&self.OffscreenCanvas&&self.ImageBitmapRenderingContext) {
    worker=new Worker("/brush.js",{type:"module"});
    worker.onmessage=({data})=>arrive(data);
    work=message=>worker.postMessage(message);
    // Older browsers have workers that cannot draw. The page paints for itself then.
    worker.onerror=()=>{
      worker.terminate();
      here();
      for(const key in sent)delete sent[key];
      known.clear();
      asked=[];
      got=0;
      view="";
      read();
      ask();
    };
  } else here();

  const layers=[...Object.keys(READ),"shapes","chart"];
  const reader=new MutationObserver(read);
  for(const id of layers)reader.observe(el(id),{childList:true});
  reader.observe(document.body,{attributes:true,attributeFilter:["data-mode"]});
  reader.observe(stage,{attributes:true,attributeFilter:["data-follow"]});
  new MutationObserver(look).observe(board,{attributes:true,attributeFilter:["data-laid","data-camera","style"]});
  new MutationObserver(change).observe(document.body,{attributes:true,attributeFilter:["data-view"]});
  // Reading the size later would make the browser lay out the page during a movement.
  new ResizeObserver(([{contentRect:{width,height}}])=>{w=width;h=height;ask()}).observe(stage);
  change();
  // Settles when the stage is covered for the first time.
  return first;
}
