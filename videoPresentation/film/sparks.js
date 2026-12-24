// Fireworks over the map, drawn as light on top of the picture.
import {hash} from "/camera.js";
const COLORS=[[255,213,122],[255,120,104],[120,230,160],[244,252,250],[110,220,240]];
export const LIFE=1.9;

// One shell `age` seconds after it opened. Before that it climbs from below.
export function burst(g,x,y,age,size,seed,strength=1) {
  if(age<-.45||age>LIFE)return;
  g.save();
  g.globalCompositeOperation="lighter";
  g.lineCap="round";
  const [r,b,c]=COLORS[Math.floor(hash(seed,1)*COLORS.length)],ink=a=>`rgba(${r},${b},${c},${a})`;
  if(age<0) {
    const k=1+age/.45,tail=(1-k)*.5+.12;
    const at=q=>[x+(1-q)*size*.12,y+(1-q)**2*size*1.7],[u,v]=at(k),[p,q]=at(Math.max(0,k-tail));
    const line=g.createLinearGradient(p,q,u,v);
    line.addColorStop(0,"rgba(255,225,160,0)");
    line.addColorStop(1,`rgba(255,236,190,${.9*strength})`);
    g.strokeStyle=line;
    g.lineWidth=size*.022;
    g.beginPath();g.moveTo(p,q);g.lineTo(u,v);g.stroke();
    return g.restore();
  }
  const fade=Math.max(0,1-age/LIFE),glow=(1-Math.min(1,age/.5))**2;
  const halo=g.createRadialGradient(x,y,0,x,y,size*1.5);
  halo.addColorStop(0,ink((.75*glow+.10*fade)*strength));
  halo.addColorStop(1,ink(0));
  g.fillStyle=halo;
  g.fillRect(x-size*1.5,y-size*1.5,size*3,size*3);
  const rays=54,spot=(i,t)=>{
    // Rays of a ball seen from outside, slowed by the air and pulled down.
    const h=1-2*(i+.5)/rays,ring=Math.sqrt(1-h*h),a=i*2.39996+seed,far=size*(.86+.28*hash(seed,i))*(1-Math.exp(-3.4*t));
    return [x+far*ring*Math.cos(a),y+far*h+size*.20*t*t];
  };
  for(let i=0;i<rays;i++) {
    const [u,v]=spot(i,age),[p,q]=spot(i,Math.max(0,age-.16)),blink=age>.9?.45+.55*Math.sin(age*40+i*7):1,a=fade**1.2*blink*strength;
    if(a<=.01)continue;
    const line=g.createLinearGradient(p,q,u,v);
    line.addColorStop(0,ink(0));
    line.addColorStop(1,ink(.85*a));
    g.strokeStyle=line;
    g.lineWidth=size*.020*(.4+.6*fade);
    g.beginPath();g.moveTo(p,q);g.lineTo(u,v);g.stroke();
    g.fillStyle=`rgba(255,250,235,${a})`;
    g.beginPath();g.arc(u,v,size*.013*(.4+.6*fade),0,7);g.fill();
  }
  g.restore();
}
