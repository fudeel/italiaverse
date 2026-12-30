// The administration: players, games and what is inside them, the token store and the website.
import {$,$$,t,locale,esc,money,number,count,date,gameDate,gameTime,ago,dayLength,pacing,real,weatherSwitch,switcher,icon,crest,logo,message,ask,api,submit,actions,copy,input,button} from "/kit.js";
import {HUES} from "/regions.js";
import {draw} from "/atlas.js";
import {after,order} from "/admin/edit.js";

const main=$("#content"),call=(op,data={})=>api("admin",{op,...data});
let session,choices,visit=0;
main.innerHTML=`<div class="loading">${crest("wait")}</div>`;

const SECTIONS=[["overview","chart",t("manage.overview")],["players","people",t("word.players")],["games","flag",t("manage.games")],["store","token",t("manage.token_store")],["site","globe",t("manage.website")],["log","book",t("manage.activity")],["server","server",t("manage.server")]];
const PARTS=[["world","globe",t("manage.world")],["people","people",t("word.players")],["rules","gear",t("manage.clock_rules")],["news","bell",t("manage.news")]];
const dot=r=>`<i class="dot" style="background:${HUES[r]}"></i>`;
const region=r=>`<span class="seat">${dot(r)}${esc(session.regions[r])}</span>`;
const face=(name,hue="#a5c9d2",online=false)=>`<span class="face ${online?"on":""}" style="--hue:${hue}">${esc([...name][0]?.toUpperCase()||"?")}</span>`;
const regions=(picked,allowed)=>session.regions.map((name,i)=>!allowed||allowed.includes(i)?`<option value="${i}" ${i===picked?"selected":""}>${esc(name)}</option>`:"").join("");
const tabs=(list,on,name)=>`<div class="tabs" role="group" aria-label="${name}">${list.map(([id,label])=>`<button class="${id===on?"on":""}" aria-pressed="${id===on}" data-tab="${id}">${label}</button>`).join("")}</div>`;
const state=g=>g.closed?`<span class="pill hot">${t("pages.closed")}</span>`:g.finished?`<span class="pill warm">${t("pages.finished")}</span>`:g.pace===0?`<span class="pill cool">${t("word.paused")}</span>`:`<span class="pill live">${g.pace>1?g.pace+"×":t("pages.running")}</span>`;
const star=`<span class="pill warm">${icon("star")}${t("manage.live_game")}</span>`;
const seen=ms=>ago(ms/1000);
const size=n=>n>=1e6?number((n/1e6).toFixed(1))+" MB":Math.ceil(n/1e3)+" KB";
const dayName=n=>n?pacing(n):t("word.paused");
const RULES=[["revenue_pct",t("manage.income"),"%",0,1000],["travel_pct",t("manage.travel_time"),"%",0,1000],["defense_pct",t("word.defense"),"%",0,500],["influence_daily",t("manage.influence_day"),"",0,10000],["joins_at",t("manage.reputation_win_province"),"%",1,100]];
const ruleFields=(rules,prefix="")=>RULES.map(([key,name,unit,min,max])=>input(unit?t("manage.percent",name):name,prefix+key,"number",`min="${min}" max="${max}" value="${rules[key]}"`)).join("");
// What every player sees about a public game, and how many can join.
const listing=l=>`<label>${t("manage.description_shown_every_player")}<textarea name="about" maxlength="200" placeholder="${t("manage.optional")}">${esc(l.about)}</textarea></label>
  <div class="fields wide">${input(t("manage.players_at_most"),"places","number",`min="1" max="20" value="${l.places}"`)}</div>
  <label class="switch"><span>${t("manage.players_can_spend_tokens")}</span><input type="checkbox" name="boosts" ${l.boosts?"checked":""}></label>
  <label class="switch"><span>${t("manage.new_players_can_join")}</span><input type="checkbox" name="joining" ${l.joining?"checked":""}></label>`;
const listed=d=>({about:d.about,places:+d.places,boosts:!!d.boosts,joining:!!d.joining});

function page(title,html,{lead="",controls="",back}={}) {
  document.title=t("manage.title",title);
  // A page that only shows new values does not come in again.
  const still=main.dataset.page===location.hash;
  main.dataset.page=location.hash;
  main.innerHTML=`<section class="page ${still?"still":""}"><div class="page-heading"><div>${back?`<a class="crumb" href="#${back[0]}">${icon("back")}${back[1]}</a>`:""}<h1>${esc(title)}</h1>${lead?`<p>${lead}</p>`:""}</div><div class="line">${controls}</div></div>${session.first_password&&here()!=="server"?`<p class="alarm">${icon("lock")}<span><b>${t("manage.administrator_still_has_first")}</b> ${t("manage.anyone_who_opens_page")}</span><a class="danger small" href="#server">${t("manage.change_now")}</a></p>`:""}${session.identified||here()==="site"?"":`<p class="alarm">${icon("user")}<span><b>${t("manage.operator_missing")}</b> ${t("manage.operator_missing_why")}</span><a class="danger small" href="#site">${t("manage.operator_add")}</a></p>`}${html}</section>`;
}
const here=()=>location.hash.slice(1).split("/")[0];
const log=(list,here="")=>list.length?`<ul class="log">${list.map(x=>`<li><small title="${new Date(x.at).toLocaleString(locale)}">${ago(x.at/1000)}</small><div>${esc(x.detail)}
  <small>${esc(x.actor)}${x.user&&here!==x.user?" · "+(x.name?`<a href="#player/${x.user}">${esc(x.name)}</a>`:t("manage.former_player")):""}${x.game&&x.title&&here!==x.game?` · <a href="#game/${x.game}">${esc(x.title)}</a>`:""}</small></div></li>`).join("")}</ul>`:`<p>${t("pages.nothing_yet")}</p>`;

