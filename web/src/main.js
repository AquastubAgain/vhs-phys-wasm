import { FFmpeg } from "@ffmpeg/ffmpeg";
import { fetchFile, toBlobURL } from "@ffmpeg/util";
import "./style.css";

const app = document.querySelector("#app");
app.innerHTML = `
  <header class="topbar">
    <div class="brand"><span class="lamp"></span><span>VHS<span class="dim">/</span>PHYS</span></div>
    <div class="topmeta">BROWSER DECK <span class="dim">·</span> PHYSICAL TAPE SIMULATION</div>
    <div class="status"><span class="status-dot"></span><span id="status">STANDBY</span></div>
  </header>
  <main>
    <section class="hero">
      <div>
        <div class="eyebrow">VIDEO SIGNAL LABORATORY / 01</div>
        <h1>THE TAPE<br><span>REMEMBERS.</span></h1>
        <p class="intro">Run video through a simulated VHS record/playback chain. Decoding and encoding happen locally in your browser with ffmpeg.wasm; the physical signal model runs in WebAssembly.</p>
      </div>
      <div class="monitor">
        <div class="monitor-head"><span>OUTPUT MONITOR</span><span id="monitor-standard">NTSC · 525</span></div>
        <div class="screen" id="screen"><div class="screen-grid"></div><div class="screen-copy"><b>NO SIGNAL</b><small>INSERT SOURCE TAPE</small></div></div>
        <div class="monitor-foot"><span>COMPOSITE VIDEO</span><span id="frame-count">0000 FRAMES</span></div>
      </div>
    </section>

    <section class="deck">
      <div class="section-head"><span>01 / SOURCE DECK</span><span class="line"></span><span>INPUT</span></div>
      <div class="controls">
        <label class="file-pick" for="video"><span class="plus">＋</span><span><b id="file-label">LOAD VIDEO FILE</b><small>MP4 · MOV · WEBM · MKV · LOCAL ONLY</small></span></label>
        <input id="video" type="file" accept="video/*" />
        <label class="setting">TELEVISION STANDARD<select id="standard"><option value="ntsc">NTSC / 525 LINES</option><option value="pal">PAL / 625 LINES (COMING SOON)</option></select></label>
        <label class="setting">RANDOM SEED<input id="seed" type="number" min="0" max="4294967295" value="1" /></label>
      </div>
    </section>

    <section class="schematic">
      <div class="section-head"><span>02 / SIGNAL PATH</span><span class="line"></span><span>LIVE SYSTEM MAP</span></div>
      <div class="signal-flow">
        <div class="node"><small>01 · INPUT</small><strong>VIDEO</strong><span>RGB / YUV</span></div><i>→</i>
        <div class="node"><small>02 · RECORD</small><strong>FM MOD</strong><span>HEAD + TAPE</span></div><i>→</i>
        <div class="node active"><small>03 · MEDIUM</small><strong>MAGNETIC</strong><span>OXIDE / TRACK</span></div><i>→</i>
        <div class="node"><small>04 · PLAYBACK</small><strong>RF / DECK</strong><span>EQ + TRACKING</span></div><i>→</i>
        <div class="node"><small>05 · OUTPUT</small><strong>CRT</strong><span>RGB FRAME</span></div>
      </div>
      <div class="schematic-note"><span class="pulse"></span> THREE-FRAME LOOKAHEAD <span class="divider">/</span> DETERMINISTIC SEED <span class="divider">/</span> PROCESSING IN YOUR BROWSER</div>
    </section>

    <section class="run-panel">
      <div class="section-head"><span>03 / TRANSPORT</span><span class="line"></span><span>CONTROL</span></div>
      <div class="transport">
        <button id="run" class="run" disabled><span>▶</span> RUN TAPE</button>
        <div class="progress-wrap"><div class="progress-label"><span id="progress-label">AWAITING SOURCE</span><span id="progress-pct">0%</span></div><div class="progress"><div id="progress-bar"></div></div></div>
        <a id="download" class="download disabled">↓ EXPORT VIDEO</a>
      </div>
      <p class="notice" id="notice">Choose a video to begin. Processing stays on this device; the source is not uploaded.</p>
    </section>
    <footer><span>VHS PHYS / WEB EXPERIMENT</span><span>RUST + WEBASSEMBLY + FFMPEG.WASM</span></footer>
  </main>
`;

const $ = (id) => document.getElementById(id);
let selectedFile = null;
let ffmpeg = null;
let wasm = null;
let busy = false;

function status(value) { $("status").textContent = value; }
function progress(value, label) {
  const pct = Math.max(0, Math.min(100, value));
  $("progress-bar").style.width = pct + "%";
  $("progress-pct").textContent = Math.round(pct) + "%";
  $("progress-label").textContent = label;
}
function message(value) { $("notice").textContent = value; }

$("video").addEventListener("change", (event) => {
  selectedFile = event.target.files?.[0] ?? null;
  $("file-label").textContent = selectedFile?.name ?? "LOAD VIDEO FILE";
  $("run").disabled = !selectedFile || busy;
  $("download").classList.add("disabled");
  $("download").removeAttribute("href");
  if (selectedFile) {
    message(`Ready: ${selectedFile.name}. Video will be normalized to the NTSC active picture (754×480).`);
    status("TAPE LOADED");
  }
});

$("standard").addEventListener("change", () => {
  if ($("standard").value === "pal") {
    message("PAL browser processing is not enabled in this first build. Select NTSC to run the current WASM binding.");
    $("run").disabled = true;
  } else {
    $("run").disabled = !selectedFile || busy;
  }
});

