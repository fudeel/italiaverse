// Words on the screen. Everything is drawn on the canvas from the time it is given, in a
// frame of 1920 by 1080, and shrinks or wraps by itself when a language needs more room.
export const INK={deep:"#04202f",sea:"#0a3b54",lagoon:"#5fdce6",foam:"#f4fcfa",mist:"#cfe4ea",gold:"#ffd57a",coral:"#ff8d75",leaf:"#7be0a4"};
export const clamp=(v,a=0,b=1)=>Math.max(a,Math.min(b,v));
export const smooth=(a,b,v)=>{const k=clamp((v-a)/(b-a));return k*k*(3-2*k)};
export const out=k=>1-(1-clamp(k))**4;
export const mix=(a,b,k)=>a+(b-a)*k;

let faces={head:"Cinzel",body:'"DM Sans"'};
// A language with another alphabet can name its own fonts in its text file.
export function useFonts(more){faces={...faces,...more}}
const font=(size,face="head",weight=700)=>`${weight} ${size}px ${faces[face]||face}, "Segoe UI", Georgia, serif`;

export function measure(g,text,size,{face,weight,space=0}={}) {
  g.font=font(size,face,weight);
  g.letterSpacing=space*size+"px";
  return g.measureText(text).width;
}
// The largest size up to `size` at which the text stays within `room`.
export function fit(g,text,size,room,style){return Math.min(size,size*room/Math.max(1,measure(g,text,size,style)))}

// Break a text into lines of about the same length.
export function wrap(g,text,size,room,style) {
  const words=text.split(" "),lay=limit=>{
    const lines=[""];
    for(const word of words) {
      const longer=(lines.at(-1)+" "+word).trim();
      if(lines.at(-1)&&measure(g,longer,size,style)>limit)lines.push(word);else lines[lines.length-1]=longer;
    }
    return lines;
  };
  let lines=lay(room);
  for(let k=.95;k>.5;k-=.05){const tighter=lay(room*k);if(tighter.length>lines.length)break;lines=tighter}
  return lines;
}

// Draw one line. `k(i)` tells how far word or letter `i` has come in, from 0 to 1, and `gone`
// how far the line has left. Returns the width.
export function line(g,text,x,y,size,{face="head",weight=700,space=0,color=INK.foam,align="left",by="word",k=()=>1,gone=0,rise=.55,shadow=.6,alpha=1}={}) {
  const style={face,weight,space},total=measure(g,text,size,style);
  const units=by==="letter"?[...text]:text.split(/(?<= )/);
  const left=align==="center"?x-(total-space*size)/2:align==="right"?x-total:x;
  let before="",n=0;
  g.save();
  g.textBaseline="alphabetic";
  g.shadowColor=`rgba(2,18,28,${shadow})`;
  g.shadowBlur=size*.32*g.getTransform().a;
  g.shadowOffsetY=size*.04*g.getTransform().a;
  for(const unit of units) {
    const come=clamp(k(n)),e=out(come),at=left+measure(g,before,size,style);
    before+=unit;
    n+=unit.trim()?1:0;
    const a=alpha*clamp(come*1.7)*(1-gone);
    if(a<=0)continue;
    g.globalAlpha=a;
    g.fillStyle=typeof color==="function"?color(n-1):color;
    g.font=font(size,face,weight);
    g.letterSpacing=space*size+"px";
    g.fillText(unit,at,y+(1-e)*size*rise-gone*size*.25);
  }
  g.restore();
  return total;
}

// A title with a line of text under it and a short gold rule above, in the lower left corner.
// `f` counts frames since the caption came in, `rest` the frames until it leaves.
export function caption(g,{title,line:text},f,rest,{x=120,bottom=968,room=900,size=88}={}) {
  const gone=clamp(1-rest/14),head={face:"head",weight:700},body={face:"body",weight:500};
  let big=size,rows=wrap(g,title,big,room,head);
  while(rows.length>2){big*=.94;rows=wrap(g,title,big,room,head)}
  big=Math.min(big,...rows.map(r=>fit(g,r,big,room,head)));
  const small=36,notes=text?wrap(g,text,small,room*.86,body):[];
  const gap=Math.max(64,big*.86);
  let y=bottom-(notes.length?(notes.length-1)*small*1.34+gap:0)-(rows.length-1)*big*1.08;
  const rule=out((f-2)/26)*96;
  g.save();
  g.globalAlpha=(1-gone);
  g.fillStyle=INK.gold;
  g.fillRect(x,y-big*1.12,rule,5);
  g.restore();
  let n=0;
  for(const row of rows) {
    const from=n;
    line(g,row,x,y,big,{...head,k:i=>(f-4-(from+i)*4)/24,gone});
    n+=row.split(" ").length;
    y+=big*1.08;
  }
  y+=gap-big*1.08;
  notes.forEach((row,i)=>line(g,row,x,y+i*small*1.34,small,{...body,color:INK.mist,k:()=>(f-18-n*3-i*5)/22,rise:.5,gone,shadow:.8}));
}

// Darkness that text can stand on: from the left, from below, in the lower left corner, or all over.
export function shade(g,{left=0,below=0,corner=0,all=0,width=1250}={}) {
  const fill=(a,style)=>{if(a<=0)return;g.save();g.globalAlpha=a;g.fillStyle=style;g.fillRect(0,0,1920,1080);g.restore()};
  const ramp=(x0,y0,x1,y1)=>{
    const r=g.createLinearGradient(x0,y0,x1,y1);
    for(let i=0;i<=8;i++){const k=i/8;r.addColorStop(k,`rgba(3,26,38,${(1-k)**1.7*.94})`)}
    return r;
  };
  fill(left,ramp(0,0,width,0));
  fill(below,ramp(0,1080,0,430));
  if(corner>0) {
    const r=g.createRadialGradient(0,0,0,0,0,1);
    for(let i=0;i<=10;i++){const k=i/10;r.addColorStop(k,`rgba(3,26,38,${(1-k*k)**1.35*.95})`)}
    g.save();
    g.globalAlpha=corner;
    g.translate(60,1080);
    g.scale(width*1.12,760);
    g.fillStyle=r;
    g.fillRect(-1,-1.5,3,1.6);
    g.restore();
  }
  fill(all,INK.deep);
}

// Three sheets in the colors of the flag cross the picture. `k` runs from -1 to 1 and the
// picture is fully covered at 0, where the scene changes.
export function sweep(g,k) {
  if(Math.abs(k)>=1)return;
  const lean=360,span=1920+lean,sheets=["#1f9d63",INK.foam,"#e2574c"];
  g.save();
  sheets.forEach((color,i)=>{
    const late=i*.13,head=k<0?smooth(-1+late,-.26+late,k):1,tail=k>0?smooth(.02+(2-i)*.13,.76+(2-i)*.13,k):0;
    if(head<=0||tail>=1)return;
    const a=mix(-lean,span,tail),b=mix(-lean,span,head);
    g.fillStyle=color;
    g.beginPath();
    g.moveTo(a,0);g.lineTo(b,0);g.lineTo(b-lean,1080);g.lineTo(a-lean,1080);
    g.closePath();
    g.fill();
  });
  g.restore();
}
