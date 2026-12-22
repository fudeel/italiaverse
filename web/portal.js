import {drawAtlas} from "./atlas.js";

const $=s=>document.querySelector(s);
const main=$("#content");
const path=location.pathname.replace(/\/$/,"")||"/";
const params=new URLSearchParams(location.search);
const esc=value=>String(value).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const money=cents=>"€"+(cents/100).toFixed(2);
const date=t=>new Date(t*1000).toLocaleDateString("en-GB",{day:"numeric",month:"short",year:"numeric"});
const gameDate=m=>new Date(Date.UTC(2026,0,1,0,m)).toLocaleDateString("en-GB",{day:"numeric",month:"short",year:"numeric",timeZone:"UTC"});
const nonce=()=>Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,"0")).join("");
const play=id=>"/game/play?id="+id;
const next=params.get("next");
const destination=/^\/(?:game(?:\/(?:play|account|new|credits|join))?|credits|account|dashboard)(?:\?[a-zA-Z0-9=&%_-]*)?$/.test(next)?next:"/game";
const authLink=screen=>"/game/"+screen+"?next="+encodeURIComponent(destination);
let session, user, timer;
function message(s){
  $("#message").textContent=s;
  clearTimeout(timer);
  timer=setTimeout(()=>$("#message").textContent="",5500);
}
function ask(title,body,button){
  const dialog=$("#confirm");
  $("#confirm h2").textContent=title;
  $("#confirm p").textContent=body;
  $('#confirm [value="ok"]').textContent=button;
  dialog.returnValue="";
  dialog.querySelectorAll("button").forEach(b=>b.onclick=()=>dialog.close(b.value));
  dialog.showModal();
  return new Promise(resolve=>dialog.onclose=()=>resolve(dialog.returnValue==="ok"));
}
async function api(name,data){
  const res=await fetch("/api/"+name,data?{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(data)}:{});
  const payload=await res.json();
  if(!res.ok){
    if(res.status===401 && user) location.replace("/game/login?next="+encodeURIComponent(path+location.search));
    throw Error(payload.error||"Please try again.");
  }
  return payload;
}
function submit(id,action){
  const form=$(id);
  form.onsubmit=async e=>{
    e.preventDefault();
    const button=form.querySelector("[type=submit]");
    if(button.disabled)return;
    const data=Object.fromEntries(new FormData(form));
    button.disabled=true;
    const error=form.querySelector(".error");
    error.textContent="";
    try {await action(data,form);}
    catch(e){error.textContent=e.message;}
    finally {button.disabled=false;}
  };
}
function actions(selector,handler){
  document.querySelectorAll(selector).forEach(button=>button.onclick=async()=>{
    button.disabled=true;
    try{await handler(button.dataset,button);}
    catch(e){message(e.message);}
    finally{button.disabled=false;}
  });
}

