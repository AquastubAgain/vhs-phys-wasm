//! The sound as a host streams it: any split of the stream, fields of the Hi-Fi tracks computed
//! on another thread, and any sample rate give the same tape and deck.

use std::f64::consts::PI;
use vhsphys_core::audio::AudioProcessor;
use vhsphys_core::config;
use vhsphys_core::dsp::Biquad;
use vhsphys_core::pipeline::Params;

fn build(preset: &str, text: &str, seed: u64) -> Params {
    config::build(Some(preset), text, seed).unwrap()
}

/// A loud sweep (it drives the level control) and a quiet tone on each channel.
fn programme(frames: usize, channels: usize, rate: f64, start: i64) -> Vec<f32> {
    let mut x = vec![0.0f32; frames * channels];
    for i in 0..frames {
        let t = (start + i as i64) as f64 / rate;
        for c in 0..channels {
            let sweep = 0.7 * (2.0 * PI * (200.0 * t + 300.0 * t * t)).sin() * (0.5 + 0.5 * (0.7 * t).sin());
            x[i * channels + c] = (sweep + 0.05 * (2.0 * PI * (1000.0 + 377.0 * c as f64) * t).sin()) as f32;
        }
    }
    x
}

fn in_blocks(ap: &mut AudioProcessor, x: &[f32], channels: usize, start: i64, block: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; x.len()];
    let frames = x.len() / channels;
    let mut i = 0;
    while i < frames {
        let n = block.min(frames - i);
        ap.process_into(&x[i * channels..(i + n) * channels], start + i as i64, &mut out[i * channels..(i + n) * channels]);
        i += n;
    }
    out
}

#[test]
fn any_split_of_the_stream_gives_the_same_sound_bit_for_bit() {
    let rate = 48_000.0;
    let start = 987_654;
    // hum (bad, dry-caps), dropouts (ruined), Hi-Fi switching (mistracked, bad), a magnet on its way in
    let cases = [
        ("bad", "", true),
        ("dry-caps", "", false),
        ("ruined", "", false),
        ("mistracked", "", true),
        ("magnet-head", "[condition]\napproach_s = 30.0\n", false),
    ];
    for (preset, text, hifi) in cases {
        for channels in [1usize, 2] {
            let mut p = build(preset, text, 3);
            p.audio.hifi = hifi;
            let frames = (1.5 * rate) as usize;
            let x = programme(frames, channels, rate, start);
            let whole = AudioProcessor::new(&p, rate, channels).process(&x, start);
            for block in [1usize, 64, 333, 4096] {
                let split = in_blocks(&mut AudioProcessor::new(&p, rate, channels), &x, channels, start, block);
                assert!(whole == split, "{preset}, {channels} ch, blocks of {block}: the split changed the sound");
            }
        }
    }
}

#[test]
fn hifi_fields_computed_on_another_thread_give_the_same_sound() {
    let rate = 44_100.0;
    let start = 123_456;
    for preset in ["bad", "mistracked"] {
        let mut p = build(preset, "", 5);
        p.audio.hifi = true;
        let channels = 2;
        let frames = (2.0 * rate) as usize;
        let x = programme(frames, channels, rate, start);
        let own = AudioProcessor::new(&p, rate, channels).process(&x, start);

        let mut ap = AudioProcessor::new(&p, rate, channels);
        let range = ap.fields_touched(start, frames).unwrap();
        let src = ap.hifi_fields();
        let fields = std::thread::spawn(move || range.map(|n| src.compute(n)).collect::<Vec<_>>()).join().unwrap();
        ap.set_field_cache_capacity(fields.len());
        for f in fields {
            assert!(ap.offer_field(f).is_none(), "the cache has room for every field");
        }
        let block = 256;
        let mut out = vec![0.0f32; x.len()];
        let mut i = 0;
        while i < frames {
            let n = block.min(frames - i);
            let k = start + i as i64;
            for m in ap.fields_touched(k, n).unwrap() {
                assert!(ap.has_field(m), "{preset}: field {m} was offered");
            }
            ap.process_into(&x[i * channels..(i + n) * channels], k, &mut out[i * channels..(i + n) * channels]);
            i += n;
        }
        assert!(own == out, "{preset}: offered fields changed the sound");
    }
}

/// `x` (one channel) through fourth-order Butterworth band edges at `lo` and `hi` Hz.
fn band(x: &[f32], rate: f64, lo: f64, hi: f64) -> Vec<f64> {
    let q = [0.5412, 1.3066];
    let mut fs: Vec<Biquad> = q.iter().map(|q| Biquad::highpass(lo, *q, rate)).chain(q.iter().map(|q| Biquad::lowpass(hi, *q, rate))).collect();
    x.iter()
        .map(|v| {
            let mut y = *v as f64;
            for f in fs.iter_mut() {
                y = f.tick(y);
            }
            y
        })
        .collect()
}

