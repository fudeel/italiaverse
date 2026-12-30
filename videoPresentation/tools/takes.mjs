// What is filmed in the real game: each take sets the scene, moves the camera and the pointer,
// and lets time run. Lengths are in bars of the music, as in film/cut.js.
import {campaign,market,welcome,P} from "./campaign.mjs";

// Camera places: [x, z] on the map, pixels per kilometre, bearing and elevation.
const smooth=u=>u<=0?0:u>=1?1:u*u*(3-2*u),mix=(a,b,k)=>a+(b-a)*k;
const glide=(a,b,ease=u=>u)=>u=>{
  const k=ease(u),at=n=>mix(a[n],b[n],k);
  return [at(0),at(1),Math.exp(mix(Math.log(a[2]),Math.log(b[2]),k)),at(3),at(4)];
};
// Falls towards the ground: most of the way in the middle, no jolt at either end.
const dive=u=>{const s=smooth(u);return .35*s+.65*smooth(s)};

// The number of the view of the troops.
const TROOPS=5;
// How many frames a long press takes, and how many each letter that is typed.
const HOLD=32,KEY=6;

export const TAKES=[
  {name:"zoom",bars:3,hide:"#minimap,#notes,#action",async set(c) {
    await welcome(c);
    await c.news();
    await c.send("mode:3");
    await c.send("key:Escape");
  },
  // From the whole country to the rooftops of Rome.
  look:u=>{
    const k=dive(Math.min(1,u*1.03)),[x,z,s,yaw,tilt]=glide([14,66,1.02,0,46],[2,11.5,23,-16,38])(k);
    // Aim at Rome early, so the city stays in the picture all the way down.
    const f=1-(1-k)**3;
    return [mix(14,-1,f),mix(66,12,f),s,yaw,tilt];
  }},
  {name:"economy",bars:2,hide:"#minimap",async set(c) {
    await market(c);
    await c.news();
    await c.send("mode:1");
    await c.send("home");
    await c.send("lens-goods:1");
    // Until 29 December 2026 only the page of the trade had a button to sell.
    if(!await c.spot('#panel [data-action="sell:1"]'))await c.send("economy_tab:1");
  },
  look:glide([-14,8,4.6,-10,43],[-12,4,5.1,-6,41]),
  minutes:()=>1,
  hand:[[0,[1250,700]],[46,'#panel [data-action="sell:1"],#panel [data-action="trade-side:2"]','click'],[88,'#panel form.post [name="qty"]','click','2000'],
    [134,'#panel form.post [name="price"]','click','1150'],[182,'#panel form.post button','click'],[250,[1330,760]]]},
  {name:"research",bars:2,hide:"#minimap,#notes,#action",css:"#overlay{padding-left:640px!important}",async set(c) {
    await c.send("mode:3");
    await c.send("home");
    await c.send("open:research");
  },
  look:glide([-10,0,4.2,0,42],[-6,2,4.6,6,42]),
  hand:[[0,[1130,930]],[40,'#overlay [data-action="study:naval_gunnery"]','click'],[88,'#overlay [data-action^="act:"]:last-of-type','click'],
    [142,'#overlay [data-action="study:weathercraft"]','click'],[190,'#overlay [data-action^="act:"]:last-of-type','click'],[250,[1560,900]]]},
  {name:"hearts",bars:2,hide:"#minimap,#notes,#action",async set(c) {
    await c.order({Edit:{target:P.TR,owner:9,population:5,troops:3,jobs:60,happiness:58,taxes:30,wealth:52,support:35,whole:false}});
    await c.news();
    await c.send("mode:0");
    await c.send("pick:"+P.TR);
  },
  look:glide([-2,-18,7.2,-8,42],[4,-30,8.4,2,40]),
  minutes:i=>i<62?0:i<150?4:2,
  hand:[[0,[1330,820]],[54,'#panel [data-action="order:aid"]','click'],[110,[1230,1010]]]},
  {name:"weather",bars:2,hide:"#minimap,#notes,#action",async set(c) {
    await welcome(c);
    await c.news();
    await c.send("mode:4");
    await c.send("key:Escape");
  },
  look:glide([-6,-60,2.02,-4,44],[26,8,2.25,5,42]),
  // Three hours of the campaign for every beat of the music, so the sky turns with it.
  minutes:i=>Math.floor((i+1)*180/32)-Math.floor(i*180/32)},
  {name:"sight",bars:2,hide:"#minimap,#notes,#action",async set(c) {
    // A column on its way through foreign land, given with the same orders as a player's.
    for(const step of ["mode:"+TROOPS,"soldiers:"+P.VT,"orders:pick:"+P.FI])await c.send(step);
    await c.send(await c.page.eval(`document.querySelector('#orders [data-action^="attack-now:"]').dataset.action`));
    await c.send("key:Enter");
    await c.settle();
    await c.send("key:Escape");
  },
  look:glide([-30,-52,6.4,-18,40],[-58,-104,6.0,-6,42]),
  minutes:()=>5},
  {name:"attack",bars:2,hide:"#minimap,#notes,#action",async set(c) {
    await c.send("mode:"+TROOPS);
    await c.send("key:Escape");
  },
  look:glide([44,-26,8.2,-12,40],[52,-30,9.2,-6,39]),
  minutes:i=>i<218?0:3,
  // The troops and the place they go to are held for half a second, the orders are clicked.
  hand:[[0,[700,860]],[26,'[data-action="soldiers:'+P.RI+'"]','hold'],[84,'#labels [data-action="pick:'+P.AQ+'"]','hold'],
    [146,'#orders [data-action^="attack-now:"]','click'],[208,'[data-action="launch"],[data-action="trespass"]','click'],[250,[1240,700]]]}
];

