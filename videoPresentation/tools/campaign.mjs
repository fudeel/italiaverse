// The campaign the film is played in: Lazio on a day in May, after some good months. An
// administrator of the game can set all of this up by hand. No rule is bent.
export const LAZIO=11,P={VT:55,RI:56,RM:57,LT:58,FR:59,TR:54,PG:53,AQ:65,TE:66,NA:62,GR:52,SI:51,CE:60,FI:47};
export const DAY=1440;
const none=[null,null,null,null,null,null];
const estate=more=>({owner:LAZIO,population:6,happiness:82,jobs:84,wealth:74,taxes:22,army:[2,1,1,0,0],workers:6,
  stores:[1800,1500,1300],plots:none,market:true,water:true,warehouse:false,trucks:0,port:false,ships:0,...more});
const built=(...list)=>none.map((_,i)=>list[i]?{kind:list[i][0],level:list[i][1]}:null);

export async function campaign(crew) {
  await crew.order({Reset:LAZIO});
  await crew.order({Advance:131*DAY+120});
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
