const $=q=>document.querySelector(q),esc=x=>String(x).replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;").replaceAll('"',"&quot;")
let data,tab="games",selected="",filter="",busy=false
const status=$("output"),user=id=>data.users.find(u=>u.id===id),name=u=>esc(u.name+" · "+u.email)
const options=(items,fn)=>items.map(x=>`<option value="${x.id??x}">${fn(x)}</option>`).join("")
const accounts=items=>`<select required name="user">${options(items,name)}</select>`
const regions=items=>`<select required name="region">${options(items,r=>esc(data.regions[r]))}</select>`
const profile=u=>`<label>Display name<input name="name" required value="${esc(u?.name??"")}"></label><label>Email<input type="email" name="email" required value="${esc(u?.email??"")}"></label>`
const action=(op,title,uid=selected)=>`<button data-op="${op}" data-uid="${uid}" class="${["suspend","remove","close"].includes(op)?"danger":""}">${title}</button>`
function list(){
 const rows=data[tab].filter(x=>(x.title||name(x)).toLowerCase().includes(filter.toLowerCase()))
 $("#rows").innerHTML=rows.map(x=>`<button style="width:100%;margin-top:4px" data-id="${x.id}" aria-pressed="${x.id===selected}">${esc(x.title||x.name)}<small>${x.title?x.players.length+" / 20 · "+(x.closed?"Closed":x.finished?"Finished":"Live"):esc(x.email)+(x.suspended?" · Suspended":"")}</small></button>`).join("")||"No matches"
}
function render(){
 const games=tab==="games",rows=data[tab],x=rows.find(y=>y.id===selected)||rows[0]
 selected=x?.id||""
 $("#tabs").innerHTML=["games","users"].map(t=>`<button data-tab="${t}" aria-pressed="${tab===t}">${t==="games"?"Campaigns":"Accounts"} · ${data[t].length}</button>`).join("")+'<button data-op="list">Refresh</button>'
 $("section").innerHTML=`<details><summary>${games?"Create a campaign":"Create an account"}</summary>${games?data.users.length?`<form data-op="create"><label>Title<input name="title" maxlength="48" required></label><label>Owner${accounts(data.users)}</label><label>Region${regions(data.regions.map((_,i)=>i))}</label><label>Access<select name="shared"><option value="yes">Invite</option><option value="no">Solo</option></select></label><button>Create and start</button></form>`:"Create an account first.":`<form data-op="register">${profile()}<label>Password<input type="password" autocomplete="new-password" name="password" required></label><button>Create account</button></form>`}</details>`
 $("aside").innerHTML=`<input type="search" value="${esc(filter)}" placeholder="Search ${tab}" aria-label="Search ${tab}"><div id="rows"></div>`
 $("aside input").oninput=e=>{filter=e.target.value;list()}
 list()
 $("article").innerHTML=!x?"No entries yet.":games?campaign(x):account(x)
}
function account(x){
 return `<h2>${esc(x.name)}</h2><p>${x.suspended?"Suspended":"Active"} · ${x.sessions} sessions · ${x.coins} coins · Joined ${new Date(x.created*1000).toLocaleDateString()}</p>
 <form data-op="profile">${profile(x)}<button>Save profile</button></form><div class="row">${action("logout","Sign out everywhere")}${action("recovery","New recovery code")}${x.suspended?action("resume","Reactivate"):action("suspend","Suspend")}</div>
 <hr><h2>Campaigns</h2>${data.games.flatMap(g=>g.players.filter(p=>p.id===x.id).map(p=>`<div class="row"><div>${esc(g.title)} · ${data.regions[p.region]}</div><button data-tab="games" data-id="${g.id}">Roster</button></div>`)).join("")||"No campaigns"}`
}
function campaign(g){
 const avail=data.users.filter(u=>!g.players.some(p=>p.id===u.id))
 return `<h2>${esc(g.title)}</h2><p>Day ${1+Math.floor(g.minute/1440)} · ${g.invite?"Invite "+esc(g.invite):"Private"} · ${g.free.length} open regions</p>${g.closed?action("reopen","Reopen campaign",g.owner):action("close","Close campaign",g.owner)}
 <hr><h2>Players</h2>${g.players.map(p=>`<div class="row"><div>${esc(user(p.id).name)} · <b>${data.regions[p.region]}</b><small>${esc(user(p.id).email)} ${p.online?" · Online":""} ${p.id===g.owner?" · Owner":""}</small></div><button data-tab="users" data-id="${p.id}">Account</button>${g.finished||p.id===g.owner?"":action("transfer","Make owner",p.id)+action("remove","Remove",p.id)}</div>`).join("")}
 ${g.finished?"<p>Final standings are locked.</p>":g.free.length?`<form data-op="assign"><label>Add or move a player${accounts([...avail,...g.players.map(p=>user(p.id))])}</label><label>Available region${regions(g.free)}</label><button>Assign</button></form><small>Moving a player leaves their previous region under computer control. Resources stay with the region.</small>`:"All active regions are occupied."}`
}
async function request(payload){
 const res=await fetch("/api/admin",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(payload)})
 const result=await res.json()
 if(!res.ok)throw Error(result.error)
 return result
}
async function run(payload){
 if(busy)return
 const op=payload.op
 if(["assign","transfer","remove","close","recovery","logout","suspend"].includes(op)&&!confirm(({assign:"Assign this player to the chosen region?",transfer:"Transfer campaign ownership?",remove:"Return this region to computer control?",close:"Close and freeze this campaign for everyone?",recovery:"Replace the recovery code and sign out all sessions?",logout:"Sign out all sessions?",suspend:"Suspend sign-in and end all sessions?"})[op]))return
 busy=true;status.textContent="Working…"
 try{
 const result=await request(payload)
 if(result.id||result.user){selected=result.id||result.user;filter=""}
 data=op==="list"?result:await request({op:"list"})
 render();status.textContent=result.code?"One-time recovery code · "+result.code:op==="list"?"":"Saved"
 }catch(e){status.textContent=e.message}finally{busy=false}
}
document.onclick=e=>{
 const b=e.target.closest("button")
 if(!b||b.form||busy)return
 const {tab:t,op,uid,id}=b.dataset
 if(op)return run({op,user:uid,id:selected})
 if(t){tab=t;filter=""}
 selected=id||"";status.textContent="";render()
}
document.onsubmit=e=>{
 e.preventDefault()
 const form=e.target,v=Object.fromEntries(new FormData(form))
 run({user:selected,id:selected,...v,op:form.dataset.op,region:Number(v.region),shared:v.shared==="yes"})
}
run({op:"list"})
