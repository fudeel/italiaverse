// Accounts at Firebase and payments at Stripe, with both of them on this computer. The keys in
// here open nothing. Run it like tests/portal.mjs, on the portable build.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {copyFileSync,mkdtempSync,rmSync,writeFileSync} from "node:fs";
import {createServer} from "node:net";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {setTimeout as delay} from "node:timers/promises";
import {randomBytes} from "node:crypto";
import {services,account,PROJECT} from "./services.mjs";

const S=await services();
const dir=mkdtempSync(join(tmpdir(),"iv-services-")),exe=process.platform==="win32"?"risorgimento.exe":"risorgimento",file=join(dir,exe);
const socket=createServer().listen(0,"127.0.0.1");
await once(socket,"listening");
const {port}=socket.address();
socket.close();
await once(socket,"close");
const url="http://127.0.0.1:"+port,none={FIREBASE_KEY:"",FIREBASE_PRIVATE_KEY:"",STRIPE_SECRET_KEY:"",STRIPE_WEBHOOK_SECRET:"",IV_ADMIN_EMAIL:"",IV_PUBLIC_URL:"",IV_DATABASE_PATH:"test.sqlite3"};
const keys={FIREBASE_KEY:account,IV_GOOGLE_URL:S.url,STRIPE_SECRET_KEY:"sk_test_sample",IV_STRIPE_URL:S.url+"/stripe",IV_ADMIN_EMAIL:"boss@test.invalid"};
let server,said="",logs="";
async function start(extra={}) {
  said="";
  server=spawn(file,["--no-open","--port",String(port)],{cwd:dir,windowsHide:true,env:{...process.env,...none,...extra}});
  for(const s of [server.stdout,server.stderr])s.on("data",b=>{said+=b;logs+=b});
  for(let i=0;i<200;i++) {
    if(server.exitCode!==null)throw Error("Server failed to start. "+said);
    if(await fetch(url+"/api/session").catch(()=>null))return;
    await delay(50);
  }
  throw Error("Server startup timed out");
}
async function stop() {
  if(server?.exitCode===null){const exit=once(server,"exit");server.kill();await exit}
  server=null;
}
async function command(args,extra={}) {
  const cli=spawn(file,args,{cwd:dir,windowsHide:true,env:{...process.env,...none,...extra}});
  let text="";
  for(const s of [cli.stdout,cli.stderr])s.on("data",b=>text+=b);
  cli.stdin.end();
  const [code]=await once(cli,"close");
  logs+=text;
  return {code,text};
}
let answers="";
function client() {
  const jar={};
  return async function call(path,body,status=200,headers={}) {
    const res=await fetch(url+"/api/"+path,{method:body?"POST":"GET",body:JSON.stringify(body),
      headers:{Cookie:Object.entries(jar).map(p=>p.join("=")).join("; "),"Content-Type":"application/json",...headers}});
    const text=await res.text(),data=JSON.parse(text);
    answers+=text;
    assert.equal(res.status,status,path+" "+text.slice(0,200));
    for(const set of res.headers.getSetCookie()) {
      assert.match(set,/HttpOnly; SameSite=Lax/);
      const [name,value]=set.split(";")[0].split("=");
      jar[name]=value;
    }
    return data;
  };
}
// The server tells Firebase on its own time. Wait until it has.
async function until(what,test) {
  for(let i=0;i<300;i++) {
    const found=await test();
    if(found)return found;
    await delay(50);
  }
  throw Error("Never happened: "+what+"\n"+S.refused.slice(-5).join("\n"));
}
const nonce=()=>randomBytes(16).toString("hex");
const user=email=>[...S.users.values()].find(u=>u.email===email);
const documents=folder=>[...S.documents].filter(([k])=>k.startsWith(folder+"/")).map(([k,v])=>({id:k.split("/")[1],...v}));
const mails=(to,type)=>S.mails.filter(m=>m.to===to&&(!type||m.type===type));
const password="sample password 123",person=(name,password_=password)=>({name,email:name.toLowerCase()+"@test.invalid",password:password_});
const login=(who,p=password)=>({email:who.toLowerCase()+"@test.invalid",password:p});
const it={"Accept-Language":"it"};
try {
  copyFileSync(process.env.IV_TEST_HOST||join("target","release",exe),file);

  /* Players from before Firebase notice nothing */
  await start();
  const giulia=client(),marco=client(),boss=client(),anna=client();
  await giulia("register",person("Giulia"));
  await marco("register",person("Marco"));
  assert.equal((await giulia("session")).firebase,false);
  await giulia("verify",{},404);
  await giulia("forgot",login("Giulia"),404);
  const {id:game}=await giulia("create",{title:"Old game",region:11});
  await stop();
  // A key that opens nothing changes nothing.
  let check=await command(["--check"],{...keys,STRIPE_SECRET_KEY:"sk_test_wrong"});
  assert.equal(check.code,1);
  assert.match(check.text,/Stripe refuses the key: 401 Invalid API Key/);
  check=await command(["--check"],{...keys,FIREBASE_KEY:"{\"type\":\"service_account\"}"});
  assert.notEqual(check.code,0);
  assert.match(check.text,/FIREBASE_KEY misses a part/);
  const one=S.product("1Token",99),ten=S.product("10Token",799),fifty=S.product("50Token",2999);
  S.product("Mug",1200);
  S.product("5Token",449,{product:{active:false}});
  S.product("2Token",25,{currency:"chf"});
  check=await command(["--check"],keys);
  assert.equal(check.code,0,check.text);
  assert.match(check.text,/project sample-project answers/);
  assert.match(check.text,/test money, 3 products for tokens: 1Token, 10Token, 50Token\nStripe: the game cannot sell 2Token\. It costs less than 0\.50 CHF.*\nStripe: the game cannot sell Mug\. The number of tokens/);
  assert.equal(S.users.size,0,"a check creates nobody");
  // Whoever signed up before this second is from before.
  await delay(1100);
  // The key can also stay in a file of its own.
  writeFileSync(join(dir,"key.json"),account);
  await start({...keys,FIREBASE_KEY:"key.json"});
  await until("everybody is at Firebase",()=>documents("users").length===3&&documents("admin").length===1);
  const first=documents("users").find(u=>u.name==="Giulia");
  assert.deepEqual([first.email,first.emailVerified,typeof first.createdAt],["giulia@test.invalid",false,"string"]);
  assert.deepEqual(Object.keys(first).sort(),["createdAt","email","emailVerified","id","name","updatedAt"],"only the basics");
  assert.equal(user("giulia@test.invalid").uid,first.id);
  assert.equal(user("giulia@test.invalid").password,undefined);
  await until("the email to the administrator",()=>S.mails.length);
  assert.deepEqual(S.mails.map(m=>[m.to,m.type]),[["boss@test.invalid","VERIFY_EMAIL"]],"no player gets an email about it");
  // The session is still open, and the same password works before and after it moves.
  let me=(await giulia("session")).user;
  assert.deepEqual([me.name,me.verified,me.unconfirmed,me.password,me.google],["Giulia",false,false,true,false]);
  await giulia("state",{id:game});
  await client()("login",login("Giulia","another password"),401);
  await client()("login",login("Giulia"));
  assert.equal(user("giulia@test.invalid").password,password,"the password moved without a word");
  await client()("login",login("Giulia"));
  await client()("login",login("Giulia","another password"),401);
  await client()("login",login("Nobody"),401);

  /* The administrator is a user first, then in the collection */
  const [chief]=documents("admin");
  assert.deepEqual(chief,{id:user("boss@test.invalid").uid,uid:user("boss@test.invalid").uid,email:"boss@test.invalid"});
  assert.equal((await boss("login",{email:"admin",password:"admin"})).admin,true,"the user name still opens the account");
  assert.equal((await boss("session")).first_password,true);
  assert.equal(user("boss@test.invalid").password,undefined,"everybody knows the first password, so it stays out");
  await boss("password",{current:"admin",password:"the first of my own"});
  assert.equal(user("boss@test.invalid").password,"the first of my own");
  assert.equal((await boss("session")).first_password,false);
  await client()("login",{email:"admin",password:"the first of my own"});
  await client()("login",{email:"boss@test.invalid",password:"the first of my own"});
  const admin=(op,v={},status)=>boss("admin",{op,...v},status);
  const list=async()=>(await admin("users")).users;
  const marcoId=(await list()).find(u=>u.name==="Marco").id;
  await admin("promote",{user:marcoId});
  await until("Marco is in admin",()=>documents("admin").length===2);
  await admin("demote",{user:marcoId});
  await until("Marco is out of admin",()=>documents("admin").length===1);
  let state=(await admin("server")).services;
  assert.deepEqual([state.firebase.project,state.firebase.connected,state.firebase.landing,state.firebase.nameless],[PROJECT,true,null,false]);
  assert.deepEqual([state.stripe.mode,state.stripe.offers,state.stripe.odd.map(o=>o[0]),state.stripe.webhook],["test",3,["2Token","Mug"],true]);
  assert.match(JSON.stringify((await boss("admin",{op:"server"},200,it)).services.stripe.odd),/Costa meno di 0\.50 CHF.*Manca il numero/);

  /* Signing up, with an email that confirms the address */
  await anna("register",person("Anna"),200,it);
  assert.equal(user("anna@test.invalid").password,password);
  const [letter]=await until("the email to Anna",()=>mails("anna@test.invalid").length&&mails("anna@test.invalid"));
  assert.deepEqual([letter.type,letter.language],["VERIFY_EMAIL","it"]);
  me=(await anna("session")).user;
  assert.deepEqual([me.verified,me.unconfirmed],[false,true]);
  await client()("register",person("Anna"),409);
  await anna("register",person("Short","short"),422);
  assert.equal(user("short@test.invalid"),undefined);
  let store=await anna("wallet");
  assert.deepEqual(store.packs.map(p=>[p.name,p.coins,p.cents,p.currency]),[["1Token",1,99,"eur"],["10Token",10,799,"eur"],["50Token",50,2999,"eur"]]);
  const order=p=>({pack:p.product.id,price:p.id,nonce:nonce()});
  assert.match((await anna("checkout",order(ten),403,it)).error,/conferma prima la tua email/);
  assert.equal(S.sessions.size,0);
  assert.equal((await anna("verify",{send:true})).sent,true);
  assert.equal(mails("anna@test.invalid").length,2);
  S.follow(letter.code);
  assert.deepEqual(await anna("verify",{send:true}),{verified:true,sent:false,email:"anna@test.invalid"});
  assert.equal((await anna("session")).user.verified,true);
  await until("Firestore knows",()=>documents("users").find(u=>u.name==="Anna")?.emailVerified);

  /* Buying: Stripe has the products, the prices and the money */
  const buy=async(who,p)=>{
    const {url:page}=await who("checkout",order(p));
    assert.match(page,/^https:\/\/checkout\.stripe\.com\//);
    return [...S.sessions.values()].at(-1);
  };
  let sold=await buy(anna,ten);
  const uid=user("anna@test.invalid").uid,facts=sold.asked.metadata;
  assert.deepEqual(sold.asked.payment_intent_data.metadata,facts,"the payment carries the same facts as the visit");
  assert.deepEqual([facts.uid,facts.username,facts.email,facts.email_verified,facts.tokens,facts.product,facts.price_id,facts.order],
    [uid,"Anna","anna@test.invalid","yes","10","10Token",ten.id,sold.client_reference_id]);
  assert.match(facts.registered,/^20\d\d-\d\d-\d\dT/);
  assert.deepEqual([sold.asked.customer_email,sold.asked.line_items[0]],["anna@test.invalid",{price:ten.id,quantity:"1"}]);
  assert.equal(sold.asked.success_url,`${url}/game/credits?order=${sold.client_reference_id}`);
  let result=await anna("confirm",{order:sold.client_reference_id});
  assert.deepEqual([result.status,result.credited,result.slow],["open",false,false]);
  await marco("confirm",{order:sold.client_reference_id},422);
  const pay=(s,intent)=>Object.assign(s,{status:"complete",payment_status:"paid",payment_intent:intent});
  pay(sold,"pi_one");
  assert.equal((await S.report("checkout.session.completed",sold,{secret:"whsec_wrong"})).status,400);
  assert.equal((await S.report("checkout.session.completed",sold,{time:1e9})).status,400);
  assert.equal((await anna("wallet")).balance,0);
  for(let i=0;i<2;i++)assert.equal((await S.report("checkout.session.completed",sold)).status,200);
  store=await anna("wallet");
  assert.deepEqual([store.balance,store.pending,store.entries[0].cents,store.entries[0].currency],[10,[],799,"eur"]);
  assert.deepEqual(await anna("confirm",{order:sold.client_reference_id}),{credited:true,status:"paid",slow:false,coins:10});
  const book=await until("the payment is in Firestore",()=>documents("payments")[0]);
  assert.deepEqual([book.id,book.uid,book.name,book.email,book.tokens,book.amountCents,book.currency,book.status,book.product,book.stripePayment,book.live],
    [sold.client_reference_id,uid,"Anna","anna@test.invalid",10,799,"eur","paid",ten.product.id,"pi_one",false]);
  // The return page alone is enough when no report arrives, also when Stripe adds a tax.
  sold=Object.assign(pay(await buy(anna,one),"pi_two"),{amount_total:107});
  assert.equal((await anna("confirm",{order:sold.client_reference_id})).status,"paid");
  assert.equal((await anna("wallet")).balance,11);
  // A card that is refused, a second try, and somebody who gives up.
  sold=await buy(anna,one);
  assert.equal((await S.report("payment_intent.payment_failed",{id:"pi_no",livemode:false,metadata:facts})).status,200);
  await S.report("payment_intent.payment_failed",{id:"pi_no",livemode:false,metadata:sold.asked.metadata});
  assert.equal((await anna("confirm",{order:sold.client_reference_id})).status,"failed");
  assert.equal((await anna("wallet")).pending[0].status,"failed");
  assert.equal((await anna("confirm",{order:sold.client_reference_id,cancel:true})).status,"failed");
  assert.equal(sold.status,"expired","nobody can pay it later");
  assert.deepEqual((await anna("wallet")).pending,[]);
  sold=await buy(anna,one);
  assert.equal((await anna("confirm",{order:sold.client_reference_id,cancel:true})).status,"cancelled");
  await S.report("checkout.session.expired",sold);
  assert.deepEqual((await anna("wallet")).pending,[]);
  sold=await buy(anna,one);
  Object.assign(sold,{status:"complete",payment_intent:"pi_slow"});
  await S.report("checkout.session.completed",sold);
  assert.equal((await anna("confirm",{order:sold.client_reference_id})).slow,true);
  await S.report("checkout.session.async_payment_failed",sold);
  assert.equal((await anna("confirm",{order:sold.client_reference_id})).status,"failed");
  assert.equal((await anna("wallet")).balance,11);
  await until("the second payment is in Firestore",()=>documents("payments").length===2);
  // What another shop of the same Stripe account sells is none of our business.
  assert.equal((await S.report("checkout.session.completed",{...sold,id:"cs_other",client_reference_id:"x"})).status,200);
  // Prices change at Stripe alone. Nobody pays another price than the one they saw.
  const old=order(fifty);
  fifty.active=false;
  const cheaper=S.product("50Token",2499,{product:{id:fifty.product.id}});
  await S.report("price.updated",fifty);
  assert.match((await anna("checkout",old,409)).error,/changed/);
  assert.equal((await anna("session")).packs.at(-1).cents,2499);
  assert.equal(cheaper.product.id,fifty.product.id);
  await admin("save-settings",{packs:[{code:"a",coins:5,cents:100}]},422);
  await admin("save-settings",{store:false});
  await anna("checkout",order(ten),503);
  await admin("save-settings",{store:true});
  // Stripe says no. Only an administrator reads why, and the owner of the account decides about
  // Managed Payments.
  S.unwilling="A reason for the owner";
  const no=(await anna("checkout",order(ten),503)).error;
  assert.match(no,/you paid nothing/);
  assert.doesNotMatch(no,/reason/);
  S.follow(mails("boss@test.invalid")[0].code);
  assert.match((await boss("checkout",order(ten),503)).error,/you paid nothing.*Stripe answered: 400 A reason for the owner/);
  S.unwilling="";
  S.managed=false;
  await buy(boss,ten);
  S.managed=true;
  // Refunds and disputes take the tokens back, here and in the books.
  const annaId=(await list()).find(u=>u.name==="Anna").id;
  const [paid]=(await admin("user",{user:annaId})).wallet.entries.filter(e=>e.cents===799);
  await admin("refund",{purchase:paid.purchase});
  assert.deepEqual(S.refunds,["pi_one"]);
  await until("the refund is in Firestore",()=>documents("payments").find(p=>p.id===paid.purchase).status==="refunded");
  await S.report("charge.dispute.created",{payment_intent:"pi_two",livemode:false,status:"needs_response"});
  await until("the dispute is in Firestore",()=>documents("payments").some(p=>p.status==="disputed"));
  assert.equal((await anna("wallet")).balance,0);
  await S.report("charge.dispute.closed",{payment_intent:"pi_two",livemode:false,status:"won"});
  await until("the dispute is over",()=>documents("payments").some(p=>p.status==="paid"));
  assert.equal((await anna("wallet")).balance,1);

  /* A forgotten password, a new one and a new address */
  assert.deepEqual(await client()("forgot",{email:"nobody@test.invalid"}),{});
  assert.deepEqual(await client()("forgot",{email:"marco@test.invalid"},200,it),{});
  const [lost]=await until("the email to Marco",()=>mails("marco@test.invalid").length&&mails("marco@test.invalid"));
  assert.deepEqual([lost.type,lost.language],["PASSWORD_RESET","it"]);
  assert.equal(mails("nobody@test.invalid").length,0);
  S.follow(lost.code,"chosen by email 1");
  // Marco never signed in since the move. The old password ends all the same.
  await client()("login",login("Marco"),401);
  await client()("login",login("Marco","chosen by email 1"));
  await marco("games",undefined,401);
  await marco("login",login("Marco","chosen by email 1"));
  assert.equal((await marco("session")).user.verified,true,"whoever opens the email has the address");
  await marco("password",{current:"wrong password!",password:"another good one"},422);
  await marco("password",{current:"chosen by email 1",password:"another good one"});
  await marco("games");
  await client()("login",login("Marco","another good one"));
  await marco("profile",{name:"Marco",email:"anna@test.invalid",current:"another good one"},409);
  // Somebody took this address at Firebase, and never confirmed it.
  S.users.set("squatter",{uid:"squatter",email:"marco@new.invalid",verified:false,password:"x"});
  await marco("profile",{name:"Marco P",email:"marco@new.invalid",current:"another good one"},200,it);
  assert.equal(S.users.has("squatter"),false);
  assert.equal(user("marco@new.invalid").uid,(await admin("user",{user:marcoId})).uid);
  await until("the email to the new address",()=>mails("marco@new.invalid","VERIFY_EMAIL").length);
  assert.equal((await marco("session")).user.verified,false);
  await until("Firestore has the new name",()=>documents("users").find(u=>u.name==="Marco P"&&u.email==="marco@new.invalid"&&!u.emailVerified));
  const {code}=await marco("recovery-code",{current:"another good one"});
  await client()("recover",{email:"marco@new.invalid",code:"wrong",password:"with the code 1"},401);
  await marco("recover",{email:"marco@new.invalid",code,password:"with the code 1"});
  await client()("recover",{email:"marco@new.invalid",code,password:"with the code 2"},401);
  assert.equal(user("marco@new.invalid").password,"with the code 1");
  // The administrator can also make accounts and change them.
  const {user:made}=await admin("register",{name:"Luca",email:"luca@test.invalid",password});
  await admin("register",{name:"Luca",email:"luca@test.invalid",password},422);
  await admin("profile",{user:made,name:"Luca B",email:"luca@new.invalid"});
  assert.equal(user("luca@new.invalid").uid,(await admin("user",{user:made})).uid);

  // The sessions outlive a restart, and the counts of how often somebody asked do not.
  await stop();
  await start(keys);

  /* Google */
  const google=async(who,person_,next="/game")=>{
    const {url:page}=await who("google",{op:"begin",next});
    const {code,state,landing}=S.pick(page,person_);
    assert.equal(landing,url+"/game/google");
    return {op:"finish",code,state};
  };
  await until("the button of Google",async()=>(await client()("session")).google);
  const gina=client(),visitor=client(),card={sub:"1001",email:"gina@test.invalid",given_name:"Gina"};
  let back=await google(gina,card,"/game/credits");
  await visitor("google",back,422);
  back=await google(gina,card,"/game/credits");
  let found=await gina("google",back);
  assert.deepEqual([found.email,found.name,found.next,found.admin],["gina@test.invalid","Gina","/game/credits",undefined]);
  await gina("google",back,422);
  await gina("games",undefined,401);
  await gina("google",{op:"register",ticket:found.ticket,name:"<b>"},422);
  await visitor("google",{op:"register",ticket:found.ticket,name:"Thief"},422);
  back=await google(gina,card);
  found=await gina("google",back);
  assert.equal((await gina("google",{op:"register",ticket:found.ticket,name:"Regina"},200,it)).next,"/game");
  me=(await gina("session")).user;
  assert.deepEqual([me.name,me.verified,me.password,me.google,me.fresh],["Regina",false,false,true,true]);
  assert.equal(me.unconfirmed,true,"every page tells her about the email");
  // Google alone is not enough to buy. The link of Firebase is.
  const [hers]=await until("the email to Gina",()=>mails("gina@test.invalid").length&&mails("gina@test.invalid"));
  assert.deepEqual([hers.type,hers.language],["VERIFY_EMAIL","it"]);
  assert.deepEqual([user("gina@test.invalid").google,user("gina@test.invalid").verified],["1001",false]);
  await gina("checkout",order(one),403);
  back=await google(gina,card);
  await gina("google",back);
  await gina("checkout",order(one),403);
  S.follow(hers.code);
  assert.equal((await gina("verify",{})).verified,true);
  await until("Regina is in Firestore",()=>documents("users").find(u=>u.name==="Regina"&&u.emailVerified));
  await gina("checkout",order(one));
  // Without a password only a new visit to Google proves who it is.
  await gina("profile",{name:"Regina G",email:"gina@test.invalid"});
  const {DatabaseSync}=await import("node:sqlite").catch(()=>({}));
  if(DatabaseSync) {
    const db=new DatabaseSync(join(dir,"test.sqlite3"));
    db.exec("PRAGMA busy_timeout=5000; UPDATE sessions SET expires=expires-700");
    db.close();
    assert.match((await gina("password",{password:"a password after all"},403)).error,/Google/);
  }
  back=await google(gina,card);
  assert.equal((await gina("google",back)).ticket,undefined);
  await gina("password",{password:"a password after all"});
  await client()("login",login("Gina","a password after all"));
  // Giulia never confirmed her address. Google says whose it is, so the old password ends.
  await giulia("games");
  back=await google(visitor,{sub:"1002",email:"giulia@test.invalid"});
  found=await visitor("google",back);
  assert.equal(found.replaced,true);
  assert.equal((await visitor("games"))[0].id,game,"the games are still there");
  await giulia("games",undefined,401);
  await client()("login",login("Giulia"),401);
  assert.equal((await visitor("session")).user.verified,false,"she has a link to open too");
  await until("the email to Giulia",()=>mails("giulia@test.invalid","VERIFY_EMAIL").length);
  await visitor("checkout",order(one),403);
  // Anna did, so she keeps hers.
  const other=client();
  back=await google(other,{sub:"1003",email:"anna@test.invalid"});
  assert.equal((await other("google",back)).replaced,false);
  assert.equal((await other("session")).user.verified,true,"she opened a link before");
  await client()("login",login("Anna"));
  await anna("games");
  // Google itself says that an address is not proven.
  back=await google(other,{sub:"1004",email:"marco@new.invalid",email_verified:false});
  await other("google",back,422);
  await admin("suspend",{user:annaId});
  back=await google(other,{sub:"1003",email:"anna@test.invalid"});
  await other("google",back,401);
  await admin("resume",{user:annaId});
  await admin("save-settings",{signups:false});
  back=await google(other,{sub:"1005",email:"late@test.invalid"});
  await other("google",back,403);
  await admin("save-settings",{signups:true});

  await stop();
  await start(keys);

  /* Google and Stripe can be away for a while */
  await until("the server found Firebase",()=>said.includes("Firebase connected"));
  S.down=true;
  assert.match((await client()("register",person("Pia"),503)).error,/account service/);
  await client()("login",login("Anna"),503);
  await other("google",{op:"finish",code:"x",state:"y"},422);
  await anna("login",login("Anna"),503);
  await marco("games");
  await admin("profile",{user:made,name:"Luca C",email:"luca@new.invalid"});
  await delay(1200);
  S.down=false;
  await until("Firebase hears of it later",()=>documents("users").find(u=>u.name==="Luca C"));

  // Somebody deleted this user in the console of Firebase. The player comes back with an email.
  S.users.delete(user("luca@new.invalid").uid);
  await client()("login",login("Luca"),401);
  await client()("forgot",{email:"luca@new.invalid"});
  const [lost_]=await until("the email to Luca",()=>mails("luca@new.invalid","PASSWORD_RESET").length&&mails("luca@new.invalid","PASSWORD_RESET"));
  S.follow(lost_.code,"back in the game 1");
  await client()("login",{email:"luca@new.invalid",password:"back in the game 1"});

  /* A deleted account leaves Firebase too, and the books keep only the numbers */
  await anna("login",login("Anna"));
  const bundle=await anna("my-data");
  assert.deepEqual([bundle.account.firebase_user,bundle.account.email_verified],[uid,1]);
  assert.deepEqual(bundle.purchases.map(p=>p.status).sort(),["cancelled","cancelled","failed","open","paid","refunded"]);
  await anna("delete-account",{current:"not the password"},422);
  await anna("delete-account",{current:password});
  await until("Anna is gone",()=>!user("anna@test.invalid")&&!S.documents.has("users/"+uid));
  const rest=await until("the payments lose her name",()=>documents("payments").every(p=>p.name===null&&p.email===null)&&documents("payments"));
  assert.deepEqual(rest.map(p=>p.uid),[uid,uid]);
  await client()("login",login("Anna"),401);
  await anna("register",person("Anna"));
  assert.notEqual(user("anna@test.invalid").uid,uid);
  await stop();

  /* Whoever counted as verified through Google alone gets the email, once */
  if(DatabaseSync) {
    const db=new DatabaseSync(join(dir,"test.sqlite3"));
    db.exec("DELETE FROM settings WHERE name='google_links'; UPDATE identities SET verified=1 WHERE google='1002'");
    db.close();
    user("giulia@test.invalid").verified=true;
    const before=mails("giulia@test.invalid").length;
    for(let i=0;i<2;i++) {
      await start(keys);
      await until("another email to Giulia",()=>mails("giulia@test.invalid").length===before+1&&!user("giulia@test.invalid").verified);
      await until("Firestore has her without a verified address",()=>documents("users").find(u=>u.email==="giulia@test.invalid")?.emailVerified===false);
      assert.equal((await visitor("session")).user.verified,false);
      await delay(700);
      await stop();
    }
    assert.equal(mails("giulia@test.invalid").length,before+1);
    await start(keys);
    S.follow(mails("giulia@test.invalid").at(-1).code);
    await visitor("checkout",order(one));
    S.follow(mails("gina@test.invalid").at(-1).code);
    await stop();
  }

  /* The live site */
  const live={...keys,STRIPE_SECRET_KEY:"sk_live_sample",IV_PUBLIC_URL:"https://127.0.0.1:"+port};
  S.known=false;
  await start(live);
  const far={Origin:live.IV_PUBLIC_URL};
  await until("Firebase knows the site",()=>S.sites.includes("127.0.0.1"));
  await until("Google does not know the page",()=>/Add https:\/\/127\.0\.0\.1:\d+\/game\/google/.test(said));
  const front=await client()("session");
  assert.deepEqual([front.mode,front.store,front.google,front.packs.length],["live",false,false,3]);
  const root=client();
  await root("login",{email:"admin",password:"the first of my own"},200,far);
  await root("admin",{op:"save-settings",store:true},422,far);
  await until("one webhook for each address",()=>S.hooks.size===2);
  const hook=[...S.hooks.values()].at(-1);
  assert.deepEqual([hook.url,hook.enabled_events.includes("charge.dispute.created")],[live.IV_PUBLIC_URL+"/api/stripe/webhook",true]);
  const pia=client();
  await pia("register",person("Pia"),200,{...far,...it});
  const [welcome]=await until("the email to Pia",()=>mails("pia@test.invalid").length&&mails("pia@test.invalid"));
  assert.equal(welcome.back,live.IV_PUBLIC_URL+"/game/account?verified=1");
  await stop();
  // A restart keeps the webhook. One that somebody removed comes back.
  await start(live);
  await delay(700);
  assert.equal([...S.hooks.values()].at(-1).id,hook.id);
  await stop();
  S.hooks.delete(hook.id);
  await start(live);
  await until("a new webhook",()=>S.hooks.size===2);
  await stop();
  // The players of this database are in one project. The key of another one stops the server.
  const foreign=JSON.stringify({...JSON.parse(account),project_id:"another-project"});
  const wrong=await command(["--no-open","--port",String(port)],{...live,FIREBASE_KEY:foreign});
  assert.equal(wrong.code,1);
  assert.match(wrong.text,/for the project another-project/);
  // An old copy of the database: whoever is at Firebase with a confirmed address comes back in.
  rmSync(join(dir,"test.sqlite3"));
  for(const more of ["-wal","-shm"])rmSync(join(dir,"test.sqlite3"+more),{force:true});
  await start(keys);
  const again=client();
  await again("login",login("Gina","a password after all"));
  assert.deepEqual((({name,verified})=>[name,verified])((await again("session")).user),["Regina G",true]);
  await client()("login",login("Pia"),401);
  await client()("register",person("Pia"));
  await stop();

  // No key ever left the server.
  const secrets=["PRIVATE KEY",JSON.parse(account).private_key.split("\n")[2],"sk_test_sample","sk_live_sample","whsec_","public-web-key","client-secret"];
  for(const s of secrets)for(const [where,text] of Object.entries({answers,logs}))assert.ok(!text.includes(s),`${s.slice(0,12)} in the ${where}`);
  for(const s of ["anna@test.invalid",password])assert.ok(!logs.includes(s),"the log names a player");
  console.log("Passed the move to Firebase, sign-ups, verification, passwords, Google, administrators, products, payments, refunds, outages and deletion.");
}catch(e) {
  console.error(said.slice(-3000));
  console.error(S.refused.slice(-8).join("\n"));
  throw e;
}finally{
  await stop();
  rmSync(dir,{recursive:true,force:true});
}
