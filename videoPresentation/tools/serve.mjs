// The studio: serves the film, its texts and its footage, and hands on everything else from
// the running copy of the game, so both share one address.
import {createServer} from "node:http";
import {mkdir,readFile,writeFile} from "node:fs/promises";
import {extname,join,normalize,sep} from "node:path";

const TYPES={".html":"text/html; charset=utf-8",".js":"text/javascript",".css":"text/css",".json":"application/json",
  ".jpg":"image/jpeg",".png":"image/png",".wav":"audio/wav",".mp4":"video/mp4",".svg":"image/svg+xml",".ttf":"font/ttf"};

export function serve(folder,game,port=0) {
  const shelves={film:"film",texts:"texts",footage:join("work","footage"),music:join("work","music"),output:"output"};
  const server=createServer(async(request,answer)=>{
    const path=decodeURIComponent(request.url.split("?")[0]),[,shelf,...rest]=path.split("/");
    try {
      if(shelf==="drop"&&request.method==="POST") {
        // Finished pieces of the film come in here.
        const parts=[];
        for await(const part of request)parts.push(part);
        await mkdir(join(folder,"work","parts"),{recursive:true});
        await writeFile(join(folder,"work","parts",rest[0].replace(/[^\w.-]/g,"_")),Buffer.concat(parts));
        return answer.end("ok");
      }
      if(shelves[shelf]) {
        const base=join(folder,shelves[shelf]),file=normalize(join(base,...(rest.join("/")?rest:["index.html"])));
        if(!file.startsWith(base+sep))throw Error("Outside the studio");
        const body=await readFile(file);
        answer.writeHead(200,{"Content-Type":TYPES[extname(file)]||"application/octet-stream","Cache-Control":"no-store"});
        return answer.end(body);
      }
      const from=await fetch(game+request.url);
      answer.writeHead(from.status,{"Content-Type":from.headers.get("content-type")||"text/plain"});
      answer.end(Buffer.from(await from.arrayBuffer()));
    } catch(error) {
      answer.writeHead(404,{"Content-Type":"text/plain"});
      answer.end(String(error.message));
    }
  });
  return new Promise(done=>server.listen(port,"127.0.0.1",()=>done({url:"http://127.0.0.1:"+server.address().port,close(){server.close();server.closeAllConnections()}})));
}
