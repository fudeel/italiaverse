// Where everything stands: woods, farms, production sites, landmarks and streets of
// houses. A fixed scatter keeps the scenery anchored when the player changes mode.
import {hash,smooth,value} from "./camera.js";

const TAU=Math.PI*2;
// Scenery with a key is a building of the game: it can be pointed at and clicked.
const FARM=/^(farmstead|vines|crops|hay|sheep|trulli)$/;

// Distance from any point to the nearest road or river bank, in map units.
function clearance(roads,streams) {
  const W=2000,H=1700,grid=new Uint8Array(W*H).fill(120);
  const mark=(x,z,r)=>{
    for(let j=Math.ceil(z-r);j<=z+r;j++)for(let i=Math.ceil(x-r);i<=x+r;i++)
      if(Math.hypot(i-x,j-z)<=r)grid[(j+850)*W+i+1000]=0;
  };
  const line=(points,width)=>{
    for(let k=1;k<points.length;k++) {
      const [a,b]=points[k-1],[u,v]=points[k],n=Math.ceil(Math.hypot(u-a,v-b)*1.5)||1;
      for(let i=0;i<=n;i++)mark(a+(u-a)*i/n,b+(v-b)*i/n,Math.max(.75,width(k)));
    }
  };
  for(const road of roads)line(road,()=>.75);
  for(const river of streams)line(river.points,k=>river.width[k]*1.2);
  // Quarter units, straight and diagonal steps.
  for(let i=W+1;i<W*H;i++)grid[i]=Math.min(grid[i],grid[i-1]+4,grid[i-W]+4,grid[i-W-1]+6,grid[i-W+1]+6);
  for(let i=W*H-W-2;i>=0;i--)grid[i]=Math.min(grid[i],grid[i+1]+4,grid[i+W]+4,grid[i+W+1]+6,grid[i+W-1]+6);
  return (x,z)=>grid[(Math.round(z)+850)*W+Math.round(x)+1000]/4;
}

export function plant(map,roads,streams,places) {
  const clear=clearance(roads,streams);
  const trees=[];
  let n=0;
  const next=()=>hash(++n,4051);
  // The roomiest spot near a point, for something too large to share it with a road.
  const roomy=(x,z,reach)=>{
    let best=[x,z,0];
    for(let k=0;k<140;k++) {
      const r=reach*Math.sqrt(k/140),a=k*2.4,u=x+r*Math.cos(a),v=z+r*Math.sin(a);
      const room=Math.min(clear(u,v),map.shore(u,v)*1.2)-r*.05;
      if(room>best[2])best=[u,v,room];
    }
    return best;
  };
  const taken=places.towns.map(p=>[p.x,p.z,p.r+1]);
  const free=(x,z,r)=>taken.every(([a,b,q])=>Math.hypot(a-x,b-z)>q+r);
  for(const [x,z] of places.volcanoes) {
    const [u,v,room]=roomy(x,z,16),size=Math.min(1.5,room/7.5);
    trees.push({type:"volcano",x:u,y:map.height(u,v)*.3,z:v,size,angle:1,smoke:true});
    taken.push([u,v,7*size]);
  }
  const STEP=4.3;
  for(let j=-125;j<175;j++)for(let i=-150;i<150;i++) {
    const x=(i+next()*.9)*STEP,z=(j+next()*.9)*STEP;
    const roll=next(),pick=next(),shore=map.shore(x,z);
    if(shore<1.6)continue;
    const id=map.id(x,z),y=map.height(x,z),open=clear(x,z);
    if(open<1.9||y>12.5)continue;
    const south=smooth(-60,420,z),north=smooth(-250,-420,z);
    const wood=value(x/36+5,z/36)*.62+value(x/12,z/12+9)*.38;
    const dense=smooth(.40,.60,wood+smooth(1,5,y)*.22-south*.08);
    const add=(type,size=1,lift=.8,sink=.1)=>{
      if(free(x,z,1))trees.push({type,x,y:y-sink,z,size:size*(.82+next()*.42),angle:next()*TAU,seed:next(),lift,
        ...FARM.test(type)&&{key:"farms",room:1.6}});
    };
    if(id===1&&roll>.42)continue;
    if(roll<dense*.86) {
      const lift=id===1?1.5:roll<.30?.8:roll<.6?1.3:1.9;
      if(y>4.5||north>.3+pick*.7)add("pine",1.05,lift);
      else if(pick<.12+south*.22)add("olive",1,lift);
      else if(pick<.30&&shore<26&&z>-250)add("parasol",1,lift);
      else if(pick<.46&&z>-300&&z<120)add("cypress",1,lift);
      else if(pick<.60-south*.3)add("pine",.9,lift);
      else add("oak",1,lift);
    } else if(y>5&&pick<.5)add("rock",1.4+y*.09,.9,.3);
    else if(id>1&&y<1&&open>2.6) {
      if(pick<.035)add("farmstead",1,1.3);
      else if(pick<.12&&z>-460)add("vines",1,1.7);
      else if(pick<.20)add("crops",1,1.7);
      else if(pick<.225)add("sheep",1,2);
      else if(pick<.26)add("hay",1,1.8);
      else if(pick<.285&&z>60&&x>250)add("trulli",1,1.4);
      else if(pick<.42)add("bush",1,1.7);
      else if(pick<.47)add("rock",.6,1.7);
      else if(pick<.50&&shore<7&&z>250)add("palm",1,1.2);
    }
  }
  return {trees,clear};
}

