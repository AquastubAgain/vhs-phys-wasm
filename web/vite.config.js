import { defineConfig } from "vite";
export default defineConfig({
  base: "/vhs-phys-wasm/",
  optimizeDeps:{exclude:["@ffmpeg/ffmpeg","@ffmpeg/util","@ffmpeg/core"]},
  worker:{format:"es"}
});
