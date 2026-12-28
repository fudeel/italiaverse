// The players' own pages: games, one game, a new game, the token store and the account.
import {$,$$,t,locale,esc,money,number,count,date,gameDate,gameDay,gameYear,gameTime,ago,pacing,real,weatherSwitch,nonce,play,icon,crest,logo,foot,tongue,message,ask,api as call,submit,actions,copy,input,button} from "./kit.js";
import {HUES,SEATS} from "./regions.js";
import {draw,regions as shapes} from "./atlas.js";
import {raise} from "./stage.js";
import {consent} from "./consent.js";

const main=$("#content"),path=location.pathname.replace(/\/$/,"")||"/game",params=new URLSearchParams(location.search);
const next=params.get("next");
// Where a sign-up or a sign-in leads. A new private game is not on the list, so it opens My games instead.
const destination=/^\/(?:(?:game(?:\/(?:play|account|credits|join|manage))?|credits|account|dashboard)(?:\?[a-zA-Z0-9=&%_-]*)?|admin)$/.test(next)?next:"/game";
const authLink=screen=>"/game/"+screen+(destination==="/game"?"":"?next="+encodeURIComponent(destination));
let session,user;
main.innerHTML=`<div class="loading">${crest("wait")}</div>`;

async function api(name,data) {
  try{return await call(name,data)}
  catch(e) {
    if(e.status===401&&user)location.replace("/game/login?next="+encodeURIComponent(path+location.search));
    throw e;
  }
}
function header() {
  const nav=user?[["/game","flag",t("pages.my_games")],["/game/credits","token",t("word.tokens")],["/game/account","user",t("pages.account")],...(session.admin?[["/admin","shield",t("pages.admin")]]:[])]:[];
  const here=path.startsWith("/game/")&&!/credits|account/.test(path)?"/game":path;
  $("#mast").innerHTML=`${logo("/")}<nav aria-label="${t("portal.main")}">${nav.map(([url,k,label])=>`<a class="${here===url?"on":""}" ${here===url?'aria-current="page"':""} href="${url}">${icon(k)}${label}</a>`).join("")}</nav>
    <div class="tools">${user?`<a class="purse" href="/game/credits" aria-label="${t("portal.tokens")}">${icon("token")}<b id="balance">${number(session.balance)}</b></a>`:
    `<a class="plain" href="${authLink("login")}">${t("pages.sign_in")}</a><a class="gold small" href="${authLink("register")}">${t("word.play")}</a>`}</div>`;
  $(".banner")?.remove();
  if(session.notice)$("#mast").insertAdjacentHTML("beforebegin",`<p class="banner">${icon("bell")}${esc(session.notice)}</p>`);
  $("#foot").innerHTML=foot(session);
  tongue($("#mast .tools"));
}
function page(title,html,{lead="",controls="",back=""}={}) {
  document.title=t("pages.title",title);
  const still=!!$(".page");
  main.innerHTML=`<section class="page ${still?"still":""}"><div class="page-heading"><div>${back?`<a class="crumb" href="${back}">${icon("back")}${t("pages.my_games")}</a>`:""}<h1>${esc(title)}</h1>${lead?`<p>${lead}</p>`:""}</div>
    <div class="line">${controls}</div></div>${html}</section>`;
}
const dot=r=>`<i class="dot" style="background:${HUES[r]}"></i>`;
const region=r=>`<span class="seat">${dot(r)}${esc(session.regions[r])}</span>`;
const face=(name,r,online)=>`<span class="face ${online?"on":""}" style="--hue:${HUES[r]}">${esc([...name][0]?.toUpperCase()||"?")}</span>`;
const speed=n=>n===0?t("word.paused"):real(n)?t("pages.real_time_italy"):n===1?t("pages.speed_normal"):t("pages.faster",n);
function state(g) {
  if(g.finished)return `<span class="pill ${g.won?"warm":""}">${icon("trophy")}${g.won?t("portal.you_won"):t("pages.finished")}</span>`;
  if(g.closed)return `<span class="pill hot">${icon("lock")}${t("pages.closed")}</span>`;
  if(g.pace===0)return `<span class="pill cool">${icon("pause")}${t("word.paused")}</span>`;
  return `<span class="pill live">${g.pace>1?t("pages.speed",g.pace):t("pages.running")}</span>`;
}
// First, second and third have endings of their own in some languages.
const places=new Intl.PluralRules(locale,{type:"ordinal"});
const place=n=>t("pages.nth_"+places.select(n),n);

/* Sign in */
const secret=(label=t("pages.password"),fresh=true,name="password")=>input(label,name,"password",fresh?`autocomplete="new-password" minlength="12" placeholder="${t("pages.at_least_12")}"`:'autocomplete="current-password"');
const profile=(u={})=>input(t("pages.player_name"),"name","text",`autocomplete="nickname" maxlength="20" placeholder="${t("portal.other_players_see")}" value="${esc(u.name||"")}"`)+
  input(t("pages.email"),"email",u.email&&!u.email.includes("@")?"text":"email",`autocomplete="email" placeholder="${t("portal.you_example_com")}" value="${esc(u.email||"")}"`);
