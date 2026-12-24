// Turns the film into video inside the browser, with the encoders it brings along (WebCodecs).
// Pictures go from the canvas to the encoder directly, so nothing is lost on the way.
const pack=(head,chunks)=>{
  const top=new TextEncoder().encode(JSON.stringify(head)),size=chunks.reduce((n,c)=>n+c.byteLength,0),out=new Uint8Array(4+top.length+size);
  new DataView(out.buffer).setUint32(0,top.length);
  out.set(top,4);
  let at=4+top.length;
  for(const c of chunks){out.set(c,at);at+=c.byteLength}
  return out;
};
const deliver=(name,head,chunks)=>fetch("/drop/"+name,{method:"POST",body:pack(head,chunks)}).then(r=>{if(!r.ok)throw Error("The studio did not take "+name)});
const collect=(sizes,keys,data,about)=>(chunk,meta)=>{
  const bytes=new Uint8Array(chunk.byteLength);
  chunk.copyTo(bytes);
  data.push(bytes);
  sizes.push(bytes.length);
  if(chunk.type==="key")keys.push(sizes.length-1);
  const c=meta?.decoderConfig;
  if(c?.description&&!about.setup){about.setup=[...new Uint8Array(c.description instanceof ArrayBuffer?c.description:c.description.buffer.slice(c.description.byteOffset,c.description.byteOffset+c.description.byteLength))];about.codec=c.codec;about.color=c.colorSpace&&{...c.colorSpace.toJSON?.()}}
};

// Pictures `from` to `to` (without the last), starting with a full picture. `skip` 2 takes every
// other one, for a small file.
export async function pictures(film,canvas,{name,from,to,bitrate,skip=1,hardware="prefer-software"}) {
  const {width,height}=canvas,fps=film.fps/skip,sizes=[],keys=[],data=[],about={};
  // Level 5.2 carries 2560 by 1440 at 60 pictures a second, level 4.2 is enough for 1080 lines.
  const config={codec:height>1088?"avc1.640034":"avc1.64002a",width,height,bitrate,framerate:fps,bitrateMode:"variable",latencyMode:"quality",hardwareAcceleration:hardware,avc:{format:"avc"}};
  if(!(await VideoEncoder.isConfigSupported(config)).supported)throw Error("This browser cannot encode "+width+" by "+height);
  let failed;
  const encoder=new VideoEncoder({output:collect(sizes,keys,data,about),error:e=>failed=e});
  encoder.configure(config);
  const step=1e6/film.fps;
  for(let n=from;n<to;n+=skip) {
    await film.seek(n);
    const picture=new VideoFrame(canvas,{timestamp:Math.round((n-from)*step),duration:Math.round(step*skip)});
    encoder.encode(picture,{keyFrame:(n-from)%(film.fps*skip)===0});
    picture.close();
    while(encoder.encodeQueueSize>4&&!failed)await new Promise(done=>setTimeout(done,2));
    if(failed)throw failed;
    window.printed=n-from+1;
  }
  await encoder.flush();
  if(failed)throw failed;
  if(sizes.length!==(to-from)/skip)throw Error(`${(to-from)/skip} pictures went in and ${sizes.length} came out`);
  await deliver(name,{sizes,keys,...about,width,height,fps},data);
}

export async function music({name,url,bitrate=192000}) {
  const context=new OfflineAudioContext(2,1,48000),sound=await context.decodeAudioData(await (await fetch(url)).arrayBuffer());
  const sizes=[],data=[],about={};
  let failed;
  const encoder=new AudioEncoder({output:collect(sizes,[],data,about),error:e=>failed=e});
  encoder.configure({codec:"mp4a.40.2",sampleRate:48000,numberOfChannels:2,bitrate});
  for(let at=0;at<sound.length;at+=4800) {
    const n=Math.min(4800,sound.length-at),block=new Float32Array(n*2);
    for(let c=0;c<2;c++)block.set(sound.getChannelData(c).subarray(at,at+n),c*n);
    const piece=new AudioData({format:"f32-planar",sampleRate:48000,numberOfFrames:n,numberOfChannels:2,timestamp:Math.round(at/.048),data:block});
    encoder.encode(piece);
    piece.close();
  }
  await encoder.flush();
  if(failed)throw failed;
  await deliver(name,{sizes,...about,rate:48000,length:sound.length,lead:await delay(sound.getChannelData(0),data,about)},data);
}
// Encoders may put some silence in front of the sound. Play the first seconds back and see how
// much later they are than the original.
async function delay(original,data,about) {
  const played=[];
  let failed;
  const decoder=new AudioDecoder({output(piece){const part=new Float32Array(piece.numberOfFrames);piece.copyTo(part,{planeIndex:0,format:"f32-planar"});played.push(part);piece.close()},error:e=>failed=e});
  decoder.configure({codec:about.codec,sampleRate:48000,numberOfChannels:2,description:new Uint8Array(about.setup)});
  data.slice(0,240).forEach((bytes,i)=>decoder.decode(new EncodedAudioChunk({type:"key",timestamp:Math.round(i*1024/.048),data:bytes})));
  await decoder.flush();
  if(failed)throw failed;
  const heard=new Float32Array(played.reduce((n,p)=>n+p.length,0));
  let at=0,best=-1,lead=0;
  for(const p of played){heard.set(p,at);at+=p.length}
  for(let late=0;late<=4096;late++) {
    let sum=0;
    for(let k=96000;k<108000;k+=3)sum+=original[k]*heard[k+late];
    if(sum>best){best=sum;lead=late}
  }
  return lead;
}