fn rms(y: &[f64]) -> f64 {
    (y.iter().map(|v| v * v).sum::<f64>() / y.len() as f64).sqrt()
}

/// Rms of `x` inside `lo..hi` Hz, after the band filters have settled for 0.2 s.
fn band_rms(x: &[f32], rate: f64, lo: f64, hi: f64) -> f64 {
    rms(&band(x, rate, lo, hi)[(0.2 * rate) as usize..])
}

fn db(r: f64) -> f64 {
    20.0 * r.max(1e-12).log10()
}

#[test]
fn the_hiss_has_the_same_density_at_every_sample_rate() {
    // a quiet deck on a steady supply: the hiss alone, in two bands under the SP corner
    let mut p = build("good", "", 2);
    p.deck.supply.hum_ire = 0.0;
    let level = |rate: f64, lo: f64, hi: f64| {
        let n = (6.0 * rate) as usize;
        let y = AudioProcessor::new(&p, rate, 1).process(&vec![0.0; n], 0);
        db(band_rms(&y, rate, lo, hi))
    };
    for (lo, hi) in [(300.0, 3000.0), (3000.0, 8000.0)] {
        let r48 = level(48_000.0, lo, hi);
        for rate in [44_100.0, 96_000.0, 192_000.0] {
            let r = level(rate, lo, hi);
            assert!((r - r48).abs() < 0.3, "{lo}..{hi} Hz at {rate} Hz: {r:.2} dB against {r48:.2} dB at 48 kHz");
        }
    }
}

#[test]
fn a_dropout_dulls_the_highs_alike_at_every_sample_rate() {
    // dense debris on the tape: the 3 kHz tone (just under the EP corner) falls and recovers as the defects pass the head.
    // The defects sit at fixed places on the tape, so every rate meets the same ones at the same time.
    // EP: the loss per micrometre of lift is three times that at SP, so large particles reach
    // the deep end of the loss bank, where a bank fixed in per-sample units would run out first
    let mut p = build("pristine", "[condition]\ntape_speed = \"ep\"\n[tape]\ndefects_per_mm2 = 300.0\nr_min_um = 60.0\n", 4);
    p.audio.wow_gain = 0.0;
    p.audio.flutter_gain = 0.0;
    p.audio.hiss_head = 0.0;
    p.audio.hiss_tape = 0.0;
    p.deck.supply.hum_ire = 0.0;
    let secs = 8.0;
    let win = 0.02;
    // stereo: the two narrow tracks at the ends of the band, where a particle can cover most of the width
    let envelope = |rate: f64| -> Vec<f64> {
        let n = (secs * rate) as usize;
        let x: Vec<f32> = (0..2 * n).map(|i| (0.25 * (2.0 * PI * 3000.0 * (i / 2) as f64 / rate).sin()) as f32).collect();
        let mut ap = AudioProcessor::new(&p, rate, 2);
        let lat = ap.latency();
        let y = ap.process(&x, 0);
        let left: Vec<f32> = y.iter().step_by(2).skip(lat).cloned().collect();
        let b = band(&left, rate, 2500.0, 3500.0);
        let w = (win * rate) as usize;
        (0..b.len() / w).map(|j| db(rms(&b[j * w..(j + 1) * w]))).collect()
    };
    let e48 = envelope(48_000.0);
    let depth = e48.iter().cloned().fold(f64::MIN, f64::max) - e48.iter().cloned().fold(f64::MAX, f64::min);
    assert!(depth > 3.0, "the tape should have dropouts deep enough to compare: {depth:.2} dB");
    for rate in [44_100.0, 96_000.0, 192_000.0] {
        let e = envelope(rate);
        // the first windows hold the filters settling
        let worst = e48.iter().zip(&e).skip(15).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(worst < 1.0, "at {rate} Hz the dropouts differ from 48 kHz by up to {worst:.2} dB");
    }
}

#[test]
fn the_latency_is_the_same_time_at_every_sample_rate() {
    let p = build("good", "", 1);
    let t48 = AudioProcessor::new(&p, 48_000.0, 2).latency() as f64 / 48_000.0;
    assert_eq!(AudioProcessor::new(&p, 48_000.0, 2).latency(), 98, "the 48 kHz latency in docs/AUDIO.md");
    for rate in [96_000.0, 192_000.0] {
        let t = AudioProcessor::new(&p, rate, 2).latency() as f64 / rate;
        // the same room for the wow excursion; only the interpolator's margin of two samples is per sample
        assert!((t - t48).abs() <= 2.0 / 48_000.0, "{rate} Hz: {t:.6} s against {t48:.6} s");
    }
}
