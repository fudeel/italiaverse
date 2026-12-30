// What every page outside the map shares: the crest, icons, dates, dialogs and calls to the host.
import {t,number,count,language,locale,switcher} from "./text.js";
export {t,number,count,locale,switcher} from "./text.js";
// What is counted, without the number: token or tokens.
export const noun=(name,n)=>count(name,n).replace(/^\S+\s/,"");
export const $=(selector,root=document)=>root.querySelector(selector);
export const $$=(selector,root=document)=>[...root.querySelectorAll(selector)];
export const esc=value=>String(value).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
export const money=(cents,currency="eur",digits=2)=>(cents/100).toLocaleString(locale,{style:"currency",currency:currency.toUpperCase(),minimumFractionDigits:digits,maximumFractionDigits:digits,useGrouping:"always"});
const DAY={day:"numeric",month:"short"};
export const date=s=>new Date(s*1000).toLocaleDateString(locale,{...DAY,year:"numeric"});
const calendar=(m,parts)=>new Date(Date.UTC(2026,0,1,0,m)).toLocaleDateString(locale,{...parts,timeZone:"UTC"});
export const gameDay=m=>calendar(m,DAY);
export const gameYear=m=>calendar(m,{year:"numeric"});
export const gameDate=m=>calendar(m,{...DAY,year:"numeric"});
export const gameTime=m=>t("pages.date_time",gameDate(m),String(Math.floor(m/60)%24).padStart(2,"0")+":"+String(m%60).padStart(2,"0"));
// How long a day in the game takes at a clock speed, in game minutes a second.
export function dayLength(pace,short=false) {
  const s=Math.round(1440/pace),hours=s>=3600,n=number(hours?s/3600:+(s/60).toFixed(1));
  if(short)return hours?t("pages.hours_short",n):t("pages.minutes_short",n);
  return hours?t("pages.hours",n):t("pages.minutes",n);
}
// In real time a minute of the game takes a minute, on the clocks of Italy.
export const real=pace=>Math.round(pace*60)===1;
export const pacing=pace=>real(pace)?t("pages.real_time_italy"):t("pages.day_takes",dayLength(pace));
// The switch for the real weather. It only works in real time.
export const weatherSwitch=(on,enabled=true)=>`<label class="switch"><span>${t("pages.real_weather")}<small>${t("pages.real_weather_why")}</small></span><input type="checkbox" name="weather" ${on?"checked":""} ${enabled?"":"disabled"}></label>`;
export const nonce=()=>Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,"0")).join("");
export const play=id=>"/game/play?id="+id;
export const calm=matchMedia("(prefers-reduced-motion: reduce)");
export function ago(time) {
  if(!time)return t("pages.never");
  const s=Math.max(0,Date.now()/1000-time);
  if(s>=30*86400)return date(time);
  if(s>=86400)return t("pages.days_ago",Math.floor(s/86400));
  if(s>=3600)return t("pages.hours_ago",Math.floor(s/3600));
  return s>=60?t("pages.minutes_ago",Math.floor(s/60)):t("pages.just_now");
}

