// The administration: players, games and what is inside them, the token store and the website.
import {$,$$,esc,money,number,count,date,gameTime,ago,dayLength,icon,crest,logo,message,ask,api,submit,actions,copy,input,button} from "/kit.js";
import {HUES} from "/regions.js";
import {draw} from "/atlas.js";

const main=$("#content"),call=(op,data={})=>api("admin",{op,...data});
let session,choices,visit=0;
main.innerHTML=`<div class="loading">${crest("wait")}</div>`;

const SECTIONS=[["overview","chart","Overview"],["players","people","Players"],["games","flag","Games"],["store","token","Token store"],["site","globe","Website"],["log","book","Activity"],["server","server","Server"]];
const PARTS=[["world","globe","World"],["people","people","Players"],["rules","gear","Clock and rules"],["news","bell","News"]];
const dot=r=>`<i class="dot" style="background:${HUES[r]}"></i>`;
const region=r=>`<span class="seat">${dot(r)}${esc(session.regions[r])}</span>`;
const face=(name,hue="#a5c9d2",online=false)=>`<span class="face ${online?"on":""}" style="--hue:${hue}">${esc([...name][0]?.toUpperCase()||"?")}</span>`;
const regions=(picked,allowed)=>session.regions.map((name,i)=>!allowed||allowed.includes(i)?`<option value="${i}" ${i===picked?"selected":""}>${esc(name)}</option>`:"").join("");
const tabs=(list,on,name)=>`<div class="tabs" role="group" aria-label="${name}">${list.map(([id,label])=>`<button class="${id===on?"on":""}" aria-pressed="${id===on}" data-tab="${id}">${label}</button>`).join("")}</div>`;
const state=g=>g.closed?`<span class="pill hot">Closed</span>`:g.finished?`<span class="pill warm">Finished</span>`:g.pace===0?`<span class="pill cool">Paused</span>`:`<span class="pill live">${g.pace>1?g.pace+"×":"Running"}</span>`;
const seen=ms=>ms?ago(ms/1000):"never";
const size=n=>n>=1e6?(n/1e6).toFixed(1)+" MB":Math.ceil(n/1e3)+" KB";
const dayName=n=>n?"A day takes "+dayLength(n):"Paused";
const RULES=[["revenue_pct","Income","%",0,1000],["travel_pct","Travel time","%",0,1000],["defense_pct","Defense","%",0,500],["influence_daily","Influence a day","",0,10000],["joins_at","Reputation to win a province","%",1,100]];
const ruleFields=(rules,prefix="")=>RULES.map(([key,name,unit,min,max])=>input(name+(unit?" ("+unit+")":""),prefix+key,"number",`min="${min}" max="${max}" value="${rules[key]}"`)).join("");
// What every player sees about a public game, and how many can join.
const listing=l=>`<label>Description, shown to every player<textarea name="about" maxlength="200" placeholder="Optional">${esc(l.about)}</textarea></label>
  <div class="fields wide">${input("Players at most","places","number",`min="1" max="20" value="${l.places}"`)}</div>
  <label class="switch"><span>Players can spend tokens in this game</span><input type="checkbox" name="boosts" ${l.boosts?"checked":""}></label>
  <label class="switch"><span>New players can join</span><input type="checkbox" name="joining" ${l.joining?"checked":""}></label>`;
const listed=d=>({about:d.about,places:+d.places,boosts:!!d.boosts,joining:!!d.joining});

function page(title,html,{lead="",controls="",back}={}) {
  document.title=title+" · Administration";
  // A page that only shows new values does not come in again.
  const still=main.dataset.page===location.hash;
  main.dataset.page=location.hash;
  main.innerHTML=`<section class="page ${still?"still":""}"><div class="page-heading"><div>${back?`<a class="crumb" href="#${back[0]}">${icon("back")}${back[1]}</a>`:""}<h1>${esc(title)}</h1>${lead?`<p>${lead}</p>`:""}</div><div class="line">${controls}</div></div>${session.first_password&&here()!=="server"?`<p class="alarm">${icon("lock")}<span><b>The administrator still has the first password.</b> Anyone who opens this page can sign in and run your server.</span><a class="danger small" href="#server">Change it now</a></p>`:""}${html}</section>`;
}
const here=()=>location.hash.slice(1).split("/")[0];
const log=(list,here="")=>list.length?`<ul class="log">${list.map(x=>`<li><small title="${new Date(x.at).toLocaleString("en-GB")}">${ago(x.at/1000)}</small><div>${esc(x.detail)}
  <small>${esc(x.actor)}${x.user&&x.name&&here!==x.user?" · "+(x.name==="Former player"?x.name:`<a href="#player/${x.user}">${esc(x.name)}</a>`):""}${x.game&&x.title&&here!==x.game?` · <a href="#game/${x.game}">${esc(x.title)}</a>`:""}</small></div></li>`).join("")}</ul>`:'<p>Nothing yet.</p>';

