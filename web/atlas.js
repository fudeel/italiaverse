// The landing atlas and region picker share the simulation's TopoJSON projection.
const palette = ["#839c74","#9fb499","#b6a26b","#b78256","#769682","#b5a471","#739995",
  "#b97451","#b4985e","#86a777","#c29f6a","#bb6952","#899459","#ba925a","#7f9e89",
  "#c2945a","#ab7954","#969c71","#c28556","#699690"];
const cities = [
  ["Milano",9.19,45.46,2],["Venezia",12.34,45.44,4],["Roma",12.49,41.9,11],
  ["Napoli",14.27,40.85,14],["Cagliari",9.12,39.22,19],["Palermo",13.36,38.12,18],
  ["Bari",16.87,41.12,15],["Genova",8.94,44.41,6],["Firenze",11.25,43.77,8]
];
const project = (x,y) => [Math.round((x-12.5)*750)/10,Math.round((42-y)*1000)/10];
const coords = cities.map(([,x,y])=>project(x,y));
const paths = [[7,4,-465,-30],[4,2,-112,82],[4,5,-170,435],[5,3,118,288],[1,6,320,-285],[6,5,565,435],[7,2,-135,-125]];
let atlas;
async function provinces() {
  const {transform:{scale,translate},arcs,objects} = await fetch("/api/map").then(r=>r.json());
  const sections=arcs.map(points=>{
    let x=0,y=0;
    return points.map(([dx,dy])=>project((x+=dx)*scale[0]+translate[0],(y+=dy)*scale[1]+translate[1]));
  });
  const land=Array.from({length:20},()=>[]);
  const sides=arcs.map(()=>new Set());
  const uses=arcs.map(()=>0);
  for(const g of objects.provinces.geometries){
    const region=g.properties.reg_istat_code_num-1;
    const rings=g.type==="Polygon"?g.arcs:g.arcs.flat();
    land[region].push(rings.map(ring=>"M"+ring.flatMap(n=>{
      const i=n<0?~n:n;
      sides[i].add(region);
      uses[i]++;
      return n<0?[...sections[i]].reverse():sections[i];
    }).join(" ")+"Z").join(""));
  }
  const lines=sections.map((points,i)=>sides[i].size>1||uses[i]===1?"M"+points.join(" "):"").join("");
  return {land,lines};
}
function fleets(){
  const moving=!matchMedia("(prefers-reduced-motion: reduce)").matches;
  return paths.map(([a,b,x,y],i)=>{
    const d="M"+coords[a]+"Q"+x+" "+y+" "+coords[b];
    return '<path d="'+d+'" stroke="#fbd495" stroke-width="1.8" opacity=".8" fill="none" stroke-dasharray="4 7"/>'+
      (moving?'<circle r="3.3" fill="#fff3ba" class="ship"><animateMotion path="'+d+'" dur="'+(7+i%3)+'s" begin="-'+(i*1.4)+'s" repeatCount="indefinite"/></circle>':"");
  }).join("");
}
function markers(){
  return coords.map(([x,y],i)=>{
    const left=[4,5,7].includes(i), roma=i===2;
    const offset=i===0||i===8?0:left?-20:22;
    return '<g transform="translate('+x+' '+y+')" class="city '+(roma?"capital":"")+'">'+
      '<circle class="beacon" r="13" style="animation-delay:-'+i*.73+'s"/>'+
      '<circle r="'+(roma?17:10)+'" stroke="#ffe0a2" stroke-width="2" fill="#162425"/>'+
      (roma?'<path d="M0 -12 3 -4 12 -4 5 2 7 11 0 6 -7 11 -5 2 -12 -4 -3 -4Z" fill="#ffda87"/>':'<circle r="4.5" fill="#ffdc93"/>')+
      '<text x="'+offset+'" y="'+(offset?7:-20)+'" text-anchor="'+(offset?(left?"end":"start"):"middle")+'">'+cities[i][0]+'</text></g>';
  }).join("");
}
export async function drawAtlas(node,names,select,free,active) {
  const {land,lines}=await (atlas??=provinces());
  const picker=!!select;
  const regions=land.map((shapes,i)=>{
    const unavailable=free&&!free.includes(i);
    return '<g data-region="'+i+'" class="territory '+(unavailable?"taken":i===active?"selected":"")+'" fill="'+palette[i]+'"><title>'+
      names[i]+(unavailable?" · Unavailable":"")+'</title>'+shapes.map(d=>'<path d="'+d+'"/>').join("")+'</g>';
  }).join("");
  node.innerHTML='<svg class="atlas" viewBox="-615 -595 1230 1210" xmlns="http://www.w3.org/2000/svg" aria-label="Map of Italian regions">'+
    '<image href="/relief.png" x="-1000" y="-850" width="2000" height="1700" opacity=".64"/>'+
    '<g class="land">'+regions+'</g><g class="routes">'+
    '<path d="'+lines+'" fill="none" stroke-width="2" stroke="#ffdfa1" opacity=".83"/>'+
    (picker?"":'<text class="sea" x="190" y="-300" transform="rotate(39 190 -300)">Adriatic Sea</text><text class="sea" x="-177" y="215" transform="rotate(-24 -177 215)">Tyrrhenian Sea</text>'+fleets()+markers())+
    '</g></svg>';
  node.addEventListener("click",event=>{
    const region=event.target.closest("[data-region]");
    if(!region || region.classList.contains("taken"))return;
    if(select)select(+region.dataset.region);
    else location.href="/game/new?region="+region.dataset.region;
  });
  return land.map(list=>list.length);
}
