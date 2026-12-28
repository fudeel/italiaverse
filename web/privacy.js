// The privacy policy. Its words are in the page, and who runs the site comes from the host.
import {$,t,esc,api,icon,logo,foot,tongue} from "./kit.js";
import {EXTRAS,ask,consent} from "./consent.js";

$("#mast").innerHTML=logo("/");
const s=await api("session"),o=s.operator;
$("#mast").innerHTML=`${logo("/")}<div class="tools"><a class="gold small" href="${s.user?"/game":"/"}">${icon("play")}${s.user?t("pages.my_games"):t("word.play")}</a></div>`;
tongue($("#mast .tools"));
if(s.notice)$("#mast").insertAdjacentHTML("beforebegin",`<p class="banner">${icon("bell")}${esc(s.notice)}</p>`);
$("#foot").innerHTML=foot(s);
const mail=s.support&&`<a class="link" href="mailto:${esc(s.support)}">${esc(s.support)}</a>`;
const lines=[[t("pages.operator_name"),esc(o.name||"")],[t("pages.operator_address"),esc(o.address||"")],[t("pages.email"),mail],
  [t("pages.operator_number"),esc(o.number||"")],[t("pages.operator_host"),esc(o.host||"")],[t("pages.operator_delegate"),esc(o.delegate||"")]];
$("#operator").innerHTML=(s.identified?"":`<p class="missing">${icon("bell")}${t("pages.operator_missing")}</p>`)+
  `<dl>${lines.filter(([,value])=>value).map(([name,value])=>`<div><dt>${name}</dt><dd>${value}</dd></div>`).join("")}</dl>`;
if(EXTRAS.length) {
  $("#choice").innerHTML=`<button class="ghost small">${t("pages.cookies_change")}</button>`;
  $("#choice button").onclick=()=>ask(EXTRAS,true);
}
consent();
// The page is longer now than when the browser went to the part in the address.
$(".policy section:target")?.scrollIntoView();
