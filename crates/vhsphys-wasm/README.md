# vhsphys-wasm

Browser-facing bindings for the existing NTSC VHS physics engine.

## Build

Install Rust's `wasm32-unknown-unknown` target and wasm-pack, then run:

```sh
wasm-pack build crates/vhsphys-wasm --target web --release
```

The generated package is consumed by the Vite app in `web/`. The crate uses
`wasm-bindgen-rayon`; serve the site with these response headers so browsers
can create shared WebAssembly memory:

- `Cross-Origin-Opener-Policy: same-origin`
- `Cross-Origin-Embedder-Policy: require-corp`

The JS host must call `await init_thread_pool(n)` before `configure()`.
Frames are RGB24 at 754x480. Keep only a few frames in flight: the simulator
has a three-frame look-ahead and `process_ready()` drains output as soon as it
becomes available.

The desktop CLI and Python GUI are unchanged. This first browser binding exposes
the NTSC engine; PAL bindings can be added alongside it without changing the
native interface.