/* Overview */
// Thirty days as columns, one series to a chart. The table under it holds the same numbers.
function chart(title,values,today,ink,show,least=1) {
  const top=Math.max(...values,least),unit=10**Math.floor(Math.log10(top)),max=[1,2,5,10].map(k=>k*unit).find(v=>v>=top),day=i=>date((today-29+i)*86400);
  const half=show(max/2),fits=Number.isInteger(max/2)||max>=100;
  return `<section class="card"><div class="head"><h2>${title}</h2><small>Last 30 days</small></div><div class="chart" style="--ink:${ink};--axis:${Math.max(26,show(max).length*8+12)}px"><div class="axis"><span style="top:0">${show(max)}</span>${fits?`<span style="top:50%">${half}</span>`:""}<span style="top:100%">${show(0)}</span></div>
    <div class="plot">${values.map((v,i)=>`<button type="button" data-day="${i}" aria-label="${day(i)}: ${show(v)}"><i style="--v:${v/max*100};--i:${i}"></i></button>`).join("")}</div>
    <div class="days"><span>${day(0)}</span><span>Today</span></div><div class="tag"></div></div>
    <details><summary>${icon("arrow")}Numbers</summary><div class="numbers"><table>${values.map((v,i)=>[day(i),v]).filter(([,v])=>v).reverse().map(([d,v])=>`<tr><td>${d}</td><td class="num">${show(v)}</td></tr>`).join("")||"<tr><td>No days above zero.</td></tr>"}</table></div></details></section>`;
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
  const o=await call("overview"),mode={live:"",test:"Stripe test mode",local:"Test store, no real money",disabled:"Payments are off"}[session.mode];
  const tile=(label,value,more,go)=>`<${go?`a href="#${go}"`:"div"} class="tile"><span>${label}</span><b>${value}</b><small>${more}</small></${go?"a":"div"}>`;
  page("Overview",`<div class="tiles">
    ${tile("Online now",number(o.online),number(o.active)+" today","players")}${tile("Players",number(o.players),number(o.joined)+" new this week","players")}
    ${tile("Running games",number(o.games),number(o.finished)+" finished","games")}${tile("Sales",money(o.cents),count(o.orders,"order"),"store")}
    ${tile("Tokens sold",number(o.sold),number(o.spent)+" spent","store")}${tile("Tokens in wallets",number(o.held),mode||"Ready to spend","players")}</div>
    <div class="grid">${chart("Sales",o.sales,o.today,"#c58617",v=>v%100?money(v):"€"+number(v/100),1000)}${chart("New players",o.signups,o.today,"#1c9fb3",v=>number(v))}</div>
    <br><section class="card"><div class="head"><h2>Latest changes</h2><a class="link" href="#log">See all</a></div>${log(o.log)}</section>`);
  hover();
}

/* Players */
let list={players:{search:"",filter:"",page:0},games:{search:"",filter:"",page:0}};
async function table(kind,filters,row,head) {
  const q=list[kind],turn=++visit;
  const load=async()=>{
    const now=++visit,data=await call(kind==="players"?"users":"games",q),rows=data[kind==="players"?"users":"games"];
    if(now!==visit||!$("#rows"))return;
    $("#rows").innerHTML=rows.length?`<div class="scroll"><table><thead><tr>${head.map(([name,k])=>`<th class="${k||""}">${name}</th>`).join("")}</tr></thead><tbody>${rows.map(row).join("")}</tbody></table></div>
      <div class="pages"><small>${count(data.total,kind==="players"?"player":"game")}</small><div class="line">${q.page?`<button class="ghost small" data-page="-1">${icon("back")}Back</button>`:""}${(q.page+1)*data.size<data.total?`<button class="ghost small" data-page="1">More${icon("arrow")}</button>`:""}</div></div>`:
      `<p class="empty">Nobody here matches.</p>`.replace("Nobody",kind==="players"?"No player":"No game");
    $$("[data-go]").forEach(tr=>tr.onclick=e=>{if(!e.target.closest("a"))location.hash=tr.dataset.go});
    actions("[data-page]",({page:by})=>{q.page+=+by;return load()});
  };
  page(kind==="players"?"Players":"Games",`<div class="finder"><label><span class="hush">Search</span>${icon("search")}<input id="search" type="search" placeholder="${kind==="players"?"Name or email":"Game or host"}" value="${esc(q.search)}"></label>${tabs(filters,q.filter,"Filter")}</div><section class="card" id="rows"></section>`,
    {controls:kind==="players"?`<button class="gold small" id="new">${icon("add")}New player</button>`:`<a class="gold small" href="#publish">${icon("add")}New public game</a>`});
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
  await table("players",[["","All"],["buyers","Buyers"],["admins","Administrators"],["suspended","Suspended"]],u=>`<tr data-go="player/${u.id}"><td><a class="who" href="#player/${u.id}">${face(u.name,undefined,Date.now()-u.seen<60000)}<div><b>${esc(u.name)}</b><small>${esc(u.email)}</small></div></a></td>
    <td>${u.admin?'<span class="pill warm">Administrator</span> ':""}${u.suspended?'<span class="pill hot">Suspended</span>':""}</td><td class="num">${number(u.tokens)}</td><td class="num">${u.games}</td><td>${seen(u.seen)}</td><td>${date(u.created)}</td></tr>`,
    [["Player"],[""],["Tokens","num"],["Games","num"],["Last played"],["Joined"]]);
  actions("#new",async()=>{
    const answer=await ask("New player","They can change the password later.","Create",{fields:input("Player name","name","text",'maxlength="20"')+input("Email","email","email")+input("Password","password","text",'minlength="12" autocomplete="off" placeholder="At least 12 characters"')});
    if(answer)location.hash="player/"+(await call("register",answer)).user;
  });
}
async function player(id) {
  const u=await call("user",{user:id}),w=u.wallet;
  const entry=e=>`<div class="row"><div class="grow"><b>${esc(e.description)}</b><small>${date(e.created)}${e.campaign?" · "+esc(e.campaign):""}${e.cents?" · "+money(e.cents):""}</small></div>${e.refunded?'<span class="pill hot">Refunded</span>':e.purchase&&e.amount>0&&e.cents?`<button class="plain" data-refund="${e.purchase}">Refund</button>`:""}<b class="${e.amount>0?"gain":""}">${e.amount>0?"+":""}${number(e.amount)}</b></div>`;
  page(u.name,`<div class="duo"><div class="stack">
    <section class="card"><div class="head"><h2>Tokens</h2><div class="big-number" style="font-size:2.2rem">${icon("token")}${number(w.balance)}</div></div>
      <form id="tokens"><div class="fields wide"><label>Give or take<input name="amount" type="number" required placeholder="100, or -100 to take" min="-1000000" max="1000000"></label><label>Reason, shown to the player<input name="reason" maxlength="80" placeholder="Optional"></label></div>${button("Change the balance")}</form>
      <div class="rows">${w.entries.map(entry).join("")}</div></section>
    <section class="card"><div class="head"><h2>Games</h2><button class="ghost small" id="create">${icon("add")}New game</button></div><div class="rows">${u.games.map(g=>`<a class="row" href="#game/${g.id}"><div class="grow"><b>${esc(g.title)}</b><small>${gameTime(g.minute)}${g.host?" · host":""}</small></div>${region(g.region)}${g.closed||g.finished?state(g):""}</a>`).join("")||"<p>No games.</p>"}</div></section>
  </div><div class="stack">
    <section class="card"><h2>Profile</h2><form id="profile">${input("Player name","name","text",`maxlength="20" value="${esc(u.name)}"`)}${input("Email","email","email",`value="${esc(u.email)}"`)}${button("Save","ghost")}</form></section>
    <section class="card"><h2>Access</h2><div class="stack"><small>Joined ${date(u.created)} · signed in on ${count(u.sessions,"device")}${u.recovery?" · has a recovery code":""}</small><div class="line">
      <button class="ghost small" data-op="recovery">Recovery code</button><button class="ghost small" data-op="logout">Sign out everywhere</button>
      <button class="ghost small" data-op="${u.admin?"demote":"promote"}">${u.admin?"Remove as administrator":"Make administrator"}</button>
      <button class="${u.suspended?"ghost":"danger"} small" data-op="${u.suspended?"resume":"suspend"}">${u.suspended?"Allow again":"Suspend"}</button><button class="danger small" data-op="erase">Delete account</button></div></div></section>
    <section class="card"><h2>Changes</h2>${log(u.log,id)}</section></div></div>`,
    {back:["players","Players"],lead:`${esc(u.email)} ${u.admin?'<span class="pill warm">Administrator</span>':""} ${u.suspended?'<span class="pill hot">Suspended</span>':""}`});
  submit("#tokens",async d=>{await call("tokens",{user:id,amount:Math.trunc(+d.amount),reason:d.reason});await player(id);message("Balance changed.")});
  submit("#profile",async d=>{await call("profile",{user:id,...d});await player(id);message("Profile saved.")});
  actions("[data-refund]",async({refund})=>{
    if(!await ask("Refund this purchase?",session.mode==="local"?"The tokens leave the wallet.":"Stripe returns the money and the tokens leave the wallet.","Refund",{danger:true}))return;
    await call("refund",{purchase:refund});
    await player(id);
    message("Refunded.");
  });
  actions("#create",async()=>{
    const answer=await ask("New private game for "+u.name,"","Create",{fields:input("Name","title","text",'maxlength="48" value="Italian Republic"')+`<label>Region<select name="region">${regions(11)}</select></label><label class="switch">With an invite code<input type="checkbox" name="shared"></label>`});
    if(answer)location.hash="game/"+(await call("create",{user:id,title:answer.title,region:+answer.region,shared:!!answer.shared})).id;
  });
  const sure={logout:["Sign out every device?","They can sign in again at once.","Sign out"],recovery:["Make a recovery code?","A code they saved before stops working, and they are signed out.","Make a code"],
    promote:["Make "+u.name+" an administrator?","They can change everything on these pages.","Make administrator"],demote:["Remove "+u.name+" as administrator?","","Remove"],
    suspend:["Suspend "+u.name+"?","They are signed out and cannot sign in. Their games go on.","Suspend",true],resume:["Let "+u.name+" sign in again?","","Allow"],erase:["Delete this account?","The name, email and seats go for good. Purchases stay in the books without a name.","Delete",true]};
  actions("[data-op]",async({op})=>{
    const [title,text,ok,danger]=sure[op];
    if(!await ask(title,text,ok,{danger}))return;
    const {code}=await call(op,{user:id});
    if(op==="erase")return location.hash="players";
    await player(id);
    if(code&&await ask("Recovery code",code+" · Send it to them privately. It is shown only once.","Copy"))await copy(code,"Copied.");
  });
}

