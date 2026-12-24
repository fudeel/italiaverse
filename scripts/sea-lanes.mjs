// Charts the sea for data/sea.json: a harbor on the shore of every provincial capital close to
// the open sea, crossings spread over the seas around Italy, and the lanes between them.
// Run with node scripts/sea-lanes.mjs after changing the projection, the coast or the seats.
// Saved marches name harbors and crossings by their order here, so a new chart breaks saves.
import fs from "node:fs";

const SPACING=66;   // map units between neighboring crossings
const REACH=10;     // farthest harbor from its city, about 11 km
const Q=2,W=2000*Q,H=1700*Q;
const file=name=>new URL(`../data/${name}`,import.meta.url);
const read=name=>fs.readFileSync(file(name),"utf8");
const project=(lon,lat)=>[(lon-12.5)*75,(42-lat)*100];
const degrees=([x,y])=>[x/75+12.5,42-y/100].map(v=>Math.round(v*1e4)/1e4);
const dist=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const cell=([x,y])=>Math.round(y*Q+H/2)*W+Math.round(x*Q+W/2);
const point=i=>[(i%W-W/2)/Q,(Math.floor(i/W)-H/2)/Q];

// Land and lakes as a mask, then the water that joins the open Tyrrhenian.
const topo=JSON.parse(read("italy.topo.json")),{scale,translate}=topo.transform;
const arcs=topo.arcs.map(chain=>{let x=0,y=0;return chain.map(([a,b])=>{x+=a;y+=b;return project(x*scale[0]+translate[0],y*scale[1]+translate[1])})});
const seats=Object.fromEntries(read("seats.csv").trim().split(/\r?\n/).map(row=>{const [code,lon,lat]=row.split(",");return [code,project(+lon,+lat)]}));
const places=topo.objects.provinces.geometries.map(g=>({
  code:g.properties.prov_acr,seat:seats[g.properties.prov_acr],
  rings:(typeof g.arcs[0][0]==="number"?g.arcs:g.arcs.flat()).map(ring=>ring.flatMap(n=>n>=0?arcs[n]:[...arcs[~n]].reverse()))
}));
const land=new Uint8Array(W*H);
function fill(rings) {
  const rows=Array.from({length:H},()=>[]);
  for(const ring of rings)ring.forEach((a,i)=>{
    const b=ring[(i+1)%ring.length],[x,y]=[a[0]*Q+W/2,a[1]*Q+H/2],[u,v]=[b[0]*Q+W/2,b[1]*Q+H/2];
    for(let j=Math.max(0,Math.ceil(Math.min(y,v)));j<Math.min(H,Math.ceil(Math.max(y,v)));j++)rows[j].push(x+(j-y)*(u-x)/(v-y));
  });
  rows.forEach((row,j)=>{
    row.sort((a,b)=>a-b);
    for(let k=0;k+1<row.length;k+=2)land.fill(1,j*W+Math.min(W,Math.max(0,Math.ceil(row[k]))),j*W+Math.min(W,Math.max(0,Math.ceil(row[k+1]))));
  });
}
for(const ring of JSON.parse(read("land.json")))fill([ring.map(([a,b])=>project(a/1000,b/1000))]);
for(const p of places)fill(p.rings);
const open=new Uint8Array(W*H),flood=[cell([-60,150])];
open[flood[0]]=1;
while(flood.length) {
  const i=flood.pop();
  for(const j of [i-1,i+1,i-W,i+W])if(j>=0&&j<W*H&&!open[j]&&!land[j]&&Math.abs(j%W-i%W)<2){open[j]=1;flood.push(j)}
}
const around=[1,-1,W,-W,W+1,W-1,-W+1,-W-1];
const coast=new Uint8Array(W*H);
for(let i=W+1;i<W*H-W-1;i++)if(open[i]&&around.some(d=>!open[i+d]))coast[i]=1;
const sea=p=>open[cell(p)]===1;
// Whether a straight lane stays on the water, apart from the last steps into a harbor.
function clear(a,b,{slack=0,offshore=false}={}) {
  const length=dist(a,b),n=Math.ceil(length*3);
  for(let i=0;i<=n;i++) {
    const t=i/n,s=t*length;
    if(s<slack||length-s<slack)continue;
    const at=cell([a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t]);
    if(!open[at]||offshore&&coast[at]&&s>3&&length-s>3)return false;
  }
  return true;
}