function accept() {
  const link=(name,url)=>`<a class="link" target="_blank" rel="noopener" href="${esc(url)}">${name}</a>`;
  return (session.terms?t("portal.accept_one",link(t("portal.terms"),session.terms))+" ":"")+t("portal.read_privacy",link(t("portal.privacy"),"/privacy"));
}
function auth(screen) {
  const register=screen==="register",recover=screen==="recover";
  const title=register?t("portal.create_account"):recover?t("portal.reset_password"):t("portal.welcome_back");
  document.title=t("pages.title",title);
  const closed=register&&!session.signups;
  main.innerHTML=`<div class="gate"><section class="card"><h1>${title}</h1><div class="chosen" id="seat" hidden></div>
    ${closed?`<p>${session.support?t("portal.write_support"):t("portal.come_back")}</p>`:`<form id="access">${register?profile():input(t("portal.email_or_user_name"),"email","text",'autocomplete="username" autocapitalize="none" spellcheck="false"')}
    ${recover?input(t("pages.recovery_code"),"code","text",`autocomplete="off" placeholder="${t("portal.from_account_page")}"`):""}
    ${secret(recover?t("pages.new_password"):t("pages.password"),register||recover)}
    ${register||recover?"":`<a class="link" href="${authLink("recover")}">${t("portal.forgot_password")}</a>`}
    ${register?`<small>${accept()}</small>`:""}
    ${button(register?t("portal.start_playing"):recover?t("portal.reset_password_2"):t("pages.sign_in"))}</form>`}
    <p>${register||recover?`${t("portal.already_playing")} <a href="${authLink("login")}">${t("pages.sign_in")}</a>`:`${t("portal.new_here")} <a href="${authLink("register")}">${t("portal.create_account_2")}</a>`}</p>
  </section></div>`;
  if(closed)return;
  // Whoever comes from the home page sees the region they picked.
  const wish=new URLSearchParams(destination.split("?")[1]),r=Number(wish.get("region")??-1);
  if(wish.has("game")&&HUES[r])api("live").then(live=>{
    if(live?.id!==wish.get("game"))return;
    $("#seat").innerHTML=`${face(session.regions[r],r)}<div><h3>${esc(session.regions[r])}</h3><small>${esc(live.title)} · ${t("word.of",number(live.players),count("players",live.places))}</small></div>`;
    $("#seat").hidden=false;
  }).catch(()=>{});
  $("#access input").focus();
  submit("#access",async data=>{
    // An administrator lands on the dashboard, unless they were on their way somewhere.
    const {admin}=await api(screen,data);
    location.replace(admin&&destination==="/game"?"/admin":destination);
  });
}

