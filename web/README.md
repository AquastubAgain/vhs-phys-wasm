# Browser app

The Vite app is a local browser front end. It loads FFmpeg.wasm for video
normalization/encoding and the Rust WebAssembly binding for the VHS deck model.

## Development

```sh
cd web
npm install
npm run dev
```

The Vite dev and preview servers set COOP/COEP headers required by the
WebAssembly Rayon thread pool. Build the Rust package first:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
wasm-pack build ../crates/vhsphys-wasm --target web --release --out-dir ../../web/public/wasm
```

Then run Vite from this directory. The browser app currently targets NTSC
(754x480, 25 fps). PAL is shown as a disabled/future selection until the PAL
engine is exported by the WASM crate.

## Current prototype limits

- Decodes the selected source to an in-memory RGB24 buffer. Large or long videos
  can use substantial browser memory; the UI caps simulation at 1,800 frames.
- Output is video-only MP4 for now; source audio is not remuxed.
- The first exported WASM API wraps the NTSC engine. The browser interface is
  a new responsive deck view with the same phosphor-green schematic language;
  the original Python desktop UI and its schematic assets are untouched.
