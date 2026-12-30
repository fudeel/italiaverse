// The words of a page. The host puts them into it, in the language of the reader, from the
// files in `languages/`. `src/language.rs` has the same rules for the texts in Rust.
const words=JSON.parse(document.getElementById("words").textContent);
// What each language calls itself, by its code.
export const languages=words.languages;
export const language=document.documentElement.lang;
export const locale=words.language.locale;

// A text by its key, with its parts in the order of {0}, {1}. A text that has one version for a
// single thing and one for other numbers chooses by its first part. {0|of} is the first part in
// a form that the file lists under `forms`, and {0|lower} in small letters.
export function t(key,...parts) {
  const [section,name]=key.split(".");
  let text=words[section]?.[name]??key;
  if(text.other!==undefined)text=String(parts[0])==="1"?text.one:text.other;
  return text.replace(/\{(\d)(?:\|(\w+))?\}/g,(_,n,form,at)=>{
    const part=String(parts[n]??"");
    if(!form)return part;
    if(form==="lower")return part.toLowerCase();
    const forms=words.forms?.[form]??{},whole=forms[part]??forms["*"]?.replace("{0}",()=>part)??part;
    // A sentence can begin with a name and its article.
    return at?whole:whole.charAt(0).toUpperCase()+whole.slice(1);
  });
}
export const number=n=>Number(n).toLocaleString(locale,{useGrouping:"always"});
export const count=(key,n)=>t("count."+key,number(n));

// Pages open in the language of the browser until the reader picks another one here.
export function speak(code) {
  document.cookie="language="+code+"; path=/; max-age=31536000; samesite=lax"+(location.protocol==="https:"?"; secure":"");
  location.reload();
}
export function switcher(root) {
  const select=document.createElement("select");
  select.className="language";
  select.ariaLabel=t("pages.language");
  select.append(...Object.entries(languages).map(([code,name])=>new Option(name,code,code===language,code===language)));
  select.onchange=()=>speak(select.value);
  root.append(select);
}
