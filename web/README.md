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

Vite serves the app with the cross-origin isolation headers required by
`wasm-bindgen-rayon` (COOP: same-origin and COEP: require-corp). Deployments
must set the same headers. The app uses FFmpeg.wasm in the browser; it does not
upload the selected video. FFmpeg core is loaded from the public unpkg CDN on
first use.

The first interface targets the NTSC engine and normalizes video to RGB24 at
754x480. Audio is copied through the FFmpeg encode stage. The first cut is
intentionally a short-clip prototype: raw RGB video is memory intensive, so
choose short source clips and close other tabs while processing.

The original native CLI and Python/PySide GUI are not changed.