/* Overview */
// Thirty days as columns, one series to a chart. The table under it holds the same numbers.
function chart(title,values,today,ink,show,least=1) {
  const top=Math.max(...values,least),unit=10**Math.floor(Math.log10(top)),max=[1,2,5,10].map(k=>k*unit).find(v=>v>=top),day=i=>date((today-29+i)*86400);
  const half=show(max/2),fits=Number.isInteger(max/2)||max>=100;
  return `<section class="card"><div class="head"><h2>${title}</h2><small>${t("manage.last_30_days")}</small></div><div class="chart" style="--ink:${ink};--axis:${Math.max(26,show(max).length*8+12)}px"><div class="axis"><span style="top:0">${show(max)}</span>${fits?`<span style="top:50%">${half}</span>`:""}<span style="top:100%">${show(0)}</span></div>
    <div class="plot">${values.map((v,i)=>`<button type="button" data-day="${i}" aria-label="${day(i)}: ${show(v)}"><i style="--v:${v/max*100};--i:${i}"></i></button>`).join("")}</div>
    <div class="days"><span>${day(0)}</span><span>${t("manage.today")}</span></div><div class="tag"></div></div>
    <details><summary>${icon("arrow")}${t("manage.numbers")}</summary><div class="numbers"><table>${values.map((v,i)=>[day(i),v]).filter(([,v])=>v).reverse().map(([d,v])=>`<tr><td>${d}</td><td class="num">${show(v)}</td></tr>`).join("")||`<tr><td>${t("manage.no_days_above_zero")}</td></tr>`}</table></div></details></section>`;
}
function hover() {
  $$(".chart").forEach(box=>{
    const tag=$(".tag",box);
    $$("[data-day]",box).forEach(b=>{
      b.onpointerenter=b.onfocus=()=>{
        const [day,value]=b.getAttribute("aria-label").split(": "),r=b.getBoundingClientRect(),q=box.getBoundingClientRect();
        tag.innerHTML=`<b>${value}</b>${day}`;
        tag.style.display="block";
        tag.style.left=Math.max(tag.offsetWidth/2,Math.min(q.width-tag.offsetWidth/2,r.left+r.width/2-q.left))+"px";
        tag.style.top=Math.max(6,150*(1-parseFloat(b.firstChild.style.getPropertyValue("--v"))/100)-10)+"px";
      };
      b.onpointerleave=b.onblur=()=>tag.style.display="none";
    });
  });
}
async function overview() {
  const [o,live]=await Promise.all([call("overview"),api("live")]),mode={live:"",test:t("manage.stripe_test_mode"),local:t("manage.test_store_no_real"),disabled:t("manage.payments_off")}[session.mode];
  const tile=(label,value,more,go)=>`<${go?`a href="#${go}"`:"div"} class="tile"><span>${label}</span><b>${value}</b><small>${more}</small></${go?"a":"div"}>`;
  page(t("manage.overview"),`<section class="card row front">${icon("star")}<div class="grow"><b>${live?esc(live.title):t("manage.no_live_game")}</b><small>${live?`${t("manage.live_game")} · ${t("word.of",number(live.players),count("players",live.places))} · ${gameDate(live.minute)}`:t("manage.no_live_why")}</small></div><a class="${live?"ghost":"gold"} small" href="${live?"#game/"+live.id:"#games"}">${live?t("word.open"):t("manage.choose")}</a></section><div class="tiles">
    ${tile(t("manage.online_now"),number(o.online),t("manage.today_active",number(o.active)),"players")}${tile(t("word.players"),number(o.players),t("manage.new_this_week",number(o.joined)),"players")}
    ${tile(t("manage.running_games"),number(o.games),t("manage.finished",number(o.finished)),"games")}${tile(t("manage.sales"),money(o.cents,o.currency),count("orders",o.orders),"store")}
    ${tile(t("manage.tokens_sold"),number(o.sold),t("manage.spent",number(o.spent)),"store")}${tile(t("manage.tokens_wallets"),number(o.held),mode||t("manage.ready_spend"),"players")}</div>
    <div class="grid">${chart(t("manage.sales"),o.sales,o.today,"#c58617",v=>money(v,o.currency,v%100?2:0),1000)}${chart(t("manage.new_players"),o.signups,o.today,"#1c9fb3",v=>number(v))}</div>
    <br><section class="card"><div class="head"><h2>${t("manage.latest_changes")}</h2><a class="link" href="#log">${t("manage.see_all")}</a></div>${log(o.log)}</section>`);
  hover();
  if(!live)$(".front a").onclick=()=>{list.games.filter="public"};
}

/* Players */
let list={players:{search:"",filter:"",page:0},games:{search:"",filter:"",page:0}};
async function table(kind,filters,row,head) {
  const q=list[kind],turn=++visit;
  const load=async()=>{
    const now=++visit,data=await call(kind==="players"?"users":"games",q),rows=data[kind==="players"?"users":"games"];
    if(now!==visit||!$("#rows"))return;
    $("#rows").innerHTML=rows.length?`<div class="scroll"><table><thead><tr>${head.map(([name,k])=>`<th class="${k||""}">${name}</th>`).join("")}</tr></thead><tbody>${rows.map(row).join("")}</tbody></table></div>
      <div class="pages"><small>${kind==="players"?count("players",data.total):count("games",data.total)}</small><div class="line">${q.page?`<button class="ghost small" data-page="-1">${icon("back")}${t("word.back")}</button>`:""}${(q.page+1)*data.size<data.total?`<button class="ghost small" data-page="1">${t("word.more")}${icon("arrow")}</button>`:""}</div></div>`:
      `<p class="empty">${kind==="players"?t("manage.no_player_matches"):t("manage.no_game_matches")}</p>`;
    $$("[data-go]").forEach(tr=>tr.onclick=e=>{if(!e.target.closest("a"))location.hash=tr.dataset.go});
    actions("[data-page]",({page:by})=>{q.page+=+by;return load()});
  };
  page(kind==="players"?t("word.players"):t("manage.games"),`<div class="finder"><label><span class="hush">${t("manage.search")}</span>${icon("search")}<input id="search" type="search" placeholder="${kind==="players"?t("manage.name_or_email"):t("manage.game_or_host")}" value="${esc(q.search)}"></label>${tabs(filters,q.filter,t("manage.filter"))}</div><section class="card" id="rows"></section>`,
    {controls:kind==="players"?`<button class="gold small" id="new">${icon("add")}${t("manage.new_player")}</button>`:`<a class="gold small" href="#publish">${icon("add")}${t("manage.new_public_game")}</a>`});
  let wait;
  $("#search").oninput=e=>{clearTimeout(wait);wait=setTimeout(()=>{q.search=e.target.value;q.page=0;load().catch(e=>message(e.message))},220)};
  actions("[data-tab]",({tab},b)=>{
    q.filter=tab;
    q.page=0;
    $$("[data-tab]").forEach(x=>{x.classList.toggle("on",x===b);x.setAttribute("aria-pressed",x===b)});
    return load();
  });
  if(turn!==visit)return;
  await load();
}
async function players() {
  await table("players",[["",t("manage.all")],["buyers",t("manage.buyers")],["admins",t("manage.administrators")],["suspended",t("manage.suspended")]],u=>`<tr data-go="player/${u.id}"><td><a class="who" href="#player/${u.id}">${face(u.name,undefined,Date.now()-u.seen<60000)}<div><b>${esc(u.name)}</b><small>${esc(u.email)}</small></div></a></td>
    <td>${u.admin?`<span class="pill warm">${t("manage.administrator")}</span> `:""}${u.suspended?`<span class="pill hot">${t("manage.suspended")}</span>`:""}</td><td class="num">${number(u.tokens)}</td><td class="num">${u.games}</td><td>${seen(u.seen)}</td><td>${date(u.created)}</td></tr>`,
    [[t("word.player")],[""],[t("word.tokens"),"num"],[t("manage.games"),"num"],[t("manage.last_played")],[t("manage.joined_2")]]);
  actions("#new",async()=>{
    const answer=await ask(t("manage.new_player"),t("manage.they_can_change_password"),t("manage.create"),{fields:input(t("pages.player_name"),"name","text",'maxlength="20"')+input(t("pages.email"),"email","email")+input(t("pages.password"),"password","text",`minlength="12" autocomplete="off" placeholder="${t("pages.at_least_12")}"`)});
    if(answer)location.hash="player/"+(await call("register",answer)).user;
  });
}
async function player(id) {
  const u=await call("user",{user:id}),w=u.wallet;
  const entry=e=>`<div class="row"><div class="grow"><b>${esc(e.description)}</b><small>${date(e.created)}${e.campaign?" · "+esc(e.campaign):""}${e.cents?" · "+money(e.cents,e.currency):""}</small></div>${e.refunded?`<span class="pill hot">${t("pages.refunded")}</span>`:e.purchase&&e.amount>0&&e.cents?`<button class="plain" data-refund="${e.purchase}">${t("manage.refund")}</button>`:""}<b class="${e.amount>0?"gain":""}">${e.amount>0?"+":""}${number(e.amount)}</b></div>`;
  page(u.name,`<div class="duo"><div class="stack">
    <section class="card"><div class="head"><h2>${t("word.tokens")}</h2><div class="big-number" style="font-size:2.2rem">${icon("token")}${number(w.balance)}</div></div>
      <form id="tokens"><div class="fields wide"><label>${t("manage.give_or_take")}<input name="amount" type="number" required placeholder="${t("manage.100_or_100_take")}" min="-1000000" max="1000000"></label><label>${t("manage.reason_shown_player")}<input name="reason" maxlength="80" placeholder="${t("manage.optional")}"></label></div>${button(t("manage.change_balance"))}</form>
      <div class="rows">${w.entries.map(entry).join("")}</div></section>
    <section class="card"><div class="head"><h2>${t("manage.games")}</h2><button class="ghost small" id="create">${icon("add")}${t("manage.new_game")}</button></div><div class="rows">${u.games.map(g=>`<a class="row" href="#game/${g.id}"><div class="grow"><b>${esc(g.title)}</b><small>${gameTime(g.minute)}${g.host?" · "+t("manage.host"):""}</small></div>${region(g.region)}${g.closed||g.finished?state(g):""}</a>`).join("")||`<p>${t("manage.no_games")}</p>`}</div></section>
  </div><div class="stack">
    <section class="card"><h2>${t("pages.profile")}</h2><form id="profile">${input(t("pages.player_name"),"name","text",`maxlength="20" value="${esc(u.name)}"`)}${input(t("pages.email"),"email","email",`value="${esc(u.email)}"`)}${button(t("word.save"),"ghost")}</form></section>
    <section class="card"><h2>${t("manage.access")}</h2><div class="stack"><small>${t("manage.joined",date(u.created))} · ${t("manage.signed_in_on",count("devices",u.sessions))}${u.recovery?" · "+t("manage.has_recovery"):""}${u.google?" · "+t("manage.signs_in_google"):""}${u.uid?`<br>${t("manage.firebase_user",`<code>${esc(u.uid)}</code>`)}`:""}</small><div class="line">
      <button class="ghost small" data-op="recovery">${t("pages.recovery_code")}</button><button class="ghost small" data-op="logout">${t("manage.sign_out_everywhere")}</button>
      <button class="ghost small" data-op="${u.admin?"demote":"promote"}">${u.admin?t("manage.remove_as_administrator"):t("manage.make_administrator")}</button>
      <button class="${u.suspended?"ghost":"danger"} small" data-op="${u.suspended?"resume":"suspend"}">${u.suspended?t("manage.allow_again"):t("manage.suspend")}</button><button class="danger small" data-op="erase">${t("manage.delete_account")}</button></div></div></section>
    <section class="card"><h2>${t("manage.changes")}</h2>${log(u.log,id)}</section></div></div>`,
    {back:["players",t("word.players")],lead:`${esc(u.email)} ${u.firebase&&u.email.includes("@")?`<span class="pill ${u.verified?"live":""}">${u.verified?t("manage.email_verified"):t("manage.email_not_verified")}</span> `:""}${u.admin?`<span class="pill warm">${t("manage.administrator")}</span>`:""} ${u.suspended?`<span class="pill hot">${t("manage.suspended")}</span>`:""}`});
  submit("#tokens",async d=>{await call("tokens",{user:id,amount:Math.trunc(+d.amount),reason:d.reason});await player(id);message(t("manage.balance_changed"))});
  submit("#profile",async d=>{await call("profile",{user:id,...d});await player(id);message(t("pages.profile_saved"))});
  actions("[data-refund]",async({refund})=>{
    if(!await ask(t("manage.refund_purchase"),session.mode==="local"?t("manage.tokens_leave_wallet"):t("manage.stripe_returns_money_tokens"),t("manage.refund"),{danger:true}))return;
    await call("refund",{purchase:refund});
    await player(id);
    message(t("manage.refunded"));
  });
  actions("#create",async()=>{
    const answer=await ask(t("manage.new_game_for",u.name),"",t("manage.create"),{fields:input(t("word.name"),"title","text",`maxlength="48" value="${t("pages.italian_republic")}"`)+`<label>${t("word.region")}<select name="region">${regions(11)}</select></label><label class="switch">${t("manage.invite_code")}<input type="checkbox" name="shared"></label>`});
    if(answer)location.hash="game/"+(await call("create",{user:id,title:answer.title,region:+answer.region,shared:!!answer.shared})).id;
  });
  const sure={logout:[t("manage.sign_out_every_device"),t("manage.they_can_sign_again"),t("pages.sign_out")],recovery:[t("manage.make_recovery_code"),t("manage.code_they_saved_before"),t("manage.make_code")],
    promote:[t("manage.promote_ask",u.name),t("manage.they_can_change_everything"),t("manage.make_administrator")],demote:[t("manage.demote_ask",u.name),"",t("word.remove")],
    suspend:[t("manage.suspend_ask",u.name),t("manage.they_signed_out_cannot"),t("manage.suspend"),true],resume:[t("manage.resume_ask",u.name),"",t("manage.allow")],erase:[t("manage.delete_account_2"),t("manage.name_email_seats_go"),t("word.delete"),true]};
  actions("[data-op]",async({op})=>{
    const [title,text,ok,danger]=sure[op];
    if(!await ask(title,text,ok,{danger}))return;
    const {code}=await call(op,{user:id});
    if(op==="erase")return location.hash="players";
    await player(id);
    if(code&&await ask(t("pages.recovery_code"),t("manage.code_private",code),t("manage.copy")))await copy(code,t("pages.copied"));
  });
}

