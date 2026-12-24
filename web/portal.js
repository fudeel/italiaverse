// The players' own pages: games, one game, a new game, the token store and the account.
import {$,$$,esc,money,number,count,date,gameDate,gameTime,ago,dayLength,nonce,play,icon,crest,logo,foot,message,ask,api as call,submit,actions,copy,input,button} from "./kit.js";
import {HUES,SEATS} from "./regions.js";
import {draw,regions as shapes} from "./atlas.js";
import {raise} from "./stage.js";

const main=$("#content"),path=location.pathname.replace(/\/$/,"")||"/game",params=new URLSearchParams(location.search);
const next=params.get("next");
const destination=/^\/(?:(?:game(?:\/(?:play|account|new|credits|join|manage))?|credits|account|dashboard)(?:\?[a-zA-Z0-9=&%_-]*)?|admin)$/.test(next)?next:"/game";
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
  const nav=user?[["/game","flag","My games"],["/game/credits","token","Tokens"],["/game/account","user","Account"],...(session.admin?[["/admin","shield","Admin"]]:[])]:[];
  const here=path.startsWith("/game/")&&!/credits|account/.test(path)?"/game":path;
  $("#mast").innerHTML=`${logo("/")}<nav aria-label="Main">${nav.map(([url,k,label])=>`<a class="${here===url?"on":""}" ${here===url?'aria-current="page"':""} href="${url}">${icon(k)}${label}</a>`).join("")}</nav>
    <div class="tools">${user?`<a class="purse" href="/game/credits" aria-label="Your tokens">${icon("token")}<b id="balance">${number(session.balance)}</b></a>`:
    `<a class="plain" href="${authLink("login")}">Sign in</a><a class="gold small" href="${authLink("register")}">Play</a>`}</div>`;
  $(".banner")?.remove();
  if(session.notice)$("#mast").insertAdjacentHTML("beforebegin",`<p class="banner">${icon("bell")}${esc(session.notice)}</p>`);
  $("#foot").innerHTML=foot(session);
}
function page(title,html,{lead="",controls="",back=""}={}) {
  document.title=title+" · Garibaldi";
  const still=!!$(".page");
  main.innerHTML=`<section class="page ${still?"still":""}"><div class="page-heading"><div>${back?`<a class="crumb" href="${back}">${icon("back")}My games</a>`:""}<h1>${esc(title)}</h1>${lead?`<p>${lead}</p>`:""}</div>
    <div class="line">${controls}</div></div>${html}</section>`;
}
const dot=r=>`<i class="dot" style="background:${HUES[r]}"></i>`;
const region=r=>`<span class="seat">${dot(r)}${esc(session.regions[r])}</span>`;
const face=(name,r,online)=>`<span class="face ${online?"on":""}" style="--hue:${HUES[r]}">${esc([...name][0]?.toUpperCase()||"?")}</span>`;
const speed=n=>n===0?"Paused":n===1?"Normal":n+"× faster";
function state(g) {
  if(g.finished)return `<span class="pill ${g.won?"warm":""}">${icon("trophy")}${g.won?"You won":"Finished"}</span>`;
  if(g.closed)return `<span class="pill hot">${icon("lock")}Closed</span>`;
  if(g.pace===0)return `<span class="pill cool">${icon("pause")}Paused</span>`;
  return `<span class="pill live">${g.pace>1?g.pace+"× speed":"Running"}</span>`;
}
const place=n=>n+(n%100>10&&n%100<14?"th":["th","st","nd","rd"][n%10]||"th");

/* Sign in */
const secret=(label="Password",fresh=true,name="password")=>input(label,name,"password",fresh?'autocomplete="new-password" minlength="12" placeholder="At least 12 characters"':'autocomplete="current-password"');
const profile=(u={})=>input("Player name","name","text",`autocomplete="nickname" maxlength="20" placeholder="Other players see this" value="${esc(u.name||"")}"`)+
  input("Email","email",u.email&&!u.email.includes("@")?"text":"email",`autocomplete="email" placeholder="you@example.com" value="${esc(u.email||"")}"`);