/* My games: the public ones first, with the live one on top, then the private ones */
async function dashboard() {
  const [games,open,school]=await Promise.all([api("games"),api("public"),api("lessons")]),active=games.filter(g=>!g.archived),old=games.filter(g=>g.archived);
  // The next page starts with the region that was picked on the home page.
  const pick=params.has("region")?"region="+Number(params.get("region")):"";
  const live=open.find(g=>g.live)?.id,star=g=>g.id===live?`<span class="pill warm">${icon("star")}${t("pages.live")}</span>`:"";
  const card=g=>`<article class="card game ${g.id===live?"first":""}">
    <a class="sea" href="${g.closed?"/game/manage?id="+g.id:play(g.id)}" data-map="${g.id}" aria-label="${g.closed?t("word.open"):t("word.play")}: ${esc(g.title)}"><span class="badges"><span class="line">${state(g)}${star(g)}</span>${g.players>1?`<span class="pill">${icon("people")}${g.online?t("portal.online_of",g.online,g.players):count("players",g.players)}</span>`:""}</span></a>
    <div class="game-body"><div><h3>${esc(g.title)}</h3><div class="where">${region(g.region)}</div></div>
    <div class="stats"><div><b>${place(g.rank)}</b><small>${t("portal.italy")}</small></div><div><b>${g.land}</b><small>${t("portal.provinces",g.land)}</small></div><div><b>${gameDay(g.minute)}</b><small>${gameYear(g.minute)}</small></div></div>
    <div class="line">${g.closed?"":`<a class="gold small" href="${play(g.id)}">${g.finished?icon("trophy")+t("portal.see_result"):icon("play")+t("word.play")}</a>`}
      <a class="ghost small" href="/game/manage?id=${g.id}">${icon("gear")}${t("portal.manage")}</a></div></div></article>`;
  const offer=g=>{
    const to=`/game/join?game=${g.id}${pick&&"&"+pick}`,about=[g.pace?pacing(g.pace):"",g.weather?t("pages.real_weather"):"",g.boosts?"":t("portal.no_tokens")].filter(Boolean).join(" · ");
    return `<article class="card game ${g.live?"first":""}">
    <${g.open?`a href="${to}"`:"div"} class="sea" data-map="${g.id}" aria-label="${esc(g.title)}"><span class="badges"><span class="line">${state(g)}${star(g)}</span></span></${g.open?"a":"div"}>
    <div class="game-body"><div><h3>${esc(g.title)}</h3>${g.about?`<p>${esc(g.about)}</p>`:""}<small>${about}</small></div>
    <div class="stats"><div><b>${t("word.of",g.players,g.places)}</b><small>${t("word.players")}</small></div><div><b>${gameDay(g.minute)}</b><small>${gameYear(g.minute)}</small></div></div>
    <div class="line">${g.open?`<a class="gold small" href="${to}">${icon("flag")}${t("portal.choose_region")}</a>`:`<span class="pill">${icon("lock")}${g.players>=g.places?t("portal.full"):t("pages.closed")}</span>`}</div></div></article>`;
  };
  const common=[...active.filter(g=>g.public).map(g=>({...g,mine:true})),...open.filter(g=>!g.joined)].sort((a,b)=>(b.id===live)-(a.id===live)),own=active.filter(g=>!g.public);
  // The tutorials stand above the games until all of them are done, then below.
  const {lessons,tokens}=school,done=lessons.filter(l=>l.done).length,next=lessons.find(l=>!l.done);
  const tutorials=`<section class="school"><div class="head"><div><h2 class="section-title">${icon("book")}${t("portal.learn")}</h2><p>${t("portal.learn_line",tokens)}</p></div><span class="pill ${next?"warm":"cool"}">${next?"":icon("check")}${t("portal.lessons_done",done,lessons.length)}</span></div>
    <div class="lessons">${lessons.map(l=>`<a class="lesson ${l.done?"done":""} ${l===next?"next":""}" href="/game/play?lesson=${l.code}"><i>${icon(l.icon)}</i><span><b>${esc(l.title)}</b><small>${esc(l.line)}</small></span><em>${l.done?icon("check")+t("portal.lesson_done"):icon("token")+t("portal.lesson_tokens",tokens)}</em></a>`).join("")}</div></section>`;
  page(active.length?t("pages.my_games"):t("portal.choose_game"),`${next?tutorials:""}<h2 class="section-title">${icon("globe")}${t("portal.public_games")}</h2>
    ${common.length?`<div class="games">${common.map(g=>g.mine?card(g):offer(g)).join("")}</div>`:`<p class="empty">${t("portal.no_public_games_right")}</p>`}
    <div class="head private"><h2 class="section-title">${icon("lock")}${t("portal.private_games")}</h2><div class="line"><a class="ghost small" href="/game/join">${icon("people")}${t("portal.join_code")}</a><a class="${common.length?"ghost":"gold"} small" href="/game/new${pick&&"?"+pick}">${icon("add")}${t("portal.new_private_game")}</a></div></div>
    ${own.length?`<div class="games">${own.map(card).join("")}</div>`:`<p>${t("portal.alone_or_friends_you")}</p>`}
    ${next?"":tutorials}
    ${old.length?`<details><summary class="section-title">${icon("arrow")}${t("portal.archived",old.length)}</summary><div class="rows card">${old.map(g=>`<div class="row">${dot(g.region)}<div class="grow"><b>${esc(g.title)}</b><small>${esc(session.regions[g.region])} · ${gameDate(g.minute)}</small></div><button class="ghost small" data-restore="${g.id}">${t("portal.restore")}</button></div>`).join("")}</div></details>`:""}`,
    {lead:esc(t("portal.hello",user.name))});
  for(const g of [...common,...own])draw($(`[data-map="${g.id}"]`),g.owners,g.region===undefined?{whole:true}:{mine:g.region}).catch(()=>{});
  actions("[data-restore]",async({restore:id})=>{await api("archive",{id,archived:false});await dashboard()});
}

