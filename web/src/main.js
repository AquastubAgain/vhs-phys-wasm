import { FFmpeg } from "@ffmpeg/ffmpeg";
import { fetchFile, toBlobURL } from "@ffmpeg/util";
import init,{configure,finish,frame_height,frame_width,init_thread_pool,process_ready,push_frame,reset} from "../pkg/vhsphys_wasm.js";
import "./style.css";
const $=id=>document.getElementById(id), input=$("source-file"),run=$("run"),preview=$("preview"),ffmpeg=new FFmpeg();
let loaded=false,busy=false,selected=null,wasmReady=false;
renderSchematic().catch(console.error);
function status(s){$("deck-status").textContent=s}
function progress(p,label){$("progress-fill").style.width=Math.max(0,Math.min(100,p))+"%";$("progress-value").textContent=Math.round(p)+"%";$("progress-label").textContent=label.toUpperCase()}
async function renderSchematic(){
 const [layout,glyphData]=await Promise.all([fetch(import.meta.env.BASE_URL+"schematic/layout.json").then(r=>r.json()),fetch(import.meta.env.BASE_URL+"schematic/glyphs.json").then(r=>r.json())]);
 const canvas=$("deck-schematic"),ctx=canvas.getContext("2d"),W=layout.canvas.w,H=layout.canvas.h,t=layout.theme;
 function draw(){
  const scale=Math.min(canvas.clientWidth/W,1),dpr=window.devicePixelRatio||1;
  canvas.width=Math.round(W*scale*dpr);canvas.height=Math.round(H*scale*dpr);ctx.setTransform(scale*dpr,0,0,scale*dpr,0,0);
  ctx.fillStyle=t.bg;ctx.fillRect(0,0,W,H);
  for(const wire of layout.wires){const color=wire.kind==="audio"?"#d8a84e":wire.kind==="power"?"#478bff":t.dim;ctx.strokeStyle=color;ctx.shadowColor=color;ctx.shadowBlur=5;ctx.lineWidth=1.4;ctx.beginPath();wire.points.forEach((p,i)=>i?ctx.lineTo(p[0],p[1]):ctx.moveTo(p[0],p[1]));ctx.stroke();ctx.shadowBlur=0;if(wire.arrow){const p=wire.points[wire.points.length-1],q=wire.points[wire.points.length-2],a=Math.atan2(p[1]-q[1],p[0]-q[0]);ctx.fillStyle=color;ctx.beginPath();ctx.moveTo(p[0],p[1]);ctx.lineTo(p[0]-7*Math.cos(a-.45),p[1]-7*Math.sin(a-.45));ctx.lineTo(p[0]-7*Math.cos(a+.45),p[1]-7*Math.sin(a+.45));ctx.fill();}}
  for(const b of layout.blocks){ctx.fillStyle="#031008";ctx.strokeStyle=t.faint;ctx.fillRect(b.x,b.y,b.w,b.h);ctx.strokeRect(b.x,b.y,b.w,b.h);ctx.fillStyle=t.phosphor;ctx.font="600 12px monospace";ctx.fillText(b.title,b.x+9,b.y+17);ctx.fillStyle=t.dim;ctx.font="9px monospace";if(b.caption)ctx.fillText(b.caption,b.x+9,b.y+b.h-9);}
  for(const inst of layout.instances){const g=glyphData.glyphs[inst.glyph];if(!g)continue;ctx.save();ctx.translate(inst.x,inst.y);ctx.scale(inst.scale||1,inst.scale||1);for(const p of g.prims){const type=p[0],v=p.slice(1),s=v[v.length-1],col=s&&s.b==="hot"?t.hot:s&&s.b==="dim"?t.dim:t.phosphor;ctx.strokeStyle=col;ctx.fillStyle=s&&s.fill?t.faint:"transparent";ctx.lineWidth=s&&s.w==="bold"?2.5:s&&s.w==="hair"?.8:1.3;ctx.beginPath();if(type==="rect"){ctx.rect(v[0],v[1],v[2],v[3]);if(s&&s.fill)ctx.fill();ctx.stroke()}else if(type==="circle"||type==="dot"){ctx.arc(v[0],v[1],type==="dot"?2:v[2],0,Math.PI*2);if(type==="dot"||s&&s.fill)ctx.fill();ctx.stroke()}else if(type==="line"){ctx.moveTo(v[0],v[1]);ctx.lineTo(v[2],v[3]);ctx.stroke()}else if(type==="poly"||type==="loop"){v[0].forEach((q,i)=>i?ctx.lineTo(q[0],q[1]):ctx.moveTo(q[0],q[1]));if(type==="loop")ctx.closePath();if(s&&s.fill)ctx.fill();ctx.stroke()}else if(type==="text"){ctx.fillStyle=col;ctx.font=(v[3]||11)+"px monospace";ctx.textAlign=v[4]==="c"?"center":v[4]==="r"?"right":"left";ctx.fillText(v[2]||"",v[0],v[1])}else if(type==="reel"){ctx.arc(v[0],v[1],v[2],0,Math.PI*2);ctx.stroke();ctx.moveTo(v[0]-v[2]*.7,v[1]);ctx.lineTo(v[0]+v[2]*.7,v[1]);ctx.moveTo(v[0],v[1]-v[2]*.7);ctx.lineTo(v[0],v[1]+v[2]*.7);ctx.stroke()}}ctx.restore();}
  ctx.fillStyle="rgba(90,255,120,.045)";for(let y=0;y<H;y+=3)ctx.fillRect(0,y,W,1);
 }
 draw();new ResizeObserver(draw).observe(canvas.parentElement);
}
async function loadRuntime(){
 if(!wasmReady){if(!crossOriginIsolated)throw Error("Page is not cross-origin isolated. Use the provided Vite server (COOP/COEP headers required).");await init();await init_thread_pool(Math.max(1,Math.min(4,navigator.hardwareConcurrency||2)));wasmReady=true}
 if(!loaded){const base="https://unpkg.com/@ffmpeg/core@0.12.6/dist/umd";await ffmpeg.load({coreURL:await toBlobURL(base+"/ffmpeg-core.js","text/javascript"),wasmURL:await toBlobURL(base+"/ffmpeg-core.wasm","application/wasm")});loaded=true}
}
input.addEventListener("change",()=>{selected=input.files?.[0]||null;$("file-name").textContent=selected?selected.name+" · "+(selected.size/1048576).toFixed(1)+" MB":"Choose a video file";run.disabled=!selected||busy});
async function runTape(){
 if(!selected||busy)return;busy=true;run.disabled=true;status("INITIALISING");preview.removeAttribute("src");$("preview-state").textContent="PROCESSING";progress(1,"Starting browser engine");
 const inName="source-input",rawName="source.rgb",outRaw="processed.rgb",outName="vhs-phys-output.mp4";let objectUrl=null;
 try{
  await loadRuntime();const duration=Number($("duration").value);await ffmpeg.writeFile(inName,await fetchFile(selected));
  progress(5,"Decoding source to NTSC RGB24");
  await ffmpeg.exec(["-i",inName,"-t",String(duration),"-vf",`fps=30000/1001,scale=${frame_width()}:${frame_height()}:flags=lanczos,setsar=1`,"-an","-pix_fmt","rgb24","-f","rawvideo",rawName]);
  const decoded=await ffmpeg.readFile(rawName),frameBytes=frame_width()*frame_height()*3,count=Math.floor(decoded.length/frameBytes);
  if(!count)throw Error("No decodable video frames found.");if(count>150)throw Error("Clip exceeds the 5-second memory safety limit. Choose a shorter segment.");
  progress(20,"Calibrating VHS deck");configure("",Number($("seed").value)>>>0);const chunks=[];
  for(let i=0;i<count;i++){push_frame(decoded.subarray(i*frameBytes,(i+1)*frameBytes));const ready=process_ready(8);for(let j=0;j<ready.length;j++)chunks.push(ready[j]);if(i%2===0)progress(20+(i/count)*65,"Simulating tape / frame "+(i+1))}
  finish();while(true){const ready=process_ready(8);if(!ready.length)break;for(let j=0;j<ready.length;j++)chunks.push(ready[j])}reset();
  if(!chunks.length)throw Error("VHS engine produced no output frames.");progress(88,"Preparing processed RGB stream");
  const total=chunks.reduce((n,f)=>n+f.length,0),output=new Uint8Array(total);let offset=0;for(const f of chunks){output.set(f,offset);offset+=f.length}
  await ffmpeg.writeFile(outRaw,output);progress(92,"Encoding video and restoring source audio");
  await ffmpeg.exec(["-f","rawvideo","-pix_fmt","rgb24","-s",`${frame_width()}x${frame_height()}`,"-r","30000/1001","-i",outRaw,"-i",inName,"-map","0:v:0","-map","1:a?","-t",String(duration),"-c:v","libx264","-preset","ultrafast","-crf","20","-pix_fmt","yuv420p","-c:a","aac","-b:a","192k","-shortest","-movflags","+faststart",outName]);
  const result=await ffmpeg.readFile(outName);objectUrl=URL.createObjectURL(new Blob([result.buffer],{type:"video/mp4"}));preview.src=objectUrl;preview.load();
  const a=document.createElement("a");a.href=objectUrl;a.download="vhs-phys-processed.mp4";a.click();$("preview-state").textContent="SIGNAL LOCKED";status("PLAYBACK READY");progress(100,"Transfer complete · "+chunks.length+" frames");
 }catch(e){console.error(e);status("FAULT");progress(0,e?.message||String(e));$("preview-state").textContent="SIGNAL LOST"}
 finally{busy=false;run.disabled=!selected;try{reset()}catch{}}
}
run.addEventListener("click",runTape);
if(!crossOriginIsolated)progress(0,"Start with npm run dev; COOP/COEP headers are required");
