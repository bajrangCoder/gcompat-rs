const {Worker}=require("worker_threads"),{execFileSync}=require("child_process"),crypto=require("crypto"),zlib=require("zlib"),os=require("os");
(async()=>{
 const w=await Promise.all([1,2,3,4].map(n=>new Promise((r,j)=>{const k=new Worker(`const{parentPort,workerData}=require("worker_threads");let s=0;for(let i=0;i<1e6;i++)s+=i%workerData;parentPort.postMessage(s)`,{eval:true,workerData:n+1});k.on("message",r);k.on("error",j)})));
 const z=zlib.gunzipSync(zlib.gzipSync("x".repeat(1e5))).length;
 const child=execFileSync("/bin/busybox",["echo","musl-child"]).toString().trim();
 const res=await fetch("https://registry.npmjs.org/left-pad/latest");
 console.log("OK node",process.version,"workers="+w.length,"gz="+z,child,"tls="+res.status,crypto.scryptSync("a","b",16).toString("hex").slice(0,8),new Intl.DateTimeFormat("de",{month:"long"}).format(0),os.cpus().length>0);
})().catch(e=>{console.error("ERR",e);process.exit(1)});