/* One game: how it goes, who plays, and the host's controls */
async function manage() {
  const id=params.get("id")||"";
  const room=await api("room",{id});
  const g={...room,won:room.result?.won},link=location.origin+"/game/join?code="+g.invite;
  const you=g.you,rank=g.standings.findIndex(s=>s.region===g.region)+1,over=g.finished||g.closed;
  const best=[...g.goals].sort((a,b)=>b.share-a.share);
  const goal=(p,i)=>`<details class="goal" ${i?"":"open"}><summary><b>${esc(p.title)}</b><span>${p.streak?`<span class="pill warm">${t("portal.streak",p.streak,p.nights)}</span> `:""}${p.share}%</span><div class="meter ${i?"":"hot"}"><i style="--v:${p.share}"></i></div></summary>
    <ul>${p.goals.map(q=>`<li class="${q.met?"met":""}"><span>${esc(q.label)}</span><b>${q.binary?q.met?t("word.yes"):t("word.no"):number(q.value)+" / "+number(q.target)}</b></li>`).join("")}${p.nights?`<li><span>${t("portal.then_hold")}</span><b>${count("nights",p.nights)}</b></li>`:""}</ul></details>`;
  const top=g.standings.map((s,i)=>({...s,n:i+1})).filter(s=>s.n<=5||s.region===g.region);
  page(g.title,`<div class="duo"><div class="stack">
    <section class="card board" id="board"><div class="board-info">${state(g)}<span class="pill">${icon("clock")}<span id="clock">${gameTime(g.minute)}</span></span><span class="pill">${dot(g.region)}${esc(session.regions[g.region])}</span></div></section>
    ${g.result?`<section class="card"><h2>${g.result.won?t("word.victory"):t("portal.game_over")}</h2><p>${esc(g.result.text)}</p></section>`:""}
    <section class="card"><div class="stats four">${[[place(rank),t("portal.italy")],[you.land,t("portal.provinces",you.land)],[number(you.gold),t("portal.gold")],[(you.income>0?"+":"")+number(you.income),t("portal.gold_a_day")],[number(you.power),t("portal.influence")],[number(you.tokens),t("portal.tokens_here")],[number(you.troops),t("portal.troops")],[you.happiness+"%",t("portal.happiness")]]
      .map(([v,name])=>`<div><b>${v}</b><small>${name}</small></div>`).join("")}</div></section>
    <section class="card"><h2>${t("pages.ways")}</h2>${best.slice(0,3).map(goal).join("")}${best.length>3?`<details><summary>${icon("arrow")}${t("portal.more_ways",best.length-3)}</summary>${best.slice(3).map((p,i)=>goal(p,i+1)).join("")}</details>`:""}</section>
    <section class="card"><h2>${t("portal.latest_news")}</h2><ul class="feed">${g.events.map(e=>`<li class="${e.mine?"mine":""}"><small>${gameTime(e.at)}</small><span>${esc(e.text)}</span></li>`).join("")}</ul></section>
  </div><div class="stack">
    ${g.host&&!over?`<section class="card"><div class="head"><h2>${t("pages.clock")}</h2><small>${g.pace?pacing(g.pace):t("portal.day_break")}</small></div>
      <div class="tabs" role="group" aria-label="${t("pages.clock")}">${g.paces.map(n=>`<button class="${n===g.pace?"on":""}" aria-pressed="${n===g.pace}" data-pace="${n}" title="${speed(n)}">${real(n)?t("pages.real_time"):n?n+"×":icon("pause")+t("word.pause")}</button>`).join("")}</div>${real(g.pace)?`<br><form id="weather">${weatherSwitch(g.weather)}</form>`:""}</section>`:""}
    ${g.host&&!over?`<section class="card"><h2>${t("portal.invite_friends")}</h2>${g.invite?`<div class="stack"><div class="code"><code>${esc(g.invite)}</code><button class="plain" data-copy="${esc(g.invite)}" aria-label="${t("portal.copy_code")}">${icon("copy")}</button></div>
      <div class="line"><button class="gold small" data-copy="${esc(link)}">${icon("link")}${t("portal.copy_link")}</button><button class="ghost small" data-op="invite">${t("pages.new_code")}</button><button class="plain" data-op="revoke">${t("pages.turn_off")}</button></div></div>`:
      `<p>${t("portal.anyone_code_can_take")}</p><br><button class="gold small" data-op="invite">${icon("add")}${t("portal.create_invite")}</button>`}</section>`:""}
    ${g.public&&!over?`<section class="card"><h2>${t("portal.public_game")}</h2><p>${g.about?esc(g.about)+"<br>":""}${g.pace?pacing(g.pace):t("portal.day_break")}${g.weather?" · "+t("pages.real_weather"):""}. ${t("portal.everybody_can_join")}</p><br><button class="ghost small" data-copy="${esc(location.origin+"/game/join?game="+id)}">${icon("link")}${t("portal.copy_link")}</button></section>`:""}
    <section class="card"><div class="head"><h2>${t("word.players")}</h2><small>${g.free.length?count("free_regions",g.free.length):""}</small></div><div class="rows">${g.players.map(p=>`<div class="row">${face(p.name,p.region,p.online)}<div class="grow"><b>${esc(p.you?t("portal.you",p.name):p.name)}</b><small>${esc(session.regions[p.region])} · ${p.host?t("portal.host"):p.online?t("pages.online"):ago(p.seen/1000)}</small></div>
      ${g.host&&!p.you&&!g.closed?`<div class="line">${over?"":`<button class="plain" data-transfer="${p.region}" title="${t("pages.make_host")}" aria-label="${esc(t("portal.make_host",p.name))}">${icon("crown")}</button><button class="plain" data-remove="${p.region}" title="${t("word.remove")}" aria-label="${esc(t("portal.remove",p.name))}">${icon("close")}</button>`}</div>`:""}</div>`).join("")}</div></section>
    <section class="card"><h2>${t("portal.standings")}</h2><div class="rows">${top.map(s=>`<div class="row"><b>${s.n}</b><div class="grow"><b class="${s.region===g.region?"gain":""}">${region(s.region)}</b></div><small>${count("provinces",s.land)}</small><b>${number(s.score)}</b></div>`).join("")}</div></section>
    <section class="card"><h2>${t("portal.settings")}</h2><div class="line">${g.host?`<button class="ghost small" id="rename">${t("pages.rename")}</button>`:""}<button class="ghost small" id="archive">${t("portal.archive")}</button>
      ${g.host?`${g.finished?"":`<button class="ghost small" id="close">${g.closed?t("pages.reopen"):t("word.close")}</button>`}<button class="danger small" id="delete">${t("word.delete")}</button>`:`<button class="danger small" id="leave">${g.finished?t("portal.remove_from_my_list"):t("portal.leave")}</button>`}</div></section>
  </div></div>`,{back:"/game",controls:g.closed?"":`<a class="gold" href="${play(id)}">${icon(g.finished?"trophy":"play")}${g.finished?t("portal.see_result"):t("word.play")}</a>`});
  draw($("#board"),g.owners,{mine:g.region,whole:true}).catch(()=>{});
  const change=async(op,more={},done)=>{await api("manage",{id,op,...more});await manage();if(done)message(done)};
  actions("[data-pace]",({pace})=>change("pace",{pace:+pace},pace==="0"?t("portal.clock_paused"):real(+pace)?t("portal.clock_real"):t("portal.clock_set",pace)));
  if($("#weather"))$("#weather input").onchange=e=>change("weather",{weather:e.target.checked},e.target.checked?t("pages.real_weather_on"):t("pages.real_weather_off")).catch(error=>{e.target.checked=!e.target.checked;message(error.message)});
  actions("[data-copy]",({copy:text})=>copy(text,t("portal.copied_send_friends")));
  actions("[data-op]",async({op})=>{
    if(g.invite&&!await ask(op==="revoke"?t("portal.turn_off_invites"):t("portal.make_new_code"),t("portal.old_code_link_stop"),op==="revoke"?t("pages.turn_off"):t("pages.new_code")))return;
    await change(op);
  });
  const name=r=>g.players.find(p=>p.region===+r).name;
  actions("[data-transfer]",async({transfer})=>{
    if(await ask(t("portal.make_host_ask",name(transfer)),t("portal.they_get_clock_invites"),t("pages.make_host")))await change("transfer",{region:+transfer});
  });
  actions("[data-remove]",async({remove})=>{
    if(await ask(t("portal.remove_ask",name(remove)),t("portal.computer_takes_stay",session.regions[remove]),t("word.remove"),{danger:true}))await change("remove",{region:+remove});
  });
  const on=(id,action)=>$(id)&&actions(id,action);
  on("#rename",async()=>{
    const answer=await ask(t("pages.rename_game"),"",t("word.save"),{fields:input(t("word.name"),"title","text",`maxlength="48" value="${esc(g.title)}"`)});
    if(answer)await change("rename",answer);
  });
  on("#archive",async()=>{await api("archive",{id,archived:true});location.href="/game"});
  on("#close",async()=>{
    if(g.closed)return change("reopen",{},t("portal.game_open_again"));
    if(await ask(t("pages.close_game"),t("portal.nobody_can_play_until"),t("word.close")))await change("close");
  });
  on("#delete",async()=>{
    if(await ask(t("pages.delete_game"),t("pages.disappears_for_all"),t("word.delete"),{danger:true})){await api("manage",{id,op:"delete"});location.href="/game"}
  });
  on("#leave",async()=>{
    if(await ask(t("portal.leave_game"),g.finished?t("portal.disappears_from_list"):t("portal.computer_takes",session.regions[g.region]),t("portal.leave"),{danger:true})){await api("manage",{id,op:"leave"});location.href="/game"}
  });
  if(!over&&g.pace)tick(g.minute,g.pace);
}
// The clock on the page runs between two visits to the server: one game minute a second.
let ticking;
function tick(minute,pace) {
  clearInterval(ticking);
  const from=Date.now();
  ticking=setInterval(()=>{const el=$("#clock");if(el)el.textContent=gameTime(minute+Math.floor((Date.now()-from)/1000*pace))},1000);
}