/* Games */
async function games() {
  await table("games",[["","All"],["public","Public"],["live","Running"],["shared","Shared"],["finished","Finished"],["closed","Closed"]],g=>`<tr data-go="game/${g.id}"><td><a href="#game/${g.id}"><b>${esc(g.title)}</b></a></td><td>${state(g)} ${g.public?'<span class="pill warm">Public</span>':""}</td><td>${g.public?"Administration":`<a class="link" href="#player/${g.owner}">${esc(g.host)}</a>`}</td><td class="num">${g.players}${g.public?" of "+g.places:""}</td><td>${gameTime(g.minute)}</td><td>${seen(g.seen)}</td></tr>`,
    [["Game"],[""],["Host"],["Players","num"],["Date in the game"],["Last played"]]);
}
/* A new public game */
async function publish() {
  const s=choices.setup,num=(name,key,value,min,max)=>input(name,key,"number",`min="${min}" max="${max}" value="${value}"`);
  page("New public game",`<form id="publish"><div class="grid">
    <section class="card"><h2>The game</h2><div class="stack">${input("Name","title","text",'maxlength="48" placeholder="Every player sees it"')}
      <label>Speed<select name="pace">${choices.paces.map(n=>`<option value="${n}" ${n===1?"selected":""}>${n?dayName(n)+(n===1?" (normal)":n*60===1?" (real time)":""):"Paused until you start it"}</option>`).join("")}</select></label>
      ${listing({about:"",places:20,boosts:true,joining:true})}</div></section>
    <section class="card"><h2>Every region starts with</h2><div class="stack">
      <fieldset><legend>Treasury</legend><div class="fields">${num("Gold","gold",s.gold,0,1e9)}${num("Influence","power",s.power,0,1e9)}${num("Tokens","tokens",s.tokens,0,1e6)}</div></fieldset>
      <fieldset><legend>Goods in every town</legend><div class="fields">${choices.goods.slice(0,3).map((name,i)=>num(name,"goods."+i,s.goods[i],0,9999)).join("")}</div></fieldset>
      <fieldset><legend>Goods of the region</legend><div class="fields">${choices.goods.slice(3).map((name,i)=>num(name,"goods."+(i+3),s.goods[i+3],0,1e6)).join("")}</div></fieldset>
      <fieldset><legend>People</legend><div class="fields">${choices.units.slice(0,3).map((name,i)=>num(name,"army."+i,s.army[i],0,500)).join("")}${num("Workers","workers",s.workers,1,24)}</div></fieldset></div></section>
    <section class="card"><h2>Rules</h2><div class="stack"><div class="fields wide">${ruleFields(s.rules,"rules.")}</div>
      <fieldset><legend>Victory</legend><div class="fields wide"><label>How to win<select name="focus"><option value="">Any of the nine ways</option>${choices.goals.map(p=>`<option value="${p.id}">${esc(p.name)}</option>`).join("")}</select></label>
        ${num("Days until the best score wins","season",s.season,7,3650)}</div><small>Uniting Italy always wins.</small></fieldset></div></section></div>
    <div class="save"><small>Players find it on their page at once. The computer runs a region until somebody takes it.</small>${button("Open the game")}</div></form>`,{back:["games","Games"]});
  submit("#publish",async d=>{
    const n=key=>Math.trunc(+d[key]),list=(key,size)=>Array.from({length:size},(_,i)=>n(key+"."+i));
    const setup={gold:n("gold"),power:n("power"),tokens:n("tokens"),goods:list("goods",8),army:list("army",3),workers:n("workers"),
      rules:Object.fromEntries(RULES.map(([key])=>[key,n("rules."+key)])),focus:d.focus||null,season:n("season")};
    const {id}=await call("publish",{title:d.title,pace:+d.pace,...listed(d),setup});
    location.hash="game/"+id;
    message("The game is open to every player.");
  });
}
let open={id:"",kind:"region",at:11};
async function game(id,part="world") {
  const g=await call("game",{id}),over=g.finished||g.closed;
  if(open.id!==id)open={id,kind:"region",at:g.players[0]?.region??11};
  const again=async done=>{await game(id,part);if(done)message(done)};
  const change=async(op,data={},done)=>{await call(op,{id,...data});await again(done)};
  page(g.title,`<div class="finder">${`<div class="tabs">${PARTS.map(([key,k,name])=>`<a class="${key===part?"on":""}" ${key===part?'aria-current="page"':""} href="#game/${id}/${key}">${icon(k)}${name}</a>`).join("")}</div>`}</div>
    ${g.result?`<p class="note">${esc(g.result)}</p><br>`:""}<div id="part"></div>`,{back:["games","Games"],lead:`${state(g)} ${g.listing?'<span class="pill warm">Public</span> ':""}<span id="clock">${gameTime(g.minute)}</span> · ${count(g.players.length,"player")}`,
    controls:`<button class="ghost small" id="rename">Rename</button><button class="${g.closed?"gold":"ghost"} small" id="close">${g.closed?"Reopen":"Close"}</button><button class="danger small" id="discard">Delete</button>`});
  actions("#rename",async()=>{const d=await ask("Rename the game","","Save",{fields:input("Name","title","text",`maxlength="48" value="${esc(g.title)}"`)});if(d)await change("rename",d)});
  actions("#close",async()=>{if(g.closed||await ask("Close this game?","Nobody can play until it opens again, and the clock stops.","Close"))await change(g.closed?"reopen":"close")});
  actions("#discard",async()=>{if(await ask("Delete this game?","It disappears for every player, for good.","Delete",{danger:true})){await call("discard",{id});location.hash="games"}});
  const root=$("#part");
  const player=r=>g.players.find(p=>p.region===r);
  if(part==="people") {
    root.innerHTML=`<div class="duo"><section class="card"><h2>Players</h2><div class="rows">${g.players.map(p=>`<div class="row">${face(p.name,HUES[p.region],p.online)}<div class="grow"><a href="#player/${p.id}"><b>${esc(p.name)}</b></a><small>${p.host?"Host · ":""}${p.online?"online":seen(p.seen)}</small></div>
      ${over?region(p.region):`<label><span class="hush">Region of ${esc(p.name)}</span><select data-move="${p.id}">${regions(p.region,[p.region,...g.free])}</select></label>${p.host?"":`<div class="line">${g.listing?"":`<button class="plain" data-host="${p.id}" title="Make host" aria-label="Make ${esc(p.name)} the host">${icon("crown")}</button>`}<button class="plain" data-remove="${p.id}" title="Remove" aria-label="Remove ${esc(p.name)}">${icon("close")}</button></div>`}`}</div>`).join("")||"<p>Nobody has joined yet.</p>"}</div></section>
      <div class="stack">${over?"":`<section class="card"><h2>Add a player</h2><form id="add"><label>Name or email<input name="who" list="found" required autocomplete="off"></label><datalist id="found"></datalist><label>Region<select name="region">${regions(-1,g.free)}</select></label>${button("Add")}</form></section>
      ${g.listing?"":`<section class="card"><h2>Invite code</h2>${g.invite?`<div class="stack"><div class="code"><code>${esc(g.invite)}</code><button class="plain" id="copy" aria-label="Copy the link">${icon("copy")}</button></div><div class="line"><button class="ghost small" id="code">New code</button><button class="plain" id="revoke">Turn off</button></div></div>`:`<button class="ghost small" id="code">Create a code</button>`}</section>`}`}</div></div>`;
    $$("[data-move]").forEach(s=>s.onchange=async()=>{
      const p=g.players.find(p=>p.id===s.dataset.move);
      try {
        if(await ask(`Move ${p.name} to ${session.regions[s.value]}?`,`The computer takes over ${session.regions[p.region]}.`,"Move"))return await change("assign",{user:p.id,region:+s.value},"Moved.");
      }catch(e){message(e.message)}
      s.value=p.region;
    });
    actions("[data-host]",({host})=>change("transfer",{user:host},"New host."));
    actions("[data-remove]",async({remove})=>{if(await ask("Remove this player?","The computer takes over the region.","Remove",{danger:true}))await change("remove",{user:remove})});
    if(over)return;
    let found=[],wait;
    $("#add [name=who]").oninput=e=>{clearTimeout(wait);wait=setTimeout(async()=>{
      found=(await call("users",{search:e.target.value}).catch(()=>({users:[]}))).users;
      if($("#found"))$("#found").innerHTML=found.slice(0,12).map(u=>`<option value="${esc(u.email)}">${esc(u.name)}</option>`).join("");
    },200)};
    submit("#add",async d=>{
      const text=d.who.trim().toLowerCase(),{users}=await call("users",{search:text}),exact=users.filter(u=>u.email.toLowerCase()===text||u.name.toLowerCase()===text);
      if(exact.length!==1)throw Error(users.length?"Several players match. Choose one by email.":"No player with this name or email.");
      await change("assign",{user:exact[0].id,region:+d.region},"Added.");
    });
    actions("#copy",()=>copy(location.origin+"/game/join?code="+g.invite,"Link copied."));
    actions("#code",()=>change("invite"));
    actions("#revoke",()=>change("revoke"));
  }else if(part==="rules") {
    root.innerHTML=`<div class="grid"><section class="card"><h2>Clock</h2><div class="stack"><small>A day in the game takes</small>${tabs(choices.paces.map(n=>[String(n),n?dayLength(n).replace(" minutes"," min").replace(/ hours?/," h"):"Pause"]),String(g.pace),"Clock").replace('"tabs"','"tabs wrap"')}
      <form id="skip"><label>Skip ahead<select name="hours">${[[1,"1 hour"],[6,"6 hours"],[24,"1 day"],[72,"3 days"],[168,"1 week"],[720,"30 days"]].map(([h,name])=>`<option value="${h}" ${h===24?"selected":""}>${name}</option>`).join("")}</select></label>${button("Skip","ghost")}</form></div></section>
      <section class="card"><h2>Rules</h2><form id="rules"><div class="fields wide">${ruleFields(g.rules)}</div>${button("Save the rules")}</form><br><small>${g.focus?esc(choices.goals.find(p=>p.id===g.focus).name)+" or a united Italy wins.":"Any of the nine ways wins."} Season until ${gameTime(g.deadline).split(",")[0]}.</small></section>
      ${g.listing?`<section class="card"><h2>Public page</h2><form id="listing">${listing(g.listing)}${button("Save")}</form><br><button class="ghost small" id="link">${icon("link")}Copy the link to join</button></section>`:""}
      ${g.finished?`<section class="card"><h2>Play on</h2><p>The result stays in the news. Everybody can go on without a race for victory.</p><br><button class="gold small" id="continue">Continue in free play</button></section>`:""}</div>`;
    actions("[data-tab]",({tab})=>change("pace",{pace:+tab},dayName(+tab)+"."));
    if(g.listing) {
      submit("#listing",d=>change("listing",listed(d),"Saved."));
      actions("#link",()=>copy(location.origin+"/game/join?game="+id,"Link copied."));
    }
    submit("#skip",async d=>{if(await ask("Skip ahead?","Everything in this time happens at once, for every player.","Skip"))await change("skip",{hours:+d.hours},"Skipped.")});
    submit("#rules",d=>change("rules",{rules:Object.fromEntries(Object.entries(d).map(([k,v])=>[k,Math.trunc(+v)]))},"Rules saved."));
    if(g.finished)actions("#continue",()=>change("continue",{},"The game goes on."));
  }else if(part==="news") {
    root.innerHTML=`<div class="grid"><section class="card"><h2>News in the game</h2><ul class="feed">${g.events.map(e=>`<li><small>${gameTime(e.at)}</small><span>${esc(e.text)}</span></li>`).join("")}</ul></section><section class="card"><h2>Changes</h2>${log(g.log,id)}</section></div>`;
  }else world(g,again,player);
  clearInterval(game.clock);
  if(!over&&g.pace){const from=Date.now();game.clock=setInterval(()=>{const el=$("#clock");if(el)el.textContent=gameTime(g.minute+Math.floor((Date.now()-from)/1000*g.pace))},1000)}
}