function auth(screen) {
  const register=screen==="register",recover=screen==="recover";
  const title=register?"Create your account":recover?"Reset your password":"Welcome back";
  document.title=title+" · Garibaldi";
  const closed=register&&!session.signups;
  main.innerHTML=`<div class="gate"><section class="card"><h1>${title}</h1>
    ${closed?`<p>New accounts are closed for now. ${session.support?"Write to support for help.":"Please come back later."}</p>`:`<form id="access">${register?profile():input("Email or user name","email","text",'autocomplete="username" autocapitalize="none" spellcheck="false"')}
    ${recover?input("Recovery code","code","text",'autocomplete="off" placeholder="From your account page"'):""}
    ${secret(recover?"New password":"Password",register||recover)}
    ${register||recover?"":`<a class="link" href="${authLink("recover")}">Forgot your password?</a>`}
    ${register&&(session.terms||session.privacy)?`<small>By playing you accept the ${[["terms",session.terms],["privacy policy",session.privacy]].filter(([,url])=>url).map(([name,url])=>`<a class="link" target="_blank" rel="noopener" href="${esc(url)}">${name}</a>`).join(" and ")}.</small>`:""}
    ${button(register?"Start playing":recover?"Reset password":"Sign in")}</form>`}
    <p>${register||recover?`Already playing? <a href="${authLink("login")}">Sign in</a>`:`New here? <a href="${authLink("register")}">Create an account</a>`}</p>
  </section></div>`;
  if(closed)return;
  $("#access input").focus();
  submit("#access",async data=>{
    // An administrator lands on the dashboard, unless they were on their way somewhere.
    const {admin}=await api(screen,data);
    location.replace(admin&&destination==="/game"?"/admin":destination);
  });
}

/* My games */
async function dashboard() {
  const [games,open]=await Promise.all([api("games"),api("public")]),active=games.filter(g=>!g.archived),old=games.filter(g=>g.archived);
  const card=g=>`<article class="card game">
    <a class="sea" href="${g.closed?"/game/manage?id="+g.id:play(g.id)}" data-map="${g.id}" aria-label="${g.closed?"Open":"Play"} ${esc(g.title)}"><span class="badges">${state(g)}${g.public?`<span class="pill warm">${icon("globe")}Public</span>`:""}${g.players>1?`<span class="pill">${icon("people")}${g.online?g.online+" of "+g.players+" online":g.players+" players"}</span>`:""}</span></a>
    <div class="game-body"><div><h3>${esc(g.title)}</h3><div class="where">${region(g.region)}</div></div>
    <div class="stats"><div><b>${place(g.rank)}</b><small>in Italy</small></div><div><b>${g.land}</b><small>${g.land===1?"province":"provinces"}</small></div><div><b>${gameDate(g.minute).replace(/ \d+$/,"")}</b><small>${gameDate(g.minute).slice(-4)}</small></div></div>
    <div class="line">${g.closed?"":`<a class="gold small" href="${play(g.id)}">${g.finished?icon("trophy")+"See the result":icon("play")+"Play"}</a>`}
      <a class="ghost small" href="/game/manage?id=${g.id}">${icon("gear")}Manage</a></div></div></article>`;
  const others=open.filter(g=>!g.joined);
  const offer=g=>`<div class="row public"><div class="grow"><b>${esc(g.title)}</b>${g.about?`<span>${esc(g.about)}</span>`:""}<small>${g.pace?"A day takes "+dayLength(g.pace):"Paused"} · ${gameDate(g.minute)}${g.boosts?"":" · no tokens"}</small></div><span class="pill">${icon("people")}${g.players} of ${g.places}</span>${g.open?`<a class="gold small" href="/game/join?game=${g.id}">Join</a>`:`<small>${g.players>=g.places?"Full":"Closed"}</small>`}</div>`;
  page("My games",`<div class="games">${active.map(card).join("")}<a class="card new-game" href="/game/new"><i>${icon("add")}</i>New private game<small>Alone or with friends you invite</small></a></div>
    <h2 class="section-title">${icon("globe")}Public games</h2>${others.length?`<div class="rows card">${others.map(offer).join("")}</div>`:`<p class="empty">${open.length?"You are in every public game.":"No public games right now."}</p>`}
    ${old.length?`<details><summary class="section-title">${icon("arrow")}Archived · ${old.length}</summary><div class="rows card">${old.map(g=>`<div class="row">${dot(g.region)}<div class="grow"><b>${esc(g.title)}</b><small>${esc(session.regions[g.region])} · ${gameDate(g.minute)}</small></div><button class="ghost small" data-restore="${g.id}">Restore</button></div>`).join("")}</div></details>`:""}`,
    {lead:`Hello, ${esc(user.name)}.`,controls:`<a href="/game/join" class="ghost">${icon("people")}Join with a code</a>`});
  for(const g of active)draw($(`[data-map="${g.id}"]`),g.owners,{mine:g.region}).catch(()=>{});
  actions("[data-restore]",async({restore:id})=>{await api("archive",{id,archived:false});await dashboard()});
}