/* A new game, or a seat in the game of a friend */
// `code` names it: the invite of a private game or the id of a public one.
function choose(code={},seat=null) {
  const free=seat?seat.free:session.regions.map((_,i)=>i),wish=Number(params.get("region")??11);
  let chosen=free.includes(wish)?wish:free[0]??11,counts;
  document.title=t("pages.title",seat?t("portal.join_game"):t("portal.new_private_game"));
  main.innerHTML=`<div class="setup"><div class="picker" id="picker"></div><div class="panel">
    <div><a class="crumb" href="/game">${icon("back")}${t("pages.my_games")}</a><h1>${seat?esc(seat.title):t("portal.new_private_game")}</h1>${seat?.about?`<p>${esc(seat.about)}</p>`:""}</div>
    <div class="chosen"><span class="face" id="face"></span><div><h3 id="name"></h3><small id="about"></small></div></div>
    <form id="create"><label>${t("word.region")}<select name="region" id="region">${session.regions.map((name,i)=>`<option value="${i}" ${free.includes(i)?"":"disabled"}>${esc(free.includes(i)?name:t("pages.taken",name))}</option>`).join("")}</select></label>
      ${seat?`<small>${count("players",seat.players)} · ${gameDate(seat.minute)} · ${seat.pace?pacing(seat.pace):t("word.paused")}${seat.weather?" · "+t("pages.real_weather"):""}</small>`:`${input(t("word.name"),"title","text",`maxlength="48" value="${t("pages.italian_republic")}"`)}
      <fieldset class="choice"><legend>${t("portal.who_plays")}</legend>
        <label><input type="radio" name="access" value="solo" checked>${icon("user")}<span>${t("portal.just_me")}</span><small>${t("portal.against_computer")}</small></label>
        <label><input type="radio" name="access" value="invite">${icon("people")}<span>${t("portal.friends")}</span><small>${t("portal.invite_link")}</small></label></fieldset>
      <fieldset class="choice"><legend>${t("portal.how_time_passes")}</legend>
        <label><input type="radio" name="time" value="fast" checked>${icon("bolt")}<span>${t("portal.fast")}</span><small>${pacing(1)}</small></label>
        <label><input type="radio" name="time" value="real">${icon("clock")}<span>${t("pages.real_time")}</span><small>${t("portal.with_italian_clock")}</small></label></fieldset>
      <div id="real-sky" hidden>${weatherSwitch(false)}</div>
      ${input(t("pages.peace_days"),"peace","number",`min="0" max="365" value="${session.peace}"`)}<small>${t("pages.peace_why")}</small>`}
      ${free.length?button(icon("play")+(seat?t("portal.take_region"):t("portal.start"))):`<p>${t("pages.game_takes_no_more")}</p>`}
      ${seat?"":`<small>${t("portal.clock_starts_at_once")}</small>`}</form></div></div>`;
  const show=r=>{
    if(!free.includes(r))return message(t("pages.taken",session.regions[r]));
    chosen=r;
    $("#region").value=r;
    $("#face").style.setProperty("--hue",HUES[r]);
    $("#face").textContent=session.regions[r][0];
    $("#name").textContent=session.regions[r];
    $("#about").textContent=SEATS[r]+(counts?" · "+count("provinces",counts[r]):"");
    $$("#picker path").forEach((p,i)=>p.classList.toggle("on",i===r));
    world.send({region:r});
  };
  const box=$("#picker"),tip=$("#region-tip");
  const world=raise(box,{choice:true,region:chosen},message=>{
    if(message.provinces){counts=message.provinces;show(chosen)}
    if("over" in message) {
      const r=message.over;
      tip.classList.toggle("on",r>=0);
      box.style.cursor=r>=0&&free.includes(r)?"pointer":"";
      if(r>=0)tip.textContent=free.includes(r)?session.regions[r]:t("pages.taken",session.regions[r]);
      if(message.click&&r>=0)show(r);
    }
  });
  shapes(box,session.regions,show,free).then(()=>show(chosen)).catch(()=>{});
  const point=e=>{const r=box.getBoundingClientRect();tip.style.transform=`translate(${e.clientX}px,${e.clientY}px)`;return [e.clientX-r.left,e.clientY-r.top]};
  box.onpointermove=e=>{if(e.pointerType!=="touch"&&box.classList.contains("live"))world.send({point:point(e)})};
  box.onpointerleave=()=>tip.classList.remove("on");
  box.onclick=e=>{if(box.classList.contains("live"))world.send({point:point(e),click:true})};
  $("#region").onchange=e=>show(+e.target.value);
  if(free.length)show(chosen);
  $$("[name=time]").forEach(x=>x.onchange=()=>$("#real-sky").hidden=x.value!=="real");
  submit("#create",async data=>{
    const {id}=await api(seat?"join":"create",{...code,region:chosen,title:data.title,shared:data.access==="invite",...(!seat&&{peace:Math.trunc(+data.peace)}),...(data.time==="real"&&{real:true,weather:!!data.weather})});
    location.href=data.access==="invite"?"/game/manage?id="+id:play(id);
  });
}
async function join() {
  const find=async code=>choose(code,await api("invite",code));
  const code=(params.get("code")||"").trim(),game=params.get("game");
  let error="";
  // Who picked a region on the home page is on the way into the game. A link from somebody else asks first.
  const wish=params.get("region"),picked=sessionStorage.getItem("iv-seat")===game+":"+wish;
  sessionStorage.removeItem("iv-seat");
  // The link of a public game keeps working for those who play in it.
  if(game&&(await api("games")).some(g=>g.id===game))return location.replace(picked?play(game):"/game/manage?id="+game);
  if(game&&picked)try{await api("join",{game,region:+wish});return location.replace(play(game))}catch(e){message(e.message)}
  if(code||game)try{return await find(game?{game}:{invite:code})}catch(e){error=e.message}
  document.title=t("pages.title",t("portal.join_game"));
  main.innerHTML=`<div class="gate"><section class="card"><h1>${t("portal.join_game")}</h1><form id="join">${input(t("pages.invite_code"),"invite","text",`autocomplete="off" spellcheck="false" placeholder="${t("portal.from_host")}" value="${esc(code)}"`)}${button(t("portal.find_game"))}</form>
    <p><a href="/game">${t("portal.back_my_games")}</a></p></section></div>`;
  $("#join .error").textContent=error;
  $("#join input").focus();
  submit("#join",data=>find({invite:data.invite.trim()}));
}

