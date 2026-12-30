// The arrow of the tutorials. Rust writes the card with what to do, and a selector for every
// thing that it could be about. This finds the first of them that is on the screen, points at it
// and takes the color out of everything else. It never blocks a press: whoever wants to look
// around can, and the card leads back.
const el=id=>document.getElementById(id);
// Below this many pixels an arrow does not fit above its target.
const ABOVE=92;

// `waiting` tells whether an order is on its way to the host.
export function startCoach(send,narrow,waiting){
  const card=el("coach"),veil=el("coach-veil"),mark=el("coach-mark"),arrow=el("coach-arrow");
  const map=el("map"),panel=el("panel"),body=document.body;
  let target=null,held=null,cue=null,place=-1,sought="",tries=0,looked=0;
  const inside=(a,b)=>a===b||a.contains(b);
  const box=node=>node.getBoundingClientRect();
  // Whether a press at this point reaches the thing. The card moves out of the way later.
  const under=(x,y)=>{const c=box(card);return x>c.left&&x<c.right&&y>c.top&&y<c.bottom};
  const hits=(x,y,node)=>{
    if(under(x,y))return true;
    const top=document.elementFromPoint(x,y);
    return !!top&&inside(node,top);
  };
  // Where to press, as a share of its box: a marker of the map where it stands, anything else in
  // its middle. Asking the page what lies at a point is slow, so this is not for every frame.
  function grip(node){
    const r=box(node);
    if(!r.width||!r.height)return null;
    const shares=[[.5,.5]];
    if(map.contains(node)){
      const m=node.getScreenCTM();
      if(m)shares.unshift([(m.e-r.x)/r.width,(m.f-r.y)/r.height]);
      shares.push([.5,.2],[.5,.8],[.2,.5],[.8,.5]);
    }
    const share=shares.find(([u,v])=>hits(r.x+r.width*u,r.y+r.height*v,node));
    return {share:share||shares[0],free:!!share};
  }
  const spot=(node,[u,v])=>{const r=box(node);return [r.x+r.width*u,r.y+r.height*v]};
  // On a small screen some things are behind a button, and an open panel lies over the map.
  function door(node){
    if(!narrow.matches)return null;
    if(map.contains(node))return body.classList.contains("province-open")&&panel.offsetWidth?"panel-close":null;
    if(node.getClientRects().length)return null;
    return panel.contains(node)?"region-toggle":el("launch").contains(node)?"tools-toggle":null;
  }
  // The first cue that is there. Of several things alike, the free one next to the middle counts.
  function search(){
    let next=null,hand=null,chosen=null;
    for(const p of card.querySelectorAll("[data-at]")){
      const all=[...document.querySelectorAll(p.dataset.at)],nodes=all.filter(node=>!door(node));
      const middle=box(map),x=middle.x+middle.width/2,y=middle.y+middle.height/2;
      let best=Infinity;
      for(const node of nodes){
        const g=grip(node);
        if(!g)continue;
        const [u,v]=spot(node,g.share),far=Math.hypot(u-x,v-y)+(g.free?0:1e5);
        if(far<best){best=far;next=node;hand=g}
      }
      if(next){chosen=p;break}
      const behind=all.map(door).find(id=>id&&el(id).offsetWidth);
      if(behind){
        chosen=card.querySelector(`[data-door="${behind}"]`);
        next=el(behind);
        hand=grip(next);
        break;
      }
    }
    if(chosen!==cue||!cue?.classList.contains("on")){
      cue?.classList.remove("on");
      chosen?.classList.add("on");
      cue=chosen;
    }
    target=next;
    held=hand;
    // Bring what is new into view once. Afterwards the player may look around.
    const key=chosen?(chosen.dataset.at??chosen.dataset.door):"";
    if(key!==sought){sought=key;tries=2}
    if(next&&hand?.free){
      if(!under(...spot(next,hand.share)))tries=0;
    }else if(next&&tries){
      tries--;
      if(!map.contains(next))next.scrollIntoView({block:"center",behavior:"instant"});
      else if(tries)send("coach:find");
      else uncover(next,hand);
    }
  }
  // Something else lies over that part of the map, so the map moves to the nearest open place.
  function uncover(node,{share}){
    const [x,y]=spot(node,share),m=box(map);
    const open=(u,v)=>{
      const top=document.elementFromPoint(u,v);
      return !!top&&(map.contains(top)||card.contains(top));
    };
    let best=Infinity,to=null;
    // With room for the arrow, or at least for a finger.
    for(const [side,above,below] of [[36,50,36],[16,12,12]]){
      if(to)break;
      for(let v=m.top+30;v<m.bottom-20;v+=22)for(let u=m.left+40;u<m.right-40;u+=30){
        const far=Math.hypot(u-x,v-y);
        if(far<best&&open(u,v)&&open(u-side,v)&&open(u+side,v)&&open(u,v-above)&&open(u,v+below)){best=far;to=[u,v]}
      }
    }
    if(!to)return;
    send("pan",to[0]-x,to[1]-y);
    send("rest");
  }
  card.addEventListener("click",e=>{if(e.target.closest(".find"))tries=1});
  const overlap=(a,b)=>Math.max(0,Math.min(a.right,b.right)-Math.max(a.left,b.left))*Math.max(0,Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top));
  const rect=(left,top,width,height)=>({left,top,right:left+width,bottom:top+height});
  // The card stays where it is as long as it covers neither the target nor the list of orders.
  function settle(aim){
    const w=card.offsetWidth,h=card.offsetHeight,head=box(el("bar")).bottom,gap=narrow.matches?8:14;
    if(card.dataset.card!=="step"){
      place=-1;
      return [(innerWidth-w)/2,Math.max(gap,(innerHeight-h)/2)];
    }
    const foot=box(el("minimap")).top||innerHeight;
    const side=box(el("rail")).right+gap,right=innerWidth-w-gap,bottom=Math.min(innerHeight-h-gap,foot-h-gap);
    const spots=narrow.matches
      ? [[(innerWidth-w)/2,head+gap],[(innerWidth-w)/2,bottom],[(innerWidth-w)/2,innerHeight-h-gap],[(innerWidth-w)/2,gap],
        [right,head+gap],[gap,head+gap],[right,innerHeight-h-gap],[gap,innerHeight-h-gap]]
      : [[side,head+gap],[(innerWidth-w)/2,head+gap],[side,bottom],[right,head+gap],[right,innerHeight-h-gap],[gap,innerHeight-h-gap]];
    const sheet=el("orders").hidden?null:box(el("orders")),screen=el("overlay").firstElementChild;
    const window=!narrow.matches&&screen?box(screen):null;
    let best=Infinity,at=0;
    spots.forEach(([x,y],k)=>{
      const r=rect(x,y,w,h);
      let cost=k*300-(k===place?3000:0);
      if(aim)cost+=overlap(r,aim)*1000;
      if(sheet)cost+=overlap(r,sheet)*30;
      if(window)cost+=overlap(r,window);
      if(cost<best){best=cost;at=k}
    });
    place=at;
    return spots[at];
  }
  let drawn="";
  function draw(){
    // The answer to an order brings the next step. Until then nothing invites to press again.
    if(card.toggleAttribute("data-sent",waiting())){
      for(const e of [mark,arrow])e.toggleAttribute("hidden",true);
      drawn="";
      return;
    }
    const g=target?.isConnected&&held;
    const step=card.dataset.card==="step",offer=cue?.hasAttribute("data-offer");
    let hole=null,aim=null,tip=null;
    if(step&&g){
      const r=box(target),onMap=map.contains(target),[x,y]=spot(target,g.share);
      const seen=x>0&&y>0&&x<innerWidth&&y<innerHeight&&(g.free||!onMap);
      card.toggleAttribute("data-lost",!seen);
      if(seen){
        // A place keeps its name beside its marker.
        if(onMap){
          const near=(low,at,high)=>[Math.max(at-90,Math.min(low-6,at-40)),Math.min(at+90,Math.max(high+6,at+40))];
          const [l,rr]=near(r.left,x,r.right),[t,b]=near(r.top,y,r.bottom);
          hole=rect(l,t,rr-l,b-t);
        }
        else{
          // A row of a list keeps its color, so that its name can be read.
          const row=target.closest(".structure,.row,.sale,.labor,.taxform,#action>*")||target,q=box(row);
          hole=rect(q.left-5,q.top-5,q.width+10,q.height+10);
        }
        const ring=onMap?rect(x-30,y-30,60,60):rect(r.left-4,r.top-4,r.width+8,r.height+8);
        const up=ring.top>ABOVE;
        tip={x:(ring.left+ring.right)/2,y:up?ring.top-6:ring.bottom+6,up,ring,round:onMap};
        aim=rect(Math.min(ring.left,tip.x-30),up?ring.top-ABOVE:ring.top,Math.max(ring.right-ring.left,60),ring.bottom-ring.top+ABOVE);
      }
    }else card.toggleAttribute("data-lost",step&&!!target);
    const [cx,cy]=settle(aim);
    const round=n=>Math.round(n*2)/2;
    const state=JSON.stringify([round(cx),round(cy),tip&&[round(tip.x),round(tip.y),tip.up,Object.values(tip.ring).map(round)],hole&&Object.values(hole).map(round),step,offer,innerWidth,innerHeight]);
    if(state===drawn)return;
    drawn=state;
    card.style.transform=`translate(${round(cx)}px,${round(cy)}px)`;
    // Nothing to press takes the color out as well, until the first and after the last step.
    const dark=!step||(!!hole&&!offer);
    veil.classList.toggle("on",dark);
    if(hole){
      const {left:l,top:t,right:r,bottom:b}=hole,c=tip.round?Math.min(r-l,b-t)/2:12;
      veil.style.clipPath=`path(evenodd,"M0 0H${innerWidth}V${innerHeight}H0ZM${l+c} ${t}H${r-c}A${c} ${c} 0 0 1 ${r} ${t+c}V${b-c}A${c} ${c} 0 0 1 ${r-c} ${b}H${l+c}A${c} ${c} 0 0 1 ${l} ${b-c}V${t+c}A${c} ${c} 0 0 1 ${l+c} ${t}Z")`;
    }else veil.style.clipPath="";
    for(const e of [mark,arrow])e.toggleAttribute("hidden",!tip);
    if(!tip)return;
    const {left,top,right,bottom}=tip.ring;
    mark.classList.toggle("round",tip.round);
    mark.style.cssText=`transform:translate(${left}px,${top}px);width:${right-left}px;height:${bottom-top}px`;
    arrow.classList.toggle("below",!tip.up);
    arrow.style.transform=`translate(${tip.x}px,${tip.y}px)`;
  }
  function frame(now){
    requestAnimationFrame(frame);
    if(document.hidden||!card.firstChild)return;
    if(now-looked>120||!target?.isConnected){looked=now;search()}
    draw();
  }
  // Rust writes the card again with every change, so the cue lights up before anybody sees it.
  new MutationObserver(()=>{if(card.firstChild){cue=null;search();draw()}}).observe(card,{childList:true});
  requestAnimationFrame(frame);
}
