// The notice about cookies, and the gate in front of everything the site could do without.
// Technical cookies hold the sign-in and the choices of the player and need no consent. Anything
// else, such as statistics or advertising, goes into EXTRAS and starts only after a yes. A no, the ×
// and no answer at all are the same: nothing starts. The list is empty, so the notice only informs.
import {$,$$,t,icon} from "./kit.js";

// Services that need a yes: {id, name, start}. `name` says in the question what it is for, and
// `start` loads it. The policy in `web/privacy.html` has to describe each of them first, and the
// Content-Security-Policy in `src/main.rs` blocks every other server until it is named there.
export const EXTRAS=[];
const KEY="risorgimento-cookies";
// A site can ask again after six months, says the Italian authority.
const PAUSE=183*864e5;

// The services that a stored answer allows, or null when there is none for the services of today.
export function allowed(stored,extras,now) {
  try {
    const {at,asked,yes}=JSON.parse(stored);
    if(now-at<PAUSE&&extras.every(x=>asked.includes(x.id)))return extras.filter(x=>yes.includes(x.id));
  }catch{}
  return null;
}
export function consent(extras=EXTRAS) {
  let stored=null;
  try{stored=localStorage.getItem(KEY)}catch{}
  const yes=allowed(stored,extras,Date.now());
  if(yes)yes.forEach(x=>x.start());
  else ask(extras);
}
// The notice, also to change an answer later. Whatever ran until then stops with a new page.
export function ask(extras=EXTRAS,again=false) {
  $(".cookies")?.remove();
  const box=document.createElement("aside");
  box.className="cookies";
  box.ariaLabel=t("pages.cookies");
  box.innerHTML=`<p>${extras.length?t("pages.cookies_ask",extras.map(x=>x.name).join(", ")):t("pages.cookies_only")} <a href="/privacy#cookies">${t("pages.cookies_more")}</a></p>
    ${extras.length?`<div class="line"><button class="ghost small" data-yes="">${t("pages.cookies_no")}</button><button class="ghost small" data-yes="1">${t("pages.cookies_yes")}</button></div>`:""}
    <button class="plain" data-yes="" aria-label="${t("word.close")}">${icon("close")}</button>`;
  $$("button",box).forEach(b=>b.onclick=()=>{
    const ids=extras.map(x=>x.id),yes=!!b.dataset.yes;
    try{localStorage.setItem(KEY,JSON.stringify({at:Date.now(),asked:ids,yes:yes?ids:[]}))}catch{}
    box.remove();
    document.body.style.removeProperty("--notice");
    if(again)location.reload();
    else if(yes)extras.forEach(x=>x.start());
  });
  document.body.append(box);
  // Words at the bottom of a small screen move above it.
  document.body.style.setProperty("--notice",box.offsetHeight+20+"px");
}