/* Account */
function account() {
  page(t("pages.account"),`<div class="grid">
    <section class="card"><h2>${t("pages.profile")}</h2><form id="profile">${profile(user)}${secret(t("pages.current_password"),false,"current")}${button(t("word.save"))}</form></section>
    <section class="card"><h2>${t("pages.password")}</h2><form id="password">${secret(t("pages.current_password"),false,"current")}${secret(t("pages.new_password"))}<small>${t("portal.other_devices_signed_out")}</small>${button(t("portal.change_password"))}</form></section>
    <section class="card"><div class="head"><h2>${t("pages.recovery_code")}</h2>${user.recovery?`<span class="pill live">${t("portal.saved")}</span>`:`<span class="pill hot">${t("portal.not_set")}</span>`}</div>
      <form id="recovery"><p>${user.recovery?t("portal.you_have_code_new"):t("portal.only_way_back_if")}</p>${secret(t("pages.current_password"),false,"current")}${button(user.recovery?t("portal.replace_code"):t("portal.create_code"),user.recovery?"ghost":"gold")}</form><output id="code"></output></section>
    <section class="card"><h2>${t("portal.other_devices")}</h2><form id="sessions"><p>${t("portal.sign_out_everywhere_except")}</p>${secret(t("pages.current_password"),false,"current")}${button(t("portal.sign_out_other_devices"),"ghost")}</form></section>
    <section class="card"><h2>${t("portal.your_data")}</h2><p>${t("portal.your_data_why")}</p><br><div class="line"><button class="ghost small" id="download">${icon("down")}${t("portal.download_data")}</button><a class="link" href="/privacy">${t("pages.cookies_more")}</a></div></section>
    <section class="card"><h2>${t("portal.delete_account")}</h2><p>${t("portal.name_email_seats_go")}</p><br><button class="danger small" id="erase">${t("portal.delete_my_account")}</button></section>
    </div>`,{lead:t("portal.playing_since",date(user.created)),controls:`<button class="ghost" id="logout">${icon("out")}${t("pages.sign_out")}</button>`});
  actions("#logout",async()=>{await api("logout",{});sessionStorage.removeItem("iv-return-game");location.replace("/")});
  for(const [id,url,text] of [["profile","profile",t("pages.profile_saved")],["password","password",t("portal.password_changed")],["sessions","signout-others",t("portal.other_devices_signed_out")]])
    submit("#"+id,async data=>{
      await api(url,data);
      session=await api("session");
      user=session.user;
      header();
      account();
      message(text);
    });
  submit("#recovery",async(data,form)=>{
    if(user.recovery&&!await ask(t("portal.replace_recovery_code"),t("portal.old_one_stops_working"),t("portal.replace")))return;
    const {code}=await api("recovery-code",data);
    form.hidden=true;
    user.recovery=true;
    $("#code").innerHTML=`<p>${t("portal.write_down_now_shown")}</p><br><div class="code"><code>${esc(code)}</code><button class="plain" aria-label="${t("portal.copy_code")}">${icon("copy")}</button></div>`;
    $("#code button").onclick=()=>copy(code,t("portal.copied_keep_somewhere_safe"));
  });
  actions("#download",async()=>{
    const file=new Blob([JSON.stringify(await api("my-data"),null,2)],{type:"application/json"}),link=document.createElement("a");
    link.href=URL.createObjectURL(file);
    link.download=t("portal.data_file")+".json";
    link.click();
    URL.revokeObjectURL(link.href);
  });
  actions("#erase",async()=>{
    const answer=await ask(t("portal.delete_account_2"),t("portal.cannot_be_undone"),t("word.delete"),{danger:true,fields:secret(t("pages.current_password"),false,"current")});
    if(!answer)return;
    await api("delete-account",answer);
    sessionStorage.removeItem("iv-return-game");
    location.replace("/");
  });
}

