// The cut of the film, shared by the pictures and the music. Every scene starts on a bar.
export const FPS=60,BEAT=32,BAR=BEAT*4,TEMPO=FPS*60/BEAT;
const list=[
  // name, bars, more. A take is filmed in the game, the others are drawn on its map.
  ["dawn",4],["title",3],["pick",3],
  ["zoom",3,{take:true,sweep:true}],["trade",2,{sweep:true}],["economy",2,{take:true}],["research",2,{take:true}],["hearts",2,{take:true}],
  ["weather",2,{take:true,sweep:true}],["sight",2,{take:true}],["attack",2,{take:true}],["war",2],["sea",2],
  ["friends",2,{sweep:true}],["ways",2],["unite",4,{sweep:true}],["question",3.5]
];
let at=0;
export const SCENES=list.map(([name,bars,more])=>({name,...more,bars,bar:at,from:at*BAR,to:(at+=bars)*BAR}));
export const LENGTH=at*BAR;
export const scene=name=>SCENES.find(s=>s.name===name);

// The road to a united Italy: each region with the frame of the scene in which it joins. The
// beats come closer together until the last region falls on the first beat of the last bar.
const order=[11,9,12,8,14,10,13,7,16,15,19,17,6,18,4,2,5,0,3,1];
const beats=[0,2,3,4,5,6,7,7.5,8,8.5,9,9.333,9.667,10,10.333,10.667,11,11.333,11.667,12];
export const FLIPS=order.map((r,i)=>[r,Math.round(beats[i]*BEAT)+(i?0:6)]);
