// Instruments made of numbers. No recordings are used, so the music belongs to the game.
export const RATE=48000;
const TAU=Math.PI*2;
let state=20260101;
export const random=()=>{state=Math.imul(state^state>>>15,state|1);state^=state+Math.imul(state^state>>>7,state|61);return ((state^state>>>14)>>>0)/4294967296};
const noise=()=>random()*2-1;
export const pitch=name=>{
  const [,letter,sign,octave]=name.match(/^([A-G])([#b]?)(\d)$/);
  return 440*2**(({C:-9,D:-7,E:-5,F:-4,G:-2,A:0,B:2}[letter]+(sign==="#"?1:sign==="b"?-1:0))/12+Number(octave)-4);
};
const make=seconds=>new Float32Array(Math.ceil(seconds*RATE));
const swell=(i,n,attack,release)=>Math.min(1,i/(attack*RATE+1))*Math.min(1,(n-i)/(release*RATE+1));

// A filter with two poles whose cutoff may move.
function filter(kind="low") {
  let low=0,band=0;
  return (x,cut,q=.8)=>{
    const g=Math.tan(Math.PI*Math.min(.45,cut/RATE)),k=1/q,a=1/(1+g*(g+k));
    const high=(x-(g+k)*band-low)*a,b=g*high+band,l=g*b+low;
    band=g*high+b;
    low=g*b+l;
    return kind==="low"?l:kind==="high"?high:b*k;
  };
}
// A saw without the harsh edge of a digital one.
function saw(phase=random()) {
  return step=>{
    phase+=step;
    if(phase>=1)phase-=1;
    let y=2*phase-1;
    if(phase<step){const t=phase/step;y-=t+t-t*t-1}
    else if(phase>1-step){const t=(phase-1)/step;y-=t*t+t+t+1}
    return y;
  };
}

// A plucked string: a burst of noise that runs round in a loop and grows duller.
function string(freq,seconds,{bright=.6,ring=2,pick=.13}={}) {
  const soft=.5+.45*bright,out=make(seconds),period=RATE/freq-(1-soft),size=Math.floor(period-.2),d=period-size,tune=(1-d)/(1+d),loop=new Float32Array(size);
  let dull=0;
  for(let i=0;i<size;i++){dull+=(noise()-dull)*(.14+.46*bright);loop[i]=dull}
  const comb=Math.max(1,Math.floor(size*pick)),start=loop.map((v,i)=>v-loop[(i+size-comb)%size]);
  loop.set(start);
  const loss=10**(-3/(freq*ring));
  let last=0,ax=0,ay=0;
  for(let i=0,p=0;i<out.length;i++) {
    const v=loop[p];
    out[i]=v;
    const f=(soft*v+(1-soft)*last)*loss;
    last=v;
    const y=tune*f+ax-tune*ay;
    ax=f;ay=y;
    loop[p]=y;
    if(++p===size)p=0;
  }
  return out;
}
export function mandolin(freq,seconds=1.4,{bright=.75}={}) {
  const a=string(freq*1.0009,seconds,{bright,ring:1.5}),b=string(freq*.9988,seconds,{bright,ring:1.4,pick:.17}),body=[filter("band"),filter("band"),filter("high")];
  return a.map((v,i)=>{const x=v+(i>150?b[i-150]:0);return (.55*body[2](x,180)+.5*body[0](x,430,3)+.35*body[1](x,1250,2.5))*swell(i,a.length,.0016,.08)*1.25});
}
export function bass(freq,seconds=.7) {
  const a=string(freq,seconds,{bright:.22,ring:1.6,pick:.3}),cut=filter();
  return a.map((v,i)=>{const t=i/RATE;return (cut(v,700)*1.3+.75*Math.sin(TAU*freq*t)*Math.exp(-t*3.2))*swell(i,a.length,.002,.06)});
}
// Many bows on one note.
export function strings(freq,seconds,{attack=.12,release=.35,bright=1,voices=6}={}) {
  const out=make(seconds+release),bows=Array.from({length:voices},(_,k)=>({wave:saw(),tune:1+(k/(voices-1)-.5)*.011,rate:4.8+random()*1.4,at:random()*TAU})),cut=filter(),thin=filter("high");
  for(let i=0;i<out.length;i++) {
    const t=i/RATE;
    let x=0;
    for(const b of bows)x+=b.wave(freq*b.tune*(1+.0028*Math.min(1,t*2)*Math.sin(TAU*b.rate*t+b.at))/RATE);
    out[i]=thin(cut(x/voices,Math.min(9000,(900+freq*2.6)*bright),.7),freq*.7)*swell(i,out.length,attack,release);
  }
  return out;
}
export function brass(freq,seconds,{force=1,release=.22}={}) {
  const out=make(seconds+release),horns=[1,1.0035,.9962].map(tune=>({wave:saw(),tune})),cut=filter(),smooth=filter();
  for(let i=0;i<out.length;i++) {
    const t=i/RATE,blow=Math.min(1,t/.055)*(.80+.20*Math.exp(-t*5))*(1+.10*Math.min(1,t/1.2)),scoop=1-.02*Math.exp(-t*45),shake=1+.0025*Math.min(1,Math.max(0,t-.35)*3)*Math.sin(TAU*5.2*t);
    let x=0;
    for(const h of horns)x+=h.wave(freq*h.tune*scoop*shake/RATE);
    const end=Math.min(1,(out.length-i)/(release*RATE)),open=freq*(1.2+5.5*force*blow*end);
    out[i]=Math.tanh(1.5*smooth(cut(x/3,Math.min(8500,open),1.0),7000))*blow*end;
  }
  return out;
}
// Voices singing "ah".
export function choir(freq,seconds,{attack=.35,release=.8,vowel=[700,1150,2700]}={}) {
  const out=make(seconds+release),people=Array.from({length:6},()=>({wave:saw(),tune:1+noise()*.006,rate:4.6+random()*1.3,at:random()*TAU})),mouth=vowel.map(()=>filter("band")),warm=filter();
  for(let i=0;i<out.length;i++) {
    const t=i/RATE;
    let x=0;
    for(const p of people)x+=p.wave(freq*p.tune*(1+.005*Math.sin(TAU*p.rate*t+p.at))/RATE);
    x=x/6+noise()*.02;
    out[i]=(mouth[0](x,vowel[0],5)+.6*mouth[1](x,vowel[1],7)+.28*mouth[2](x,vowel[2],8)+.5*warm(x,freq*1.4))*swell(i,out.length,attack,release);
  }
  return out;
}
export function accordion(freq,seconds,{attack=.018,release=.05}={}) {
  const out=make(seconds+release),reeds=[[1,.25,1],[1.0062,.3,.9],[2.001,.4,.35]].map(([tune,,gain])=>({a:saw(.1),b:saw(.1+.32),tune,gain})),cut=filter();
  for(let i=0;i<out.length;i++) {
    let x=0;
    for(const r of reeds)x+=(r.a(freq*r.tune/RATE)-r.b(freq*r.tune/RATE))*r.gain;
    out[i]=cut(x*.4,3600,.7)*swell(i,out.length,attack,release);
  }
  return out;
}
export function bell(freq,seconds=2.2) {
  const parts=[[1,1,1],[2.01,.55,1.5],[2.99,.30,2.2],[4.17,.22,3.2],[5.43,.12,4.5]];
  return make(seconds).map((_,i)=>{const t=i/RATE;return parts.reduce((s,[m,a,d])=>s+a*Math.sin(TAU*freq*m*t)*Math.exp(-t*d*2),0)*.5*Math.min(1,i/60)});
}

export function taiko(freq=58,seconds=1.1,{hard=1}={}) {
  const skin=filter();
  let phase=0;
  return make(seconds).map((_,i)=>{
    const t=i/RATE;
    phase+=freq*(1+1.5*Math.exp(-t*34))/RATE;
    return Math.tanh(1.7*(Math.sin(TAU*phase)*Math.exp(-t*4.2)+hard*.55*skin(noise(),1500*Math.exp(-t*18)+120)*Math.exp(-t*26)))*.8;
  });
}
const PLATES=[4210,5380,6170,7340,8260,9710];
export function tambourine(seconds=.22,{skin=0,ring=26}={}) {
  const high=filter("high");
  return make(seconds).map((_,i)=>{
    const t=i/RATE;
    let x=0;
    for(const p of PLATES)x+=Math.sin(TAU*p*t+p);
    return (high(noise()*.6+x*.10,5200)*Math.exp(-t*ring)*.5+skin*Math.sin(TAU*(205-60*t)*t)*Math.exp(-t*22))*Math.min(1,i/30);
  });
}
export function snare(seconds=.2) {
  const body=filter("band");
  return make(seconds).map((_,i)=>{const t=i/RATE;return (body(noise(),2300,.6)*.9+.4*Math.sin(TAU*190*t))*Math.exp(-t*24)});
}
export function crash(seconds=3.2) {
  const high=filter("high");
  return make(seconds).map((_,i)=>{
    const t=i/RATE;
    let x=noise();
    for(const p of PLATES)x+=.16*Math.sin(TAU*p*.71*t+3*Math.sin(TAU*p*.337*t));
    return high(x,2600)*(.55*Math.exp(-t*1.7)+.45*Math.exp(-t*11))*.6*Math.min(1,i/40);
  });
}

// Air rushing past. It is loudest at `peak`.
export function whoosh(seconds=1,peak=.55,{from=250,top=3200,q=1.2}={}) {
  const air=filter("band");
  return make(seconds).map((_,i)=>{const u=i/(seconds*RATE),k=u<peak?(u/peak)**2.2:((1-u)/(1-peak))**1.6;return air(noise(),from+(top-from)*k,q)*k});
}
export function riser(seconds,{from=220,to=6000}={}) {
  const air=filter("band");
  return make(seconds).map((_,i)=>{const u=i/(seconds*RATE);return air(noise(),from*(to/from)**u,1.6)*u**2.4*Math.min(1,(seconds*RATE-i)/400)});
}
export function cannon(seconds=2.2,{size=1}={}) {
  const low=filter(),rumble=filter();
  let phase=0;
  return make(seconds).map((_,i)=>{
    const t=i/RATE;
    phase+=(32+78*Math.exp(-t*13))/size/RATE;
    return Math.tanh(2.2*(.9*Math.sin(TAU*phase)*Math.exp(-t*3.4)+low(noise(),2600*Math.exp(-t*9)+90)*Math.exp(-t*4.6)*1.2)+rumble(noise(),160)*Math.exp(-t*1.6))*.75;
  });
}
export function thunder(seconds=4) {
  const low=filter(),far=filter();
  let roll=0,goal=0;
  return make(seconds).map((_,i)=>{
    const t=i/RATE;
    if(i%1700===0)goal=random()**1.5;
    roll+=(goal-roll)*.0012;
    const crack=Math.exp(-t*9)*low(noise(),4200*Math.exp(-t*7)+200);
    return Math.tanh(3.4*(far(noise(),170+260*Math.exp(-t*1.2))*roll*Math.exp(-t*.75)*2.4+crack*.7))*.7*Math.min(1,(seconds-t)/.6);
  });
}
// A rocket that opens far above, and the crackle after it.
export function firework(seconds=1.9) {
  const boom=filter(),spark=filter("high");
  let hiss=0;
  return make(seconds).map((_,i)=>{
    const t=i/RATE;
    if(t>.22&&random()<.0035*Math.exp(-(t-.22)*1.8))hiss=noise();
    const x=spark(hiss,3000)*.5;
    hiss*=.9;
    return Math.tanh(2*boom(noise(),900*Math.exp(-t*14)+70)*Math.exp(-t*7.5)*1.9)*.8+x;
  });
}
export function click() {
  return make(.05).map((_,i)=>{const t=i/RATE;return (Math.sin(TAU*1500*t)*Math.exp(-t*160)+.4*noise()*Math.exp(-t*900))*.6});
}

// A mixing desk with one hall for everybody.
export function desk(seconds) {
  const n=Math.round(seconds*RATE),dry=[new Float32Array(n),new Float32Array(n)],wet=[new Float32Array(n),new Float32Array(n)];
  return {
    tracks:[...dry,...wet],
    play(sound,at,gain=1,pan=0,hall=.2) {
      const from=Math.round(at*RATE),a=(pan+1)*Math.PI/4,left=Math.cos(a)*gain*1.2,right=Math.sin(a)*gain*1.2;
      for(let i=Math.max(0,-from),end=Math.min(sound.length,n-from);i<end;i++) {
        const v=sound[i],k=from+i;
        dry[0][k]+=v*left;dry[1][k]+=v*right;
        wet[0][k]+=v*left*hall;wet[1][k]+=v*right*hall;
      }
    },
    // The hall: eight echoes that feed each other and lose their highs.
    finish(loudness=-14) {
      const lines=[2141,2467,2903,3259,3637,4153,4621,5087].map(size=>({buffer:new Float32Array(size),p:0,low:0,gain:10**(-3*size/RATE/2.7)}));
      const cut=[filter("high"),filter("high")],early=new Float32Array(1100);
      for(let i=0,e=0;i<n;i++) {
        const l=cut[0](wet[0][i],170),r=cut[1](wet[1][i],170),out=lines.map(line=>line.buffer[line.p]);
        const sum=out.reduce((a,b)=>a+b,0)/4;
        lines.forEach((line,k)=>{
          line.low+=(out[k]-sum-line.low)*.42;
          line.buffer[line.p]=(line.low*line.gain+(k%2?r:l)*.5);
          if(++line.p===line.buffer.length)line.p=0;
        });
        dry[0][i]+=(out[0]+out[2]-out[4]+out[6]);
        dry[1][i]+=(out[1]-out[3]+out[5]+out[7]);
        early[e]=l;if(++e===early.length)e=0;
      }
      return master(dry,loudness);
    }
  };
}

// Loudness as streaming services measure it (ITU-R BS.1770, with its gate).
export function measure([left,right]) {
  const weigh=x=>{
    const pass=(data,[b0,b1,b2,a1,a2])=>{let x1=0,x2=0,y1=0,y2=0;return data.map(v=>{const y=b0*v+b1*x1+b2*x2-a1*y1-a2*y2;x2=x1;x1=v;y2=y1;y1=y;return y})};
    return pass(pass(Float64Array.from(x),[1.53512485958697,-2.69169618940638,1.19839281085285,-1.69065929318241,.73248077421585]),[1,-2,1,-1.99004745483398,.99007225036621]);
  };
  const a=weigh(left),b=weigh(right),size=.4*RATE,hop=.1*RATE,blocks=[];
  for(let i=0;i+size<=a.length;i+=hop){let e=0;for(let k=i;k<i+size;k++)e+=a[k]*a[k]+b[k]*b[k];blocks.push(e/size)}
  const lufs=e=>-.691+10*Math.log10(e),mean=list=>list.reduce((s,v)=>s+v,0)/list.length;
  const loud=blocks.filter(e=>lufs(e)>-70),gate=lufs(mean(loud))-10;
  return {loudness:lufs(mean(loud.filter(e=>lufs(e)>gate))),blocks:blocks.map(lufs)};
}
// A gentle tilt: less rumble, more air.
function tilt(side) {
  const rumble=filter("high"),low=filter(),high=filter("high");
  for(let i=0;i<side.length;i++){const x=rumble(side[i],36,.7);side[i]=x-.24*low(x,130,.6)+.42*high(x,3800,.6)}
}
function master(sides,goal) {
  sides.forEach(tilt);
  // Glue, then the level the services ask for, then a limiter that sees peaks coming.
  let hold=0;
  for(let i=0;i<sides[0].length;i++) {
    const level=Math.max(Math.abs(sides[0][i]),Math.abs(sides[1][i]));
    hold+=(level-hold)*(level>hold?.004:.00012);
    const gain=hold>.28?(.28/hold)**.42:1;
    for(const side of sides)side[i]*=gain;
  }
  const limit=.84,ahead=240;
  let lift=10**((goal-measure(sides).loudness)/20);
  for(let round=0;round<3;round++) {
    const n=sides[0].length,out=[new Float32Array(n),new Float32Array(n)],need=new Float32Array(n);
    for(let i=0;i<n;i++)need[i]=Math.min(1,limit/Math.max(1e-9,lift*Math.max(Math.abs(sides[0][i]),Math.abs(sides[1][i]))));
    // The smallest gain in the window ahead, then a smooth way there and back.
    const queue=[],lowest=new Float32Array(n);
    let head=0;
    for(let i=0;i<n+ahead;i++) {
      const v=i<n?need[i]:1;
      while(queue.length>head&&need[queue.at(-1)]>=v)queue.pop();
      if(i<n)queue.push(i);
      if(i>=ahead){while(queue[head]<i-ahead)head++;lowest[i-ahead]=queue.length>head?need[queue[head]]:1}
      if(head>50000){queue.splice(0,head);head=0}
    }
    let back=1,sum=ahead;
    const line=new Float32Array(ahead).fill(1);
    for(let i=0,p=0;i<n;i++) {
      back=Math.min(lowest[i],back+(1-back)*.00022);
      sum+=back-line[p];line[p]=back;if(++p===ahead)p=0;
      const gain=Math.min(need[i],sum/ahead);
      for(let s=0;s<2;s++)out[s][i]=sides[s][i]*lift*gain;
    }
    const now=measure(out).loudness;
    if(Math.abs(now-goal)<.3||round===2)return out;
    lift*=10**((goal-now)/20);
  }
}
export function wav([left,right]) {
  const n=left.length,out=Buffer.alloc(44+n*4);
  out.write("RIFF",0);out.writeUInt32LE(36+n*4,4);out.write("WAVEfmt ",8);out.writeUInt32LE(16,16);out.writeUInt16LE(1,20);out.writeUInt16LE(2,22);
  out.writeUInt32LE(RATE,24);out.writeUInt32LE(RATE*4,28);out.writeUInt16LE(4,32);out.writeUInt16LE(16,34);out.write("data",36);out.writeUInt32LE(n*4,40);
  for(let i=0;i<n;i++)for(const [s,side] of [left,right].entries())
    out.writeInt16LE(Math.max(-32768,Math.min(32767,Math.round(side[i]*32767+random()-random()))),44+i*4+s*2);
  return out;
}
