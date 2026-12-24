// Writes an MP4 file: H.264 pictures and AAC sound, with the index in front so that it starts
// to play before all of it has arrived.
const join=Buffer.concat;
const u16=n=>{const b=Buffer.alloc(2);b.writeUInt16BE(n&65535);return b};
const u32=(...list)=>{const b=Buffer.alloc(list.length*4);list.forEach((n,i)=>b.writeUInt32BE(n>>>0,i*4));return b};
const box=(type,...parts)=>{const body=join(parts.map(p=>Buffer.isBuffer(p)?p:Buffer.from(p)));return join([u32(body.length+8),Buffer.from(type,"latin1"),body])};
const full=(type,version,flags,...parts)=>box(type,u32(version<<24|flags),...parts);
const MATRIX=u32(0x10000,0,0,0,0x10000,0,0,0,0x40000000);
const PRIMARIES={bt709:1,bt470bg:5,smpte170m:6},TRANSFER={bt709:1,smpte170m:6,"iec61966-2-1":13},SPACE={rgb:0,bt709:1,bt470bg:5,smpte170m:6};

// `video` and `audio` hold `sizes`, `data` (one buffer) and the setup of their decoder.
// `lead` counts the silent samples an AAC encoder puts in front of the sound.
export function mp4({video,audio,lead=0,title=""}) {
  const SCALE=48000,span=Math.round(video.sizes.length/video.fps*SCALE),tick=256,clock=video.fps*tick;
  const tracks=[{...video,each:tick,scale:clock,total:video.sizes.length*tick},{...audio,each:1024,scale:audio.rate,total:audio.sizes.length*1024}];
  // Half a second of pictures, then half a second of sound, and so on.
  const plan=[];
  for(const t of tracks)t.chunks=[];
  const next=[0,0];
  for(let end=.5;next.some((n,k)=>n<tracks[k].sizes.length);end+=.5)tracks.forEach((t,k)=>{
    const from=next[k];
    let size=0;
    while(next[k]<t.sizes.length&&next[k]*t.each/t.scale<end)size+=t.sizes[next[k]++];
    if(next[k]>from){const c={count:next[k]-from,size};t.chunks.push(c);plan.push([k,c])}
  });
  const table=(t,entry)=>{
    const runs=[];
    t.chunks.forEach((c,i)=>{if(runs.at(-1)?.[1]!==c.count)runs.push([i+1,c.count])});
    return box("stbl",full("stsd",0,0,u32(1),entry),full("stts",0,0,u32(1,t.sizes.length,t.each)),
      ...(t.keys?[full("stss",0,0,u32(t.keys.length,...t.keys.map(k=>k+1)))]:[]),
      full("stsc",0,0,u32(runs.length),...runs.map(([at,n])=>u32(at,n,1))),
      full("stsz",0,0,u32(0,t.sizes.length,...t.sizes)),full("stco",0,0,u32(t.chunks.length,...t.chunks.map(c=>c.at||0))));
  };
  const color=video.color||{},seen=Buffer.from([PRIMARIES[color.primaries]||1,TRANSFER[color.transfer]||1,SPACE[color.matrix]??1]);
  const avc1=box("avc1",Buffer.alloc(6),u16(1),Buffer.alloc(16),u16(video.width),u16(video.height),u32(0x480000,0x480000,0),u16(1),Buffer.alloc(32),u16(24),u16(65535),
    box("avcC",video.setup),box("colr",Buffer.from("nclx"),u16(seen[0]),u16(seen[1]),u16(seen[2]),Buffer.from([color.fullRange?128:0])),box("pasp",u32(1,1)));
  const tag=(id,...parts)=>{const body=join(parts);return join([Buffer.from([id,0x80,0x80,0x80,body.length]),body])};
  const most=Math.round(audio.sizes.reduce((a,b)=>a+b,0)*8/(audio.sizes.length*1024/audio.rate));
  const mp4a=box("mp4a",Buffer.alloc(6),u16(1),Buffer.alloc(8),u16(2),u16(16),u32(0),u32(audio.rate*65536),
    full("esds",0,0,tag(3,u16(0),Buffer.from([0]),tag(4,Buffer.from([0x40,0x15,0,0x18,0]),u32(most,most),tag(5,Buffer.from(audio.setup))),tag(6,Buffer.from([2])))));
  const dinf=box("dinf",full("dref",0,0,u32(1),full("url ",0,1)));
  const track=(id,t,entry,kind,name,head,size,media)=>box("trak",
    full("tkhd",0,3,u32(0,0,id,0,span,0,0),u16(0),u16(0),u16(id===2?256:0),u16(0),MATRIX,u32(...size)),
    box("edts",full("elst",0,0,u32(1,span,media,0x10000))),
    box("mdia",full("mdhd",0,0,u32(0,0,t.scale,t.total),u16(0x55c4),u16(0)),full("hdlr",0,0,u32(0),Buffer.from(kind),Buffer.alloc(12),Buffer.from(name+"\0")),
      box("minf",head,dinf,table(t,entry))));
  const text=(key,value)=>box(key,box("data",u32(1,0),Buffer.from(value,"utf8")));
  const moov=()=>box("moov",full("mvhd",0,0,u32(0,0,SCALE,span,0x10000),u16(256),Buffer.alloc(10),MATRIX,Buffer.alloc(24),u32(3)),
    track(1,tracks[0],avc1,"vide","Video",full("vmhd",0,1,Buffer.alloc(8)),[video.width*65536,video.height*65536],0),
    track(2,tracks[1],mp4a,"soun","Music",full("smhd",0,0,u32(0)),[0,0],lead),
    ...(title?[box("udta",full("meta",0,0,full("hdlr",0,0,u32(0),Buffer.from("mdir"),Buffer.from("appl"),Buffer.alloc(9)),box("ilst",text("\xa9nam",title))))]:[]));
  const head=box("ftyp",Buffer.from("isom"),u32(512),Buffer.from("isomiso2avc1mp41"));
  let at=head.length+moov().length+8;
  for(const [,c] of plan){c.at=at;at+=c.size}
  const total=plan.reduce((n,[,c])=>n+c.size,0),read=[0,0],body=[];
  for(const [k,c] of plan){body.push(tracks[k].data.subarray(read[k],read[k]+c.size));read[k]+=c.size}
  return join([head,moov(),u32(total+8),Buffer.from("mdat"),...body]);
}
