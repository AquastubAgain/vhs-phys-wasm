//! The edge of the camera's scan (`docs/design/CAMERA_SCAN.md`, "The edge of the scan"): the
//! tube scans a few guard lines beyond the picture at the top and bottom of each field, and the
//! system blanking drops them, so the first and last picture rows are read like any other.
//!
//! The interior is frozen from the engine before the guard lines: rows more than
//! `INTERIOR_MARGIN` rows from either edge, averaged in blocks of `BLOCK_ROWS`, on a moving
//! scene. To freeze a deliberate change of the camera, run
//! `cargo test --release -p vhsphys-core --test camera_guard_band -- --ignored --nocapture`
//! and paste the table it prints over `FROZEN_INTERIOR`.

use vhsphys_core::tube::TubeKind;

/// Frames rendered per clip: the first frames carry the switch-on, so the last is measured.
const FRAMES: usize = 4;
/// Rows from either edge that the guard lines may change.
const INTERIOR_MARGIN: usize = 32;
/// Rows averaged per frozen figure.
const BLOCK_ROWS: usize = 16;
/// How far a frozen interior figure may move, levels of 255: the black reference now comes
/// from the centre rows, which moves the whole picture by a small constant.
const INTERIOR_TOL: f64 = 0.15;

/// Frame `i` of a clip in which everything moves (as `bit_identity`).
macro_rules! moving_frame {
    ($frame:ty, $w:expr, $h:expr, $i:expr) => {{
        let (w, h, i) = ($w, $h, $i);
        let mut f = <$frame>::new(w, h);
        let bars: [[u8; 3]; 7] =
            [[191, 191, 191], [191, 191, 0], [0, 191, 191], [0, 191, 0], [191, 0, 191], [191, 0, 0], [0, 0, 191]];
        for y in 0..h {
            for x in 0..w {
                let xs = (x + 23 * i) % w;
                let c: [u8; 3] = if y < h / 2 {
                    bars[xs * 7 / w]
                } else if y < h * 3 / 4 {
                    let g = ((xs * 255 / (w - 1)) as u8).wrapping_add((y % 7) as u8);
                    [g, g / 2 + 40, 255 - g]
                } else if (xs / 3) % 2 == 0 {
                    [255, 255, 255]
                } else {
                    [0, 0, 0]
                };
                let block = x >= 40 + 31 * i && x < 140 + 31 * i && y >= 60 + 17 * i && y < 130 + 17 * i;
                let p = (y * w + x) * 3;
                f.rgb[p..p + 3].copy_from_slice(if block { &[255, 250, 235] } else { &c });
            }
        }
        f
    }};
}

