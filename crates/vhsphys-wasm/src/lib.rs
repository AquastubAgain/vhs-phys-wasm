use js_sys::{Array, Uint8Array};
use std::{cell::RefCell, sync::Once};
use vhsphys_core::ntsc::{
    consts::{ACTIVE_H, ACTIVE_W},
    pipeline::{Params, Session},
};
use wasm_bindgen::prelude::*;

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

static PANIC_HOOK: Once = Once::new();

#[wasm_bindgen(start)]
pub fn start() {
    PANIC_HOOK.call_once(console_error_panic_hook::set_once);
}

/// Start the Rayon worker pool. The hosting page must be cross-origin isolated
/// (COOP: same-origin, COEP: require-corp) for shared WebAssembly memory.
#[wasm_bindgen]
pub async fn init_thread_pool(threads: usize) -> Result<(), JsValue> {
    wasm_bindgen_rayon::init_thread_pool(threads.max(1)).await
        .map_err(|e| JsValue::from_str(&format!("Could not start WASM workers: {e:?}")))
}

/// Active-picture dimensions for the NTSC engine.
#[wasm_bindgen]
pub fn frame_width() -> usize { ACTIVE_W }

#[wasm_bindgen]
pub fn frame_height() -> usize { ACTIVE_H }

/// Create a fresh deterministic deck session. TOML overrides use the same
/// configuration keys as the native application; an empty string uses defaults.
#[wasm_bindgen]
pub fn configure(config_toml: &str, seed: u32) -> Result<(), JsValue> {
    let mut params = Params::default();
    params.seed = seed as u64;
    if !config_toml.trim().is_empty() {
        params = vhsphys_core::ntsc::config::build(None, config_toml, seed as u64)
            .map_err(|e| JsValue::from_str(&e))?;
    }
    SESSION.with(|slot| *slot.borrow_mut() = Some(Session::new(params)));
    Ok(())
}

/// Queue one tightly packed RGB24 frame (754x480 for NTSC).
#[wasm_bindgen]
pub fn push_frame(rgb: &[u8]) -> Result<(), JsValue> {
    let expected = ACTIVE_W * ACTIVE_H * 3;
    if rgb.len() != expected {
        return Err(JsValue::from_str(&format!(
            "Expected {expected} RGB bytes ({}x{}), got {}", ACTIVE_W, ACTIVE_H, rgb.len()
        )));
    }
    SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut().ok_or_else(|| JsValue::from_str("Call configure() first"))?;
        session.push(&vhsphys_core::frame::Frame { w: ACTIVE_W, h: ACTIVE_H, rgb: rgb.to_vec() });
        Ok(())
    })
}

/// Drain currently-ready output frames. The engine needs three frames of look-ahead.
#[wasm_bindgen]
pub fn process_ready(max_frames: usize) -> Result<Array, JsValue> {
    SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut().ok_or_else(|| JsValue::from_str("Call configure() first"))?;
        let frames = session.process(max_frames.max(1));
        let out = Array::new();
        for frame in frames {
            let bytes = Uint8Array::from(frame.rgb.as_slice());
            out.push(&bytes);
        }
        Ok(out)
    })
}

/// Mark end-of-stream and drain the delayed tail. Call process_ready repeatedly
/// until it returns an empty array.
#[wasm_bindgen]
pub fn finish() -> Result<(), JsValue> {
    SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let session = slot.as_mut().ok_or_else(|| JsValue::from_str("Call configure() first"))?;
        session.finish();
        Ok(())
    })
}

#[wasm_bindgen]
pub fn reset() {
    SESSION.with(|slot| *slot.borrow_mut() = None);
}