/* Games */
async function games() {
  await table("games",[["",t("manage.games_all")],["public",t("manage.games_public")],["live",t("manage.games_running")],["shared",t("manage.games_shared")],["finished",t("manage.games_finished")],["closed",t("manage.games_closed")]],g=>`<tr data-go="game/${g.id}"><td><a href="#game/${g.id}"><b>${esc(g.title)}</b></a></td><td>${state(g)} ${g.public?`<span class="pill warm">${t("pages.public")}</span>`:""} ${g.live?star:""}</td><td>${g.public?t("word.administration"):`<a class="link" href="#player/${g.owner}">${esc(g.host)}</a>`}</td><td class="num">${g.public?t("word.of",g.players,g.places):g.players}</td><td>${gameTime(g.minute)}</td><td>${seen(g.seen)}</td></tr>`,
    [[t("manage.game")],[""],[t("manage.host_column")],[t("word.players"),"num"],[t("manage.date_game")],[t("manage.last_played")]]);
}
/* A new public game */
async function publish() {
  const s=choices.setup,first=!await api("live"),num=(name,key,value,min,max)=>input(name,key,"number",`min="${min}" max="${max}" value="${value}"`);
  page(t("manage.new_public_game"),`<form id="publish"><div class="grid">
    <section class="card"><h2>${t("manage.game_2")}</h2><div class="stack">${input(t("word.name"),"title","text",`maxlength="48" placeholder="${t("manage.every_player_sees")}"`)}
      <label>${t("manage.speed")}<select name="pace">${choices.paces.map(n=>`<option value="${n}" ${n===1?"selected":""}>${n===1?t("manage.pace_normal",dayName(n)):n?dayName(n):t("manage.paused_until_you_start")}</option>`).join("")}</select></label>
      ${weatherSwitch(false,false)}
      ${listing({about:"",places:20,boosts:true,joining:true})}
      ${num(t("pages.peace_days"),"peace",s.peace,0,365)}<small>${t("pages.peace_why")}</small>
      <label class="switch"><span>${t("manage.live_game")}<small>${t("manage.live_why")}</small></span><input type="checkbox" name="live" ${first?"checked":""}></label></div></section>
    <section class="card"><h2>${t("manage.every_region_starts")}</h2><div class="stack">
      <fieldset><legend>${t("manage.treasury")}</legend><div class="fields">${num(t("word.gold"),"gold",s.gold,0,1e9)}${num(t("word.influence"),"power",s.power,0,1e9)}${num(t("word.tokens"),"tokens",s.tokens,0,1e6)}</div></fieldset>
      <fieldset><legend>${t("manage.goods_every_town")}</legend><div class="fields">${choices.goods.slice(0,3).map((name,i)=>num(name,"goods."+i,s.goods[i],0,9999)).join("")}</div></fieldset>
      <fieldset><legend>${t("manage.goods_region")}</legend><div class="fields">${choices.goods.slice(3).map((name,i)=>num(name,"goods."+(i+3),s.goods[i+3],0,1e6)).join("")}</div></fieldset>
      <fieldset><legend>${t("manage.people")}</legend><div class="fields">${choices.units.slice(0,3).map((name,i)=>num(name,"army."+i,s.army[i],0,500)).join("")}${num(t("word.workers"),"workers",s.workers,1,24)}</div></fieldset></div></section>
    <section class="card"><h2>${t("word.rules")}</h2><div class="stack"><div class="fields wide">${ruleFields(s.rules,"rules.")}</div>
      <fieldset><legend>${t("word.victory")}</legend><div class="fields wide"><label>${t("manage.how_win")}<select name="focus"><option value="">${t("manage.any_nine_ways")}</option>${choices.goals.map(p=>`<option value="${p.id}">${esc(p.name)}</option>`).join("")}</select></label>
        ${num(t("manage.days_until_best_score"),"season",s.season,7,3650)}</div><small>${t("manage.uniting_italy_always_wins")}</small></fieldset></div></section></div>
    <div class="save"><small>${t("manage.players_find_their_page")}</small>${button(t("manage.open_game"))}</div></form>`,{back:["games",t("manage.games")]});
  $("[name=pace]").onchange=e=>{const box=$("[name=weather]");box.disabled=!real(e.target.value);if(box.disabled)box.checked=false};
  submit("#publish",async d=>{
    const n=key=>Math.trunc(+d[key]),list=(key,size)=>Array.from({length:size},(_,i)=>n(key+"."+i));
    const setup={gold:n("gold"),power:n("power"),tokens:n("tokens"),goods:list("goods",8),army:list("army",3),workers:n("workers"),
      rules:Object.fromEntries(RULES.map(([key])=>[key,n("rules."+key)])),focus:d.focus||null,season:n("season"),peace:n("peace")};
    const {id}=await call("publish",{title:d.title,pace:+d.pace,weather:!!d.weather,live:!!d.live,...listed(d),setup});
    location.hash="game/"+id;
    message(t("manage.game_open_every_player"));
  });
}
let open={id:"",kind:"region",at:11};
async function game(id,part="world") {
  const g=await call("game",{id}),over=g.finished||g.closed;
  if(open.id!==id)open={id,kind:"region",at:g.players[0]?.region??11};
  const again=async done=>{await game(id,part);if(done)message(done)};
  const change=async(op,data={},done)=>{await call(op,{id,...data});await again(done)};
  page(g.title,`<div class="finder">${`<div class="tabs">${PARTS.map(([key,k,name])=>`<a class="${key===part?"on":""}" ${key===part?'aria-current="page"':""} href="#game/${id}/${key}">${icon(k)}${name}</a>`).join("")}</div>`}</div>
    ${g.result?`<p class="note">${esc(g.result)}</p><br>`:""}<div id="part"></div>`,{back:["games",t("manage.games")],lead:`${state(g)} ${g.listing?`<span class="pill warm">${t("pages.public")}</span> `:""}${g.live?star+" ":""}<span id="clock">${gameTime(g.minute)}</span> · ${count("players",g.players.length)}`,
    controls:`${g.listing&&!over?`<button class="${g.live?"ghost":"gold"} small" id="live" title="${t("manage.live_why")}">${icon("star")}${g.live?t("manage.end_live"):t("manage.make_live")}</button>`:""}<button class="ghost small" id="rename">${t("pages.rename")}</button><button class="${g.closed?"gold":"ghost"} small" id="close">${g.closed?t("pages.reopen"):t("word.close")}</button><button class="danger small" id="discard">${t("word.delete")}</button>`});
  actions("#live",()=>change("live",{on:!g.live},g.live?t("manage.off_home"):t("manage.now_live")));
  actions("#rename",async()=>{const d=await ask(t("pages.rename_game"),"",t("word.save"),{fields:input(t("word.name"),"title","text",`maxlength="48" value="${esc(g.title)}"`)});if(d)await change("rename",d)});
  actions("#close",async()=>{if(g.closed||await ask(t("pages.close_game"),t("manage.nobody_can_play_until"),t("word.close")))await change(g.closed?"reopen":"close")});
  actions("#discard",async()=>{if(await ask(t("pages.delete_game"),t("pages.disappears_for_all"),t("word.delete"),{danger:true})){await call("discard",{id});location.hash="games"}});
  const root=$("#part");
  const player=r=>g.players.find(p=>p.region===r);
  if(part==="people") {
    root.innerHTML=`<div class="duo"><section class="card"><h2>${t("word.players")}</h2><div class="rows">${g.players.map(p=>`<div class="row">${face(p.name,HUES[p.region],p.online)}<div class="grow"><a href="#player/${p.id}"><b>${esc(p.name)}</b></a><small>${p.host?t("manage.host_online",p.online?t("pages.online"):seen(p.seen)):p.online?t("pages.online"):seen(p.seen)}</small></div>
      ${over?region(p.region):`<label><span class="hush">${esc(t("manage.region_of",p.name))}</span><select data-move="${p.id}">${regions(p.region,[p.region,...g.free])}</select></label>${p.host?"":`<div class="line">${g.listing?"":`<button class="plain" data-host="${p.id}" title="${t("pages.make_host")}" aria-label="${esc(t("manage.make_host",p.name))}">${icon("crown")}</button>`}<button class="plain" data-remove="${p.id}" title="${t("word.remove")}" aria-label="${esc(t("manage.remove",p.name))}">${icon("close")}</button></div>`}`}</div>`).join("")||`<p>${t("manage.nobody_has_joined_yet")}</p>`}</div></section>
      <div class="stack">${over?"":`<section class="card"><h2>${t("manage.add_player")}</h2><form id="add"><label>${t("manage.name_or_email")}<input name="who" list="found" required autocomplete="off"></label><datalist id="found"></datalist><label>${t("word.region")}<select name="region">${regions(-1,g.free)}</select></label>${button(t("word.add"))}</form></section>
      ${g.listing?"":`<section class="card"><h2>${t("pages.invite_code")}</h2>${g.invite?`<div class="stack"><div class="code"><code>${esc(g.invite)}</code><button class="plain" id="copy" aria-label="${t("manage.copy_link")}">${icon("copy")}</button></div><div class="line"><button class="ghost small" id="code">${t("pages.new_code")}</button><button class="plain" id="revoke">${t("pages.turn_off")}</button></div></div>`:`<button class="ghost small" id="code">${t("manage.create_code")}</button>`}</section>`}`}</div></div>`;
    $$("[data-move]").forEach(s=>s.onchange=async()=>{
      const p=g.players.find(p=>p.id===s.dataset.move);
      try {
        if(await ask(t("manage.move_ask",p.name,session.regions[s.value]),t("manage.computer_takes",session.regions[p.region]),t("manage.move")))return await change("assign",{user:p.id,region:+s.value},t("manage.moved"));
      }catch(e){message(e.message)}
      s.value=p.region;
    });
    actions("[data-host]",({host})=>change("transfer",{user:host},t("manage.new_host")));
    actions("[data-remove]",async({remove})=>{if(await ask(t("manage.remove_player"),t("manage.computer_takes_over_region"),t("word.remove"),{danger:true}))await change("remove",{user:remove})});
    if(over)return;
    let found=[],wait;
    $("#add [name=who]").oninput=e=>{clearTimeout(wait);wait=setTimeout(async()=>{
      found=(await call("users",{search:e.target.value}).catch(()=>({users:[]}))).users;
      if($("#found"))$("#found").innerHTML=found.slice(0,12).map(u=>`<option value="${esc(u.email)}">${esc(u.name)}</option>`).join("");
    },200)};
    submit("#add",async d=>{
      const text=d.who.trim().toLowerCase(),{users}=await call("users",{search:text}),exact=users.filter(u=>u.email.toLowerCase()===text||u.name.toLowerCase()===text);
      if(exact.length!==1)throw Error(users.length?t("manage.several_players_match_choose"):t("manage.no_player_name_or"));
      await change("assign",{user:exact[0].id,region:+d.region},t("manage.added"));
    });
    actions("#copy",()=>copy(location.origin+"/game/join?code="+g.invite,t("manage.link_copied")));
    actions("#code",()=>change("invite"));
    actions("#revoke",()=>change("revoke"));
  }else if(part==="rules") {
    root.innerHTML=`<div class="grid"><section class="card"><h2>${t("pages.clock")}</h2><div class="stack"><small>${t("manage.day_game_takes")}</small>${tabs(choices.paces.map(n=>[String(n),real(n)?t("pages.real_time"):n?dayLength(n,true):t("word.pause")]),String(g.pace),t("pages.clock")).replace('"tabs"','"tabs wrap"')}
      ${real(g.pace)?`<form id="weather">${weatherSwitch(g.weather)}</form>`:`<form id="skip"><label>${t("manage.skip_ahead")}<select name="hours">${[1,6,24,72,168,720].map(h=>`<option value="${h}" ${h===24?"selected":""}>${h<24?t("manage.hour",h):t("manage.day",h/24)}</option>`).join("")}</select></label>${button(t("manage.skip"),"ghost")}</form>`}</div></section>
      <section class="card"><h2>${t("word.rules")}</h2><form id="rules"><div class="fields wide">${ruleFields(g.rules)}</div>${button(t("manage.save_rules"))}</form><br><small>${g.focus?esc(t("manage.or_united",choices.goals.find(p=>p.id===g.focus).name)):t("manage.any_wins")} ${t("manage.season_until",gameDate(g.deadline))}</small></section>
      ${g.listing?`<section class="card"><h2>${t("manage.public_page")}</h2><form id="listing">${listing(g.listing)}${button(t("word.save"))}</form><br><button class="ghost small" id="link">${icon("link")}${t("manage.copy_link_join")}</button></section>`:""}
      ${g.finished?`<section class="card"><h2>${t("manage.play")}</h2><p>${t("manage.result_stays_news_everybody")}</p><br><button class="gold small" id="continue">${t("manage.continue_free_play")}</button></section>`:""}</div>`;
    actions("[data-tab]",({tab})=>change("pace",{pace:+tab},dayName(+tab)+"."));
    if(g.listing) {
      submit("#listing",d=>change("listing",listed(d),t("manage.saved_2")));
      actions("#link",()=>copy(location.origin+"/game/join?game="+id,t("manage.link_copied")));
    }
    if(real(g.pace))$("#weather input").onchange=e=>change("weather",{weather:e.target.checked},e.target.checked?t("pages.real_weather_on"):t("pages.real_weather_off")).catch(error=>{e.target.checked=!e.target.checked;message(error.message)});
    else submit("#skip",async d=>{if(await ask(t("manage.skip_ahead_2"),t("manage.everything_time_happens_at"),t("manage.skip")))await change("skip",{hours:+d.hours},t("manage.skipped"))});
    submit("#rules",d=>change("rules",{rules:Object.fromEntries(Object.entries(d).map(([k,v])=>[k,Math.trunc(+v)]))},t("manage.rules_saved")));
    if(g.finished)actions("#continue",()=>change("continue",{},t("manage.game_goes")));
  }else if(part==="news") {
    root.innerHTML=`<div class="grid"><section class="card"><h2>${t("manage.news_game")}</h2><ul class="feed">${g.events.map(e=>`<li><small>${gameTime(e.at)}</small><span>${esc(e.text)}</span></li>`).join("")}</ul></section><section class="card"><h2>${t("manage.changes")}</h2>${log(g.log,id)}</section></div>`;
  }else world(g,again,player);
  clearInterval(game.clock);
  if(!over&&g.pace){const from=Date.now();game.clock=setInterval(()=>{const el=$("#clock");if(el)el.textContent=gameTime(g.minute+Math.floor((Date.now()-from)/1000*g.pace))},1000)}
}