/* One game: how it goes, who plays, and the host's controls */
async function manage() {
  const id=params.get("id")||"";
  const room=await api("room",{id});
  const g={...room,won:room.result?.won},link=location.origin+"/game/join?code="+g.invite;
  const you=g.you,rank=g.standings.findIndex(s=>s.region===g.region)+1,over=g.finished||g.closed;
  const best=[...g.goals].sort((a,b)=>b.share-a.share);
  const goal=(p,i)=>`<details class="goal" ${i?"":"open"}><summary><b>${esc(p.title)}</b><span>${p.streak?`<span class="pill warm">${p.streak} of ${p.nights} nights</span> `:""}${p.share}%</span><div class="meter ${i?"":"hot"}"><i style="--v:${p.share}"></i></div></summary>
    <ul>${p.goals.map(q=>`<li class="${q.met?"met":""}"><span>${esc(q.label)}</span><b>${q.binary?q.met?"Yes":"No":number(q.value)+" / "+number(q.target)}</b></li>`).join("")}${p.nights?`<li><span>Then hold it for</span><b>${count(p.nights,"night")}</b></li>`:""}</ul></details>`;
  const top=g.standings.map((s,i)=>({...s,n:i+1})).filter(s=>s.n<=5||s.region===g.region);
  page(g.title,`<div class="duo"><div class="stack">
    <section class="card board" id="board"><div class="board-info">${state(g)}<span class="pill">${icon("clock")}<span id="clock">${gameTime(g.minute)}</span></span><span class="pill">${dot(g.region)}${esc(session.regions[g.region])}</span></div></section>
    ${g.result?`<section class="card"><h2>${g.result.won?"Victory":"The game is over"}</h2><p>${esc(g.result.text)}</p></section>`:""}
    <section class="card"><div class="stats four">${[[place(rank),"in Italy"],[you.land,you.land===1?"province":"provinces"],[number(you.gold),"gold"],[(you.income>0?"+":"")+number(you.income),"gold a day"],[number(you.power),"influence"],[number(you.tokens),"tokens here"],[number(you.troops),"troops"],[you.happiness+"%","happiness"]]
      .map(([v,name])=>`<div><b>${v}</b><small>${name}</small></div>`).join("")}</div></section>
    <section class="card"><h2>Ways to win</h2>${best.slice(0,3).map(goal).join("")}${best.length>3?`<details><summary>${icon("arrow")}${best.length-3} more</summary>${best.slice(3).map((p,i)=>goal(p,i+1)).join("")}</details>`:""}</section>
    <section class="card"><h2>Latest news</h2><ul class="feed">${g.events.map(e=>`<li class="${e.mine?"mine":""}"><small>${gameTime(e.at)}</small><span>${esc(e.text)}</span></li>`).join("")}</ul></section>
  </div><div class="stack">
    ${g.host&&!over?`<section class="card"><div class="head"><h2>Clock</h2><small>One day takes ${g.pace?dayLength(g.pace):"a break"}</small></div>
      <div class="tabs" role="group" aria-label="Clock">${g.paces.map(n=>`<button class="${n===g.pace?"on":""}" aria-pressed="${n===g.pace}" data-pace="${n}" title="${speed(n)}">${n?n+"×":icon("pause")+"Pause"}</button>`).join("")}</div></section>`:""}
    ${g.host&&!over?`<section class="card"><h2>Invite friends</h2>${g.invite?`<div class="stack"><div class="code"><code>${esc(g.invite)}</code><button class="plain" data-copy="${esc(g.invite)}" aria-label="Copy the code">${icon("copy")}</button></div>
      <div class="line"><button class="gold small" data-copy="${esc(link)}">${icon("link")}Copy link</button><button class="ghost small" data-op="invite">New code</button><button class="plain" data-op="revoke">Turn off</button></div></div>`:
      `<p>Anyone with the code can take a free region.</p><br><button class="gold small" data-op="invite">${icon("add")}Create an invite</button>`}</section>`:""}
    ${g.public&&!over?`<section class="card"><h2>Public game</h2><p>${g.about?esc(g.about)+"<br>":""}${g.pace?"A day takes "+dayLength(g.pace)+".":"The clock is paused."} Everybody can join. The administrators set the speed and the rules.</p><br><button class="ghost small" data-copy="${esc(location.origin+"/game/join?game="+id)}">${icon("link")}Copy link</button></section>`:""}
    <section class="card"><div class="head"><h2>Players</h2><small>${g.free.length?count(g.free.length,"free region"):""}</small></div><div class="rows">${g.players.map(p=>`<div class="row">${face(p.name,p.region,p.online)}<div class="grow"><b>${esc(p.name)}${p.you?" (you)":""}</b><small>${esc(session.regions[p.region])} · ${p.host?"host":p.online?"online":ago(p.seen/1000)}</small></div>
      ${g.host&&!p.you&&!g.closed?`<div class="line">${over?"":`<button class="plain" data-transfer="${p.region}" title="Make host" aria-label="Make ${esc(p.name)} the host">${icon("crown")}</button><button class="plain" data-remove="${p.region}" title="Remove" aria-label="Remove ${esc(p.name)}">${icon("close")}</button>`}</div>`:""}</div>`).join("")}</div></section>
    <section class="card"><h2>Standings</h2><div class="rows">${top.map(s=>`<div class="row"><b>${s.n}</b><div class="grow"><b class="${s.region===g.region?"gain":""}">${region(s.region)}</b></div><small>${count(s.land,"province")}</small><b>${number(s.score)}</b></div>`).join("")}</div></section>
    <section class="card"><h2>Settings</h2><div class="line">${g.host?`<button class="ghost small" id="rename">Rename</button>`:""}<button class="ghost small" id="archive">Archive</button>
      ${g.host?`${g.finished?"":`<button class="ghost small" id="close">${g.closed?"Reopen":"Close"}</button>`}<button class="danger small" id="delete">Delete</button>`:`<button class="danger small" id="leave">${g.finished?"Remove from my list":"Leave"}</button>`}</div></section>
  </div></div>`,{back:"/game",controls:g.closed?"":`<a class="gold" href="${play(id)}">${icon(g.finished?"trophy":"play")}${g.finished?"See the result":"Play"}</a>`});
  draw($("#board"),g.owners,{mine:g.region,whole:true}).catch(()=>{});
  const change=async(op,more={},done)=>{await api("manage",{id,op,...more});await manage();if(done)message(done)};
  actions("[data-pace]",({pace})=>change("pace",{pace:+pace},pace==="0"?"The game is paused for everyone.":"Clock set to "+pace+"×."));
  actions("[data-copy]",({copy:text})=>copy(text,"Copied. Send it to your friends."));
  actions("[data-op]",async({op})=>{
    if(g.invite&&!await ask(op==="revoke"?"Turn off invites?":"Make a new code?","The old code and link stop working.",op==="revoke"?"Turn off":"New code"))return;
    await change(op);
  });
  const name=r=>g.players.find(p=>p.region===+r).name;
  actions("[data-transfer]",async({transfer})=>{
    if(await ask(`Make ${name(transfer)} the host?`,"They get the clock, the invites and these settings. You keep your region.","Make host"))await change("transfer",{region:+transfer});
  });
  actions("[data-remove]",async({remove})=>{
    if(await ask(`Remove ${name(remove)}?`,`The computer takes over ${session.regions[remove]}. Its land and army stay.`,"Remove",{danger:true}))await change("remove",{region:+remove});
  });
  const on=(id,action)=>$(id)&&actions(id,action);
  on("#rename",async()=>{
    const answer=await ask("Rename the game","","Save",{fields:input("Name","title","text",`maxlength="48" value="${esc(g.title)}"`)});
    if(answer)await change("rename",answer);
  });
  on("#archive",async()=>{await api("archive",{id,archived:true});location.href="/game"});
  on("#close",async()=>{
    if(g.closed)return change("reopen",{},"The game is open again.");
    if(await ask("Close this game?","Nobody can play until you open it again, and the clock stops.","Close"))await change("close");
  });
  on("#delete",async()=>{
    if(await ask("Delete this game?","It disappears for every player, for good.","Delete",{danger:true})){await api("manage",{id,op:"delete"});location.href="/game"}
  });
  on("#leave",async()=>{
    if(await ask("Leave this game?",g.finished?"It disappears from your list.":`The computer takes over ${session.regions[g.region]}.`,"Leave",{danger:true})){await api("manage",{id,op:"leave"});location.href="/game"}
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
  document.title=(seat?"Join a game":"New private game")+" · Garibaldi";
  main.innerHTML=`<div class="setup"><div class="picker" id="picker"></div><div class="panel">
    <div><a class="crumb" href="/game">${icon("back")}My games</a><h1>${seat?esc(seat.title):"New private game"}</h1>${seat?.about?`<p>${esc(seat.about)}</p>`:""}</div>
    <div class="chosen"><span class="face" id="face"></span><div><h3 id="name"></h3><small id="about"></small></div></div>
    <form id="create"><label>Region<select name="region" id="region">${session.regions.map((name,i)=>`<option value="${i}" ${free.includes(i)?"":"disabled"}>${esc(name)}${free.includes(i)?"":" · taken"}</option>`).join("")}</select></label>
      ${seat?`<small>${count(seat.players,"player")} · ${gameDate(seat.minute)} · ${seat.pace?"a day takes "+dayLength(seat.pace):"paused"}</small>`:`${input("Name","title","text",'maxlength="48" value="Italian Republic"')}
      <fieldset class="choice"><legend>Who plays?</legend>
        <label><input type="radio" name="access" value="solo" checked>${icon("user")}<span>Just me</span><small>Against the computer</small></label>
        <label><input type="radio" name="access" value="invite">${icon("people")}<span>Friends</span><small>With an invite link</small></label></fieldset>`}
      ${free.length?button(icon("play")+(seat?"Take this region":"Start")):"<p>This game takes no more players.</p>"}
      ${seat?"":"<small>The clock starts at once and keeps running while you are away. You can pause it any time.</small>"}</form></div></div>`;
  const show=r=>{
    if(!free.includes(r))return message(session.regions[r]+" is taken.");
    chosen=r;
    $("#region").value=r;
    $("#face").style.setProperty("--hue",HUES[r]);
    $("#face").textContent=session.regions[r][0];
    $("#name").textContent=session.regions[r];
    $("#about").textContent=SEATS[r]+(counts?" · "+count(counts[r],"province"):"");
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
      if(r>=0)tip.textContent=session.regions[r]+(free.includes(r)?"":" · taken");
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
  submit("#create",async data=>{
    const {id}=await api(seat?"join":"create",{...code,region:chosen,title:data.title,shared:data.access==="invite"});
    location.href=data.access==="invite"?"/game/manage?id="+id:play(id);
  });
}
async function join() {
  const find=async code=>choose(code,await api("invite",code));
  const code=(params.get("code")||"").trim(),game=params.get("game");
  let error="";
  // The link of a public game keeps working for those who play in it.
  if(game&&(await api("games")).some(g=>g.id===game))return location.replace("/game/manage?id="+game);
  if(code||game)try{return await find(game?{game}:{invite:code})}catch(e){error=e.message}
  document.title="Join a game · Garibaldi";
  main.innerHTML=`<div class="gate"><section class="card"><h1>Join a game</h1><form id="join">${input("Invite code","invite","text",`autocomplete="off" spellcheck="false" placeholder="From the host" value="${esc(code)}"`)}${button("Find the game")}</form>
    <p><a href="/game">Back to my games</a></p></section></div>`;
  $("#join .error").textContent=error;
  $("#join input").focus();
  submit("#join",data=>find({invite:data.invite.trim()}));
}

/* Account */
function account() {
  page("Account",`<div class="grid">
    <section class="card"><h2>Profile</h2><form id="profile">${profile(user)}${secret("Current password",false,"current")}${button("Save")}</form></section>
    <section class="card"><h2>Password</h2><form id="password">${secret("Current password",false,"current")}${secret("New password")}<small>Other devices are signed out.</small>${button("Change password")}</form></section>
    <section class="card"><div class="head"><h2>Recovery code</h2>${user.recovery?'<span class="pill live">Saved</span>':'<span class="pill hot">Not set</span>'}</div>
      <form id="recovery"><p>${user.recovery?"You have a code. A new one replaces it.":"The only way back in if you forget your password."}</p>${secret("Current password",false,"current")}${button(user.recovery?"Replace the code":"Create a code",user.recovery?"ghost":"gold")}</form><output id="code"></output></section>
    <section class="card"><h2>Other devices</h2><form id="sessions"><p>Sign out everywhere except here.</p>${secret("Current password",false,"current")}${button("Sign out other devices","ghost")}</form></section>
    <section class="card"><h2>Delete account</h2><p>Your name, email and seats go for good. Games you host pass to another player. Tokens are lost.</p><br><button class="danger small" id="erase">Delete my account</button></section>
    </div>`,{lead:"Playing since "+date(user.created),controls:`<button class="ghost" id="logout">${icon("out")}Sign out</button>`});
  actions("#logout",async()=>{await api("logout",{});sessionStorage.removeItem("iv-return-game");location.replace("/")});
  for(const [id,url,text] of [["profile","profile","Profile saved."],["password","password","Password changed."],["sessions","signout-others","Other devices are signed out."]])
    submit("#"+id,async data=>{
      await api(url,data);
      session=await api("session");
      user=session.user;
      header();
      account();
      message(text);
    });
  submit("#recovery",async(data,form)=>{
    if(user.recovery&&!await ask("Replace your recovery code?","The old one stops working.","Replace"))return;
    const {code}=await api("recovery-code",data);
    form.hidden=true;
    user.recovery=true;
    $("#code").innerHTML=`<p>Write it down now. It is shown only once and works once.</p><br><div class="code"><code>${esc(code)}</code><button class="plain" aria-label="Copy the code">${icon("copy")}</button></div>`;
    $("#code button").onclick=()=>copy(code,"Copied. Keep it somewhere safe.");
  });
  actions("#erase",async()=>{
    const answer=await ask("Delete your account?","This cannot be undone.","Delete",{danger:true,fields:secret("Current password",false,"current")});
    if(!answer)return;
    await api("delete-account",answer);
    sessionStorage.removeItem("iv-return-game");
    location.replace("/");
  });
}

/* Tokens */
const GAINS=b=>b.tokens?["token",count(b.tokens,"token"),"to finish building and training at once"]:b.gold?["bank",number(b.gold)+" gold","for your treasury"]:["star",number(b.power)+" influence","for your diplomacy"];
async function store() {
  const mode=session.mode,open=session.store,local=mode==="local";
  const asked=params.get("game")||sessionStorage.getItem("iv-return-game")||"";
  if(params.has("game"))sessionStorage.setItem("iv-return-game",asked);
  let note=params.has("cancelled")?"Checkout cancelled. Nothing was charged.":"";
  if(params.has("order")) {
    try{note=(await api("confirm",{order:params.get("order")})).credited?"Payment received. Your tokens are here.":"Your payment is still on its way."}
    catch(e){note=e.message}
  }
  if(params.size){history.replaceState(null,"","/game/credits");params.delete("order");params.delete("cancelled")}
  const wallet=await api("wallet");
  $("#balance").textContent=number(session.balance=wallet.balance);
  const unit=p=>p.cents/p.coins,dear=Math.max(...session.packs.map(unit)),best=session.packs.reduce((a,b)=>unit(b)<unit(a)?b:a,session.packs[0]);
  const how={local:"Test store: nothing is charged, and these tokens stay on this computer.",test:"Test store: pay with a Stripe test card. These tokens stay in the test wallet.",live:"One payment in euros through Stripe, no subscription."}[mode];
  page("Tokens",`<section class="card"><div class="head"><div class="big-number">${icon("token")}<span id="held">${number(wallet.balance)}</span></div>
      <a class="ghost" href="${/^[a-f0-9]{64}$/.test(asked)?play(asked):"/game"}">${icon("play")}${/^[a-f0-9]{64}$/.test(asked)?"Back to the game":"My games"}</a></div>${note?`<br><p class="gain" role="status">${esc(note)}</p>`:""}</section>
    ${open?`<h2 class="section-title">Get more</h2><div class="offers">${session.packs.map(p=>{
      const save=Math.round((1-unit(p)/dear)*100);
      return `<div class="offer ${p===best&&save?"best":""}">${save?`<span class="pill warm">${save}% off</span>`:""}<i class="gem">${icon("token")}</i><b>${number(p.coins)}</b><span>tokens</span><button class="${p===best?"gold":"ghost"}" data-pack="${p.code}">${money(p.cents)}</button></div>`}).join("")}</div>
      <p style="margin-top:14px">${how}${session.terms?` <a target="_blank" rel="noopener" href="${esc(session.terms)}">Terms</a>`:""}</p>`:
      `<h2 class="section-title">Get more</h2><p class="empty">The store is closed for now. You can still spend the tokens you have.</p>`}
    <h2 class="section-title">What they do</h2><div class="uses">${session.boosts.map(b=>{const [k,gain,why]=GAINS(b);return `<div class="use">${icon(k)}<div><b>${gain}</b><small>${count(b.cost,"token")} · ${why}</small></div></div>`}).join("")}</div>
    <p style="margin-top:14px">Spend them inside a game: open the token menu in the top bar.</p>
    ${wallet.pending.length?`<h2 class="section-title">Waiting for payment</h2><div class="card rows">${wallet.pending.map(p=>`<div class="row"><b class="grow">${count(p.coins,"token")}</b><button class="ghost small" data-order="${p.id}">Check</button></div>`).join("")}</div>`:""}
    <h2 class="section-title">History</h2>
    ${wallet.entries.length?`<div class="card rows">${wallet.entries.map(e=>`<div class="row"><div class="grow"><b>${esc(e.description)}</b><small>${date(e.created)}${e.campaign?" · "+esc(e.campaign):""}${e.cents?" · "+money(e.cents):""}</small></div>${e.refunded?'<span class="pill hot">Refunded</span>':""}<b class="${e.amount>0?"gain":""}">${e.amount>0?"+":""}${number(e.amount)}</b></div>`).join("")}</div>`:'<p class="empty">Nothing yet.</p>'}`);
  actions("[data-order]",({order})=>location.href="/game/credits?order="+order);
  actions("[data-pack]",async({pack},btn)=>{
    const p=session.packs.find(p=>p.code===pack);
    if(!await ask(count(p.coins,"token")+" for "+money(p.cents),how,local?"Add tokens":"Go to checkout"))return;
    btn.dataset.nonce??=nonce();
    const result=await api("checkout",{pack,nonce:btn.dataset.nonce});
    if(result.url)location.assign(result.url);
    else{await store();message(count(p.coins,"token")+" added.")}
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
start().catch(e=>{main.innerHTML=`<div class="gate"><section class="card"><h1>That did not work</h1><p>${esc(e.message)}</p><br><a class="gold" href="/game">My games</a></section></div>`});
addEventListener("pageshow",e=>{if(e.persisted)location.reload()});