// The world of a game: pick a province on the map or a region in the table, change any value.
// Only the fields that were touched are sent, on top of what the game holds at that moment.
function world(g,again,player) {
  const root=$("#part"),to=`<label>For<select name="to"><option value="all">Everyone</option><option value="players">All players</option>${regions(-1)}</select></label>`;
  root.innerHTML=`<div class="world"><section class="card board" id="board"><div class="board-info"><span class="pill" id="label"></span></div></section><section class="card" id="editor"></section></div>
    <div class="grid"><section class="card"><h2>Send a gift</h2><form id="gift">${to}<div class="fields">${[["gold","Gold"],["power","Influence"],["tokens","Tokens"],...choices.goods.map((name,i)=>["goods."+i,name])].map(([key,name])=>`<label>${name}<input name="${key}" type="number" min="0" placeholder="0"></label>`).join("")}</div>${button(icon("gift")+"Send")}</form></section>
      <section class="card"><h2>Send a message</h2><form id="notice">${to}<label>Message<textarea name="text" required maxlength="240" placeholder="It appears in the news of the game"></textarea></label>${button(icon("mail")+"Send")}</form></section></div>
    <br><section class="card"><h2>Regions</h2><div class="scroll"><table><thead><tr><th>Region</th><th>Player</th><th class="num">Score</th><th class="num">Provinces</th><th class="num">Troops</th><th class="num">Gold</th><th class="num">A day</th><th class="num">Influence</th><th class="num">Tokens</th></tr></thead><tbody>${g.regions.map((q,r)=>({...q,r})).sort((a,b)=>b.score-a.score).map(q=>`<tr data-region="${q.r}" tabindex="0"><td>${region(q.r)}</td><td>${player(q.r)?`<b>${esc(player(q.r).name)}</b>`:"<small>Computer</small>"}</td><td class="num">${number(q.score)}</td><td class="num">${q.land}</td><td class="num">${number(q.troops)}</td><td class="num">${number(q.holdings.gold)}</td><td class="num">${q.income>0?"+":""}${number(q.income)}</td><td class="num">${number(q.holdings.power)}</td><td class="num">${number(q.holdings.tokens)}</td></tr>`).join("")}</tbody></table></div></section>`;
  let map;
  const owners=g.provinces.map(p=>p.estate.owner);
  const mark=()=>map?.set(open.kind==="region"?{mine:open.at,pick:-1}:{mine:-1,pick:open.at});
  const choose=(kind,at)=>{open={...open,kind,at};edit();mark();$$("tr[data-region]").forEach(tr=>tr.classList.toggle("on",kind==="region"&&+tr.dataset.region===at))};
  draw($("#board"),owners,{whole:true}).then(m=>{map=m;mark()}).catch(()=>{});
  const under=e=>map&&!e.target.closest("button")?map.at(e):-1;
  const rest=()=>$("#label").innerHTML="Click a province";
  $("#board").onpointermove=e=>{const i=under(e);if(i<0)rest();else $("#label").innerHTML=dot(owners[i])+esc(g.provinces[i].name)+" · "+esc(session.regions[owners[i]])};
  $("#board").onpointerleave=rest;
  $("#board").onclick=e=>{const i=under(e);if(i>=0)choose("province",i)};
  rest();
  $$("tr[data-region]").forEach(tr=>{tr.onclick=()=>{choose("region",+tr.dataset.region);$("#editor").scrollIntoView({block:"nearest",behavior:"smooth"})};tr.onkeydown=e=>{if(e.key==="Enter")tr.onclick()}});
  const num=(name,key,value,min,max)=>`<label>${name}<input name="${key}" type="number" required min="${min}" max="${max}" value="${value}"></label>`;
  const yes=(name,key,on,off=false)=>`<label><input type="checkbox" name="${key}" ${on?"checked":""} ${off?"disabled":""}>${name}</label>`;
  function edit() {
    const box=$("#editor"),prov=open.kind==="province",at=open.at;
    const head=`<div class="head"><div class="line">${tabs([["region","Region"],["province","Province"]],open.kind,"What to edit")}</div>
      <label><span class="hush">Which one</span><select id="which">${prov?g.provinces.map((p,i)=>`<option value="${i}" ${i===at?"selected":""}>${esc(p.name)}</option>`).join(""):regions(at)}</select></label></div>`;
    const foot=`<div class="save"><small></small><button class="plain" type="button" id="undo">Undo</button>${button("Save").replace('<div role="alert" class="error"></div>',"")}</div>`;
    let fields;
    if(prov) {
      const {estate:e,harbor}=g.provinces[at];
      const plot=(b,i)=>`<label>Plot ${i+1}<select name="plots.${i}"><option value="">Empty</option>${choices.kinds.map(k=>[1,2,3].map(n=>`<option value="${k.id}:${n}" ${b?.kind===k.id&&b.level===n?"selected":""}>${k.name} ${n}</option>`).join("")).join("")}</select></label>`;
      fields=`<fieldset><legend>Government</legend><div class="fields"><label>Owner<select name="owner">${regions(e.owner)}</select></label>${num("Population","population",e.population,1,"")}${num("Happiness %","happiness",e.happiness,0,100)}${num("Employment %","jobs",e.jobs,0,100)}${num("Wealth %","wealth",e.wealth,0,100)}${num("Taxes %","taxes",e.taxes,0,100)}</div></fieldset>
        <fieldset><legend>Garrison</legend><div class="fields">${choices.units.map((name,i)=>num(name,"army."+i,e.army[i],0,"")).join("")}</div></fieldset>
        <fieldset><legend>Town</legend><div class="fields">${num("Workers","workers",e.workers,0,24)}${choices.goods.slice(0,3).map((name,i)=>num(name,"stores."+i,e.stores[i],0,9999)).join("")}${num("Trucks","trucks",e.trucks,0,10)}${harbor?num("Siege ships","ships",e.ships,0,5):""}</div>
          <div class="checks">${yes("Market","market",e.market)}${yes("Fountains","water",e.water)}${yes("Warehouse","warehouse",e.warehouse)}${harbor?yes("Port","port",e.port):""}</div></fieldset>
        <fieldset><legend>Buildings</legend><div class="fields wide">${e.plots.map(plot).join("")}</div></fieldset>`;
    }else {
      const h=g.regions[at].holdings,p=player(at);
      fields=`<p>${p?`Played by <a href="#player/${p.id}">${esc(p.name)}</a>`:"Run by the computer"}${g.regions[at].capital==null?"":" · capital "+esc(g.provinces[g.regions[at].capital].name)}</p>
        <fieldset><legend>Treasury</legend><div class="fields">${num("Gold","gold",h.gold,0,1e9)}${num("Influence","power",h.power,0,1e9)}${num("Tokens","tokens",h.tokens,0,1e6)}</div></fieldset>
        <fieldset><legend>Reserves</legend><div class="fields">${choices.goods.map((name,i)=>num(name,"reserve."+i,h.reserve[i],0,1e6)).join("")}</div><small>Food, wood and stone lie in the towns. Edit a province to change them there.</small></fieldset>
        <fieldset><legend>Troop levels</legend><div class="fields">${h.levels.map((v,i)=>num(["Infantry","Armor","Artillery"][i],"levels."+i,v,1,3)).join("")}</div></fieldset>
        <fieldset><legend>Research</legend><div class="checks">${choices.research.map(t=>`<label><input type="checkbox" name="research" value="${t.id}" ${h.research.includes(t.id)?"checked":""}>${esc(t.name)}</label>`).join("")}</div></fieldset>`;
    }
    box.innerHTML=head+`<form id="world">${fields}<div role="alert" class="error"></div>${foot}</form>`;
    const form=$("#world"),status=$(".save small",form),touched=()=>$$("input,select",form).filter(f=>f.type==="checkbox"?f.checked!==f.defaultChecked:f.localName==="select"?![...f.options].find(o=>o.selected).defaultSelected&&!(f.value===""&&![...f.options].some(o=>o.defaultSelected)):f.value!==f.defaultValue);
    const review=()=>{
      const list=touched();
      $$("input,select",form).forEach(f=>f.classList.toggle("changed",list.includes(f)));
      status.textContent=list.length?count(list.length,"change"):"No changes yet";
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
    review();
    actions("[data-tab]",({tab})=>choose(tab,tab==="region"?owners[at]??at:g.regions[at]?.capital??0),box);
    $("#which").onchange=e=>choose(open.kind,+e.target.value);
    $("#undo").onclick=()=>edit();
    submit(form,async()=>{
      const list=touched(),fresh=await call("game",{id:g.id}),value=prov?fresh.provinces[at].estate:fresh.regions[at].holdings;
      for(const f of list) {
        const [key,i]=f.name.split("."),v=f.name==="research"?null:f.type==="checkbox"?f.checked:key==="plots"?(f.value?{kind:f.value.split(":")[0],level:+f.value.split(":")[1]}:null):Math.trunc(+f.value);
        if(f.name==="research")value.research=$$("[name=research]:checked",form).map(x=>x.value);
        else if(i===undefined)value[key]=v;
        else value[key][i]=v;
      }
      await call("world",{id:g.id,order:{[prov?"Province":"Region"]:[at,value]}});
      await again((prov?g.provinces[at].name:session.regions[at])+" saved.");
    });
  }
  const targets=v=>v==="all"?session.regions.map((_,i)=>i):v==="players"?g.players.map(p=>p.region):[+v];
  submit("#gift",async d=>{
    const n=key=>Math.trunc(+d[key]||0),parcel={gold:n("gold"),power:n("power"),tokens:n("tokens"),goods:choices.goods.map((_,i)=>n("goods."+i))};
    if(![parcel.gold,parcel.power,parcel.tokens,...parcel.goods].some(v=>v>0))throw Error("Put something in the parcel.");
    await call("world",{id:g.id,order:{Gift:[targets(d.to),parcel]}});
    await again("Gift sent.");
  });
  submit("#notice",async d=>{
    await call("world",{id:g.id,order:{Notice:[targets(d.to),d.text]}});
    await again("Message sent.");
  });
  choose(open.kind,open.at);
}

/* Token store */
async function store() {
  const s=await call("settings"),mode={live:"Real payments through Stripe",test:"Stripe test mode, no real money",local:"Test store on this computer, no real money",disabled:"No payment provider is set up on this server"}[s.mode];
  const packs=s.packs.map(p=>({...p})),boosts=s.boosts.map(b=>({...b}));
  page("Token store",`<div class="grid"><section class="card"><h2>Store</h2><form id="open"><label class="switch"><span>Players can buy tokens</span><input type="checkbox" name="store" ${s.store?"checked":""} ${s.mode==="disabled"?"disabled":""}></label></form><br><p>${mode}.</p>
      ${s.mode==="live"&&!(s.terms&&s.privacy&&s.support)?`<br><p class="note">Add your terms, privacy policy and support address under <a href="#site">Website</a> before you open it.</p>`:""}
      ${s.mode==="disabled"?`<br><p class="note">Set the Stripe keys on the server to sell tokens.</p>`:""}</section></div><br>
    <div class="grid"><section class="card"><div class="head"><h2>Packs</h2><button class="ghost small" id="add-pack">${icon("add")}Add</button></div><form id="packs"><div class="offer-rows"></div>${button("Save the packs")}</form></section>
      <section class="card"><div class="head"><h2>What tokens buy in a game</h2><button class="ghost small" id="add-boost">${icon("add")}Add</button></div><form id="boosts"><div class="offer-rows"></div>${button("Save the boosts")}</form></section></div>`);
  $("#open input").onchange=async e=>{
    try{await call("save-settings",{store:e.target.checked});message(e.target.checked?"The store is open.":"The store is closed.")}
    catch(error){e.target.checked=!e.target.checked;message(error.message)}
  };
  const field=(label,name,value,extra="")=>`<label>${label}<input name="${name}" value="${esc(value)}" required ${extra}></label>`;
  const drop=`<button type="button" title="Remove" aria-label="Remove">${icon("close")}</button>`;
  // Codes tie past purchases to a pack, so they stay out of sight and never change.
  const fresh=list=>{let c;do c=Array.from({length:8},()=>"abcdefghijkmnpqrstuvwxyz"[Math.floor(Math.random()*24)]).join("");while(list.some(x=>x.code===c));return c};
  const rows=(form,list,row)=>{
    const box=$(form+" .offer-rows");
    const keep=()=>$$(".offer-row",box).forEach((el,i)=>$$("input,select",el).forEach(f=>list[i][f.name]=f.value));
    const paint=()=>{box.innerHTML=list.map(row).join("");$$(".offer-row button",box).forEach((b,i)=>b.onclick=()=>{keep();list.splice(i,1);paint()})};
    paint();
    return {keep,paint};
  };
  packs.forEach(p=>p.price=(p.cents/100).toFixed(2));
  const a=rows("#packs",packs,p=>`<div class="offer-row">${field("Tokens","coins",p.coins,'type="number" min="1" max="1000000"')}${field("Price in €","price",p.price,'type="number" min="0.5" max="10000" step="0.01"')}<label>Per 100 tokens<input disabled value="${money(Math.round(p.price*1e4/p.coins)||0)}"></label>${drop}</div>`);
  boosts.forEach(b=>{b.kind=b.gold?"gold":b.power?"power":"tokens";b.amount=b[b.kind]});
  const b=rows("#boosts",boosts,b=>`<div class="offer-row five">${field("Name","label",b.label,'maxlength="40"')}${field("Tokens","cost",b.cost,'type="number" min="1" max="1000000"')}<label>Gives<select name="kind">${[["gold","Gold"],["power","Influence"],["tokens","Tokens in the game"]].map(([k,name])=>`<option value="${k}" ${k===b.kind?"selected":""}>${name}</option>`).join("")}</select></label>${field("Amount","amount",b.amount,'type="number" min="1" max="1000000"')}${drop}</div>`);
  actions("#add-pack",()=>{a.keep();packs.push({code:fresh(packs),coins:500,price:"7.99"});a.paint()});
  actions("#add-boost",()=>{b.keep();boosts.push({code:fresh(boosts),label:"New boost",cost:20,kind:"gold",amount:200});b.paint()});
  submit("#packs",async()=>{a.keep();await call("save-settings",{packs:packs.map(p=>({code:p.code,coins:+p.coins,cents:Math.round(p.price*100)}))});await store();message("Packs saved.")});
  submit("#boosts",async()=>{b.keep();await call("save-settings",{boosts:boosts.map(b=>({code:b.code,label:b.label,cost:+b.cost,gold:0,power:0,tokens:0,[b.kind]:+b.amount}))});await store();message("Boosts saved.")});
}

/* Website */
async function site() {
  const s=await call("settings");
  page("Website",`<div class="grid"><section class="card"><h2>Announcement</h2><form id="notice"><label>Shown on top of every page<textarea name="notice" maxlength="160" placeholder="Leave empty for none">${esc(s.notice)}</textarea></label>${button("Save")}</form></section>
    <section class="card"><h2>New accounts</h2><form id="signups"><label class="switch"><span>Anyone can create an account</span><input type="checkbox" ${s.signups?"checked":""}></label></form><br><p>When it is off, only you can create accounts, under Players.</p></section>
    <section class="card"><h2>Links</h2><form id="links"><label>Terms<input name="terms" type="url" placeholder="https://" value="${esc(s.terms)}"></label><label>Privacy policy<input name="privacy" type="url" placeholder="https://" value="${esc(s.privacy)}"></label><label>Support email<input name="support" type="email" value="${esc(s.support)}"></label>${button("Save")}</form></section></div>`,
    {controls:`<a class="ghost small" href="/">${icon("globe")}Open the website</a>`});
  submit("#notice",async d=>{await call("save-settings",d);message(d.notice.trim()?"Announcement published.":"Announcement removed.")});
  submit("#links",async d=>{await call("save-settings",d);message("Links saved.")});
  $("#signups input").onchange=async e=>{
    try{await call("save-settings",{signups:e.target.checked});message(e.target.checked?"Anyone can join.":"New accounts are closed.")}
    catch(error){e.target.checked=!e.target.checked;message(error.message)}
  };
}
async function activity() {
  const all=[];
  const more=async()=>{
    const next=await call("log",all.length?{before:all.at(-1).at}:{});
    all.push(...next);
    page("Activity",`<section class="card">${log(all)}</section>${next.length===60?`<br><button class="ghost" id="more">Show older</button>`:""}`);
    if(next.length===60)actions("#more",more);
  };
  await more();
}

/* Server */
async function server() {
  const s=await call("server"),own=session.user,row=c=>`<div class="row"><div class="grow"><b>${esc(c.name)}</b><small>${ago(c.at)}</small></div><small>${size(c.bytes)}</small></div>`;
  page("Server",`<div class="grid"><section class="card"><h2>Your password</h2>${session.first_password?`<p class="alarm">${icon("lock")}<span>You still have the first password. Choose your own before you open the server to others.</span></p><br>`:""}
      <form id="password"><p>You sign in as <b>${esc(own.email)}</b>.</p>${input("Current password","current","password",'autocomplete="current-password"')}${input("New password","password","password",'autocomplete="new-password" minlength="12" placeholder="At least 12 characters"')}${input("New password again","again","password",'autocomplete="new-password" minlength="12"')}${button("Change the password")}</form></section>
    <section class="card"><div class="head"><h2>Database</h2><button class="gold small" id="backup">${icon("down")}Save a copy now</button></div>
      <p>${size(s.bytes)} in <code>${esc(s.database)}</code></p><br><p>It holds every account, token and game. Keep its folder when you replace the server file. The server saves a copy of it every day and keeps the last 14.</p><br>
      <div class="rows">${s.copies.slice(0,16).map(row).join("")||"<p>No copies yet.</p>"}</div></section>
    <section class="card"><h2>Address</h2><p>${esc(s.address)}</p><br>${s.secure?`<p>${icon("lock")} Visitors connect over HTTPS.</p>`:`<p class="note">Visitors connect without HTTPS, so others on the way can read passwords. Before you open the server to the internet, follow the Linux chapter of the guide.</p>`}</section></div>`);
  submit("#password",async d=>{
    if(d.password!==d.again)throw Error("The two new passwords are not the same.");
    await api("password",d);
    session=await api("session");
    await server();
    message("Password changed. Other devices are signed out.");
  });
  actions("#backup",async()=>{await call("backup");await server();message("Saved a copy of the database.")});
}

async function route() {
  visit++;
  clearInterval(game.clock);
  const [name="overview",id,part]=location.hash.slice(1).split("/"),here={player:"players",game:"games",publish:"games"}[name]||name||"overview";
  $("#side").innerHTML=`${logo("/")}${SECTIONS.map(([key,k,label])=>`<a class="${key===here?"on":""}" ${key===here?'aria-current="page"':""} href="#${key}">${icon(k)}${label}</a>`).join("")}
    <div class="rest"><a href="/admin/game-simulation">${icon("flask")}Game simulation</a><a href="/game">${icon("play")}My games</a><button id="leave">${icon("out")}Sign out</button></div>`;
  $("#leave").onclick=async()=>{await api("logout",{}).catch(()=>{});location.reload()};
  $("#side .on")?.scrollIntoView({inline:"center",block:"nearest"});
  try {
    choices??=await call("choices");
    await ({overview,players,games,publish,store,site,server,log:activity,player:()=>player(id),game:()=>game(id,part)}[name]||overview)();
  }catch(e){main.innerHTML=`<section class="card"><h1>That did not work</h1><p>${esc(e.message)}</p><br><a class="gold" href="#overview">Overview</a></section>`}
}
async function start() {
  session=await api("session");
  const simulation=new URLSearchParams(location.search).get("next")==="simulation";
  if(session.admin) {
    if(simulation)return location.replace("/admin/game-simulation");
    addEventListener("hashchange",()=>{scrollTo(0,0);route()});
    return route();
  }
  document.title="Administration · Garibaldi";
  document.body.className="app";
  $("#side").hidden=true;
  main.innerHTML=`<div class="gate"><section class="card"><h1>Administration</h1>${session.user?`<p>${esc(session.user.name)} is not an administrator. Sign in with an account that is.</p><br>`:""}
    <form id="access">${input("User name or email","email","text",'autocomplete="username" autocapitalize="none" spellcheck="false"')}${input("Password","password","password",'autocomplete="current-password"')}${button("Sign in")}</form>
    <p><a href="/game">Go to the players' pages</a></p></section></div>`;
  $("#access input").focus();
  submit("#access",async d=>{
    if(!(await api("login",d)).admin)throw Error("This account is not an administrator.");
    location.reload();
  });
}
start().catch(e=>message(e.message));