// The world of a game: pick a province on the map or a region in the table, change any value.
// A number is added to what the game holds at that moment. What nobody touched stays as it is.
function world(g,again,player) {
  const root=$("#part"),to=`<label>${t("manage.for")}<select name="to"><option value="all">${t("manage.everyone")}</option><option value="players">${t("manage.all_players")}</option>${regions(-1)}</select></label>`;
  root.innerHTML=`<div class="world"><section class="card board" id="board"><div class="board-info"><span class="pill" id="label"></span></div></section><section class="card" id="editor"></section></div>
    <div class="grid"><section class="card"><h2>${t("manage.send_gift")}</h2><form id="gift">${to}<div class="fields">${[["gold",t("word.gold")],["power",t("word.influence")],["tokens",t("word.tokens")],...choices.goods.map((name,i)=>["goods."+i,name])].map(([key,name])=>`<label>${name}<input name="${key}" type="number" min="0" placeholder="0"></label>`).join("")}</div>${button(icon("gift")+t("word.send"))}</form></section>
      <section class="card"><h2>${t("manage.send_message")}</h2><form id="notice">${to}<label>${t("manage.message")}<textarea name="text" required maxlength="240" placeholder="${t("manage.appears_news_game")}"></textarea></label>${button(icon("mail")+t("word.send"))}</form></section></div>
    <br><section class="card"><h2>${t("word.regions")}</h2><div class="scroll"><table><thead><tr><th>${t("word.region")}</th><th>${t("word.player")}</th><th class="num">${t("word.score")}</th><th class="num">${t("word.provinces")}</th><th class="num">${t("word.troops")}</th><th class="num">${t("word.gold")}</th><th class="num">${t("manage.day_2")}</th><th class="num">${t("word.influence")}</th><th class="num">${t("word.tokens")}</th></tr></thead><tbody>${g.regions.map((q,r)=>({...q,r})).sort((a,b)=>b.score-a.score).map(q=>`<tr data-region="${q.r}" tabindex="0"><td>${region(q.r)}</td><td>${player(q.r)?`<b>${esc(player(q.r).name)}</b>`:`<small>${t("word.computer")}</small>`}</td><td class="num">${number(q.score)}</td><td class="num">${q.land}</td><td class="num">${number(q.troops)}</td><td class="num">${number(q.holdings.gold)}</td><td class="num">${q.income>0?"+":""}${number(q.income)}</td><td class="num">${number(q.holdings.power)}</td><td class="num">${number(q.holdings.tokens)}</td></tr>`).join("")}</tbody></table></div></section>`;
  let map;
  const owners=g.provinces.map(p=>p.estate.owner);
  const mark=()=>map?.set(open.kind==="region"?{mine:open.at,pick:-1}:{mine:-1,pick:open.at});
  const choose=(kind,at)=>{open={...open,kind,at};edit();mark();$$("tr[data-region]").forEach(tr=>tr.classList.toggle("on",kind==="region"&&+tr.dataset.region===at))};
  draw($("#board"),owners,{whole:true}).then(m=>{map=m;mark()}).catch(()=>{});
  const under=e=>map&&!e.target.closest("button")?map.at(e):-1;
  const rest=()=>$("#label").innerHTML=t("manage.click_province");
  $("#board").onpointermove=e=>{const i=under(e);if(i<0)rest();else $("#label").innerHTML=dot(owners[i])+esc(g.provinces[i].name)+" · "+esc(session.regions[owners[i]])};
  $("#board").onpointerleave=rest;
  $("#board").onclick=e=>{const i=under(e);if(i>=0)choose("province",i)};
  rest();
  $$("tr[data-region]").forEach(tr=>{tr.onclick=()=>{choose("region",+tr.dataset.region);$("#editor").scrollIntoView({block:"nearest",behavior:"smooth"})};tr.onkeydown=e=>{if(e.key==="Enter")tr.onclick()}});
  const num=(name,key,now,min,max=1e9)=>`<label>${name}<input name="${key}" type="number" min="-1000000000" max="1000000000" placeholder="+ / −" data-now="${now}" data-min="${min}" data-max="${max}"><small>${number(now)}</small></label>`;
  const yes=(name,key,on,off=false)=>`<label><input type="checkbox" name="${key}" ${on?"checked":""} ${off?"disabled":""}>${name}</label>`;
  function edit() {
    const box=$("#editor"),prov=open.kind==="province",at=open.at;
    const head=`<div class="head"><div class="line">${tabs([["region",t("word.region")],["province",t("word.province")]],open.kind,t("manage.what_edit"))}</div>
      <label><span class="hush">${t("manage.which_one")}</span><select id="which">${prov?g.provinces.map((p,i)=>`<option value="${i}" ${i===at?"selected":""}>${esc(p.name)}</option>`).join(""):regions(at)}</select></label></div>`;
    const foot=`<div class="save"><small></small><button class="plain" type="button" id="undo">${t("word.undo")}</button>${button(t("word.save")).replace('<div role="alert" class="error"></div>',"")}</div>`;
    let fields;
    if(prov) {
      const {estate:e,harbor}=g.provinces[at];
      const plot=(b,i)=>`<label>${t("manage.plot",i+1)}<select name="plots.${i}"><option value="">${t("manage.empty")}</option>${choices.kinds.map(k=>[1,2,3].map(n=>`<option value="${k.id}:${n}" ${b?.kind===k.id&&b.level===n?"selected":""}>${k.name} ${n}</option>`).join("")).join("")}</select></label>`;
      fields=`<fieldset><legend>${t("word.government")}</legend><div class="fields"><label>${t("manage.owner")}<select name="owner">${regions(e.owner)}</select></label>${num(t("manage.population"),"population",e.population,1,g.population)}${num(t("manage.percent",t("word.happiness")),"happiness",e.happiness,0,100)}${num(t("manage.percent",t("word.jobs")),"jobs",e.jobs,0,100)}${num(t("manage.percent",t("word.wealth")),"wealth",e.wealth,0,100)}${num(t("manage.percent",t("word.taxes")),"taxes",e.taxes,0,100)}</div></fieldset>
        <fieldset><legend>${t("manage.garrison")}</legend><div class="fields">${choices.units.map((name,i)=>num(name,"army."+i,e.army[i],0,1e7)).join("")}</div></fieldset>
        <fieldset><legend>${t("manage.town")}</legend><div class="fields">${num(t("word.workers"),"workers",e.workers,0,24)}${choices.goods.slice(0,3).map((name,i)=>num(name,"stores."+i,e.stores[i],0,9999)).join("")}${num(t("manage.trucks"),"trucks",e.trucks,0,10)}${harbor?num(t("manage.siege_ships"),"ships",e.ships,0,5):""}</div>
          <div class="checks">${yes(t("manage.market"),"market",e.market)}${yes(t("manage.fountains"),"water",e.water)}${yes(t("manage.warehouse"),"warehouse",e.warehouse)}${harbor?yes(t("manage.port"),"port",e.port):""}</div></fieldset>
        <fieldset><legend>${t("manage.buildings")}</legend><div class="fields wide">${e.plots.map(plot).join("")}</div></fieldset>`;
    }else {
      const h=g.regions[at].holdings,p=player(at);
      fields=`<p>${p?t("manage.played_by",`<a href="#player/${p.id}">${esc(p.name)}</a>`):t("manage.run_by_computer")}${g.regions[at].capital==null?"":" · "+esc(t("manage.capital",g.provinces[g.regions[at].capital].name))}</p>
        <fieldset><legend>${t("manage.treasury")}</legend><div class="fields">${num(t("word.gold"),"gold",h.gold,0,1e9)}${num(t("word.influence"),"power",h.power,0,1e9)}${num(t("word.tokens"),"tokens",h.tokens,0,1e6)}</div></fieldset>
        <fieldset><legend>${t("manage.reserves")}</legend><div class="fields">${choices.goods.map((name,i)=>num(name,"reserve."+i,h.reserve[i],0,1e6)).join("")}</div><small>${t("manage.food_wood_stone_lie")}</small></fieldset>
        <fieldset><legend>${t("manage.troop_levels")}</legend><div class="fields">${h.levels.map((v,i)=>num(choices.units[i],"levels."+i,v,1,3)).join("")}</div></fieldset>
        <fieldset><legend>${t("word.research")}</legend><div class="checks">${choices.research.map(t=>`<label><input type="checkbox" name="research" value="${t.id}" ${h.research.includes(t.id)?"checked":""}>${esc(t.name)}</label>`).join("")}</div></fieldset>`;
    }
    box.innerHTML=head+`<form id="world"><p>${t("manage.add_or_take")}</p>${fields}<div role="alert" class="error"></div>${foot}</form>`;
    const form=$("#world"),status=$(".save small",form),touched=()=>$$("input,select",form).filter(f=>f.type==="checkbox"?f.checked!==f.defaultChecked:f.type==="number"?+f.value!==0:![...f.options].find(o=>o.selected).defaultSelected&&!(f.value===""&&![...f.options].some(o=>o.defaultSelected)));
    const review=()=>{
      const list=touched();
      $$("input,select",form).forEach(f=>f.classList.toggle("changed",list.includes(f)));
      // The value there is now, and the one that the change makes of it.
      $$("[data-now]",form).forEach(f=>{const {now,min,max}=f.dataset;f.nextSibling.textContent=number(now)+(list.includes(f)?" → "+number(after(+now,+f.value,+min,+max)):"")});
      status.textContent=list.length?count("changes",list.length):t("manage.no_changes_yet");
      $("[type=submit]",form).disabled=!list.length;
    };
    form.oninput=e=>{
      // A project needs the ones before it, and takes the ones after it along.
      if(e.target.name==="research") {
        const box=id=>$(`[value="${id}"]`,form),on=e.target.checked;
        const walk=id=>choices.research.filter(t=>on?choices.research.find(q=>q.id===id).requires.includes(t.id):t.requires.includes(id)).forEach(t=>{box(t.id).checked=on;walk(t.id)});
        walk(e.target.value);
      }
      review();
    };
    // Digits and the minus only: a browser reads 1.000 as one, and nothing at all from +500.
    form.addEventListener("beforeinput",e=>{if(e.target.type==="number"&&e.inputType==="insertText"&&/[^\d-]/.test(e.data))e.preventDefault()});
    review();
    actions("[data-tab]",({tab})=>choose(tab,tab==="region"?owners[at]??at:g.regions[at]?.capital??0),box);
    $("#which").onchange=e=>choose(open.kind,+e.target.value);
    $("#undo").onclick=()=>edit();
    submit(form,async()=>{
      const list=touched(),fresh=await call("game",{id:g.id}),value=prov?fresh.provinces[at].estate:fresh.regions[at].holdings;
      await call("world",{id:g.id,order:order(prov,at,value,list,$$("[name=research]:checked",form).map(x=>x.value))});
      await again(t("manage.saved",prov?g.provinces[at].name:session.regions[at]));
    });
  }
  const targets=v=>v==="all"?session.regions.map((_,i)=>i):v==="players"?g.players.map(p=>p.region):[+v];
  submit("#gift",async d=>{
    const n=key=>Math.trunc(+d[key]||0),parcel={gold:n("gold"),power:n("power"),tokens:n("tokens"),goods:choices.goods.map((_,i)=>n("goods."+i))};
    if(![parcel.gold,parcel.power,parcel.tokens,...parcel.goods].some(v=>v>0))throw Error(t("manage.put_something_parcel"));
    await call("world",{id:g.id,order:{Gift:[targets(d.to),parcel]}});
    await again(t("manage.gift_sent"));
  });
  submit("#notice",async d=>{
    await call("world",{id:g.id,order:{Notice:[targets(d.to),d.text]}});
    await again(t("manage.message_sent"));
  });
  choose(open.kind,open.at);
}