const harbors=[];
for(const {code,seat} of places) {
  let best=REACH+1e-6,at;
  for(let dy=-REACH*Q;dy<=REACH*Q;dy++)for(let dx=-REACH*Q;dx<=REACH*Q;dx++) {
    const p=[seat[0]+dx/Q,seat[1]+dy/Q],d=Math.hypot(dx,dy)/Q;
    if(d<best&&sea(p)){best=d;at=p}
  }
  if(at)harbors.push({code,at});
}

// Spread crossings evenly: a random start with a minimum gap, then a few Lloyd steps.
const water=[];
for(let y=-385;y<640;y+=3)for(let x=-455;x<470;x+=3) {
  const room=Array.from({length:12},(_,k)=>k*Math.PI/6).every(a=>sea([x+Math.cos(a)*5,y+Math.sin(a)*5]));
  if(room&&sea([x,y]))water.push([x,y]);
}
let seed=7;
const random=()=>(seed=(seed*1103515245+12345)&0x7fffffff)/0x7fffffff;
let buoys=[];
for(const [,p] of water.map(p=>[random(),p]).sort((a,b)=>a[0]-b[0]))if(buoys.every(q=>dist(p,q)>=SPACING*.82))buoys.push(p);
const nearest=(list,p)=>{let best=0,d=Infinity;list.forEach((q,i)=>{const e=dist(p,q);if(e<d){d=e;best=i}});return best};
for(let k=0;k<12;k++) {
  const sum=buoys.map(()=>[0,0,0]);
  for(const p of water){const s=sum[nearest(buoys,p)];s[0]+=p[0];s[1]+=p[1];s[2]++}
  buoys=buoys.map((p,i)=>sum[i][2]?water[nearest(water,[sum[i][0]/sum[i][2],sum[i][1]/sum[i][2]])]:p);
}

// Ends of a lane are harbor codes or crossing numbers.
const at=end=>typeof end==="string"?harbors.find(h=>h.code===end).at:buoys[end];
const lanes=[],linked=(a,b)=>lanes.some(l=>l.includes(a)&&l.includes(b));
const link=(a,b)=>{if(a!==b&&!linked(a,b))lanes.push([a,b])};
buoys.forEach((a,i)=>buoys.forEach((b,j)=>{
  const d=dist(a,b);
  if(j<=i||d>SPACING*2||!clear(a,b))return;
  const mid=[(a[0]+b[0])/2,(a[1]+b[1])/2];
  if(!buoys.some((q,k)=>k!==i&&k!==j&&dist(q,mid)<d*.485&&clear(q,a)&&clear(q,b)))link(i,j);
}));
for(const {code,at:p} of harbors) {
  const ways=[];
  for(const [d,i] of buoys.map((q,i)=>[dist(p,q),i]).sort((a,b)=>a[0]-b[0])) {
    if(ways.length===3||d>SPACING*2.2)break;
    const way=[(buoys[i][0]-p[0])/d,(buoys[i][1]-p[1])/d];
    if(clear(p,buoys[i],{slack:1.5})&&ways.every(w=>w[0]*way[0]+w[1]*way[1]<.55)){ways.push(way);link(code,i)}
  }
}
harbors.forEach((a,i)=>harbors.slice(i+1).forEach(b=>{if(dist(a.at,b.at)<45&&clear(a.at,b.at,{slack:1.5}))link(a.code,b.code)}));