const paths={
  play:"M7 4 20 12 7 20Z",arrow:"M4 12H20M13 5 20 12 13 19",back:"M20 12H4M11 5 4 12 11 19",down:"M12 4V20M5 13 12 20 19 13",
  user:"M5 21v-2a7 5 0 0 1 14 0v2M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
  token:"M12 2 21 7V17L12 22 3 17V7ZM8 9l4 7 4-7",
  store:"M4.5 8H19.5L20.5 21.5H3.5ZM8.5 11V6.5a3.5 3.5 0 0 1 7 0V11",
  add:"M12 4V20M4 12H20",check:"M4 12l5 5L20 6",close:"M5 5 19 19M19 5 5 19",copy:"M8 8H20V21H8ZM4 16V3H15",link:"M10 14 14 10M8 11l-3 3a4 4 0 0 0 5.5 5.5l3-3M16 13l3-3A4 4 0 0 0 13.5 4.500l-3 3",
  flag:"M5 22V3M5 4c6-5 8 4 15 0v10c-7 4-9-5-15 0",shield:"M12 2 21 6v5q0 7-9 11Q3 18 3 11V6ZM8 12l3 3 5-6",
  bank:"M2 9 12 3 22 9ZM3 21H21M5 18V11M10 18V11M14 18V11M19 18V11",
  people:"M9 10a3 3 0 1 1 0-6 3 3 0 1 1 0 6ZM2 20v-2a7 5 0 0 1 14 0v2M15 4q6 3 0 6m2 3q5 1 5 7",
  globe:"M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2Q3 12 12 22Q21 12 12 2",
  trophy:"M6 4H18V9Q18 15 12 16Q6 15 6 9ZM6 6H2Q2 12 7 12M18 6H22Q22 12 17 12M12 16V21M7 21H17",
  swords:"M4 3 17 16M20 3 7 16M14 19l5-5M10 19 5 14M17 17l4 4M7 17l-4 4",
  ship:"M12 3V14M12 4l7 8H12M3 15H21L18 21H6Z",gear:"M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 1 0 0-7M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2",
  clock:"M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 6V12L16 15",pause:"M8 5V19M16 5V19",crown:"M3 19H21M4 16 3 6 8 10 12 4 16 10 21 6 20 16Z",
  gift:"M3 9H21V13H3ZM5 13V21H19V13M12 9V21M12 9C8 9 6 3 9 3S12 9 12 9 12 3 15 3 16 9 12 9",heart:"M12 21C2 14 2 9 3 7 5 3 10 4 12 8 14 4 19 3 21 7 22 9 22 14 12 21Z",
  bolt:"M13 2 4 14H11L10 22 20 9H13Z",flask:"M9 3H15M10 3V10L4 20H20L14 10V3M7 15H17",mask:"M4 5Q12 1 20 5V12Q18 21 12 21 6 21 4 12ZM8 10h2M14 10h2M9 16Q12 14 15 16",
  hands:"M2 7 8 5 12 8 16 5 22 7V15L12 21 2 15ZM12 8 8 12 11 14 15 11",chart:"M4 20V4M4 20H21M8 16V11M13 16V7M18 16V9",
  star:"M12 2 15 9 22 9.5 16.5 14 18.5 21 12 17 5.5 21 7.5 14 2 9.5 9 9Z",search:"M11 4a7 7 0 1 0 0 14 7 7 0 1 0 0-14M16 16 21 21",
  bell:"M6 17V10a6 6 0 0 1 12 0V17L20 19H4ZM10 22h4",lock:"M5 11H19V21H5ZM8 11V7a4 4 0 0 1 8 0v4",out:"M10 4H4V20H10M9 12H21M16 7 21 12 16 17",
  goods:"M12 2 21 7V17L12 22 3 17V7ZM3 7 12 12 21 7M12 12V22",mail:"M3 5H21V19H3ZM3 6 12 13 21 6",door:"M6 21V3H18V21M3 21H21M14 12h.01",
  server:"M4 4H20V10H4ZM4 14H20V20H4ZM8 7h.01M8 17h.01M12 7h4M12 17h4",book:"M4 4H11Q12 4 12 6V21Q12 19 10 19H4ZM20 4H13Q12 4 12 6V21Q12 19 14 19H20Z",city:"M3 21V10H9V21M9 21V4H16V21M16 21V12H21V21M2 21H22M12 8h1M12 12h1M12 16h1",
  hammer:"M13 9 4 18 7 21 16 12M10 6Q14 1 20 4L18 7 21 10 17 14Z"
};
export const icon=k=>`<svg class="icon" aria-hidden="true" viewBox="0 0 24 24"><path d="${paths[k]}" ${k==="play"?'fill="currentColor"':""}/></svg>`;
export const crest=(clip="escutcheon")=>`<svg class="crest" viewBox="0 0 54 54" aria-hidden="true"><defs><clipPath id="${clip}"><path d="M15 13H39V28Q37 35 27 41Q17 35 15 28Z"/></clipPath></defs>
<g clip-path="url(#${clip})"><path fill="#2fa37a" d="M15 13h8v28h-8Z"/><path fill="#fffaf0" d="M23 13h8v28h-8Z"/><path fill="#e8604c" d="M31 13h8v28h-8Z"/></g>
<path d="M27 1l2 4 5 1-4 3 1 4-4-2-4 2 1-4-4-3 5-1Z" fill="currentColor"/>
${[1,-1].map(s=>`<g transform="translate(${s===1?0:54}) scale(${s} 1)" fill="currentColor">
<path d="M30 50 Q-3 39 11 15" fill="none" stroke="currentColor" stroke-width="1.5"/>
${[[-1,0],[1,1],[2,2],[4,3],[7,4],[12,5]].map(([x,i])=>`<path transform="translate(${8+x+(i-2)**2*.38} ${20+5*i}) rotate(${-8-13*i})" d="M0 5Q-6 0-5-6Q1-3 0 5"/>`).join("")}</g>`).join("")}
</svg>`;
export const logo=(href="/",clip)=>`<a class="brand" href="${href}" aria-label="${t("pages.home")}">${crest(clip)}<span>risorgimento</span></a>`;