/* Token store */
async function store() {
  const s=await call("settings"),mode={live:t("manage.real_payments_through_stripe"),test:t("manage.stripe_test_mode_no"),local:t("manage.test_store_computer_no"),disabled:t("manage.no_payment_provider_set")}[s.mode];
  const packs=s.packs.map(p=>({...p})),boosts=s.boosts.map(b=>({...b})),paid=s.mode==="live"||s.mode==="test";
  // Stripe has the only list of products, so this page shows it and never changes it.
  const stripe="https://dashboard.stripe.com/"+(s.mode==="test"?"test/":"")+"products",shelf=paid&&`<section class="card"><div class="head"><h2>${t("manage.packs")}</h2><a class="ghost small" target="_blank" rel="noopener noreferrer" href="${stripe}">${icon("link")}${t("manage.change_at_stripe")}</a></div>
    <p>${t("manage.packs_come_from_stripe")}</p><br><div class="rows">${packs.map(p=>`<div class="row">${icon("token")}<div class="grow"><b>${esc(p.name)}</b><small>${count("tokens",p.coins)}</small></div><b>${money(p.cents,p.currency)}</b></div>`).join("")||`<p class="note">${t("manage.stripe_sells_nothing")}</p>`}
    ${(s.odd||[]).map(([name,why])=>`<div class="row">${icon("close")}<div class="grow"><b>${esc(name)}</b><small>${esc(why)}</small></div></div>`).join("")}</div></section>`;
  page(t("manage.token_store"),`<div class="grid"><section class="card"><h2>${t("manage.store")}</h2><form id="open"><label class="switch"><span>${t("manage.players_can_buy_tokens")}</span><input type="checkbox" name="store" ${s.store?"checked":""} ${s.mode==="disabled"?"disabled":""}></label></form><br><p>${mode}.</p>
      ${s.mode==="live"&&!(s.identified&&s.terms)?`<br><p class="note">${t("manage.add_links_first",`<a href="#site">${t("manage.website")}</a>`)}</p>`:""}
      ${s.mode==="live"&&!session.firebase?`<br><p class="note">${t("manage.selling_needs_firebase")}</p>`:""}
      ${s.mode==="disabled"?`<br><p class="note">${t("manage.set_stripe_keys_server")}</p>`:""}</section></div><br>
    <div class="grid">${shelf||`<section class="card"><div class="head"><h2>${t("manage.packs")}</h2><button class="ghost small" id="add-pack">${icon("add")}${t("word.add")}</button></div><form id="packs"><div class="offer-rows"></div>${button(t("manage.save_packs"))}</form></section>`}
      <section class="card"><div class="head"><h2>${t("manage.what_tokens_buy_game")}</h2><button class="ghost small" id="add-boost">${icon("add")}${t("word.add")}</button></div><form id="boosts"><div class="offer-rows"></div>${button(t("manage.save_boosts"))}</form></section></div>`);
  $("#open input").onchange=async e=>{
    try{await call("save-settings",{store:e.target.checked});message(e.target.checked?t("manage.store_open"):t("manage.store_closed"))}
    catch(error){e.target.checked=!e.target.checked;message(error.message)}
  };
  const field=(label,name,value,extra="")=>`<label>${label}<input name="${name}" value="${esc(value)}" required ${extra}></label>`;
  const drop=`<button type="button" title="${t("word.remove")}" aria-label="${t("word.remove")}">${icon("close")}</button>`;
  // Codes tie past purchases to a pack, so they stay out of sight and never change.
  const fresh=list=>{let c;do c=Array.from({length:8},()=>"abcdefghijkmnpqrstuvwxyz"[Math.floor(Math.random()*24)]).join("");while(list.some(x=>x.code===c));return c};
  const rows=(form,list,row)=>{
    const box=$(form+" .offer-rows");
    const keep=()=>$$(".offer-row",box).forEach((el,i)=>$$("input,select",el).forEach(f=>list[i][f.name]=f.value));
    const paint=()=>{box.innerHTML=list.map(row).join("");$$(".offer-row button",box).forEach((b,i)=>b.onclick=()=>{keep();list.splice(i,1);paint()})};
    paint();
    return {keep,paint};
  };
  boosts.forEach(b=>{b.kind=b.gold?"gold":b.power?"power":"tokens";b.amount=b[b.kind]});
  const b=rows("#boosts",boosts,b=>`<div class="offer-row five">${field(t("word.name"),"label",b.label,'maxlength="40"')}${field(t("word.tokens"),"cost",b.cost,'type="number" min="1" max="1000000"')}<label>${t("manage.gives")}<select name="kind">${[["gold",t("word.gold")],["power",t("word.influence")],["tokens",t("manage.tokens_game")]].map(([k,name])=>`<option value="${k}" ${k===b.kind?"selected":""}>${name}</option>`).join("")}</select></label>${field(t("manage.amount"),"amount",b.amount,'type="number" min="1" max="1000000"')}${drop}</div>`);
  actions("#add-boost",()=>{b.keep();boosts.push({code:fresh(boosts),label:t("manage.new_boost"),cost:20,kind:"gold",amount:200});b.paint()});
  if(!paid) {
    packs.forEach(p=>p.price=(p.cents/100).toFixed(2));
    const a=rows("#packs",packs,p=>`<div class="offer-row">${field(t("word.tokens"),"coins",p.coins,'type="number" min="1" max="1000000"')}${field(t("manage.price"),"price",p.price,'type="number" min="0.5" max="10000" step="0.01"')}<label>${t("manage.pack_per")}<input disabled value="${money(Math.round(p.price*1e4/p.coins)||0)}"></label>${drop}</div>`);
    actions("#add-pack",()=>{a.keep();packs.push({code:fresh(packs),coins:500,price:"7.99"});a.paint()});
    submit("#packs",async()=>{a.keep();await call("save-settings",{packs:packs.map(p=>({code:p.code,coins:+p.coins,cents:Math.round(p.price*100)}))});await store();message(t("manage.packs_saved"))});
  }
  submit("#boosts",async()=>{b.keep();await call("save-settings",{boosts:boosts.map(b=>({code:b.code,label:b.label,cost:+b.cost,gold:0,power:0,tokens:0,[b.kind]:+b.amount}))});await store();message(t("manage.boosts_saved"))});
}