macro_rules! engine_cases {
    ($engine:ident) => {
        mod $engine {
            use vhsphys_core::$engine::camera::{CameraParams, CameraTube, Layout};
            use vhsphys_core::$engine::consts::{ACTIVE_H, ACTIVE_W};
            use vhsphys_core::$engine::video::Frame;
            use vhsphys_core::tube::TubeKind;

            pub fn params(tube: TubeKind, layout: Layout, geometry: bool, blooming: f64) -> CameraParams {
                CameraParams { tube, layout, geometry, blooming, ..Default::default() }
            }

            /// Per-row means over the middle three quarters of the line, per channel, levels of 255,
            /// of the last of `super::FRAMES` frames of a flat card, and the camera after it.
            pub fn flat_rows(p: &CameraParams, level: u8) -> (Vec<[f64; 3]>, CameraTube) {
                let mut cam = CameraTube::seeded(p, 11).expect("a tube");
                let mut f = Frame::new(ACTIVE_W, ACTIVE_H);
                f.rgb.fill(level);
                let mut rows = Vec::new();
                for _ in 0..super::FRAMES {
                    rows = cam.video(&f, &f).rows;
                }
                (rows.iter().map(|row| super::row_mean(row, ACTIVE_W)).collect(), cam)
            }

            /// Mean and standard deviation of the samples of the centre half of the picture rows, over
            /// the middle three quarters of the line, per channel, levels of 255, of one more capped frame.
            #[allow(dead_code)]
            pub fn capped_centre(cam: &mut CameraTube) -> ([f64; 3], [f64; 3]) {
                let f = Frame::new(ACTIVE_W, ACTIVE_H);
                let rows = cam.video(&f, &f).rows;
                let centre = &rows[ACTIVE_H / 4..3 * ACTIVE_H / 4];
                let mut mean = [0.0; 3];
                let mut sd = [0.0; 3];
                for k in 0..3 {
                    let v: Vec<f64> = centre
                        .iter()
                        .flat_map(|r| r[k][ACTIVE_W / 8..7 * ACTIVE_W / 8].iter().map(|&x| x as f64 * 255.0))
                        .collect();
                    mean[k] = v.iter().sum::<f64>() / v.len() as f64;
                    sd[k] = (v.iter().map(|x| (x - mean[k]).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
                }
                (mean, sd)
            }

            pub const LAYOUTS: [Layout; 2] = [Layout::ThreeTube, Layout::Stripe];
            // the single-raster checks use the 525-line engine's figures
            #[allow(dead_code)]
            pub const H: usize = ACTIVE_H;
            #[allow(dead_code)]
            pub const W: usize = ACTIVE_W;

            /// Block means of the interior rows of the last frame of the moving clip, per channel,
            /// levels of 255.
            pub fn interior_blocks(p: &CameraParams) -> Vec<[f64; 3]> {
                let mut cam = CameraTube::seeded(p, 21).expect("a tube");
                let mut rows = Vec::new();
                for i in 0..super::FRAMES {
                    let f = moving_frame!(Frame, ACTIVE_W, ACTIVE_H, i);
                    rows = cam.video(&f, &f).rows;
                }
                let interior = &rows[super::INTERIOR_MARGIN..ACTIVE_H - super::INTERIOR_MARGIN];
                interior
                    .chunks(super::BLOCK_ROWS)
                    .map(|block| {
                        let mut m = [0.0f64; 3];
                        for row in block {
                            for k in 0..3 {
                                m[k] += row[k].iter().map(|&v| v as f64).sum::<f64>();
                            }
                        }
                        m.map(|s| s * 255.0 / (block.len() * ACTIVE_W) as f64)
                    })
                    .collect()
            }
        }
    };
}

engine_cases!(ntsc);
engine_cases!(pal);

/// Every tube the camera offers.
const TUBES: [TubeKind; 8] = [
    TubeKind::Plumbicon,
    TubeKind::PlumbiconBias,
    TubeKind::PlumbiconAct,
    TubeKind::PlumbiconDbc,
    TubeKind::Vidicon,
    TubeKind::Newvicon,
    TubeKind::Saticon,
    TubeKind::Chalnicon,
];
/// The flat cards: lens capped, mid grey, white.
const CARDS: [(&str, u8); 3] = [("capped", 0), ("grey", 128), ("white", 255)];
/// Edge rows checked at each end, and how far they may read from the rows inside them, levels: this,
/// or the worst the same comparison finds among the camera's interior rows when that is larger (a
/// stripe camera's rows scatter by a few levels anywhere in the picture).
const EDGE_ROWS: usize = 4;
const EDGE_TOL: f64 = 1.5;
/// Rows from either edge left out of the interior comparison.
const NULL_MARGIN: usize = 60;
/// The rows an edge row is compared with: this many rows `ROW_PERIOD`, `2 * ROW_PERIOD`, ... further
/// in, so of the same field and the same stripe phase. The two fields of a flat card need not read
/// alike (a lagging tube's do not), and the stripe decoder leaves a ripple over the filter's period.
const INSIDE_ROWS: usize = 4;
/// Frame rows over which the stripe filter's phase repeats; even, so also a whole number of fields.
const ROW_PERIOD: usize = 8;

/// Mean over the middle three quarters of a row, per channel, levels of 255.
fn row_mean(row: &[Vec<f32>; 3], w: usize) -> [f64; 3] {
    std::array::from_fn(|k| {
        let span = &row[k][w / 8..7 * w / 8];
        span.iter().map(|&v| v as f64).sum::<f64>() * 255.0 / span.len() as f64
    })
}

fn mean_of(rows: &[[f64; 3]]) -> [f64; 3] {
    std::array::from_fn(|k| rows.iter().map(|r| r[k]).sum::<f64>() / rows.len() as f64)
}

/// What row `r` should read from the `INSIDE_ROWS` rows `ROW_PERIOD`, `2 * ROW_PERIOD`, ... away in
/// direction `step` (+1 inwards from the top, -1 from the bottom): the straight line through them,
/// extrapolated to `r`, so the smooth shading of a geometry camera, steepest at the edges, is followed.
fn expected_at(rows: &[[f64; 3]], r: usize, step: isize) -> [f64; 3] {
    let xs: Vec<f64> = (1..=INSIDE_ROWS).map(|j| (j * ROW_PERIOD) as f64).collect();
    let mx = xs.iter().sum::<f64>() / xs.len() as f64;
    let sxx = xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>();
    std::array::from_fn(|k| {
        let ys: Vec<f64> =
            (1..=INSIDE_ROWS).map(|j| rows[(r as isize + step * (j * ROW_PERIOD) as isize) as usize][k]).collect();
        let my = ys.iter().sum::<f64>() / ys.len() as f64;
        let slope = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>() / sxx;
        my - slope * mx
    })
}

/// Each of the first and last `EDGE_ROWS` rows against what the rows of its own field and stripe
/// phase inside it lead to; the worst difference and where it is. With `top` false the first rows
/// are left out: an ACT tube's first picture lines see fewer flybacks than the lines below them and
/// read differently by design (US 4,143,305), which `camera_highlights` tests.
fn worst_edge(rows: &[[f64; 3]], top: bool) -> (f64, String) {
    let h = rows.len();
    let mut worst = (0.0f64, String::new());
    for r in (0..EDGE_ROWS).filter(|_| top) {
        worst = worse(worst, r, rows[r], expected_at(rows, r, 1));
    }
    for r in h - EDGE_ROWS..h {
        worst = worse(worst, r, rows[r], expected_at(rows, r, -1));
    }
    worst
}

/// The worst the edge comparison finds among interior rows, each compared as a top edge row is.
fn interior_spread(rows: &[[f64; 3]]) -> f64 {
    let h = rows.len();
    let mut worst = 0.0f64;
    for r in NULL_MARGIN..h - NULL_MARGIN {
        let inside = expected_at(rows, r, 1);
        for k in 0..3 {
            worst = worst.max((rows[r][k] - inside[k]).abs());
        }
    }
    worst
}

/// `worst`, or row `r`'s largest difference from `inside` when that is larger.
fn worse(mut worst: (f64, String), r: usize, row: [f64; 3], inside: [f64; 3]) -> (f64, String) {
    for k in 0..3 {
        let d = row[k] - inside[k];
        if d.abs() > worst.0.abs() {
            worst = (d, format!("row {r} channel {k}: {:.2} against {:.2}", row[k], inside[k]));
        }
    }
    worst
}

macro_rules! edge_cases {
    ($engine:ident, $failures:ident) => {{
        use rayon::prelude::*;
        let cases: Vec<_> = TUBES
            .iter()
            .flat_map(|&t| [false, true].into_iter().map(move |g| (t, g)))
            .flat_map(|(t, g)| $engine::LAYOUTS.into_iter().map(move |l| (t, g, l)))
            .flat_map(|(t, g, l)| CARDS.into_iter().map(move |c| (t, g, l, c)))
            .collect();
        let found: Vec<String> = cases
            .par_iter()
            .filter_map(|&(tube, geometry, layout, (card, level))| {
                let p = $engine::params(tube, layout, geometry, 0.0);
                let (rows, _) = $engine::flat_rows(&p, level);
                let (d, at) = worst_edge(&rows, tube != TubeKind::PlumbiconAct);
                let bound = EDGE_TOL.max(interior_spread(&rows));
                (d.abs() > bound).then(|| {
                    format!(
                        "{} {tube:?} {layout:?} geometry {geometry} {card}: {d:+.2} at {at} (bound {bound:.2})",
                        stringify!($engine)
                    )
                })
            })
            .collect();
        $failures.extend(found);
    }};
}

/// On flat cards, through every tube, with and without geometry, in both layouts and at both
/// rasters, the first and last rows of the picture read as the rows just inside them (an ACT tube's last
/// rows only: see `worst_edge`).
#[test]
fn edge_rows_read_as_the_rows_inside_them() {
    let mut failures: Vec<String> = Vec::new();
    edge_cases!(ntsc, failures);
    edge_cases!(pal, failures);
    assert!(failures.is_empty(), "edge rows off by more than their bound:\n{}", failures.join("\n"));
}

/// The spurious signal at the edge of the scan is still made: the target beyond the scanned area
/// charges up and the outermost guard line reads it, above black, while the picture rows do not.
#[test]
fn the_outermost_guard_line_reads_the_charged_margin() {
    use vhsphys_core::ntsc::camera::Layout;
    let p = ntsc::params(TubeKind::Vidicon, Layout::ThreeTube, true, 0.0);
    let (rows, cam) = ntsc::flat_rows(&p, 0);
    let guard = cam.guard_rows();
    assert_eq!(guard.len(), 2 * vhsphys_core::ntsc::camera::GUARD_ROWS);
    let top = row_mean(&guard[0], ntsc::W);
    let bottom = row_mean(&guard[guard.len() - 1], ntsc::W);
    let centre = mean_of(&rows[ntsc::H / 4..3 * ntsc::H / 4]);
    for k in 0..3 {
        assert!(top[k] > centre[k] + 10.0, "top guard line channel {k}: {:.2}, centre {:.2}", top[k], centre[k]);
        assert!(bottom[k] > centre[k] + 10.0, "bottom guard line channel {k}: {:.2}, centre {:.2}", bottom[k], centre[k]);
        for r in [0, ntsc::H - 1] {
            assert!(
                (rows[r][k] - centre[k]).abs() < EDGE_TOL,
                "picture row {r} channel {k}: {:.2}, centre {:.2}",
                rows[r][k],
                centre[k]
            );
        }
    }
}

/// Black is set on the capped camera from the centre rows: there a capped camera reads black, within
/// its noise.
#[test]
fn a_capped_camera_reads_black_in_its_centre_rows() {
    use vhsphys_core::ntsc::camera::Layout;
    for tube in TUBES {
        let p = ntsc::params(tube, Layout::ThreeTube, false, 0.0);
        let (_, mut cam) = ntsc::flat_rows(&p, 0);
        let (mean, sd) = ntsc::capped_centre(&mut cam);
        for k in 0..3 {
            assert!(
                mean[k].abs() <= BLACK_NOISE_SHARE * sd[k],
                "{tube:?} channel {k}: centre reads {:.3} levels with noise {:.3}",
                mean[k],
                sd[k]
            );
        }
    }
}

/// How far a capped camera's centre may read from black, as a share of its noise (the standard
/// deviation of one sample): the gamma corrector, steep near black, bends the noise up a little.
const BLACK_NOISE_SHARE: f64 = 0.25;

/// The cases whose interior is frozen: each scan path once (uniform, geometry, the row-by-row
/// path that beam bending takes, the stripe target) and both rasters.
fn frozen_cases() -> Vec<(&'static str, Vec<[f64; 3]>)> {
    use vhsphys_core::ntsc::camera::Layout as NL;
    use vhsphys_core::pal::camera::Layout as PL;
    vec![
        ("ntsc plumbicon", ntsc::interior_blocks(&ntsc::params(TubeKind::Plumbicon, NL::ThreeTube, false, 0.0))),
        ("ntsc vidicon geometry", ntsc::interior_blocks(&ntsc::params(TubeKind::Vidicon, NL::ThreeTube, true, 0.0))),
        ("ntsc saticon stripe", ntsc::interior_blocks(&ntsc::params(TubeKind::Saticon, NL::Stripe, false, 0.0))),
        ("pal plumbicon-act bending", pal::interior_blocks(&pal::params(TubeKind::PlumbiconAct, PL::ThreeTube, false, 1.0))),
        ("pal newvicon stripe geometry", pal::interior_blocks(&pal::params(TubeKind::Newvicon, PL::Stripe, true, 0.0))),
    ]
}

#[test]
fn interior_rows_are_those_of_the_engine_before_the_guard_lines() {
    let frozen = FROZEN_INTERIOR;
    for (name, blocks) in frozen_cases() {
        let want = frozen.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no frozen figures for {name}")).1;
        assert_eq!(blocks.len(), want.len(), "{name}: block count");
        for (b, (got, want)) in blocks.iter().zip(want.iter()).enumerate() {
            for k in 0..3 {
                assert!(
                    (got[k] - want[k]).abs() <= INTERIOR_TOL,
                    "{name}: block {b} channel {k} reads {:.3}, frozen {:.3}",
                    got[k],
                    want[k]
                );
            }
        }
    }
}

#[test]
#[ignore = "prints the frozen interior table"]
fn print_frozen_interior() {
    println!("const FROZEN_INTERIOR: &[(&str, &[[f64; 3]])] = &[");
    for (name, blocks) in frozen_cases() {
        println!("    (\n        \"{name}\",\n        &[");
        for b in blocks {
            println!("            [{:.3}, {:.3}, {:.3}],", b[0], b[1], b[2]);
        }
        println!("        ],\n    ),");
    }
    println!("];");
}

const FROZEN_INTERIOR: &[(&str, &[[f64; 3]])] = &[
    (
        "ntsc plumbicon",
        &[
            [115.109, 112.211, 115.912],
            [115.199, 112.323, 116.295],
            [115.306, 112.440, 117.874],
            [116.263, 112.778, 121.408],
            [124.316, 115.864, 129.314],
            [138.393, 120.203, 133.533],
            [138.684, 120.217, 133.363],
            [138.993, 120.257, 132.831],
            [136.230, 118.709, 125.696],
            [121.877, 114.426, 118.833],
            [116.017, 112.851, 117.079],
            [116.059, 112.864, 117.168],
            [118.042, 115.168, 118.758],
            [131.647, 108.864, 130.047],
            [131.744, 108.809, 130.235],
            [131.770, 108.842, 130.385],
            [131.785, 108.862, 130.277],
            [131.808, 108.826, 130.226],
            [131.787, 108.813, 130.241],
            [131.777, 108.839, 130.295],
            [146.279, 134.557, 144.825],
            [158.844, 158.700, 157.525],
            [158.621, 158.553, 157.279],
            [158.387, 158.550, 157.045],
            [158.204, 158.587, 156.801],
            [158.164, 158.625, 156.566],
        ],
    ),
    (
        "ntsc vidicon geometry",
        &[
            [96.156, 98.941, 92.701],
            [96.315, 99.061, 93.071],
            [96.794, 99.497, 95.044],
            [97.835, 100.261, 99.998],
            [104.889, 103.866, 109.253],
            [113.701, 107.353, 112.839],
            [113.550, 107.098, 112.212],
            [113.208, 106.663, 107.291],
            [108.210, 104.201, 98.406],
            [99.526, 100.396, 93.921],
            [96.610, 99.176, 93.210],
            [96.650, 99.201, 93.215],
            [97.504, 99.532, 94.365],
            [106.223, 76.433, 106.364],
            [106.438, 76.341, 106.786],
            [106.481, 76.373, 106.866],
            [106.451, 76.363, 106.908],
            [106.453, 76.349, 106.922],
            [106.556, 76.454, 106.965],
            [106.452, 76.452, 107.110],
            [112.429, 98.256, 111.481],
            [115.219, 115.510, 115.620],
            [115.259, 115.618, 115.666],
            [115.269, 115.652, 115.665],
            [115.214, 115.657, 115.635],
            [115.083, 115.617, 115.563],
        ],
    ),
    (
        "ntsc saticon stripe",
        &[
            [113.945, 115.073, 113.502],
            [113.775, 114.806, 113.981],
            [113.540, 115.613, 114.243],
            [114.651, 116.098, 114.584],
            [122.819, 119.026, 124.183],
            [139.650, 123.362, 129.067],
            [139.981, 123.244, 128.883],
            [140.354, 123.110, 128.891],
            [137.954, 121.160, 123.878],
            [123.294, 115.733, 118.175],
            [114.421, 115.246, 114.596],
            [114.093, 115.583, 114.528],
            [117.174, 116.991, 116.774],
            [129.521, 103.093, 126.203],
            [128.495, 104.997, 123.946],
            [128.159, 105.050, 124.863],
            [127.663, 105.074, 124.907],
            [128.393, 105.039, 123.629],
            [127.898, 104.993, 124.967],
            [128.377, 105.020, 124.885],
            [162.087, 132.655, 159.647],
            [201.794, 150.506, 199.228],
            [202.393, 149.519, 200.171],
            [203.226, 148.322, 200.929],
            [204.107, 147.149, 201.578],
            [204.942, 145.861, 202.542],
        ],
    ),
    (
        "pal plumbicon-act bending",
        &[
            [114.834, 112.092, 115.876],
            [114.928, 112.181, 116.256],
            [115.030, 112.284, 117.724],
            [116.126, 112.641, 120.947],
            [125.082, 115.915, 128.922],
            [139.741, 120.189, 132.803],
            [140.009, 120.201, 132.674],
            [140.280, 120.284, 132.155],
            [137.035, 118.499, 125.036],
            [121.856, 114.224, 118.601],
            [115.774, 112.689, 117.058],
            [115.837, 112.746, 117.175],
            [115.938, 112.771, 117.245],
            [116.000, 112.771, 117.325],
            [116.042, 112.781, 117.417],
            [118.090, 115.168, 119.103],
            [131.955, 108.810, 130.557],
            [132.094, 108.808, 130.798],
            [132.118, 108.792, 130.846],
            [132.120, 108.837, 130.869],
            [132.153, 108.836, 130.797],
            [132.131, 108.761, 130.732],
            [132.144, 108.810, 130.881],
            [132.149, 108.825, 130.742],
            [132.380, 109.136, 130.922],
            [159.918, 159.315, 158.941],
            [159.117, 158.851, 158.092],
            [158.876, 158.784, 157.863],
            [158.690, 158.780, 157.606],
            [158.589, 158.804, 157.353],
            [158.584, 158.795, 157.189],
            [158.613, 158.790, 157.125],
        ],
    ),
    (
        "pal newvicon stripe geometry",
        &[
            [98.910, 136.918, 99.439],
            [100.301, 134.711, 100.513],
            [101.672, 132.623, 102.116],
            [102.797, 131.771, 103.863],
            [113.809, 133.651, 115.020],
            [129.144, 134.510, 121.080],
            [130.967, 132.479, 121.441],
            [131.976, 130.667, 122.276],
            [129.591, 126.915, 117.875],
            [117.118, 120.157, 112.613],
            [109.608, 118.962, 110.462],
            [109.954, 118.432, 110.109],
            [110.186, 117.410, 111.659],
            [110.843, 117.124, 111.435],
            [110.569, 116.991, 111.882],
            [112.353, 118.002, 112.702],
            [124.956, 105.520, 124.973],
            [124.324, 106.197, 121.401],
            [123.330, 106.868, 122.089],
            [123.721, 107.060, 121.379],
            [123.179, 107.410, 120.883],
            [122.740, 108.294, 120.797],
            [121.909, 109.109, 120.110],
            [120.962, 110.073, 119.042],
            [121.787, 114.306, 118.599],
            [169.875, 184.915, 165.415],
            [167.942, 184.432, 164.054],
            [166.954, 185.541, 162.323],
            [165.674, 186.601, 160.974],
            [164.104, 187.949, 159.306],
            [162.494, 189.125, 157.933],
            [160.958, 190.517, 155.848],
        ],
    ),
];