const icons={
  play:"M7 4 20 12 7 20Z",arrow:"M4 12H20M13 5 20 12 13 19",down:"M12 4V20M5 13 12 20 19 13",
  user:"M5 21v-2a7 5 0 0 1 14 0v2M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
  coins:"M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M8 8l4 9 4-9M7 8h3m4 0h3",
  add:"M12 4V20M4 12H20",check:"M4 12l5 5L20 6",copy:"M8 8H20V21H8ZM4 16V3H15",
  flag:"M5 22V3M5 4c6-5 8 4 15 0v10c-7 4-9-5-15 0",shield:"M12 2 21 6v5q0 7-9 11Q3 18 3 11V6ZM8 12l3 3 5-6",
  bank:"M2 9 12 3 22 9ZM3 21H21M5 18V11M10 18V11M14 18V11M19 18V11",
  people:"M9 10a3 3 0 1 1 0-6 3 3 0 1 1 0 6ZM2 20v-2a7 5 0 0 1 14 0v2M15 4q6 3 0 6m2 3q5 1 5 7",
  globe:"M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2Q3 12 12 22Q21 12 12 2",
  trophy:"M6 4H18V9Q18 15 12 16Q6 15 6 9ZM6 6H2Q2 12 7 12M18 6H22Q22 12 17 12M12 16V21M7 21H17"
};
const icon=k=>`<svg class="icon" aria-hidden="true" viewBox="0 0 24 24"><path d="${icons[k]}" ${k==="play"?'fill="currentColor"':""}/></svg>`;
const logo=`<a class="brand" href="/" aria-label="ItaliaVersalis home"><svg viewBox="0 0 54 54" aria-hidden="true"><defs><clipPath id="escutcheon"><path d="M15 13H39V28Q37 35 27 41Q17 35 15 28Z"/></clipPath></defs>
<g clip-path="url(#escutcheon)"><path fill="#40977b" d="M15 13h8v28h-8Z"/><path fill="#f3ead2" d="M23 13h8v28h-8Z"/><path fill="#c95845" d="M31 13h8v28h-8Z"/></g>
<path d="M27 1l2 4 5 1-4 3 1 4-4-2-4 2 1-4-4-3 5-1Z" fill="currentColor"/>
${[1,-1].map(s=>`<g transform="translate(${s===1?0:54}) scale(${s} 1)" fill="currentColor">
<path d="M30 50 Q-3 39 11 15" fill="none" stroke="currentColor" stroke-width="1.5"/>
${[[-1,0],[1,1],[2,2],[4,3],[7,4],[12,5]].map(([x,i])=>`<path transform="translate(${8+x+(i-2)**2*.38} ${20+5*i}) rotate(${-8-13*i})" d="M0 5Q-6 0-5-6Q1-3 0 5"/>`).join("")}</g>`).join("")}
</svg><span>ItaliaVersalis</span></a>`;
function header(){
  const home=path==="/";
  const nav=home?[["/#overview","Overview"],["/#guide","How to play"],["/#victory","Victory paths"]]:
    user?[["/game","Campaigns"],["/game/credits","Credits"],["/game/account","Account"]]:[];
  $("#mast").innerHTML=`${logo}<nav>${nav.map(([url,label])=>`<a class="${path===url?"active":""}" href="${url}">${label}</a>`).join("")}</nav>
    <div class="tools">${user?`<a class="purse" href="/game/credits">${icon("coins")} <b id="mini-balance">${session.balance}</b></a>
    <a class="outline small" href="${home?"/game":"/game/account"}">${home?"Dashboard":esc(user.name)}</a>`:
    `<a href="${authLink("login")}">Sign in</a><a class="outline small" href="${authLink("register")}">Create account</a>`}</div>`;
}
const goals=[
  ["Diplomacy","Keep eight mutual supporters and four trade pacts for five peaceful midnights."],
  ["Trade leadership","Deliver 2,000 goods to foreign markets, trade with four partners and stay at peace for three midnights."],
  ["Cultural influence","Earn strong support from six governments, enact Cultural exchange and maintain 75% happiness for four peaceful midnights."],
  ["Civic prosperity","Build markets and fountains everywhere. Keep average employment and happiness at 85% for five peaceful midnights."],
  ["Scientific breakthrough","Complete the three satellite projects over nine peaceful midnights, with a market and fountains in one province."],
  ["Coalition","Form a coalition of three to five players. Hold 126 territorial points together for five peaceful midnights."],
  ["Territorial dominance","Secure 106 territorial points for three midnights. Regional capitals count for six each."],
  ["Italian unification","Bring all 110 provinces under one government through negotiations, influence or military action."],
  ["World score","Lead the world rankings on 1 January 2027 if no other government wins first."]
];
function home(){
  document.body.className="home";
  main.innerHTML=`<section class="hero" id="overview">
    <div class="chart" id="chart"></div>
    <div class="hero-copy">
      <div class="eyebrow"><i class="flag"></i>Modern grand strategy</div>
      <h1>Italia<span>Versalis</span></h1>
      <p>Lead one of Italy’s 20 regions. Forge alliances, control trade routes and shape the future of a nation.</p>
      <div class="line"><a class="gold" href="${user?"/game":"/game/register"}">${icon("play")} ${user?"My campaigns":"Play now"}</a>
        <a class="learn" href="#guide"><span>${icon("down")}</span> How to play</a></div>
    </div>
    <div class="facts">${[["20","Regions"],["110","Provinces"],["9","Victory paths"]].map(([n,s])=>`<div><b>${n}</b><span>${s}</span></div>`).join("")}</div>
    <div class="compass" aria-hidden="true"><span>N</span><svg viewBox="-50 -50 100 100"><circle r="39" fill="none" stroke="currentColor" stroke-width=".7"/><circle r="34" fill="none" stroke="currentColor" stroke-width="4" stroke-dasharray="1 3.45"/>${Array.from({length:8},(_,i)=>`<g transform="rotate(${45*i}) scale(${i%2?.62:1})"><path d="M0 0 0 -49 -7 -8Z" fill="currentColor"/><path d="M0 0 0 -49 7 -8Z" fill="#946d3f"/></g>`).join("")}<circle r="5" fill="#102527" stroke="currentColor"/></svg></div>
  </section>
  <section id="guide" class="chapter"><div class="eyebrow">01 &nbsp; / &nbsp; How to play</div>
    <h2>Your first day in office</h2><div class="steps">${[
      ["flag","Choose a region","Start alone or invite friends. Every region begins with 15 troops and 12 workers, spread across its provinces."],
      ["bank","Build an economy","Put workers to work, set taxes and dispatch convoys. Spend the proceeds on local services to keep people happy."],
      ["shield","Shape your borders","Make allies, request passage or send troops along the roads. Time starts at creation. Use V to track victory."]
    ].map(([k,t,d])=>`<article>${icon(k)}<h3>${t}</h3><p>${d}</p></article>`).join("")}</div>
  </section>
  <section id="victory" class="chapter split"><div><div class="eyebrow">02 &nbsp; / &nbsp; Victory paths</div><h2>Nine ways to win</h2><p>Every path is open from the start. You can win without taking a single province.</p>
    <a class="gold" href="/game/new">Start a campaign ${icon("arrow")}</a></div>
    <div>${goals.map(([t,d],i)=>`<details ${i?"":"open"} name="goal"><summary>0${i+1} &nbsp; ${t} ${icon("add")}</summary><p>${d}</p></details>`).join("")}</div>
  </section><footer>${logo}<span>Map data © ISTAT 2026 · CC BY 4.0</span><a href="#overview">Back to top ↑</a></footer>`;
  drawAtlas($("#chart"),session.regions).catch(()=>message("Map unavailable. Refresh to try again."));
  if(location.hash)document.getElementById(location.hash.slice(1))?.scrollIntoView();
}
function input(label,name,type="text",extra=""){
  return `<label>${label}<input required name="${name}" type="${type}" ${extra}></label>`;
}
const password=(current=false)=>input(current?"Current password":"Password",current?"current":"password","password",current?'autocomplete="current-password"':'autocomplete="new-password" minlength="12" placeholder="At least 12 characters"');
const button=label=>`<div role="alert" class="error"></div><button class="gold" type="submit">${label} ${icon("arrow")}</button>`;
const profile=(u={})=>input("Commander name","name","text",`autocomplete="nickname" maxlength="20" placeholder="Your public name" value="${esc(u.name||"")}"`)+
  input("Email address","email","email",`autocomplete="email" placeholder="you@example.com" value="${esc(u.email||"")}"`);
