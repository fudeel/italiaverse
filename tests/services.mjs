// Google and Stripe on this computer: the few answers the server needs, close to the real ones.
// Nothing here ever reaches Google or Stripe.
import {createServer} from "node:http";
import {once} from "node:events";
import {createHash,createHmac,createVerify,generateKeyPairSync,randomBytes} from "node:crypto";

export const PROJECT="sample-project",WEB_KEY="public-web-key",CLIENT="client-1.apps.test",SECRET="client-secret";
const id=n=>randomBytes(n).toString("hex"),part=v=>JSON.parse(Buffer.from(v,"base64url"));
const pair=generateKeyPairSync("rsa",{modulusLength:2048,publicKeyEncoding:{type:"spki",format:"pem"},privateKeyEncoding:{type:"pkcs8",format:"pem"}});
export const account=JSON.stringify({type:"service_account",project_id:PROJECT,private_key_id:"1",private_key:pair.privateKey,client_email:"server@sample-project.test"});

export async function services() {
  const S={
    down:false,users:new Map(),documents:new Map(),mails:[],codes:new Map(),passes:new Set(),sites:["localhost"],
    google:true,known:true,strict:true,managed:true,calls:[],
    prices:[],sessions:new Map(),hooks:new Map(),refunds:[],keys:new Map(),refused:[]
  };
  const user=u=>S.users.get(u);
  const mail=address=>[...S.users.values()].find(u=>u.email===address);
  class Refusal extends Error{constructor(status,body){super();Object.assign(this,{status,body})}}
  const no=(message,status=400)=>{throw new Refusal(status,{error:{code:status,message}})};
  const statement=token=>{
    const [head,body,seal]=token.split(".");
    if(!createVerify("RSA-SHA256").update(head+"."+body).verify(pair.publicKey,seal,"base64url"))no("INVALID_SIGNATURE");
    return part(body);
  };
  const show=u=>({
    localId:u.uid,email:u.email,displayName:u.name,emailVerified:u.verified,disabled:!!u.disabled,passwordUpdatedAt:u.changed,
    providerUserInfo:[...(u.password?[{providerId:"password",rawId:u.email}]:[]),...(u.google?[{providerId:"google.com",rawId:u.google}]:[])]
  });
  const secret=(u,password)=>{
    if(password.length<6)no("WEAK_PASSWORD : Password should be at least 6 characters");
    u.password=password;
    u.changed=Date.now();
  };
  // Accounts of Firebase, with the pass of the service account.
  const accounts={
    "":b=>{
      if(b.email&&mail(b.email))no("EMAIL_EXISTS");
      if(user(b.localId))no("DUPLICATE_LOCAL_ID");
      const u={uid:b.localId||id(14),email:b.email,name:b.displayName,verified:!!b.emailVerified};
      if(b.password)secret(u,b.password);
      S.users.set(u.uid,u);
      return {localId:u.uid,email:u.email};
    },
    ":lookup":b=>{
      const found=[...S.users.values()].filter(u=>b.localId?.includes(u.uid)||b.email?.includes(u.email));
      return found.length?{users:found.map(show)}:{};
    },
    ":update":b=>{
      const u=user(b.localId)||no("USER_NOT_FOUND");
      if(b.email&&b.email!==u.email){if(mail(b.email))no("EMAIL_EXISTS");u.email=b.email}
      if(b.displayName)u.name=b.displayName;
      if("emailVerified" in b)u.verified=b.emailVerified;
      if(b.password)secret(u,b.password);
      if(b.deleteProvider?.includes("password"))delete u.password;
      if(b.linkProviderUserInfo)u.google=b.linkProviderUserInfo.rawId;
      return show(u);
    },
    ":delete":b=>S.users.delete(b.localId)?{}:no("USER_NOT_FOUND")
  };
  // What a browser could ask too, with the public key of the project.
  const open={
    signInWithPassword:b=>{
      const u=mail(b.email);
      if(!u?.password||u.password!==b.password)no("INVALID_LOGIN_CREDENTIALS");
      if(u.disabled)no("USER_DISABLED");
      return {localId:u.uid,idToken:"id-"+u.uid};
    },
    signInWithCustomToken:b=>{
      const v=statement(b.token);
      if(!v.aud.endsWith("v1.IdentityToolkit"))no("INVALID_CUSTOM_TOKEN");
      return {idToken:"id-"+v.uid};
    },
    sendOobCode:(b,req)=>{
      const u=b.requestType==="VERIFY_EMAIL"?user(b.idToken?.slice(3)):mail(b.email);
      if(!u)no(b.idToken?"INVALID_ID_TOKEN":"EMAIL_NOT_FOUND");
      if(b.continueUrl&&!S.sites.includes(new URL(b.continueUrl).hostname))no("UNAUTHORIZED_CONTINUE_URI : Domain not allowlisted by project");
      const code=id(8);
      S.codes.set(code,{uid:u.uid,type:b.requestType});
      S.mails.push({to:u.email,type:b.requestType,code,back:b.continueUrl,language:req.headers["x-firebase-locale"]});
      return {email:u.email};
    }
  };
  // The player opens the link in an email, which leads to a page of Firebase.
  S.follow=(code,password)=>{
    const {uid,type}=S.codes.get(code),u=user(uid);
    S.codes.delete(code);
    if(type==="PASSWORD_RESET")secret(u,password);
    u.verified=true;
  };
  const visits=new Map();
  // The player picks an account on the page of Google. Returns what the browser brings back.
  S.pick=(url,who)=>{
    const q=new URL(url).searchParams;
    if(q.get("client_id")!==CLIENT||q.get("code_challenge_method")!=="S256")throw Error("Unexpected question: "+url);
    const code=id(8);
    visits.set(code,{q,who});
    return {code,state:q.get("state"),landing:q.get("redirect_uri")};
  };
  const token=q=>{
    if(q.get("grant_type").endsWith("jwt-bearer")) {
      const v=statement(q.get("assertion"));
      if(v.iss!=="server@sample-project.test"||v.exp-v.iat>3600)no("invalid_grant");
      const pass=id(16);
      S.passes.add(pass);
      return {access_token:pass,expires_in:3599};
    }
    const seen=visits.get(q.get("code"));
    visits.delete(q.get("code"));
    const challenge=createHash("sha256").update(q.get("code_verifier")||"").digest("base64url");
    if(!seen||challenge!==seen.q.get("code_challenge")||q.get("client_secret")!==SECRET||q.get("redirect_uri")!==seen.q.get("redirect_uri"))throw new Refusal(400,{error:"invalid_grant",error_description:"Bad Request"});
    const claims={iss:"https://accounts.google.com",aud:CLIENT,exp:Date.now()/1000+3600|0,nonce:seen.q.get("nonce"),email_verified:true,...seen.who};
    return {id_token:`x.${Buffer.from(JSON.stringify(claims)).toString("base64url")}.y`};
  };
  const value=v=>"integerValue" in v?+v.integerValue:Object.values(v)[0];
  function google(host,path,q,body,req) {
    if(host==="oauth2.googleapis.com")return token(new URLSearchParams(body));
    if(host==="accounts.google.com") {
      // Without the address of the site Google shows an error, and says so in Base64.
      const to=S.known?"/v3/signin/identifier":"/signin/oauth/error?authError="+Buffer.from("\n\x15redirect_uri_mismatch\x12").toString("base64url");
      return {to:"https://accounts.google.com"+to};
    }
    const b=body?JSON.parse(body):{},pass=req.headers.authorization?.slice(7);
    if(host==="identitytoolkit.googleapis.com"&&path.startsWith("/v1/accounts:")) {
      if(q.get("key")!==WEB_KEY)no("API key not valid. Please pass a valid API key.");
      return open[path.slice(13)](b,req);
    }
    if(!S.passes.has(pass))no("Request had invalid authentication credentials.",401);
    if(host==="identitytoolkit.googleapis.com") {
      const all=`/v1/projects/${PROJECT}/accounts`,config=`/admin/v2/projects/${PROJECT}`;
      if(path.startsWith(all))return accounts[path.slice(all.length)](b);
      if(path===config+"/config") {
        if(req.method==="PATCH")S.sites=b.authorizedDomains;
        return {client:{apiKey:WEB_KEY},signIn:{email:{enabled:true}},authorizedDomains:S.sites};
      }
      if(path===config+"/defaultSupportedIdpConfigs/google.com")return {enabled:S.google,clientId:CLIENT,clientSecret:SECRET};
    }
    const documents=`/v1/projects/${PROJECT}/databases/(default)/documents/`;
    if(host==="firestore.googleapis.com"&&path.startsWith(documents)) {
      const name=path.slice(documents.length),old=S.documents.get(name);
      if(req.method==="DELETE")return S.documents.delete(name),{};
      if(req.method==="GET")return old?{}:no(`Document "${path}" not found.`,404);
      const fields=Object.fromEntries(Object.entries(b.fields).map(([k,v])=>[k,value(v)]));
      for(const k of q.getAll("updateMask.fieldPaths"))if(!(k in fields))no("Missing field "+k);
      S.documents.set(name,{...old,...fields});
      return {};
    }
    no("Not found: "+host+path,404);
  }

  /* Stripe */
  const deep=body=>{
    const all={};
    for(const [k,v] of new URLSearchParams(body)) {
      const keys=k.replace(/\]/g,"").split("[");
      let at=all;
      keys.slice(0,-1).forEach(k=>at=at[k]??={});
      at[keys.at(-1)]=v;
    }
    return all;
  };
  const sorry=(code,message=code,status=400)=>{throw new Refusal(status,{error:{type:"invalid_request_error",code,message}})};
  function stripe(path,q,body,req) {
    if(!/^Bearer sk_(test|live)_sample$/.test(req.headers.authorization))sorry("api_key_invalid","Invalid API Key provided",401);
    if(!req.headers["stripe-version"])sorry("version");
    const live=req.headers.authorization.includes("live"),b=deep(body),once=req.headers["idempotency-key"];
    if(once&&S.keys.has(once)) {
      const [was,answer]=S.keys.get(once);
      return was===body?answer:sorry("idempotency_key_in_use","Keys for idempotent requests can only be used with the same parameters",400);
    }
    const keep=answer=>(once&&S.keys.set(once,[body,answer]),answer);
    const [,kind,one,verb]=path.match(/^\/v1\/([a-z_]+(?:\/sessions)?)(?:\/([^/]+))?(?:\/(\w+))?$/)||[];
    if(kind==="prices") {
      const all=S.prices.filter(p=>p.active&&p.product.active),from=all.findIndex(p=>p.id===q.get("starting_after"))+1;
      return {data:all.slice(from,from+3),has_more:from+3<all.length};
    }
    if(kind==="webhook_endpoints") {
      if(req.method==="GET")return {data:[...S.hooks.values()].map(({secret,...h})=>h)};
      if(req.method==="DELETE")return S.hooks.delete(one),{id:one,deleted:true};
      const hook={id:"we_"+id(6),url:b.url,status:"enabled",enabled_events:Object.values(b.enabled_events),metadata:b.metadata,secret:"whsec_"+id(12)};
      S.hooks.set(hook.id,hook);
      return hook;
    }
    if(kind==="checkout/sessions") {
      if(req.method==="POST"&&!one) {
        const price=S.prices.find(p=>p.id===b.line_items[0].price);
        if(!price?.active)sorry("resource_missing","The price specified is inactive.");
        // New accounts have this on, and Stripe answers a request against it like this.
        if((b.managed_payments?.enabled??String(S.managed))==="true"&&b.adaptive_pricing?.enabled==="false")
          sorry(undefined,"adaptive_pricing[enabled] must be `true` when Managed Payments is enabled. Omit this parameter or pass adaptive_pricing[enabled]=true.");
        if(S.unwilling)sorry(undefined,S.unwilling);
        for(const [k,v] of Object.entries(b.metadata))if(k.length>40||v.length>500)sorry("metadata");
        const s={id:"cs_test_"+id(10),object:"checkout.session",mode:b.mode,status:"open",payment_status:"unpaid",livemode:live,currency:price.currency,
          amount_subtotal:price.unit_amount,amount_total:price.unit_amount,client_reference_id:b.client_reference_id,metadata:b.metadata,customer_email:b.customer_email,payment_intent:null,
          asked:b,url:"https://checkout.stripe.com/c/pay/"+id(4)};
        S.sessions.set(s.id,s);
        return keep(s);
      }
      const s=S.sessions.get(one)||sorry("resource_missing","No such checkout session",404);
      if(verb==="expire") {
        if(s.status!=="open")sorry("session_not_open","Only open sessions can be expired");
        s.status="expired";
      }
      return s;
    }
    if(kind==="refunds") {
      S.refunds.push(b.payment_intent);
      return keep({id:"re_"+id(6),status:"succeeded"});
    }
    sorry("unknown","Unknown "+path,404);
  }
  const server=createServer(async(req,res)=>{
    const url=new URL(req.url,"http://services"),[,host]=url.pathname.split("/"),path=decodeURIComponent(url.pathname.slice(host.length+1));
    let body="";
    for await(const chunk of req)body+=chunk;
    S.calls.push(`${req.method} ${host}${path}`);
    if(S.down)return req.socket.destroy();
    let status=200,answer;
    try{answer=host==="stripe"?stripe(path,url.searchParams,body,req):google(host,path,url.searchParams,body,req)}
    catch(e){
      if(!(e instanceof Refusal))console.error(e);
      ({status=500,body:answer={error:{message:String(e)}}}=e);
      S.refused.push(`${host}${path}: ${JSON.stringify(answer.error)}`);
    }
    if(answer.to)return res.writeHead(302,{Location:answer.to}).end();
    res.writeHead(status,{"Content-Type":"application/json"}).end(JSON.stringify(answer));
  }).listen(0,"127.0.0.1").unref();
  await once(server,"listening");
  S.url="http://127.0.0.1:"+server.address().port;
  // Stripe reports something to the server, signed like the real thing.
  S.report=async(type,object,{secret,time=Date.now()/1000|0}={})=>{
    const hook=[...S.hooks.values()].at(-1),body=JSON.stringify({id:"evt_"+id(6),type,data:{object}});
    const seal=createHmac("sha256",secret||hook.secret).update(`${time}.${body}`).digest("hex");
    return fetch(hook.url,{method:"POST",body,headers:{"Content-Type":"application/json","Stripe-Signature":`t=${time},v1=${seal}`}});
  };
  S.product=(name,unit_amount,more={})=>{
    const price={id:"price_"+id(5),active:true,type:"one_time",billing_scheme:"per_unit",currency:"eur",unit_amount,...more};
    price.product={id:"prod_"+id(5),name,active:true,metadata:{},default_price:price.id,...more.product};
    S.prices.unshift(price);
    return price;
  };
  return S;
}
