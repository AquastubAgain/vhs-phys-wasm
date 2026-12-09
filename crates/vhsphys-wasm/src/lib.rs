use js_sys::{Array,Uint8Array};
use std::{cell::RefCell,sync::Once};
use vhsphys_core::ntsc::{consts::{ACTIVE_H,ACTIVE_W},pipeline::{Params,Session}};
use wasm_bindgen::prelude::*;
thread_local!{static SESSION:RefCell<Option<Session>>=const{RefCell::new(None)};}
static PANIC_HOOK:Once=Once::new();
#[wasm_bindgen(start)]pub fn start(){PANIC_HOOK.call_once(console_error_panic_hook::set_once);}
/// Initialise the browser worker pool (requires COOP/COEP headers).
#[wasm_bindgen]pub async fn init_thread_pool(threads:usize)->Result<(),JsValue>{wasm_bindgen_rayon::init_thread_pool(threads.max(1)).await.map(|_|()).map_err(|e|JsValue::from_str(&format!("WASM worker pool: {e:?}")))}
#[wasm_bindgen]pub fn frame_width()->usize{ACTIVE_W}
#[wasm_bindgen]pub fn frame_height()->usize{ACTIVE_H}
#[wasm_bindgen]pub fn configure(config_toml:&str,seed:u32)->Result<(),JsValue>{let mut p=if config_toml.trim().is_empty(){Params::default()}else{vhsphys_core::ntsc::config::build(None,config_toml,seed as u64).map_err(|e|JsValue::from_str(&e))?};p.seed=seed as u64;SESSION.with(|s|*s.borrow_mut()=Some(Session::new(p)));Ok(())}
#[wasm_bindgen]pub fn push_frame(rgb:&[u8])->Result<(),JsValue>{let n=ACTIVE_W*ACTIVE_H*3;if rgb.len()!=n{return Err(JsValue::from_str(&format!("Expected {n} RGB bytes, got {}",rgb.len())))}SESSION.with(|s|{let mut s=s.borrow_mut();let session=s.as_mut().ok_or_else(||JsValue::from_str("Call configure() first"))?;session.push(&vhsphys_core::frame::Frame{w:ACTIVE_W,h:ACTIVE_H,rgb:rgb.to_vec()});Ok(())})}
#[wasm_bindgen]pub fn process_ready(max_frames:usize)->Result<Array,JsValue>{SESSION.with(|s|{let mut s=s.borrow_mut();let session=s.as_mut().ok_or_else(||JsValue::from_str("Call configure() first"))?;let frames=session.process(max_frames.max(1));let out=Array::new();for f in frames{out.push(&Uint8Array::from(f.rgb.as_slice()));}Ok(out)})}
#[wasm_bindgen]pub fn finish()->Result<(),JsValue>{SESSION.with(|s|{let mut s=s.borrow_mut();let session=s.as_mut().ok_or_else(||JsValue::from_str("Call configure() first"))?;session.finish();Ok(())})}
#[wasm_bindgen]pub fn reset(){SESSION.with(|s|*s.borrow_mut()=None);}
