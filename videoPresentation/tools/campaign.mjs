// The campaign the film is played in: Lazio on a day in May, after some good months. An
// administrator of the game can set all of this up by hand. No rule is bent.
export const LAZIO=11,P={VT:55,RI:56,RM:57,LT:58,FR:59,TR:54,PG:53,AQ:65,TE:66,NA:62,GR:52,SI:51,CE:60,FI:47};
export const DAY=1440;
const CLIMATE=20260512;
const none=[null,null,null,null,null,null];
const estate=more=>({owner:LAZIO,population:6,happiness:82,jobs:84,wealth:74,taxes:22,army:[2,1,1,0,0],workers:6,
  stores:[1800,1500,1300],plots:none,market:true,water:true,warehouse:false,trucks:0,port:false,ships:0,...more});
const built=(...list)=>none.map((_,i)=>list[i]?{kind:list[i][0],level:list[i][1]}:null);

// A new campaign begins today and with a weather of its own. The one of the film always begins on
// 1 January 2026 under the same sky, so every take looks the same whenever it is filmed.
export async function beginning(crew,game) {
  if(!await crew.page.eval(`!document.querySelector('[data-action^="join:"]')`)){await crew.send("join:"+LAZIO);await crew.settle()}
  await crew.order({Reset:LAZIO});
  const g=JSON.parse(await game.saved()),time=g.now;
  if(g.peace?.until)g.peace.until-=time;
  for(const c of g.camps)if(c.product_from)c.product_from-=time;
  for(const e of g.log)e.at-=time;
  return JSON.stringify({...g,now:0,began:0,epoch:0,climate:CLIMATE,cipher:1});
}

// Everybody thinks well of Lazio, so the line of sight reaches the whole country. A reputation
// above 90 opens a province, and at 100 it would join. Hardship at home counts towards it.
const hardship=p=>Math.floor(((100-p.happiness)*30+(100-p.jobs)*20+p.taxes*20+(100-p.wealth)*10)/100);
export async function welcome(crew) {
  const w=await crew.world();
  await Promise.all(w.provinces.map((p,target)=>p.owner===LAZIO?0:crew.order({Edit:{target,owner:p.owner,population:p.population,
    troops:w.camps[target].army.reduce((a,b)=>a+b,0),jobs:p.jobs,happiness:p.happiness,taxes:p.taxes,wealth:p.wealth,support:94-hardship(p),whole:false}})));
}

// Other players with something to sell: region, name, good, quantity and price in gold.
const SELLERS=[[4,"Giulia",1,600,390],[7,"Matteo",0,900,520],[8,"Chiara",2,500,420],[12,"Luca",3,300,560],[14,"Sofia",4,400,500],
  [18,"Elena",1,800,480],[2,"Davide",6,120,880],[6,"Anna",7,150,700],[16,"Paolo",5,60,900]];
export async function market(crew) {
  const w=await crew.world();
  for(const [region,name,good,qty,amount] of SELLERS) {
    await crew.order({Join:{region,name}},region);
    await crew.order({Steward:{Region:[region,{gold:6000,power:300,tokens:0,reserve:[0,0,0,800,800,300,300,300],levels:[1,1,1],research:[]}]}});
    await crew.order({Trade:{Post:{province:w.capitals[region].province,wanted:false,good,qty,price:{good:null,amount},audience:"Market"}}},region);
  }
}

export async function campaign(crew) {
  await crew.order({Advance:131*DAY+600-(await crew.world()).now});
  const set=(id,more)=>crew.order({Steward:{Province:[id,estate(more)]}});
  await crew.order({Steward:{Region:[LAZIO,{gold:12480,power:640,tokens:60,reserve:[0,0,0,900,1200,640,820,760],levels:[2,2,1],
    research:["ballistics","engineering","logistics","optics"]}]}});
  await set(P.RM,{population:10,happiness:96,jobs:92,wealth:88,army:[9,6,4,0,0],workers:14,warehouse:true,trucks:8,
    plots:built(["Barracks",3],["Stable",2],["Foundry",2],["Tower",2])});
  await set(P.RI,{army:[12,6,4,0,0],plots:built(["Barracks",2],["Tower",1])});
  await set(P.VT,{population:7,happiness:88,plots:built(["Barracks",1])});
  await set(P.FR,{population:7,plots:built(["Stable",1],["Tower",1])});
  await set(P.LT,{population:7,happiness:93,port:true,plots:built(["Foundry",1])});
}