// The way to the account at the end of every header, where the bar of the game has it too.
export const person=(user,on)=>`<a class="person ${on?"on":""}" ${on?'aria-current="page"':""} href="/game/account" aria-label="${t("pages.account")}"><i>${icon("user")}</i><span><b>${esc(user.name)}</b><small>${t("pages.account")}</small></span></a>`;

// The choice of a language in a header, which has room for its code only.
export function tongue(root) {
  const box=document.createElement("label");
  box.className="tongue";
  box.innerHTML=`${icon("globe")}<span>${language.toUpperCase()}</span>`;
  switcher(box);
  root.prepend(box);
}
// Who runs the site and the links, with the source of the map.
export function foot(s) {
  const o=s.operator,who=[o.name,o.address,o.number].filter(Boolean).map(esc).join(" · ");
  const links=[[t("pages.terms"),s.terms],[t("pages.privacy"),"/privacy"],[t("pages.cookies"),"/privacy#cookies"],[t("pages.support"),s.support&&"mailto:"+s.support]];
  return `${logo("/","seal")}<span>${links.filter(([,url])=>url).map(([name,url])=>`<a href="${esc(url)}">${name}</a>`).join("")}<small>${t("pages.map_data")}</small></span>
    ${who?`<small class="who">${t("pages.run_by",who)}</small>`:""}`;
}

let timer;
export function message(text) {
  $("#message").textContent=text;
  clearTimeout(timer);
  timer=setTimeout(()=>$("#message").textContent="",5500);
}
// A question in a dialog. `fields` is optional HTML for a form, and its values are the answer.
export function ask(title,body,button,{fields="",danger=false}={}) {
  const dialog=$("#confirm");
  dialog.innerHTML=`<form method="dialog"><h2>${esc(title)}</h2>${body?`<p>${esc(body)}</p>`:""}${fields}<div class="line"><button class="ghost" value="cancel" formnovalidate>${t("word.cancel")}</button><button class="${danger?"danger":"gold"}" value="ok">${esc(button)}</button></div></form>`;
  dialog.returnValue="";
  dialog.showModal();
  $("input,textarea,select",dialog)?.focus();
  // Enter confirms, though Cancel comes first in the form.
  $("form",dialog).onkeydown=event=>{
    if(event.key!=="Enter"||!/^(INPUT|SELECT)$/.test(event.target.tagName))return;
    event.preventDefault();
    $('[value="ok"]',dialog).click();
  };
  return new Promise(resolve=>dialog.onclose=()=>resolve(dialog.returnValue==="ok"&&(fields?Object.fromEntries(new FormData($("form",dialog))):true)));
}
export async function api(name,data) {
  const res=await fetch("/api/"+name,data?{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(data)}:{});
  const payload=await res.json().catch(()=>({}));
  if(!res.ok)throw Object.assign(Error(payload.error||t("pages.try_again")),{status:res.status});
  return payload;
}
export function submit(id,action) {
  const form=typeof id==="string"?$(id):id;
  form.onsubmit=async event=>{
    event.preventDefault();
    const button=$("[type=submit]",form),error=$(".error",form);
    if(button.disabled)return;
    const data=Object.fromEntries(new FormData(form));
    button.disabled=true;
    if(error)error.textContent="";
    try {await action(data,form);}
    catch(e) {error?error.textContent=e.message:message(e.message);}
    finally {button.disabled=false;}
  };
}
export function actions(selector,handler,root=document) {
  $$(selector,root).forEach(button=>button.onclick=async()=>{
    button.disabled=true;
    try{await handler(button.dataset,button);}
    catch(e){message(e.message);}
    finally{button.disabled=false;}
  });
}
export async function copy(text,done) {
  try{await navigator.clipboard.writeText(text);message(done);}
  catch{await ask(t("pages.copy_this"),text,t("pages.done"));}
}
export const input=(label,name,type="text",extra="")=>`<label>${label}<input required name="${name}" type="${type}" ${extra}></label>`;
export const button=(label,look="gold")=>`<div role="alert" class="error"></div><button class="${look}" type="submit">${label}</button>`;