/* Tokens */
const GAINS=b=>b.tokens?["token",count("tokens",b.tokens),t("portal.gain_tokens")]:b.gold?["bank",count("gold",b.gold),t("portal.gain_gold")]:["star",count("influence",b.power),t("portal.gain_influence")];
async function store() {
  const mode=session.mode,open=session.store,local=mode==="local";
  const asked=params.get("game")||sessionStorage.getItem("iv-return-game")||"";
  if(params.has("game"))sessionStorage.setItem("iv-return-game",asked);
  let note=params.has("cancelled")?t("portal.checkout_cancelled_nothing_was"):"";
  if(params.has("order")) {
    try{note=(await api("confirm",{order:params.get("order")})).credited?t("portal.payment_received_tokens_here"):t("portal.payment_still_its_way")}
    catch(e){note=e.message}
  }
  if(params.size){history.replaceState(null,"","/game/credits");params.delete("order");params.delete("cancelled")}
  const wallet=await api("wallet");
  $("#balance").textContent=number(session.balance=wallet.balance);
  const unit=p=>p.cents/p.coins,dear=Math.max(...session.packs.map(unit)),best=session.packs.reduce((a,b)=>unit(b)<unit(a)?b:a,session.packs[0]);
  const how={local:t("portal.test_store_nothing_charged"),test:t("portal.test_store_pay_stripe"),live:t("portal.one_payment_euros_through")}[mode];
  page(t("word.tokens"),`<section class="card"><div class="head"><div class="big-number">${icon("token")}<span id="held">${number(wallet.balance)}</span></div>
      <a class="ghost" href="${/^[a-f0-9]{64}$/.test(asked)?play(asked):"/game"}">${icon("play")}${/^[a-f0-9]{64}$/.test(asked)?t("portal.back_game"):t("pages.my_games")}</a></div>${note?`<br><p class="gain" role="status">${esc(note)}</p>`:""}</section>
    ${open?`<h2 class="section-title">${t("portal.get_more")}</h2><div class="offers">${session.packs.map(p=>{
      const save=Math.round((1-unit(p)/dear)*100);
      return `<div class="offer ${p===best&&save?"best":""}">${save?`<span class="pill warm">${t("portal.save",save)}</span>`:""}<i class="gem">${icon("token")}</i><b>${number(p.coins)}</b><span>${t("pages.tokens")}</span><button class="${p===best?"gold":"ghost"}" data-pack="${p.code}">${money(p.cents)}</button></div>`}).join("")}</div>
      <p style="margin-top:14px">${how}${session.terms?` <a target="_blank" rel="noopener" href="${esc(session.terms)}">${t("pages.terms")}</a>`:""}</p>`:
      `<h2 class="section-title">${t("portal.get_more")}</h2><p class="empty">${t("portal.store_closed_now_you")}</p>`}
    <h2 class="section-title">${t("portal.what_they_do")}</h2><div class="uses">${session.boosts.map(b=>{const [k,gain,why]=GAINS(b);return `<div class="use">${icon(k)}<div><b>${gain}</b><small>${count("tokens",b.cost)} · ${why}</small></div></div>`}).join("")}</div>
    <p style="margin-top:14px">${t("portal.spend_them_inside_game")}</p>
    ${wallet.pending.length?`<h2 class="section-title">${t("portal.waiting_payment")}</h2><div class="card rows">${wallet.pending.map(p=>`<div class="row"><b class="grow">${count("tokens",p.coins)}</b><button class="ghost small" data-order="${p.id}">${t("portal.check")}</button></div>`).join("")}</div>`:""}
    <h2 class="section-title">${t("portal.history")}</h2>
    ${wallet.entries.length?`<div class="card rows">${wallet.entries.map(e=>`<div class="row"><div class="grow"><b>${esc(e.description)}</b><small>${date(e.created)}${e.campaign?" · "+esc(e.campaign):""}${e.cents?" · "+money(e.cents):""}</small></div>${e.refunded?`<span class="pill hot">${t("pages.refunded")}</span>`:""}<b class="${e.amount>0?"gain":""}">${e.amount>0?"+":""}${number(e.amount)}</b></div>`).join("")}</div>`:`<p class="empty">${t("pages.nothing_yet")}</p>`}`);
  actions("[data-order]",({order})=>location.href="/game/credits?order="+order);
  actions("[data-pack]",async({pack},btn)=>{
    const p=session.packs.find(p=>p.code===pack);
    if(!await ask(t("portal.for_money",count("tokens",p.coins),money(p.cents)),how,local?t("portal.add_tokens"):t("portal.go_checkout")))return;
    btn.dataset.nonce??=nonce();
    const result=await api("checkout",{pack,nonce:btn.dataset.nonce});
    if(result.url)location.assign(result.url);
    else{await store();message(t("portal.added",count("tokens",p.coins)))}
  });
}

async function start() {
  session=await api("session");
  user=session.user;
  header();
  if(/^\/game\/(login|register|recover)$/.test(path))return user?location.replace(destination):auth(path.split("/").pop());
  // An invitation shows the game first and asks for an account when it is time to sit down.
  if(!user)return location.replace("/game/"+(path==="/game/join"||path==="/game/new"?"register":"login")+"?next="+encodeURIComponent(path+location.search));
  switch(path) {
    case "/game/credits":case "/credits":return store();
    case "/game/account":case "/account":return account();
    case "/game/new":return choose();
    case "/game/join":return join();
    case "/game/manage":return manage();
    default:return dashboard();
  }
}
start().catch(e=>{main.innerHTML=`<div class="gate"><section class="card"><h1>${t("pages.did_not_work")}</h1><p>${esc(e.message)}</p><br><a class="gold" href="/game">${t("pages.my_games")}</a></section></div>`});
consent();
addEventListener("pageshow",e=>{if(e.persisted)location.reload()});