// Every province works in a few municipalities, and moves when it turns to another good. The
// nearest open spot to the middle of each one takes its farm, camp or mine.
export function industry(sites,places,map,clear) {
  return sites.map(([x,z,kind,comune])=>{
    let best=[x,z,-1];
    for(let k=0;k<60&&best[2]<2.3;k++) {
      const r=.62*Math.sqrt(k),a=k*2.4,u=x+r*Math.cos(a),v=z+r*Math.sin(a);
      const town=Math.min(...places.towns.map(p=>Math.hypot(p.x-u,p.z-v)-p.r));
      const room=Math.min(clear(u,v),map.shore(u,v),town);
      if(room>best[2])best=[u,v,room];
    }
    const [u,v]=best;
    return {type:"site"+kind,x:u,y:map.height(u,v)*.6,z:v,size:1,angle:hash(comune,7)*TAU,seed:hash(comune,9),lift:1.05,
      key:"worksite:"+comune,room:2.4};
  });
}

// Streets grow outwards from the seat as the population rises, leaving the roads open.
export function settle(places,built,map,clear) {
  const levels=built.split(",").map(Number),out=[];
  places.towns.forEach((town,i)=>{
    const level=levels[i]||1,taken=[];
    let n=i*97;
    const next=()=>hash(++n,619);
    const fits=(x,z,r,room)=>clear(x,z)>room&&map.shore(x,z)>r*.8&&taken.every(([a,b,q])=>Math.hypot(a-x,b-z)>q+r);
    const place=(type,r,room,reach,k0,more={})=>{
      for(let k=k0;k<260;k++) {
        const d=.52*Math.sqrt(k)*Math.max(1.5,r*.72),a=k*2.39996+i;
        if(d>reach)return false;
        const x=town.x+d*Math.cos(a),z=town.z+d*Math.sin(a);
        if(!fits(x,z,r,room))continue;
        taken.push([x,z,r]);
        // Fronts face the nearest street, give or take.
        const turn=Math.atan2(town.z-z,town.x-x);
        out.push({type,x,y:0,z,size:1,angle:turn+(next()-.5)*.5,seed:next(),lift:0,key:"town:"+i,room:r*1.25,...more});
        return true;
      }
      return false;
    };
    if(town.landmark)place(town.landmark,3.1,2.9,town.r+3,1,{angle:.9});
    else if(level>2)place("church",1.7,2.1,town.r,1,{angle:.9});
    const count=Math.round((town.capital?14:7)+level*(town.capital?3.2:2.4));
    const modern=town.capital&&level>2?Math.min(5,Math.floor(level/2)):0;
    for(let k=0;k<count;k++) {
      const pick=next(),near=k<count*.45;
      const type=k<modern?(pick<.5?"highrise":"office"):near?(pick<.5?"palazzo":"terrace"):pick<.62?"house":pick<.86?"villa":"terrace";
      if(!place(type,1.12,1.6,town.r*(town.capital?1.4:1.1),1+Math.floor(k*.5)))break;
    }
    for(let k=0;k<4;k++) {
      const a=next()*TAU,d=town.r*(.75+next()*.5),x=town.x+d*Math.cos(a),z=town.z+d*Math.sin(a);
      if(fits(x,z,.8,1.6))out.push({type:town.z>-300?["cypress","parasol","oak"][k%3]:"oak",x,y:0,z,size:.8,angle:next()*TAU,seed:next(),lift:.9});
    }
  });
  return out;
}
