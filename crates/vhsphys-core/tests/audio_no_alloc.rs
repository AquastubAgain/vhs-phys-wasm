//! Once its Hi-Fi fields are handed to it, the audio processor neither allocates nor frees
//! memory while it runs, nor when the host jumps to another place, so it can run on a host's
//! audio thread. One test in its own binary, because the allocator below counts every thread
//! of the process.

use std::alloc::{GlobalAlloc, Layout, System};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use vhsphys_core::audio::{AudioProcessor, HifiField};
use vhsphys_core::config;

struct Counting;

static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if COUNTING.load(Ordering::Relaxed) {
            FREES.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn processing_allocates_nothing_once_the_fields_are_offered() {
    let rate = 48_000.0;
    let channels = 2;
    let block = 64;
    // dropouts, hum, interference and Hi-Fi switching all at once
    for (preset, hifi) in [("ruined", true), ("bad", true), ("worn", false), ("phone-buzz", true)] {
        let mut p = config::build(Some(preset), "", 9).unwrap();
        p.audio.hifi = hifi;
        let mut ap = AudioProcessor::new(&p, rate, channels);
        let warm = (2.0 * rate) as usize;
        let total = warm + (10.0 * rate) as usize;
        let src = ap.hifi_fields();
        let mut offered: Vec<HifiField> = Vec::new();
        let mut given_up: Vec<HifiField> = Vec::with_capacity(4096);
        if let Some(range) = ap.fields_touched(0, total) {
            ap.set_field_cache_capacity((range.end() - range.start() + 1) as usize);
            offered = range.map(|n| src.compute(n)).collect();
        }
        for f in offered.drain(..) {
            if let Some(g) = ap.offer_field(f) {
                given_up.push(g);
            }
        }
        let x: Vec<f32> = (0..total * channels).map(|i| (0.6 * (2.0 * PI * 440.0 * (i / channels) as f64 / rate).sin()) as f32).collect();
        let mut out = vec![0.0f32; block * channels];
        // halfway through the counted stretch the host jumps back three seconds
        let seek_at = warm + (5.0 * rate) as usize;
        let mut sought = false;
        let mut k = 0;
        while k < total {
            if k >= seek_at && !sought {
                k -= (3.0 * rate) as usize;
                sought = true;
            }
            if k == warm {
                ALLOCS.store(0, Ordering::Relaxed);
                FREES.store(0, Ordering::Relaxed);
                COUNTING.store(true, Ordering::Relaxed);
            }
            let n = block.min(total - k);
            ap.process_into(&x[k * channels..(k + n) * channels], k as i64, &mut out[..n * channels]);
            k += n;
        }
        COUNTING.store(false, Ordering::Relaxed);
        let (a, f) = (ALLOCS.load(Ordering::Relaxed), FREES.load(Ordering::Relaxed));
        assert_eq!((a, f), (0, 0), "{preset}: {a} allocations and {f} frees in 10 s of 64-sample blocks with a seek");
        drop(given_up);
    }
}