function auth(screen){
  const register=screen==="register",recover=screen==="recover";
  const title=register?"Create account":recover?"Reset password":"Welcome back";
  document.title=title+" · ItaliaVersalis";
  main.innerHTML=`<div class="auth-wrap"><div class="chart" id="chart"></div><section class="panel auth">
    <div class="eyebrow"><i class="flag"></i>Player access</div><h2>${title}</h2>
    <form id="access">${register?profile():input("Email address","email","email",'autocomplete="email"')}
    ${recover?input("One-use recovery code","code","text",'autocomplete="off"'):""}
    ${register||recover?password():input("Password","password","password",'autocomplete="current-password"')}
    ${register?'<small>Set up a recovery code under Account after you join. Your email stays private.</small>':recover?'<small>Use the code you saved in Account. This signs out all other devices.</small>':`<a class="subtle" href="${authLink("recover")}">Forgot password?</a>`}
    ${button(register?"Create account":recover?"Reset password":"Sign in")}</form>
    <p>${register||recover?`Already registered? <a href="${authLink("login")}">Sign in</a>`:`New here? <a href="${authLink("register")}">Create account</a>`}</p>
  </section></div>`;
  drawAtlas($("#chart"),session.regions).catch(()=>{});
  submit("#access",async data=>{await api(screen,data);location.replace(destination);});
}
function page(title,label,html,controls=""){
  document.title=title+" · ItaliaVersalis";
  main.innerHTML=`<section class="page"><div class="page-heading"><div><div class="eyebrow"><i class="flag"></i>${label}</div><h1>${title}</h1></div>
    <div class="line">${controls}</div></div>${html}</section>`;
}
async function dashboard(){
  const games=await api("games");
  const controls=`<a href="/game/join" class="outline">${icon("people")} Join game</a><a href="/game/new" class="gold">${icon("add")} New game</a>`;
  const active=games.filter(g=>!g.archived);
  const recent=active[0];
  const row=g=>`<article class="row">
    <div class="shield">${icon(g.finished?"trophy":g.players>1?"people":"flag")}</div>
    <div class="row-title"><h3>${esc(g.title)}</h3><small>${esc(session.regions[g.region])} · ${gameDate(g.minute)} · ${g.players} ${g.players===1?"player":"players"}${g.finished?" · Finished":""}</small></div>
    <div class="line">
    ${g.invite&&!g.archived&&!g.finished?`<button class="plain" data-copy="${g.invite}">${icon("copy")} Invite</button>`:""}
    ${!g.closed?`<button class="plain" data-archive="${g.id}">${g.archived?"Restore":"Archive"}</button>`:""}
    ${g.archived?"":`<a class="outline small" href="${play(g.id)}">${g.finished?"Results":"Open"} ${icon("arrow")}</a>`}</div>
  </article>`;
  page("My campaigns","Command center",
    `<article class="feature"><div class="chart" id="chart"></div><div class="feature-copy">
    <div class="eyebrow">${recent?"Last played":"First campaign"}</div>
    <h2>${recent?esc(recent.title):"Italy awaits"}</h2>
    <p>${recent?`${esc(session.regions[recent.region])} &nbsp;·&nbsp; ${gameDate(recent.minute)} &nbsp;·&nbsp; ${recent.owner?"Campaign host":"Invited player"}`:"Choose your region and start a solo or shared game. Your progress saves automatically."}</p>
    <a class="gold" href="${recent?play(recent.id):"/game/new"}">${icon("play")} ${recent?recent.finished?"View results":"Continue game":"Choose region"}</a>
    </div></article>
    <h3 class="section-title">Active games <span>${active.length}</span></h3>
    ${active.map(row).join("")||'<p class="empty">No active games yet. Have an invite code? <a href="/game/join">Join a game</a></p>'}
    ${games.some(g=>g.archived)?`<details><summary>Archived games ${icon("add")}</summary>${games.filter(g=>g.archived).map(row).join("")}</details>`:""}`,controls);
  drawAtlas($("#chart"),session.regions).catch(()=>{});
  actions("[data-archive]",async({archive:id})=>{
    const game=games.find(g=>g.id===id);
    if(!game.archived&&!await ask("Archive this game?","Hide it on your dashboard. The clock keeps running for everyone.","Archive"))return;
    await api("archive",{id,archived:!game.archived});
    await dashboard();
  });
  actions("[data-copy]",async({copy})=>{
    try{await navigator.clipboard.writeText(copy);message("Invite code copied. Friends can enter it under Join game.");}
    catch{await ask("Invite code",copy,"Done");}
  });
}
function newGame(invite="",preview=null){
  const joined=!!preview;
  const free=joined?preview.free:session.regions.map((_,i)=>i);
  const chosen=Number(params.get("region")??11);
  const selected=free.includes(chosen)?chosen:free[0];
  const title=joined?"Choose your seat":"New campaign";
  page(title,joined?"Join a game":"Choose your region",`<div class="setup">
    <div class="map-picker"><div id="chart" class="chart"></div></div>
    <div class="panel"><form id="create">
      ${joined?`<h2>${esc(preview.title)}</h2>`:input("Campaign name","title","text",'maxlength="48" placeholder="Name this campaign" value="Italian Republic"')}
      <label>Region<select name="region" id="region" required>${session.regions.map((name,i)=>`<option value="${i}" ${free.includes(i)?"":"disabled"} ${i===selected?"selected":""}>${esc(name)}${free.includes(i)?"":" · Unavailable"}</option>`).join("")}</select></label>
      <div class="brief"><b id="region-info"></b><small>${joined?"You inherit this region’s existing territory and forces.":"15 level 1 troops · 12 workers · 2,450 gold"}</small></div>
      ${joined?"":`<fieldset><legend>Access</legend><label><input type="radio" name="access" value="solo" checked> Solo</label><label><input type="radio" name="access" value="invite"> Invite friends</label></fieldset>
      <small id="access-info">Play against computer-controlled governments. Time starts immediately and runs while you are away. One game day takes 24 minutes.</small>`}
      ${free.length?button(joined?"Join campaign":"Start campaign"):"<p>No open seats remain.</p>"}
    </form></div></div>`,'<a class="subtle" href="/game">Back to dashboard</a>');
  const select=$("#region");
  let counts;
  const change=i=>{
    select.value=i;
    document.querySelectorAll(".territory").forEach(g=>g.classList.toggle("selected",+g.dataset.region===i));
    $("#region-info").textContent=free.length?session.regions[i]+(!joined&&counts?" · "+counts[i]+(counts[i]===1?" province":" provinces"):""):"Unavailable";
  };
  select.onchange=()=>change(+select.value);
  change(selected);
  drawAtlas($("#chart"),session.regions,change,free,selected).then(data=>{counts=data;change(+select.value);}).catch(()=>message("Choose your region from the list."));
  if(!joined)document.querySelectorAll("[name=access]").forEach(r=>r.onchange=()=>{
    $("#access-info").textContent=r.value==="invite"?"Get your invite code from the dashboard. Time starts immediately and keeps running. One game day takes 24 minutes.":"Play against computer-controlled governments. Time starts immediately and runs while you are away. One game day takes 24 minutes.";
  });
  submit("#create",async data=>{
    const result=await api(joined?"join":"create",{invite,region:+data.region,title:data.title,shared:data.access==="invite"});
    location.href=play(result.id);
  });
}
function join(){
  page("Join a game","Invitation",`<div class="panel narrow"><form id="join">
    ${input("Invite code","invite","text",'autocomplete="off" placeholder="Enter your host’s code"')}
    <small>Ask the host to copy the code from their campaign dashboard.</small>${button("Find campaign")}</form></div>`,'<a class="subtle" href="/game">Back to dashboard</a>');
  submit("#join",async data=>newGame(data.invite,await api("invite",data)));
}