/* Website */
async function site() {
  const s=await call("settings"),o=s.operator,line=(label,name,extra="")=>`<label>${label}<input name="${name}" maxlength="200" value="${esc(o[name]||"")}" ${extra}></label>`;
  page(t("manage.website"),`<div class="grid"><section class="card"><h2>${t("manage.operator")}</h2><p>${t("manage.operator_why")}</p><br><form id="operator">${line(t("manage.operator_name"),"name","required")}${line(t("manage.operator_address"),"address","required")}
      <label>${t("manage.support_email")}<input name="support" type="email" required value="${esc(s.support)}"></label>${line(t("pages.operator_host"),"host","required")}${line(t("manage.operator_number"),"number",'placeholder="CHE-123.456.789"')}
      ${line(t("manage.operator_delegate"),"delegate")}<small>${t("manage.operator_delegate_why")}</small>
      <label>${t("manage.terms_link")}<input name="terms" type="url" placeholder="https://" value="${esc(s.terms)}"></label>${button(t("word.save"))}</form></section>
    <div class="stack"><section class="card"><h2>${t("manage.announcement")}</h2><form id="notice"><label>${t("manage.shown_top_every_page")}<textarea name="notice" maxlength="160" placeholder="${t("manage.leave_empty_none")}">${esc(s.notice)}</textarea></label>${button(t("word.save"))}</form></section>
    <section class="card"><h2>${t("manage.new_accounts")}</h2><form id="signups"><label class="switch"><span>${t("manage.anyone_can_create_account")}</span><input type="checkbox" ${s.signups?"checked":""}></label></form><br><p>${t("manage.when_off_only_you")}</p></section></div></div>`,
    {controls:`<a class="ghost small" href="/">${icon("globe")}${t("manage.open_website")}</a>`});
  submit("#notice",async d=>{await call("save-settings",d);message(d.notice.trim()?t("manage.announcement_published"):t("manage.announcement_removed"))});
  submit("#operator",async({support,terms,...operator})=>{
    await call("save-settings",{operator,support,terms});
    session=await api("session");
    message(t("manage.operator_saved"));
  });
  $("#signups input").onchange=async e=>{
    try{await call("save-settings",{signups:e.target.checked});message(e.target.checked?t("manage.anyone_can_join"):t("manage.new_accounts_closed"))}
    catch(error){e.target.checked=!e.target.checked;message(error.message)}
  };
}
async function activity() {
  const all=[];
  const more=async()=>{
    const next=await call("log",all.length?{before:all.at(-1).at}:{});
    all.push(...next);
    page(t("manage.activity"),`<section class="card">${log(all)}</section>${next.length===60?`<br><button class="ghost" id="more">${t("manage.show_older")}</button>`:""}`);
    if(next.length===60)actions("#more",more);
  };
  await more();
}