// Straits, bays and capes: follow the water around the land and mark the turns.
function seaway(from,to,limit) {
  const start=cell(from),end=cell(to),cost=new Map([[start,0]]),back=new Map(),rings=[[start]];
  for(let c=0;c<limit*10*Q;c++) {
    for(const i of rings[c]||[]) {
      if(cost.get(i)!==c)continue;
      if(i===end) {
        const way=[i];
        while(way.at(-1)!==start)way.push(back.get(way.at(-1)));
        return {length:c/10/Q,way:way.reverse().map(point)};
      }
      around.forEach((d,k)=>{
        const j=i+d,e=c+(k<4?10:14)+(coast[j]?6:0);
        if(open[j]&&e<(cost.get(j)??Infinity)){cost.set(j,e);back.set(j,i);(rings[e]??=[]).push(j)}
      });
    }
    rings[c]=undefined;
  }
}
function follow(a,b,way) {
  const turns=[way[0]];
  for(let i=0;i<way.length-1;) {
    let j=way.length-1;
    while(j>i+1&&!clear(way[i],way[j],{slack:1.5,offshore:true}))j--;
    turns.push(way[i=j]);
  }
  let last=a;
  turns.slice(1,-1).forEach((p,k)=>{
    const next=turns[k+2],near=q=>dist(q,p)<6&&clear(at(last),q,{slack:1.5})&&clear(q,next,{slack:1.5});
    let here=buoys.findIndex(near);
    if(here<0)here=buoys.push(p)-1;
    link(last,here);
    last=here;
  });
  link(last,b);
}
function distances(from,limit) {
  const next=new Map();
  for(const [a,b] of lanes)for(const [p,q] of [[a,b],[b,a]])(next.get(p)??next.set(p,[]).get(p)).push([q,dist(at(a),at(b))]);
  const cost=new Map([[from,0]]),queue=[[0,from]];
  while(queue.length) {
    queue.sort((a,b)=>b[0]-a[0]);
    const [c,i]=queue.pop();
    if(c>cost.get(i)||c>limit)continue;
    for(const [j,d] of next.get(i)||[])if(c+d<(cost.get(j)??Infinity)){cost.set(j,c+d);queue.push([c+d,j])}
  }
  return cost;
}
for(const {code,at:p} of harbors)if(!lanes.some(l=>l.includes(code)&&l.some(v=>typeof v==="number"))) {
  const ways=buoys.map((q,i)=>dist(p,q)<SPACING*1.6?[i,seaway(p,q,SPACING*3)]:[i]).filter(w=>w[1]);
  const [i,{way}]=ways.sort((a,b)=>a[1].length-b[1].length)[0];
  follow(code,i,way);
}
const detour=(d,g)=>g>d*2.4&&g-d>SPACING*1.2;
const ends=[...buoys.keys(),...harbors.map(h=>h.code)],gaps=[];
for(const a of ends) {
  const near=ends.filter(b=>String(b)>String(a)&&dist(at(a),at(b))<SPACING*1.9),cost=near.length?distances(a,SPACING*5):null;
  for(const b of near) {
    const d=dist(at(a),at(b)),g=cost.get(b)??1e4;
    if(detour(d,g))gaps.push([g/d,a,b]);
  }
}
for(const [,a,b] of gaps.sort((x,y)=>y[0]-x[0])) {
  const g=distances(a,SPACING*5).get(b)??1e4;
  if(!detour(dist(at(a),at(b)),g))continue;
  const found=seaway(at(a),at(b),Math.min(SPACING*4,g/1.7));
  if(found)follow(a,b,found.way);
}

function basin([lon,lat]) {
  if(lon>16.6&&lat<40.75&&!(lon>18.45&&lat>40.1)||lon>15.05&&lat<38.05&&lat>36.2||lon>=15.3&&lat<=36.2)return "Ionio";
  if(lat>40&&lon>12.2&&(lat>42.2||lon>15.5)&&(lon>14||lat>42.6))return "Adriatico";
  if(lat>43&&lon<10.6)return "Mar Ligure";
  if(lat<37.75&&lon>10.6||lat<38.1&&lon>11.2&&lon<12.6)return "Canale di Sicilia";
  if(lon<8.9&&lat<=43||lat<38.8&&lon<9.4)return "Mar di Sardegna";
  return "Tirreno";
}
// Rounding and merged turns can put a lane ashore. Those are dropped unless something needs them.
const afloat=lanes.filter(([a,b])=>clear(at(a),at(b),{slack:1.5}));
const used=new Set(afloat.flat()),count={};
const order=[...buoys.keys()].filter(i=>used.has(i)).sort((a,b)=>buoys[a][1]-buoys[b][1]||buoys[a][0]-buoys[b][0]);
const number=new Map([...harbors.map(h=>h.code),...order].map((end,i)=>[end,i]));
const named=order.map(i=>{const p=degrees(buoys[i]),sea=basin(p);count[sea]=(count[sea]||0)+1;return [`${sea} ${count[sea]}`,...p]});
const pairs=afloat.map(l=>l.map(end=>number.get(end)).sort((a,b)=>a-b)).sort((a,b)=>a[0]-b[0]||a[1]-b[1]);
const group=[...number.values()],root=i=>group[i]===i?i:group[i]=root(group[i]);
for(const [a,b] of pairs)group[root(a)]=root(b);
if(new Set(group.map(root)).size!==1)throw Error("The sea lanes fall apart");
const rows=list=>list.map(v=>JSON.stringify(v)).join(",\n    ");
const lines=[];
for(let i=0;i<pairs.length;i+=10)lines.push(pairs.slice(i,i+10).map(v=>JSON.stringify(v)).join(", "));
fs.writeFileSync(file("sea.json"),`{
  "harbors": [
    ${rows(harbors.map(h=>[h.code,...degrees(h.at)]))}
  ],
  "crossings": [
    ${rows(named)}
  ],
  "lanes": [
    ${lines.join(",\n    ")}
  ]
}
`);
console.log(`${harbors.length} harbors, ${named.length} crossings, ${pairs.length} lanes`);