function account(){
  page("Account","Member since "+date(user.created),`<div class="columns">
    <section class="panel"><h2>Profile</h2><form id="profile">${profile(user)}${password(true)}
      ${button("Save profile")}</form></section>
    <section class="panel"><h2>Security</h2><form id="password">${password(true)}
      ${password()}<small>Changing your password signs out other devices and revokes your recovery code.</small>${button("Change password")}</form></section>
    <section class="panel"><h2>Recovery code</h2><p>${user.recovery?"A code is active. Generating another replaces it.":"Save a one-use code now to reset a forgotten password without email."}</p>
      <form id="recovery">${password(true)}${button("Generate code")}</form>
      <output id="code"></output></section>
    <section class="panel"><h2>Other devices</h2><p>Revoke all other sessions. You’ll stay signed in on this device.</p>
      <form id="sessions">${password(true)}${button("Sign out other devices")}</form></section>
    </div>`,'<button class="outline" id="logout">Sign out</button>');
  actions("#logout",async()=>{await api("logout",{});sessionStorage.removeItem("iv-return-game");location.replace("/");});
  for(const [id,url,text] of [["profile","profile","Profile saved."],["password","password","Password changed."],["sessions","signout-others","Other devices signed out."]]){
    submit("#"+id,async data=>{
      await api(url,data);
      session=await api("session");user=session.user;header();account();message(text);
    });
  }
  submit("#recovery",async(data,form)=>{
    if(user.recovery&&!await ask("Replace recovery code?","Your previous code will stop working.","Replace"))return;
    const {code}=await api("recovery-code",data);
    form.reset();user.recovery=true;
    $("#code").innerHTML=`<p>Save this code privately. It appears only once.</p><code>${esc(code)}</code>`;
  });
}
async function credits(){
  const mode=session.mode;
  const local=mode==="local";
  const game=params.get("game")||sessionStorage.getItem("iv-return-game");
  if(params.has("game"))sessionStorage.setItem("iv-return-game",game);
  const returnGame=/^[a-f0-9]{64}$/.test(game||"");
  let note=params.has("cancelled")?"Checkout cancelled.":"";
  if(params.has("order")){
    try{note=(await api("confirm",{order:params.get("order")})).credited?"Payment confirmed. Your coins are available.":"Awaiting payment confirmation.";}
    catch(e){note=e.message;}
    history.replaceState(null,"","/game/credits");
  }
  const wallet=await api("wallet");
  $("#mini-balance").textContent=session.balance=wallet.balance;
  const copy={local:"Simulation · No money will be charged. These coins stay in the local wallet.",test:"Stripe test mode · Use test payment details. These coins stay in your test wallet.",live:"Stripe Checkout · One-time purchases in euros. Coins give an in-game advantage.",disabled:"Purchases are unavailable on this server."};
  page("Credits","Coin wallet",`<div class="balance">${icon("coins")} <b>${wallet.balance}</b> coins</div><p class="mode">${copy[mode]}</p>
    ${note?`<p class="notice">${esc(note)}</p>`:""}
    <div class="packs">${session.packs.map((p,i)=>`<section class="panel pack"><div class="medals">${Array.from({length:i+1},()=>icon("coins")).join("")}</div>
      <h2>${p.coins} coins</h2><button class="${i===1?"gold":"outline"}" data-pack="${p.code}" ${mode==="disabled"?"disabled":""}>${local?"Simulate":mode==="test"?"Test":"Buy"} · ${money(p.cents)}</button></section>`).join("")}</div>
    <p>Open the coin menu on the campaign map to spend coins. ${session.boosts.map(b=>b.cost+" coins add "+(b.tokens?b.tokens+" campaign tokens":b.gold?b.gold+" gold":b.power+" influence")+".").join(" ")} Boosts affect your current region and appear in campaign history.</p>
    ${wallet.pending.map(p=>`<div class="row">Pending checkout · ${p.coins} coins <button class="outline small" data-order="${p.id}">Check payment</button></div>`).join("")}
    <h3 class="section-title">Recent activity</h3>
    ${wallet.entries.map(e=>`<article class="row"><div class="row-title"><b>${esc(e.description)}${e.campaign?" · "+esc(e.campaign):""}</b><small>${date(e.created)}${e.cents?" · "+money(e.cents):""}</small></div><b class="${e.amount>0?"gain":""}">${e.amount>0?"+":""}${e.amount} coins</b></article>`).join("")||'<p class="empty">No transactions yet.</p>'}`,
    `<a class="outline" href="${returnGame?play(game):"/game"}">${returnGame?"Return to game":"Dashboard"} ${icon("arrow")}</a>`);
  actions("[data-order]",({order})=>location.href="/game/credits?order="+order);
  actions("[data-pack]",async({pack},btn)=>{
    const p=session.packs.find(p=>p.code===pack);
    if(!await ask(local?"Simulate purchase?":"Continue to Stripe?",p.coins+" coins · "+money(p.cents)+". "+copy[mode],local?"Add coins":"Checkout"))return;
    btn.dataset.nonce??=nonce();
    const result=await api("checkout",{pack,nonce:btn.dataset.nonce});
    if(result.url)location.assign(result.url);
    else {await credits();message(p.coins+" simulated coins added.");}
  });
}
async function start(){
  session=await api("session");
  user=session.user;
  header();
  if(path==="/")return home();
  if(["/game/login","/game/register","/game/recover"].includes(path)){
    if(user)return location.replace(destination);
    return auth(path.split("/").pop());
  }
  if(!user)return location.replace("/game/login?next="+encodeURIComponent(path+location.search));
  switch(path){
    case "/game/credits":case "/credits":return credits();
    case "/game/account":case "/account":return account();
    case "/game/new":return newGame();
    case "/game/join":return join();
    default:return dashboard();
  }
}
start().catch(e=>{main.innerHTML=`<div class="page"><h2>Unable to load this page</h2><p>${esc(e.message)}</p><a class="outline" href="/game">Return to dashboard</a></div>`;});
window.addEventListener("pageshow",e=>{if(e.persisted)location.reload();});