/* Server */
// What the keys of the server open: the accounts of Firebase and the money of Stripe.
function services({firebase:f,stripe:s}) {
  const line=(ok,name,text)=>`<div class="row">${icon(ok?"check":"bell")}<div class="grow"><b>${name}</b><small>${text}</small></div></div>`;
  const rows=[];
  if(f) {
    rows.push(line(f.connected,"Firebase",f.connected?t("manage.firebase_project",esc(f.project)):t("manage.does_not_answer")));
    if(f.connected)rows.push(line(!f.waiting||!f.stuck,"Firestore",f.waiting?count("waiting",f.waiting):t("manage.everything_sent")));
    if(f.landing)rows.push(line(false,"Google",t("manage.google_needs_address",`<code>${esc(f.landing)}</code>`,`<a class="link" target="_blank" rel="noopener noreferrer" href="https://console.cloud.google.com/apis/credentials?project=${encodeURIComponent(f.project)}">${t("manage.google_console")}</a>`)));
    else if(f.connected)rows.push(line(f.google,"Google",f.google?t("manage.google_on"):t("manage.google_off")));
    if(f.nameless)rows.push(line(false,t("manage.administrator"),t("manage.administrator_needs_email")));
  }
  else rows.push(line(false,"Firebase",t("manage.no_key")));
  if(s) {
    rows.push(line(s.at,"Stripe",s.at?`${s.mode==="live"?t("manage.real_payments_through_stripe"):t("manage.stripe_test_mode")} · ${count("products",s.offers)}`:t("manage.does_not_answer")));
    rows.push(line(s.webhook,"Webhook",s.webhook?t("manage.webhook_on"):t("manage.webhook_off")));
  }
  else rows.push(line(false,"Stripe",t("manage.no_key")));
  return `<section class="card"><h2>${t("manage.services")}</h2><div class="rows">${rows.join("")}</div><br><p>${t("manage.services_why")}</p></section>`;
}
async function server() {
  const s=await call("server"),own=session.user,row=c=>`<div class="row"><div class="grow"><b>${esc(c.name)}</b><small>${ago(c.at)}</small></div><small>${size(c.bytes)}</small></div>`;
  page(t("manage.server"),`<div class="grid"><section class="card"><h2>${t("manage.password")}</h2>${session.first_password?`<p class="alarm">${icon("lock")}<span>${t("manage.you_still_have_first")}</span></p><br>`:""}
      ${own.password?"":`<p>${t("manage.you_use_google")}</p><br><a class="ghost small" href="/game/account">${t("pages.account")}</a>`}<form id="password" ${own.password?"":"hidden"}><p>${t("manage.sign_in_as",`<b>${esc(own.email)}</b>`)}</p>${input(t("pages.current_password"),"current","password",'autocomplete="current-password"')}${input(t("pages.new_password"),"password","password",`autocomplete="new-password" minlength="12" placeholder="${t("pages.at_least_12")}"`)}${input(t("manage.new_password_again"),"again","password",'autocomplete="new-password" minlength="12"')}${button(t("manage.change_password"))}</form></section>
    <section class="card"><div class="head"><h2>${t("manage.database")}</h2><button class="gold small" id="backup">${icon("down")}${t("manage.save_copy_now")}</button></div>
      <p>${t("manage.size_in",size(s.bytes),`<code>${esc(s.database)}</code>`)}</p><br><p>${t("manage.holds_every_account_token")}</p><br><p>${t("manage.copies_hold_people")}</p><br>
      <div class="rows">${s.copies.slice(0,16).map(row).join("")||`<p>${t("manage.no_copies_yet")}</p>`}</div></section>
    ${services(s.services)}
    <section class="card"><h2>${t("manage.address")}</h2><p>${esc(s.address)}</p><br>${s.secure?`<p>${icon("lock")} ${t("manage.visitors_connect_over_https")}</p>`:`<p class="note">${t("manage.visitors_connect_without_https")}</p>`}</section>
    <section class="card"><h2>${t("pages.real_weather")}</h2><p>${s.weather?t("manage.weather_from",gameTime(s.weather)):t("manage.weather_not_yet")}</p><br>
      <form id="sky"><label>${t("manage.weather_contact")}<input name="weather_contact" maxlength="120" placeholder="https://" value="${esc(s.weather_contact)}"></label><small>${t("manage.weather_contact_why")}</small>${button(t("word.save"))}</form></section></div>`,{lead:t("manage.version",esc(s.version))});
  submit("#password",async d=>{
    if(d.password!==d.again)throw Error(t("manage.two_new_passwords_not"));
    await api("password",d);
    session=await api("session");
    await server();
    message(t("manage.password_changed_other_devices"));
  });
  submit("#sky",async d=>{await call("save-settings",d);await server();message(t("manage.weather_contact_saved"))});
  actions("#backup",async()=>{await call("backup");await server();message(t("manage.saved_copy_database"))});
}

