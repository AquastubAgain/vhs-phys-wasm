import { FFmpeg } from "@ffmpeg/ffmpeg";
import { fetchFile, toBlobURL } from "@ffmpeg/util";
import init,{configure,finish,frame_height,frame_width,init_thread_pool,process_ready,push_frame,reset} from "../pkg/vhsphys_wasm.js";
import "./style.css";
const $=id=>document.getElementById(id), input=$("source-file"),run=$("run"),preview=$("preview"),ffmpeg=new FFmpeg();
let loaded=false,busy=false,selected=null,wasmReady=false;
function status(s){$("deck-status").textContent=s}
function progress(p,label){$("progress-fill").style.width=Math.max(0,Math.min(100,p))+"%";$("progress-value").textContent=Math.round(p)+"%";$("progress-label").textContent=label.toUpperCase()}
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
  if(!count)throw Error("No decodable video frames found.");if(count>900)throw Error("Clip exceeds the 30-second processing limit.");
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
