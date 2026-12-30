// The home page: seven scenes of one flight. Scrolling moves the camera from one to the next.
import {$,$$,t,esc,api,icon,logo,person,foot,tongue,message,money,number,count,noun,play,calm} from "./kit.js";
import {SEATS} from "./regions.js";
import {raise} from "./stage.js";
import {consent} from "./consent.js";

const WAYS=[
  ["hands",t("word.diplomacy"),t("home.eight_friends_four_trade")],
  ["goods",t("word.trade"),t("home.sell_2_000_goods")],
  ["star",t("home.culture"),t("home.win_over_six_governments")],
  ["heart",t("home.prosperity"),t("home.markets_fountains_everywhere_work")],
  ["flask",t("home.science"),t("home.finish_three_satellite_projects")],
  ["people",t("home.coalition"),t("home.hold_126_points_together")],
  ["swords",t("home.dominance"),t("home.hold_106_points_land")],
  ["flag",t("home.unification"),t("home.bring_all_110_provinces")],
  ["trophy",t("home.world_score"),t("home.lead_ranking_1_january")]
];
const body=document.body,scenes=$$(".scene"),names=[t("home.italy"),t("word.regions"),t("word.economy"),t("home.army"),t("home.sea"),t("home.friends"),t("word.victory")];
// `game` is the live game: the public one that new players join from this page. Null without one.
let region=11,regions=[],provinces,game=null,user=null;

body.classList.add("ready");
$("h1").innerHTML=$$("h1 span").map((word,k)=>`<span aria-hidden="true">${[...word.textContent].map((c,i)=>`<i style="--i:${i+k*6}">${c}</i>`).join("")}</span>`).join("");
$$(".pick button").forEach((b,i)=>b.innerHTML=icon(i?"arrow":"back"));
$$("[data-play]").forEach(a=>a.innerHTML=icon("play")+a.textContent);
$("#rail").innerHTML=scenes.map((s,i)=>`<a href="#${s.id}" aria-label="${names[i]}"><span>${names[i]}</span></a>`).join("");

const world=raise($("#world"),{goal:0,region},message=>{
  if(message.provinces){provinces=message.provinces;show(region)}
  if("over" in message)hover(message.over,message.click);
  if(message.fail)$("#region-help").textContent=t("home.flip");
});

const free=r=>!game||game.free.includes((r+40)%20);
function show(next) {
  region=game?.joined?game.region:(next+40)%20;
  const name=regions[region]||"Lazio";
  $("#region-name").textContent=name;
  $("#region-seat").textContent=SEATS[region]+(provinces?" · "+count("provinces",provinces[region]):"");
  world.send({region});
  if(game&&(game.joined||!game.free.length))return;
  $("#region-play").innerHTML=icon("play")+esc(t("home.play_as",name));
  // Whoever is not signed in finds the pick on My games afterwards. A player goes on into the live game.
  const pick=`?${game?`game=${game.id}&`:""}region=${region}`;
  $("#region-play").href=user?(game?"/game/join":"/game")+pick:"/game/register?next="+encodeURIComponent("/game"+pick);
}
$$("[data-step]").forEach(b=>b.onclick=()=>{
  const by=Number(b.dataset.step);
  let next=region+by;
  // Flip past the regions of other players.
  if(game?.free.length)while(!free(next))next+=by;
  show(next);
});
// The next page takes the region without another question, unless there has to be a sign-in first.
$("#region-play").onclick=()=>{if(user&&game?.free.length)sessionStorage.setItem("iv-seat",game.id+":"+region)};

// The live game: its name at the top, and its regions in the chapter with the map.
function offer() {
  const full=!game.free.length&&!game.joined,seats=t("word.of",number(game.players),count("players",game.places));
  const pill=game.pace?`<span class="pill live">${t("pages.live")}</span>`:`<span class="pill cool">${icon("pause")}${t("word.paused")}</span>`;
  $("#live").innerHTML=`${pill}<b>${esc(game.title)}</b><small>${seats}</small>`;
  $("#live").hidden=false;
  $("#region-help").innerHTML=game.joined?esc(t("home.you_play_in",regions[game.region],game.title)):
    `<b>${esc(game.title)}</b> · ${seats}<br>${full?t("pages.game_takes_no_more"):count("free_regions",game.free.length)}`;
  $("#pick").hidden=game.joined||full;
  if(game.joined)$("#region-title").textContent=t("home.your_region");
  if(game.joined||full) {
    $("#region-play").href=game.joined?play(game.id):user?"/game":"/game/register";
    $("#region-play").innerHTML=game.joined?icon("play")+t("home.keep_playing"):icon("globe")+t("home.other_games");
  }
  for(let i=0;i<20&&!full&&!game.joined&&!free(region);i++)region=(region+1)%20;
}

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
  if(on){tip.textContent=game?.joined||free(over)?regions[over]:t("pages.taken",regions[over]);tip.style.transform=`translate(${spot[0]}px,${spot[1]}px)`}
  if(click&&on&&!game?.joined)free(over)?show(over):message(t("pages.taken",regions[over]));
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
  const [s,live]=await Promise.all([api("session"),api("live").catch(()=>null)]);
  regions=s.regions;
  game=live;
  user=s.user;
  // Every Play leads to My games, with the sign-up on the way for new players.
  const home=user?"/game":"/game/register";
  $("#mast").innerHTML=`${logo("/")}<nav><a href="#region">${t("word.regions")}</a><a href="#victory">${t("pages.ways")}</a>${s.store?`<a href="#tokens">${t("word.store")}</a>`:""}</nav>
    <div class="tools">${user?`<a class="gold small" href="${home}">${icon("play")}${t("pages.my_games")}</a>`:`<a class="plain" href="/game/login">${t("pages.sign_in")}</a><a class="gold small" href="${home}">${t("word.play")}</a>`}</div>`;
  $$("[data-play]").forEach(a=>{a.href=home;if(user)a.innerHTML=icon("play")+t("pages.my_games")});
  if(game)offer();
  show(region);
  if(s.notice)$("#mast").insertAdjacentHTML("beforebegin",`<p class="banner">${icon("bell")}${esc(s.notice)}</p>`);
  $("#offers").innerHTML=s.packs.map(q=>`<a class="offer" href="/game/credits"><i class="gem">${icon("token")}</i><b>${number(q.coins)}</b><span>${noun("tokens",q.coins)}</span><small>${money(q.cents,q.currency)}</small></a>`).join("");
  $("#tokens").hidden=!s.store;
  $("#foot").innerHTML=foot(s);
  tongue($("#mast .tools"));
  if(user)$("#mast .tools").insertAdjacentHTML("beforeend",person(user));
}
$("#mast").innerHTML=logo("/");
session().catch(()=>{});
consent();