async function loadFFmpeg() {
  if (ffmpeg) return ffmpeg;
  ffmpeg = new FFmpeg();
  ffmpeg.on("log", ({ message: line }) => {
    if (/frame=/.test(line)) $("progress-label").textContent = "FFMPEG / " + line.trim().slice(0, 60);
  });
  const base = "https://unpkg.com/@ffmpeg/core@0.12.10/dist/umd";
  await ffmpeg.load({
    coreURL: await toBlobURL(`${base}/ffmpeg-core.js`, "text/javascript"),
    wasmURL: await toBlobURL(`${base}/ffmpeg-core.wasm`, "application/wasm")
  });
  return ffmpeg;
}

async function loadEngine() {
  if (wasm) return wasm;
  const module = await import("/wasm/vhsphys_wasm.js");
  await module.default();
  const threads = Math.max(1, Math.min(4, navigator.hardwareConcurrency || 2));
  try {
    await module.init_thread_pool(threads);
  } catch (error) {
    console.warn("WASM thread pool unavailable; continuing with the browser's single-thread fallback.", error);
  }
  wasm = module;
  return wasm;
}

function saveBlob(blob, filename) {
  const url = URL.createObjectURL(blob);
  $("download").href = url;
  $("download").download = filename;
  $("download").classList.remove("disabled");
}

$("run").addEventListener("click", async () => {
  if (!selectedFile || busy || $("standard").value !== "ntsc") return;
  busy = true;
  $("run").disabled = true;
  $("download").classList.add("disabled");
  $("screen").innerHTML = '<div class="screen-grid"></div><div class="screen-copy"><b>TRACKING...</b><small>PLEASE WAIT</small></div>';
  $("frame-count").textContent = "PROCESSING";
  status("RUNNING");
  progress(1, "INITIALIZING LOCAL ENGINES");
  let outputUrl = null;
  try {
    const engine = await loadEngine();
    const media = await loadFFmpeg();
    const inputName = "source." + (selectedFile.name.split(".").pop() || "mp4");
    await media.writeFile(inputName, await fetchFile(selectedFile));

    progress(5, "DECODING SOURCE VIDEO");
    // Fixed-rate RGB24 is the bridge format shared by FFmpeg and the Rust Frame type.
    const info = await media.exec(["-i", inputName, "-vf", "fps=25,scale=754:480:force_original_aspect_ratio=decrease,pad=754:480:(ow-iw)/2:(oh-ih)/2", "-f", "rawvideo", "-pix_fmt", "rgb24", "input.rgb"]);
    if (info !== 0) throw new Error("FFmpeg could not decode this video.");
    const raw = await media.readFile("input.rgb");
    const frameBytes = 754 * 480 * 3;
    const total = Math.floor(raw.length / frameBytes);
    if (!total) throw new Error("No video frames were decoded.");
    if (raw.length % frameBytes) console.warn("Ignoring an incomplete trailing raw frame.");
    const maxFrames = Math.min(total, 1800);
    engine.configure("", Number($("seed").value) >>> 0);
    const outputChunks = [];
    const input = raw;
    for (let index = 0; index < maxFrames; index++) {
      const start = index * frameBytes;
      engine.push_frame(input.subarray(start, start + frameBytes));
      const ready = engine.process_ready(4);
      for (let j = 0; j < ready.length; j++) outputChunks.push(ready[j]);
      if (index % 5 === 0) {
        progress(8 + 82 * (index + 1) / maxFrames, `SIMULATING TAPE · FRAME ${index + 1}/${maxFrames}`);
        $("frame-count").textContent = String(outputChunks.length).padStart(4, "0") + " FRAMES";
        await new Promise(resolve => setTimeout(resolve, 0));
      }
    }
    engine.finish();
    while (true) {
      const tail = engine.process_ready(8);
      if (!tail.length) break;
      for (let j = 0; j < tail.length; j++) outputChunks.push(tail[j]);
    }
    if (!outputChunks.length) throw new Error("The simulator produced no output frames.");
    progress(92, "ENCODING PROCESSED VIDEO");
    const output = new Uint8Array(outputChunks.length * frameBytes);
    outputChunks.forEach((chunk, index) => output.set(chunk, index * frameBytes));
    await media.writeFile("processed.rgb", output);
    const encoded = await media.exec([
      "-f", "rawvideo", "-pixel_format", "rgb24", "-video_size", "754x480", "-framerate", "25",
      "-i", "processed.rgb", "-an", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "vhs-processed.mp4"
    ]);
    if (encoded !== 0) throw new Error("FFmpeg could not encode the processed video.");
    const bytes = await media.readFile("vhs-processed.mp4");
    const blob = new Blob([bytes], { type: "video/mp4" });
    saveBlob(blob, selectedFile.name.replace(/\.[^.]+$/, "") + "-vhs.mp4");
    $("screen").innerHTML = '<video controls autoplay loop muted playsinline></video><div class="scanlines"></div>';
    $("screen").querySelector("video").src = URL.createObjectURL(blob);
    $("frame-count").textContent = String(outputChunks.length).padStart(4, "0") + " FRAMES";
    progress(100, "TAPE TRANSFER COMPLETE");
    status("COMPLETE");
    message(`Finished ${outputChunks.length} processed frames. Export is ready. This initial browser path exports video-only MP4; source audio is not yet remuxed.`);
  } catch (error) {
    console.error(error);
    status("FAULT");
    message(error?.message || String(error));
    progress(0, "TRANSFER ABORTED");
    $("screen").innerHTML = '<div class="screen-grid"></div><div class="screen-copy"><b>NO SIGNAL</b><small>CHECK SYSTEM / RETRY</small></div>';
  } finally {
    busy = false;
    $("run").disabled = !selectedFile || $("standard").value !== "ntsc";
    if (wasm) wasm.reset();
  }
});
