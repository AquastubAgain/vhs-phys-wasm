//! The colour loops across a burst dropout. While the deck's dropout compensator holds the
//! colour-under at zero there is no burst: the ACC may raise its gain only as far as its
//! amplifier goes, and the APC has nothing to compare, so it holds its phase. When the burst
//! returns, the colour must come back near its level and hue within a few lines.

use vhsphys_core::ntsc::config;
use vhsphys_core::ntsc::consts::*;
use vhsphys_core::ntsc::decode::{decode_baseband, StreamView};
use vhsphys_core::ntsc::pipeline::Session;
use vhsphys_core::ntsc::video::{Baseband, Frame};

/// Field line at which the colour-under drops out, and the lines it stays out.
const DROP_LINE: usize = 100;
const DROP_LINES: usize = 3;
/// The line measured: the seventh after the burst returns.
const CHECK_LINE: usize = DROP_LINE + DROP_LINES + 7;
/// Samples before the line's sync at which the dropout starts and ends, so the dropout covers
/// whole lines, bursts included, and leaves the burst of the first line after it whole.
const EDGE_LEAD: i64 = 10;

fn solid(rgb: [u8; 3]) -> Frame {
    let mut f = Frame::new(ACTIVE_W, ACTIVE_H);
    for px in f.rgb.chunks_mut(3) {
        px.copy_from_slice(&rgb);
    }
    f
}

/// Mean colour amplitude and angle over the middle half of field 0's line `j`.
fn colour_of_line(bb: &Baseband, j: usize) -> (f64, f64) {
    let base = (FIELD_FIRST_LINE[0] + j) * BB_PER_LINE + ACTIVE_START;
    let (mut u, mut v) = (0.0f64, 0.0f64);
    for x in ACTIVE_W / 4..3 * ACTIVE_W / 4 {
        u += bb.cu[base + x] as f64;
        v += bb.cv[base + x] as f64;
    }
    let n = (ACTIVE_W / 2) as f64;
    let (u, v) = (u / n, v / n);
    ((u * u + v * v).sqrt(), v.atan2(u).to_degrees())
}

#[test]
fn colour_recovers_within_a_few_lines_after_a_burst_dropout() {
    let p = config::build(Some("pristine"), "", 5).unwrap();
    let mut s = Session::new(p);
    let frame = solid([191, 40, 40]);
    for _ in 0..4 {
        s.push(&frame);
    }
    s.finish();
    let k = 1i64;
    let fields: Vec<_> = (2 * k..=2 * k + 2).map(|n| s.debug_field(n)).collect();
    let luma: Vec<f32> = fields.iter().flat_map(|d| d.luma.iter().copied()).collect();
    let cunder: Vec<f32> = fields.iter().flat_map(|d| d.cunder.iter().copied()).collect();
    let bb0 = fields[0].bb_start;
    let decode = |cu: &[f32]| {
        let view = StreamView { bb0, luma: &luma, cunder: cu };
        decode_baseband(k, &view, &s.params.decode, &s.params.composite, &s.params.interference)
    };
    let clean = decode(&cunder);

    let line_start = |j: usize| (k * LINES as i64 + (FIELD_FIRST_LINE[0] + j) as i64) * BB_PER_LINE as i64 - bb0;
    let mut dropped = cunder.clone();
    let (a, b) = (line_start(DROP_LINE) - EDGE_LEAD, line_start(DROP_LINE + DROP_LINES) - EDGE_LEAD);
    dropped[a as usize..b as usize].fill(0.0);
    let after = decode(&dropped);

    let (amp_clean, hue_clean) = colour_of_line(&clean, CHECK_LINE);
    let (amp_after, hue_after) = colour_of_line(&after, CHECK_LINE);
    assert!(amp_clean > 1.0, "the test colour must be well above the noise: {amp_clean}");
    let back = CHECK_LINE - DROP_LINE - DROP_LINES;
    let ratio = amp_after / amp_clean;
    assert!((0.8..1.5).contains(&ratio), "colour level {ratio:.2} of its clean level {back} lines after the burst returned");
    let dh = (hue_after - hue_clean + 540.0).rem_euclid(360.0) - 180.0;
    assert!(dh.abs() < 3.0, "hue {dh:.1} deg off {back} lines after the burst returned");
}
