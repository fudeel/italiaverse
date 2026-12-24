// The music of the film, written for it on the bars of its cut: a tarantella that starts as a
// single mandolin at night and ends as a hymn. It carries no words, so it fits every language.
import {SCENES,LENGTH,FLIPS,FPS,BEAT,BAR,scene} from "../film/cut.js";
import {TAKES} from "../tools/takes.mjs";
import * as s from "./synth.js";

const B=BEAT/FPS,E=B/3,bar=n=>n*BAR/FPS;
const N=s.pitch;

// Plays every section whose number leaves `part` when divided by `parts`, onto a desk of its own.
export function perform(part=0,parts=1) {
  let section=0;
  const mine=()=>section++%parts===part;
  const d=s.desk(LENGTH/FPS),play=d.play;
  const kept=new Map(),once=(key,make)=>{if(!kept.has(key))kept.set(key,make());return kept.get(key)};
  const human=()=>(s.random()-.5)*.008;
  // Three takes of every short note are enough for the ear.
  let turn=0;
  const some=(key,make)=>once(key+"/"+(turn=(turn+1)%3),make);
  const mandolin=(f,long,bright=.75)=>some(["m",f.toFixed(1),long,bright].join(),()=>s.mandolin(f,long,{bright}));

  // ---- Players ------------------------------------------------------------------------------
  // A melody is a row of [note, eighths]. "-" is a rest.
  const sing=(from,row,voice)=>{let at=0;for(const [note,long] of row){if(note!=="-")voice(from+at*E,note,long*E,at);at+=long}};
  const line=text=>text.trim().split(/\s+/).filter(x=>x!=="|").map(x=>{const [note,long]=x.split(":");return [note,Number(long||1)]});
  const pluck=(gain=.5,pan=-.18,octave=1)=>(at,note,long,k)=>{
    const f=N(note)*octave,loud=1.45*gain*(k%3===0?1:.78);
    // Long notes tremble, as they do on a real mandolin.
    if(long>E*3.5)for(let t=0,i=0;t<long-.03;t+=.0889,i++)play(mandolin(f,.5,.6),at+t+human(),loud*.62*(.7+.3*Math.sin(Math.PI*Math.min(1,t/long))),pan,.30);
    else play(mandolin(f,1.1),at+human(),loud,pan,.24);
  };
  const horns=(gain=.3,force=1,pan=.12)=>(at,note,long)=>{play(s.brass(N(note),long*.94,{force}),at,gain,pan,.32);play(s.brass(N(note)/2,long*.94,{force:force*.8}),at,gain*.62,-pan,.32)};
  const bows=(gain=.3,more={})=>(at,note,long)=>{for(const side of [-.72,.72])play(long<.3?some(["b",note,long,more.bright].join(),()=>s.strings(N(note),long,more)):s.strings(N(note),long,more),at,gain,side,.36)};
  const pad=(at,notes,long,gain=.16,more={})=>notes.forEach(n=>bows(gain,{attack:.3,release:.7,bright:.75,...more})(at,n,long));
  const people=(at,notes,long,gain=.14,more={})=>notes.forEach((n,i)=>play(s.choir(N(n),long,more),at,gain*1.7,(i%2?1:-1)*(.35+.15*i),.55));
  const squeeze=(at,notes,long,gain=.13)=>notes.forEach((n,i)=>play(once(["a",n,long].join(),()=>s.accordion(N(n),long)),at,gain,.50-i*.06,.18));
  const low=(at,note,gain=.55,long=.7)=>play(some(["l",note,long].join(),()=>s.bass(N(note),long)),at+human(),gain*.72,0,.06);
  const taiko=(at,gain=.8,f=58,pan=0)=>play(once("t"+f,()=>s.taiko(f)),at,gain*.74,pan,.28);
  const jingle=(at,gain=.3,skin=0)=>play(some("j"+skin,()=>s.tambourine(.22,{skin})),at+human(),gain*1.15,.34,.16);
  const crash=(at,gain=.5)=>play(s.crash(),at,gain,-.1,.3);
  const roll=(from,to,gain=.4)=>{for(let t=from,i=0;t<to;t+=E/2,i++){const u=(t-from)/(to-from);play(some("s",()=>s.snare()),t+human(),gain*(.12+.88*u**1.8)*(i%6===0?1:.72),.1,.2)}};

  // The step of the tarantella: skin on the beats, jingles on every eighth.
  const dance=(from,bars,gain=1,drums=true)=>{
    for(let k=0;k<bars*12;k++) {
      const at=from+k*E,first=k%3===0,third=k%3===2;
      jingle(at,gain*(first?.34:third?.24:.15),first?.8:0);
      if(drums&&k%12===0)taiko(at,.55*gain,62);
      if(drums&&k%12===6)taiko(at,.36*gain,78,.15);
      if(drums&&k%12===11)taiko(at,.22*gain,96,-.2);
    }
  };
  // Bass on the beat and the accordion after it.
  const step=(from,root,fifth,chord,gain=1)=>{
    for(let k=0;k<4;k++) {
      low(from+k*B,k%2?fifth:root,.60*gain);
      squeeze(from+k*B+E,chord,E*.72,.095*gain);
      squeeze(from+k*B+2*E,chord,E*.62,.120*gain);
    }
  };

  // ---- Bars 0 to 3: night -------------------------------------------------------------------
  if(mine()) {
    const t=bar(scene("dawn").bar);
    pad(t+.1,["D2","A2","D3"],bar(4)-.2,.12,{attack:2.2,release:.5,bright:.5});
    people(t+bar(1),["D4","A4"],bar(1),.075,{attack:1.0});
    people(t+bar(2),["D4","Bb4"],bar(1),.085,{attack:.6});
    people(t+bar(3),["E4","A4","C#5"],bar(1)-.1,.10,{attack:.5,release:.25});
    pad(t+bar(2),["Bb2","F3"],bar(1),.12,{attack:.6});
    pad(t+bar(3),["A2","E3","C#4"],bar(1)-.1,.14,{attack:.4,release:.2});
    sing(t+B*1.5,line("A4:3 D5:2 E5:1 F5:6"),pluck(.28));
    sing(t+bar(1)+B*2,line("D5:2 E5:1 F5:1 E5:1 D5:1"),pluck(.28));
    sing(t+bar(2),line("Bb5:2 A5:1 G5:2 F5:1 G5:6"),pluck(.31));
    sing(t+bar(3),line("A5:2 G5:1 F5:2 E5:1 E5:2 F5:1 C#5:2 E5:1"),pluck(.36));
    for(const [k,n] of ["D6","A5","F6"].entries())play(s.bell(N(n)),t+bar(k)+(k?B*2:.5),.10,.5-k*.5,.7);
    taiko(t+bar(1)+B*2,.35,48);
    taiko(t+bar(2)+B*3,.40,48);
    play(s.riser(bar(1)+B),t+bar(3)-B,.34,0,.3);
    roll(t+bar(3),t+bar(4)-E/2,.34);
  }
  // ---- Bars 4 to 6: the name ----------------------------------------------------------------
  if(mine()) {
    const t=bar(scene("title").bar);
    crash(t,.72);
    play(s.cannon(3,{size:1.2}),t,.62,0,.35);
    sing(t,line("D5:5 A4:1 D5:3 E5:3 | F5:6 D5:3 F5:3 | G5:5 F5:1 E5:3 C5:3"),horns(.30,1));
    sing(t,line("D4:12 | D4:12 | E4:12"),horns(.15,.7,-.3));
    [["D3","A3","F4","A4"],["Bb2","F3","D4","F4"],["C3","G3","E4","G4"]].forEach((c,k)=>{pad(t+bar(k),c,bar(1)-.05,.15,{attack:.05,release:.3,bright:1.1});people(t+bar(k),c.slice(2),bar(1)-.05,.12,{attack:.12,release:.3})});
    ["D2","Bb1","C2"].forEach((n,k)=>{for(let j=0;j<4;j++)low(t+bar(k)+j*B,n,.62,.9);for(const [j,g] of [[0,.85],[3,.35],[5,.3],[6,.65],[9,.45],[10,.35],[11,.45]])taiko(t+bar(k)+j*E,g,j%6?74:54,j%2?.25:-.1)});
    for(let k=0;k<36;k++)jingle(t+k*E,k%3?.12:.24);
    sing(t,line("D6:1 A5:1 F5:1 A5:1 F5:1 D5:1 F5:1 A5:1 D6:1 A5:1 D6:1 E6:1 | F6:1 D6:1 Bb5:1 D6:1 Bb5:1 F5:1 Bb5:1 D6:1 F6:1 D6:1 F6:1 D6:1 | G6:1 E6:1 C6:1 E6:1 C6:1 G5:1 C6:1 E6:1 G6:1 E6:1 C6:1 G5:1"),pluck(.20,.35));
  }
  // ---- Bars 7 to 9: a region on every beat --------------------------------------------------
  if(mine()) {
    const t=bar(scene("pick").bar);
    ["D4","E4","F4","G4","A4","Bb4","C5","C#5"].forEach((n,k)=>{
      const at=t+k*B;
      play(mandolin(N(n)*2,1),at,.42,-.2,.3);
      play(mandolin(N(n),1.2),at,.42,.2,.3);
      bows(.16,{attack:.012,release:.12})(at,n,.14);
      taiko(at,.46+.03*k,k%2?72:60,k%2?.2:-.2);
      jingle(at+E,.14);jingle(at+2*E,.20);
      for(let j=0;j<3;j++)low(at+j*E,k<4?"D2":"A1",j?.28:.5,.3);
    });
    pad(t,["D3","A3"],bar(1),.10);
    pad(t+bar(1),["A2","E3","G3"],bar(1),.12);
    const home=t+bar(2);
    crash(home,.5);
    taiko(home,.9,52);taiko(home+B*2,.5,60);
    sing(home,line("D5:5 E5:1 F5:3 A5:3"),horns(.24,.8));
    pad(home,["D3","A3","F4"],bar(1)-.1,.15,{attack:.05});
    low(home,"D2",.7,1.2);
    play(s.whoosh(.9,.6),home+bar(1)-.54,.5,0,.2);
    roll(home+B*2,home+bar(1)-.02,.26);
  }
  // ---- Bars 10 to 12: from the sky to the street --------------------------------------------
  if(mine()) {
    const t=bar(scene("zoom").bar);
    taiko(t,.7,54);crash(t,.34);
    const chords=[["F3","C4","A4","F2"],["C3","G3","E4","C2"],["D3","A3","F4","D2"]];
    chords.forEach((c,k)=>{
      pad(t+bar(k),c.slice(0,3),bar(1)-.05,.13,{attack:.15,release:.3});
      for(let j=0;j<4;j++)low(t+bar(k)+j*B,c[3],.5);
      const [a,b,e]=c.map(N);
      for(let j=0;j<12;j++)play(mandolin([a*2,b*2,e*2,a*4,e*2,b*2][j%6],.7),t+bar(k)+j*E+human(),j%3?.17:.25,.3*Math.sin(j),.3);
      for(let j=0;j<12;j++)jingle(t+bar(k)+j*E,j%3?.10:.20,j%6===0?.6:0);
    });
    sing(t,line("A5:9 C6:3 | G5:6 E5:3 G5:3 | F5:6 A5:3"),bows(.13,{attack:.08}));
    play(s.whoosh(bar(2.4),.75,{from:140,top:1500,q:.9}),t+.2,.26,.1,.3);
    // The numbers count up.
    for(const [from,n] of [[B,18],[bar(1)+B*2,22]])for(let k=0;k<n;k++)play(once("click",s.click),t+from+.9*(1-(1-k/n)**.5),.10,-.4,.1);
    for(const [at,n] of [[B+.5,"C6"],[bar(1)+B*2+.6,"D6"]])play(s.bell(N(n)),t+at,.14,-.3,.5);
    roll(t+bar(2)+B*2,t+bar(3)-.02,.24);
  }
  // ---- Bars 13 to 20: the dance -------------------------------------------------------------
  const theme=line(`D5:2 A4:1 D5:2 E5:1 F5 E5 F5 G5:2 F5:1 | Bb5:2 A5:1 G5:2 F5:1 G5 A5 Bb5 G5:3 |
    E5:2 G5:1 C6:2 Bb5:1 A5 G5 F5 E5:2 G5:1 | F5:2 E5:1 C#5:2 E5:1 D5:6 |
    D5:2 F5:1 Bb5:2 A5:1 Bb5 A5 G5 F5:2 D5:1 | C5:2 F5:1 A5:2 G5:1 A5 G5 F5 E5:2 C5:1 |
    Bb4:2 D5:1 G5:2 F5:1 E5 F5 G5 A5:2 G5:1 | F5 E5 D5 E5:2 C#5:1 D5:6`);
  if(mine()) {
    const t=bar(scene("trade").bar);
    crash(t,.42);
    sing(t,theme,pluck(.52));
    sing(t,theme,(at,note,long)=>squeeze(at,[note],long*.9,.085));
    // The second time round another mandolin and the bows join in below.
    sing(t+bar(4),line(`Bb4:2 D5:1 F5:2 F5:1 G5 F5 D5 D5:2 Bb4:1 | A4:2 C5:1 F5:2 E5:1 F5 E5 C5 C5:2 A4:1 |
      G4:2 Bb4:1 D5:2 D5:1 C5 D5 E5 F5:2 E5:1 | D5 C#5 A4 C#5:2 A4:1 A4:6`),pluck(.34,.4));
    sing(t+bar(4),line("Bb4:12 | A4:12 | G4:9 A4:3 | A4:6 D5:6"),bows(.14,{attack:.1}));
    [["D2","A2",["A3","D4","F4"]],["G2","D2",["Bb3","D4","G4"]],["C2","G2",["G3","C4","E4"]],["A1","D2",["A3","C#4","E4"]],
      ["Bb1","F2",["Bb3","D4","F4"]],["F2","C2",["A3","C4","F4"]],["G2","D2",["Bb3","D4","G4"]],["A1","D2",["A3","C#4","E4"]]].forEach((c,k)=>step(t+bar(k),...c,1));
    dance(t,8,.95);
    pad(t+bar(4),["D3","Bb3"],bar(1),.08);pad(t+bar(5),["C3","A3"],bar(1),.08);pad(t+bar(6),["D3","G3"],bar(1),.09);pad(t+bar(7),["E3","A3"],bar(.5),.10);
    crash(t+bar(4),.24);
  }
  // ---- Bars 21 to 26: weather, darkness, the order to attack --------------------------------
  if(mine()) {
    const t=bar(scene("weather").bar);
    play(s.thunder(4.4),t-.05,.62,-.25,.4);
    play(s.thunder(3.6),t+bar(1)+B*1.5,.40,.4,.4);
    const plan=[["D2",["D3","A3","F4"]],["Bb1",["D3","Bb3","F4"]],["G1",["D3","G3","Bb3"]],["D2",["D3","A3","D4"]],["Eb2",["Eb3","G3","Bb3"]],["A1",["E3","A3","C#4"]]];
    plan.forEach(([root,chord],k)=>{
      const at=t+bar(k),grow=.7+.09*k;
      pad(at,chord,bar(1)-.04,.12*grow,{attack:.2,release:.25,bright:.8});
      // Short bows push on, louder on the first of every three.
      for(let j=0;j<12;j++) {
        const n=[0,0,1,0,0,2,0,0,1,2,1,0][j];
        bows(.17*grow*(j%3?.62:1),{attack:.008,release:.07,bright:1.25,voices:4})(at+j*E,chord[n],.09);
      }
      for(let j=0;j<4;j++)low(at+j*B,root,.52*grow,.6);
      for(const [j,g] of [[0,.8],[4,.3],[6,.55],[10,.35],[11,.4]])taiko(at+j*E,g*grow,j%6?80:52,j%4?.3:-.15);
      for(let j=0;j<12;j++)jingle(at+j*E,(j%3?.07:.15)*grow);
    });
    sing(t+bar(2),line("D5:6 Bb4:3 C5:3 | A4:12 | Bb4:6 G4:3 Bb4:3 | A4:3 E5:3 C#5:3 G5:3"),horns(.17,.55));
    sing(t,line("A5:12 | Bb5:12 | Bb5:6 G5:6 | A5:12 | G5:6 Bb5:6 | A5:6 C#6:6"),pluck(.17,.45));
    roll(t+bar(5),t+bar(6)-.02,.34);
    play(s.riser(bar(1)),t+bar(5),.26,0,.3);
  }
  // ---- Bars 27 to 30: mountains and sea -----------------------------------------------------
  if(mine()) {
    const t=bar(scene("war").bar);
    crash(t,.62);crash(t+bar(2),.42);
    sing(t,line("D5:3 A4:2 D5:1 F5:3 G5:3 | Bb5:5 A5:1 G5:3 D5:3 | E5:3 G5:2 A5:1 C6:3 Bb5:3 | A5:6 G5:3 E5:3"),horns(.27,1));
    sing(t,line("D6:2 A5:1 D6:2 E6:1 F6 E6 F6 G6:2 F6:1 | Bb5:2 A5:1 G5:2 F5:1 G5 A5 Bb5 G5:3 | E6:2 G5:1 C6:2 Bb5:1 A5 G5 F5 E5:2 G5:1 | A5 G5 F5 E5 D5 C#5 E5 F5 G5 A5 Bb5 C#6"),pluck(.28,.35));
    [["D2",["D3","A3","F4"]],["G1",["D3","Bb3","G4"]],["C2",["E3","C4","G4"]],["A1",["E3","C#4","A4"]]].forEach(([root,c],k)=>{
      const at=t+bar(k);
      pad(at,c,bar(1)-.04,.15,{attack:.05,release:.2,bright:1.15});
      people(at,c.slice(1),bar(1)-.04,.09,{attack:.1,release:.2});
      for(let j=0;j<12;j++)low(at+j*E,root,j%3?.26:.56,.32);
      for(const [j,g] of [[0,.95],[2,.4],[3,.6],[5,.4],[6,.85],[8,.4],[9,.6],[10,.45],[11,.55]])taiko(at+j*E,g*.85,j%6?j%3?88:70:52,j%2?.3:-.2);
      for(let j=0;j<12;j++)jingle(at+j*E,j%3?.12:.24);
    });
    for(const [k,at] of [0,B*2.67,bar(1)+B*1.33,bar(1)+B*3].entries())play(s.cannon(1.8,{size:1.1}),t+at,.26,k%2?.45:-.1,.35);
    // The guns of the ships, where the picture fires them.
    const sea=bar(scene("sea").bar),long=bar(scene("sea").bars);
    for(const [i,phase] of [.05,.42,.72].entries())for(let k=1;(k-phase)/.56<long;k++) {
      const at=(k-phase)/.56;
      play(s.cannon(2),sea+at,.34,-.25+i*.3,.4);
      play(s.cannon(1.6,{size:1.5}),sea+at+.625/.56,.17,.2,.5);
    }
  }
  // ---- Bars 31 to 34: friends, and nine ways ------------------------------------------------
  if(mine()) {
    const t=bar(scene("friends").bar);
    pad(t,["Bb2","F3","D4","A4"],bar(1),.12,{attack:.25});pad(t+bar(1),["F2","C3","A3","G4"],bar(1),.12,{attack:.25});
    people(t,["D4","F4"],bar(1),.10);people(t+bar(1),["C4","F4"],bar(1),.10);
    sing(t,line("D5:2 F5:1 Bb5:2 A5:1 A5:6 | C5:2 F5:1 A5:2 G5:1 G5:3 F5:3"),pluck(.46));
    ["Bb1","F2"].forEach((n,k)=>{low(t+bar(k),n,.55,1.4);low(t+bar(k)+B*2,n,.40,1)});
    taiko(t,.42,50);
    for(const [k,n] of ["F6","D6","C6","A5"].entries())play(s.bell(N(n)),t+B*(1+k*2),.07,k%2?.5:-.5,.7);
    const w=bar(scene("ways").bar);
    pad(w,["G2","D3","Bb3"],bar(1),.12,{attack:.2});pad(w+bar(1),["A2","E3","G3","C#4"],bar(1)-.05,.14,{attack:.2,release:.15});
    low(w,"G1",.5,1.4);low(w+B*2,"G1",.4,1);
    ["G4","A4","Bb4","D5","E5","F5","G5","A5","C#6"].forEach((n,i)=>{
      const at=w+B+i*B/2;
      play(mandolin(N(n),1.6),at,.46,-.5+(i%3)*.5,.35);
      play(s.bell(N(n)*2,1.6),at,.10,-.5+(i%3)*.5,.5);
      play(once("click",s.click),at,.12,0,.2);
      taiko(at,.22+.05*i,84-3*i,(i%2?.25:-.25));
    });
    for(let j=0;j<12;j++)low(w+bar(1)+j*E,"A1",.22+.03*j,.3);
    roll(w+bar(1),w+bar(2)-.02,.42);
    play(s.riser(bar(1.2)),w+bar(.8),.34,0,.3);
  }
  // ---- Bars 35 to 38: one region after the other --------------------------------------------
  if(mine()) {
    const t=bar(scene("unite").bar);
    crash(t,.55);play(s.cannon(2.4),t,.42,0,.3);
    const tune=line("D5:2 A4:1 D5:2 E5:1 F#5 E5 F#5 G5:2 A5:1 | B5:2 A5:1 G5:2 F#5:1 G5 A5 B5 D6:3 | C#6:2 B5:1 A5:2 G5:1 A5 B5 C#6 E6:2 C#6:1");
    sing(t,tune,pluck(.46));
    sing(t,line("D5:3 D5:2 E5:1 F#5:3 G5:2 A5:1 | B5:3 G5:3 G5:2 A5:1 B5:3 | C#6:3 A5:3 A5:2 B5:1 C#6:3"),horns(.25,1));
    sing(t,tune,bows(.12,{attack:.02,release:.1}));
    [["D2","A2",["A3","D4","F#4"]],["G2","D2",["B3","D4","G4"]],["A1","E2",["A3","C#4","E4"]]].forEach((c,k)=>{
      step(t+bar(k),...c,.9);
      pad(t+bar(k),c[2],bar(1)-.03,.12,{attack:.05,release:.15});
      people(t+bar(k),c[2].slice(1),bar(1)-.03,.09+.02*k,{attack:.1,release:.2});
    });
    dance(t,3,1.05);
    roll(t+bar(2),t+bar(3)-.02,.46);
    play(s.riser(bar(1.5)),t+bar(1.5),.36,0,.3);
    // Every region that joins rings a bell a little higher.
    const steps=["D5","E5","F#5","A5","B5","D6","E6","F#6","A6","B6"];
    FLIPS.forEach(([,at],i)=>{
      if(!i)return;
      const when=t+at/FPS,last=i===FLIPS.length-1,pan=Math.sin(i*2.4)*.5;
      play(s.bell(N(steps[Math.min(9,Math.floor(i/2))]),1.4),when,.11,pan,.4);
      play(s.firework(1.7),when,last?.34:.15,pan,.35);
    });
    // The last one.
    const all=t+bar(3);
    crash(all,.85);crash(all+.03,.4);
    play(s.cannon(3.4,{size:1.25}),all,.72,0,.4);
    sing(all,line("D6:9 A5:1 B5:1 C#6:1"),horns(.30,1.1));
    sing(all,line("F#5:12"),horns(.20,.9,-.3));
    pad(all,["D3","A3","D4","F#4","A4"],bar(1)-.1,.17,{attack:.03,release:.5,bright:1.25});
    people(all,["D4","F#4","A4","D5"],bar(1)-.1,.14,{attack:.06,release:.6});
    sing(all,line("D6:12"),pluck(.42));
    for(const [j,g] of [[0,1],[3,.5],[5,.4],[6,.8],[8,.4],[9,.7],[10,.6],[11,.7]])taiko(all+j*E,g,j%6?72:50,j%2?.3:-.2);
    for(let j=0;j<12;j++)jingle(all+j*E,j%3?.16:.30);
    for(let j=0;j<4;j++)low(all+j*B,"D2",.6,.9);
    for(let k=0;k<11;k++)play(s.firework(1.8),all+.35+k*.17+s.random()*.08,.10+.10*s.random(),s.random()*1.6-.8,.45);
  }
  // ---- Bars 39 to the end: the question -----------------------------------------------------
  if(mine()) {
    const t=bar(scene("question").bar),end=LENGTH/FPS;
    crash(t,.30);taiko(t,.8,46);
    pad(t,["G2","D3","B3","F#4"],bar(1),.13,{attack:.04,release:.9,bright:.7});
    people(t,["D4","F#4"],bar(1)-.1,.09,{attack:.2,release:.8});
    for(let k=0;k<9;k++)play(s.firework(1.8),t+.3+k*.42+s.random()*.1,.075*(1-k*.08),s.random()*1.6-.8,.6);
    sing(t+B*.6,line("D5:2 A4:1 D5:2 E5:1 F#5:4"),pluck(.46,-.1));
    pad(t+bar(1),["A2","E3","A3","D4"],bar(.5)-.05,.12,{attack:.2,release:.25,bright:.7});
    sing(t+bar(1),line("E5:2 F#5:1 E5:3"),pluck(.42,-.1));
    const home=t+bar(1.5);
    play(s.cannon(3.6,{size:1.4}),home,.50,0,.5);
    crash(home,.36);
    pad(home,["D2","A2","D3","F#3","A3"],end-home-1.6,.14,{attack:.05,release:1.5,bright:.8});
    people(home,["A3","D4","F#4","A4"],end-home-1.9,.12,{attack:.25,release:1.6});
    low(home,"D2",.65,2);
    sing(home,line("D5:2 A5:1 D6:3 A5:2 F#5:1 D5:9"),pluck(.44,-.1));
    for(const [k,n] of ["D6","F#6","A6"].entries())play(s.bell(N(n),3),home+B*(1+k),.09,.5-k*.5,.8);
  }

  // ---- Sounds of the picture ----------------------------------------------------------------
  if(mine())for(const q of SCENES) {
    if(q.sweep)play(s.whoosh(.62,.5,{from:300,top:4200}),q.from/FPS-.31,.42,0,.15);
    const take=TAKES.find(k=>k.name===q.name);
    for(const [at,,act] of take?.hand||[])if(act)play(once("click",s.click),(q.from+at)/FPS,.30,.25,.12);
  }

  return d.tracks;
}

