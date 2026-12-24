// The home page: seven scenes of one flight. Scrolling moves the camera from one to the next.
import {$,$$,esc,api,icon,logo,foot,money,calm} from "./kit.js";
import {SEATS} from "./regions.js";
import {raise} from "./stage.js";

const WAYS=[
  ["hands","Diplomacy","Eight friends and four trade pacts, at peace for five nights."],
  ["goods","Trade","Sell 2,000 goods abroad and trade with four partners."],
  ["star","Culture","Win over six governments and keep your people happy."],
  ["heart","Prosperity","Markets and fountains everywhere, work and joy for all."],
  ["flask","Science","Finish the three satellite projects in peace."],
  ["people","Coalition","Hold 126 points together with your allies."],
  ["swords","Dominance","Hold 106 points of land for three nights."],
  ["flag","Unification","Bring all 110 provinces under one flag."],
  ["trophy","World score","Lead the ranking on 1 January 2027."]
];
const body=document.body,scenes=$$(".scene"),names=["Italy","Regions","Economy","Army","Sea","Friends","Victory"];
let region=11,regions=[],provinces;

body.classList.add("ready");
$("h1").innerHTML=$$("h1 span").map((word,k)=>`<span aria-hidden="true">${[...word.textContent].map((c,i)=>`<i style="--i:${i+k*6}">${c}</i>`).join("")}</span>`).join("");
$$(".pick button").forEach((b,i)=>b.innerHTML=icon(i?"arrow":"back"));
$$("[data-play]").forEach(a=>a.innerHTML=icon("play")+a.textContent);
$("#rail").innerHTML=scenes.map((s,i)=>`<a href="#${s.id}" aria-label="${names[i]}"><span>${names[i]}</span></a>`).join("");

const world=raise($("#world"),{goal:0,region},message=>{
  if(message.provinces){provinces=message.provinces;show(region)}
  if("over" in message)hover(message.over,message.click);
  if(message.fail)$("#region-help").textContent="Flip through all twenty.";
});

function show(next) {
  region=(next+20)%20;
  const name=regions[region]||"Lazio";
  $("#region-name").textContent=name;
  $("#region-seat").textContent=SEATS[region]+(provinces?" · "+provinces[region]+(provinces[region]===1?" province":" provinces"):"");
  $("#region-play").innerHTML=icon("play")+"Play as "+esc(name);
  $("#region-play").href="/game/new?region="+region;
  world.send({region});
}
$$("[data-step]").forEach(b=>b.onclick=()=>show(region+Number(b.dataset.step)));

// Where the page stands between two scenes, from 0 to 6. A scene rests while its words do.
let scene=0,p=-1;
function follow() {
  const y=scrollY,h=innerHeight;
  let next=0;
  scenes.forEach((s,i)=>{
    const from=s.offsetTop,to=from+s.offsetHeight-h,last=scenes[i-1];
    if(y>=from)next=i;
    else if(last&&y>last.offsetTop+last.offsetHeight-h)next=i-1+(y-(last.offsetTop+last.offsetHeight-h))/(from-(last.offsetTop+last.offsetHeight-h));
  });
  if(next!==p) {
    p=next;
    world.send({goal:calm.matches?Math.round(p):p});
    scene=Math.round(p);
    body.dataset.scene=scene;
    scenes.forEach((s,i)=>s.classList.toggle("on",Math.abs(p-i)<.36));
    $$("#rail a").forEach((a,i)=>a.classList.toggle("on",i===scene));
  }
  body.classList.toggle("moved",y>40);
  const end=scenes.at(-1),bottom=end.offsetTop+end.offsetHeight;
  body.classList.toggle("past",y>bottom-innerHeight*.6);
  world.rest(y>bottom+20);
}
let waiting=false;
const later=()=>{if(!waiting){waiting=true;requestAnimationFrame(()=>{waiting=false;follow()})}};
addEventListener("scroll",later,{passive:true});
addEventListener("resize",later);
follow();

// The land answers the pointer in the chapter about regions.
const tip=$("#region-tip"),land=event=>scene===1&&!event.target.closest("a,button,input,.pick,#mast,#rail");
let spot=[0,0],asked=false;
addEventListener("pointermove",event=>{
  spot=[event.clientX,event.clientY];
  if(event.pointerType==="touch")return;
  world.send({aim:[event.clientX/innerWidth-.5,event.clientY/innerHeight-.5]});
  if(land(event)&&!asked){asked=true;requestAnimationFrame(()=>{asked=false;world.send({point:spot})})}
  else if(!land(event))hover(-1);
},{passive:true});
addEventListener("click",event=>{if(land(event))world.send({point:[event.clientX,event.clientY],click:true})});
function hover(over,click) {
  const on=scene===1&&over>=0;
  body.classList.toggle("over",on);
  tip.classList.toggle("on",on&&over!==region);
  if(on){tip.textContent=regions[over];tip.style.transform=`translate(${spot[0]}px,${spot[1]}px)`}
  if(click&&on)show(over);
}

function ways() {
  const root=$("#paths");
  root.innerHTML=WAYS.map(([k,name],i)=>`<button type="button" data-way="${i}" style="--i:${i}">${icon(k)}<span>${name}</span></button>`).join("");
  const pick=i=>{
    $$("button",root).forEach((b,k)=>b.classList.toggle("on",k===i));
    $("#path-text").textContent=WAYS[i][2];
  };
  let at=0,turn;
  const next=()=>{if(scene===6&&!document.hidden)pick(at=(at+1)%WAYS.length)};
  const hold=()=>{clearInterval(turn);if(!calm.matches)turn=setInterval(next,3200)};
  $$("button",root).forEach((b,i)=>{b.onclick=b.onmouseenter=()=>{pick(at=i);hold()}});
  pick(0);
  hold();
}
ways();

async function session() {
  const s=await api("session");
  regions=s.regions;
  show(region);
  const home=s.user?"/game":"/game/register";
  $("#mast").innerHTML=`${logo("/")}<nav><a href="#region">Regions</a><a href="#victory">Ways to win</a>${s.store?'<a href="#tokens">Tokens</a>':""}</nav>
    <div class="tools">${s.user?`<a class="gold small" href="/game">${icon("play")}My games</a>`:`<a class="plain" href="/game/login">Sign in</a><a class="gold small" href="/game/register">Play</a>`}</div>`;
  $$("[data-play]").forEach(a=>{a.href=home;if(s.user)a.innerHTML=icon("play")+"My games"});
  if(s.notice)$("#mast").insertAdjacentHTML("beforebegin",`<p class="banner">${icon("bell")}${esc(s.notice)}</p>`);
  $("#offers").innerHTML=s.packs.map(q=>`<a class="offer" href="/game/credits"><i class="gem">${icon("token")}</i><b>${q.coins}</b><span>tokens</span><small>${money(q.cents)}</small></a>`).join("");
  $("#tokens").hidden=!s.store;
  $("#foot").innerHTML=foot(s);
}
$("#mast").innerHTML=logo("/");
session().catch(()=>{});