export async function record(crew,take,save,{frames=take.bars*128,every=1,only}={}) {
  const {page}=crew;
  // The clock stops before the scene is set, so the page draws nothing while it is not needed.
  await page.eval("__crew.freeze()");
  await campaign(crew);
  await crew.news();
  await crew.send("dismiss:all");
  await take.set(crew);
  await page.eval(`(()=>{let s=document.getElementById("crew-style");if(!s){s=document.createElement("style");s.id="crew-style";document.head.append(s)}
    s.textContent=${JSON.stringify("#comuni{display:none}#toast,#hint,#peek"+(take.hide?","+take.hide:"")+"{opacity:0!important}"+(take.css||""))}})()`);
  // Moves the camera of the game to a place by the same messages the mouse sends.
  await page.eval(`__crew.look=(x,z,zoom,yaw,tilt)=>{
    const stage=document.getElementById("stage"),atlas=document.getElementById("atlas"),w=stage.clientWidth,h=stage.clientHeight,{send}=__crew;
    const b=Number(stage.dataset.bearing),e=Math.asin(Number(stage.dataset.pitch))*180/Math.PI,turn=((yaw-b)%360+540)%360-180;
    if(Math.abs(turn)>1e-4||Math.abs(tilt-e)>1e-4)send("orbit",turn,tilt-e);
    let v=atlas.viewBox.baseVal;
    const f=zoom*v.width/w;
    if(Math.abs(f-1)>1e-6)send("pinch",w/2,h/2,f);
    v=atlas.viewBox.baseVal;
    const a=yaw*Math.PI/180,p=Math.sin(tilt*Math.PI/180),u=x*Math.cos(a)-z*Math.sin(a),q=(x*Math.sin(a)+z*Math.cos(a))*p,k=w/v.width;
    send("pan",(v.x+v.width/2-u)*k,(v.y+v.height/2-q)*k);
  }`);
  const place=take.look(0);
  await page.eval(`__crew.look(${place})`);
  // Let the light of the hour settle.
  for(let i=0;i<24;i++)await page.eval("__crew.tick(80)");
  await page.eval("__crew.tick(16.667)");
  const hand=take.hand||[];
  let spot=hand[0]?.[1]||[0,0],from=spot,to=spot,leg=0,pressed=-99;
  // For a quick look at single frames, the frames in between only move the clock.
  const busy=i=>!only||only.includes(i)||hand.some(([at,,act,text=""])=>at===i||act&&at===i-1||act==="hold"&&(at+HOLD===i||at+HOLD-1===i)||(i-at)%KEY===0&&i>at&&i<=at+text.length*KEY);
  let minutes=0,ticks=0;
  for(let i=0;i<frames;i++) {
    const u=i/(frames-1);
    minutes+=take.minutes?.(i)??0;
    ticks++;
    if(!busy(i))continue;
    if(minutes)await crew.news(minutes);
    minutes=0;
    await page.eval(`__crew.look(${take.look(u)})`);
    if(hand.length) {
      const next=hand[leg+1];
      if(next) {
        const [start,,last]=hand[leg],[end,goal,act,text]=next,travel=Math.min(end-start-(last==="hold"?HOLD:0),34);
        if(i>=end-travel&&i<=end) {
          // Follow the target, which may move with the map.
          const now=typeof goal==="string"?await crew.spot(goal):goal;
          if(!now)throw Error(take.name+": nothing to press at "+goal);
          to=now;
          const k=smooth((i-(end-travel))/travel),bow=Math.sin(Math.PI*k)*Math.min(40,Math.hypot(to[0]-from[0],to[1]-from[1])*.08);
          spot=[mix(from[0],to[0],k),mix(from[1],to[1],k)-bow];
          await crew.mouse("mouseMoved",...spot);
        }
        if(i===end) {
          if(act) {
            await crew.press(...spot);
            if(act!=="hold")await crew.lift(...spot);
            await crew.settle();
            pressed=i;
          }
          from=spot;
          leg++;
        }
      }
      for(const [at,,act,text=""] of hand) {
        if(act==="hold"&&i===at+HOLD){await crew.lift(...spot);await crew.settle()}
        const key=(i-at)/KEY;
        if(key>0&&key<=text.length&&Number.isInteger(key)) {
          if(key===1)await page.eval("document.activeElement.select()");
          await crew.write(text[key-1]);
        }
      }
      const show=Math.min(1,i/14)*Math.min(1,(frames-i)/14);
      await page.eval(`__crew.point(${spot},${show},${Math.min(1,(i-pressed)/22)*(i-pressed<22?1:0)})`);
    }
    await page.eval(`__crew.tick(${16.6667*ticks})`);
    ticks=0;
    if(only?only.includes(i):i%every===0)await save(i,await page.shot({format:"jpeg",quality:only?86:95}));
  }
}