async function route() {
  visit++;
  clearInterval(game.clock);
  const [name="overview",id,part]=location.hash.slice(1).split("/"),here={player:"players",game:"games",publish:"games"}[name]||name||"overview";
  $("#side").innerHTML=`${logo("/")}${SECTIONS.map(([key,k,label])=>`<a class="${key===here?"on":""}" ${key===here?'aria-current="page"':""} href="#${key}">${icon(k)}${label}</a>`).join("")}
    <div class="rest"><a href="/admin/game-simulation">${icon("flask")}${t("manage.game_simulation")}</a><a href="/game">${icon("play")}${t("pages.my_games")}</a><button id="leave">${icon("out")}${t("pages.sign_out")}</button></div>`;
  switcher($("#side .rest"));
  $("#leave").onclick=async()=>{await api("logout",{}).catch(()=>{});location.reload()};
  $("#side .on")?.scrollIntoView({inline:"center",block:"nearest"});
  try {
    choices??=await call("choices");
    await ({overview,players,games,publish,store,site,server,log:activity,player:()=>player(id),game:()=>game(id,part)}[name]||overview)();
  }catch(e){main.innerHTML=`<section class="card"><h1>${t("pages.did_not_work")}</h1><p>${esc(e.message)}</p><br><a class="gold" href="#overview">${t("manage.overview")}</a></section>`}
}
async function start() {
  session=await api("session");
  const simulation=new URLSearchParams(location.search).get("next")==="simulation";
  if(session.admin) {
    if(simulation)return location.replace("/admin/game-simulation");
    addEventListener("hashchange",()=>{scrollTo(0,0);route()});
    return route();
  }
  document.title=t("pages.title",t("word.administration"));
  document.body.className="app";
  $("#side").hidden=true;
  main.innerHTML=`<div class="gate"><section class="card"><h1>${t("word.administration")}</h1>${session.user?`<p>${esc(t("manage.not_administrator",session.user.name))}</p><br>`:""}
    <form id="access">${input(t("manage.user_name_or_email"),"email","text",'autocomplete="username" autocapitalize="none" spellcheck="false"')}${input(t("pages.password"),"password","password",'autocomplete="current-password"')}${button(t("pages.sign_in"))}</form>
    <p><a href="/game">${t("manage.go_players_pages")}</a></p></section></div>`;
  switcher($(".gate .card"));
  $("#access input").focus();
  submit("#access",async d=>{
    if(!(await api("login",d)).admin)throw Error(t("manage.account_not_administrator"));
    location.reload();
  });
}
start().catch(e=>message(e.message));
