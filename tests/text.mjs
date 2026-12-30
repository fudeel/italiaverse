// The texts of the web pages, with the same rules as `src/language.rs`.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";

const file=JSON.parse(readFileSync(new URL("../languages/it.json",import.meta.url),"utf8"));
const words={...file,languages:{en:"English",it:"Italiano"},test:{
  region:"{0|of} e {1}",middle:"Capitale {0|of}",lower:"{0|lower}!",many:{one:"{0} notte",other:"{0} notti"},twice:"{0} {0} {1}",
}};
globalThis.document={getElementById:()=>({textContent:JSON.stringify(words)}),documentElement:{lang:"it"}};
const {t,number,count,language,languages,locale}=await import("../web/text.js");

assert.equal(language,"it");
assert.equal(locale,file.language.locale);
assert.deepEqual(Object.keys(languages),["en","it"]);
assert.equal(t("word.gold"),"Oro");
assert.equal(t("no.such"),"no.such");
// Forms of names, and a capital letter for the one that begins a sentence.
assert.equal(t("test.region","Lazio","Roma"),"Del Lazio e Roma");
assert.equal(t("test.middle","Umbria"),"Capitale dell’Umbria");
assert.equal(t("test.middle","Pavia"),"Capitale di Pavia");
assert.equal(t("test.lower","Fanteria"),"fanteria!");
// One thing, and any other number of things.
assert.deepEqual([0,1,2].map(n=>t("test.many",n)),["0 notti","1 notte","2 notti"]);
assert.equal(number(1234567),"1.234.567");
assert.equal(number(1234),"1.234");
assert.equal(count("players",1),t("count.players","1"));
assert.notEqual(count("players",1).slice(2),count("players",2).slice(2));
// What a person types never becomes part of the pattern.
assert.equal(t("test.twice","{1}","$&"),"{1} {1} $&");
console.log("Passed texts, forms of names, plurals and numbers.");