// All sections together, in the hall, at the loudness that streaming services ask for.
export function mix(performances) {
  const d=s.desk(LENGTH/FPS);
  for(const tracks of performances)tracks.forEach((track,k)=>{const sum=d.tracks[k];for(let i=0;i<sum.length;i++)sum[i]+=track[i]});
  const sides=d.finish(-14),n=sides[0].length,fade=Math.round(1.1*s.RATE);
  for(const side of sides)for(let i=0;i<fade;i++)side[n-1-i]*=(i/fade)**1.5;
  return sides;
}

// The sections are played on several cores at once.
export async function compose(file,parts=4) {
  const {Worker}=await import("node:worker_threads"),{writeFileSync,mkdirSync}=await import("node:fs"),{dirname}=await import("node:path");
  const began=Date.now(),performances=await Promise.all(Array.from({length:parts},(_,part)=>new Promise((done,fail)=>{
    const w=new Worker(new URL(import.meta.url),{workerData:{part,parts}});
    w.on("message",done);
    w.on("error",fail);
  }))),sides=mix(performances),{loudness}=s.measure(sides);
  mkdirSync(dirname(file),{recursive:true});
  writeFileSync(file,s.wav(sides));
  console.log(`Music of ${(LENGTH/FPS).toFixed(1)} s at ${loudness.toFixed(1)} LUFS, made in ${((Date.now()-began)/1000).toFixed(0)} s`);
}

const {isMainThread,parentPort,workerData}=await import("node:worker_threads");
if(!isMainThread&&workerData?.parts)parentPort.postMessage(perform(workerData.part,workerData.parts));
else if(process.argv[1]?.endsWith("score.js")) {
  const {join,dirname}=await import("node:path"),{fileURLToPath}=await import("node:url");
  await compose(join(dirname(fileURLToPath(import.meta.url)),"..","work","music","score.wav"));
}
