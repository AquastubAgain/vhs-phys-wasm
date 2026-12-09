# Browser build

This is a browser-only front end for the existing VHS physical simulation.

## Requirements

- Pinned Rust nightly (`nightly-2025-11-15`) with `rust-src` and `wasm32-unknown-unknown`
- `wasm-pack`
- Node.js 20+

## Run locally

```sh
rustup target add wasm32-unknown-unknown
npm install --prefix web
npm run build --prefix web
npm run dev --prefix web
```

The WebAssembly engine uses a single-threaded scheduler in browsers, so it
needs no `SharedArrayBuffer`, COOP/COEP headers or special server configuration.
The app and the single-threaded FFmpeg.wasm core are bundled into the static site;
there is no runtime CDN dependency. Video decoding, processing and encoding all
happen locally in the browser; the selected video is never uploaded.

The first interface targets the NTSC engine and normalizes video to RGB24 at
754x480. Audio is copied through the FFmpeg encode stage. The first cut is
intentionally a short-clip prototype: raw RGB video is memory intensive, so
choose short source clips and close other tabs while processing.

The original native CLI and Python/PySide GUI are not changed.
