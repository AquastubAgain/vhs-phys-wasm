// Throwaway probe: edge rows of the camera output against the interior.
use vhsphys_core::camera::{CameraParams, CameraTube};
use vhsphys_core::consts::{ACTIVE_H, ACTIVE_W};
use vhsphys_core::tube::TubeKind;
use vhsphys_core::video::{decode_ideal, encode_frame, Frame};

fn flat(v: u8) -> Frame {
    let mut f = Frame::new(ACTIVE_W, ACTIVE_H);
    f.rgb.fill(v);
    f
}

fn row_means(f: &Frame) -> Vec<[f64; 3]> {
    (0..ACTIVE_H)
        .map(|r| {
            let mut s = [0.0; 3];
            for x in ACTIVE_W / 8..7 * ACTIVE_W / 8 {
                for k in 0..3 {
                    s[k] += f.rgb[(r * ACTIVE_W + x) * 3 + k] as f64;
                }
            }
            s.map(|v| v / (ACTIVE_W * 3 / 4) as f64)
        })
        .collect()
}

fn main() {
    let tubes = [
        TubeKind::Plumbicon,
        TubeKind::PlumbiconAct,
        TubeKind::Vidicon,
        TubeKind::Saticon,
        TubeKind::Newvicon,
        TubeKind::Chalnicon,
    ];
    for (name, level) in [("grey", 128u8), ("white", 255u8)] {
        let m = row_means(&decode_ideal(&encode_frame(&flat(level))));
        let interior: f64 = m[ACTIVE_H / 4..3 * ACTIVE_H / 4].iter().map(|v| v[1]).sum::<f64>() / (ACTIVE_H / 2) as f64;
        let d = |r: usize| m[r][1] - interior;
        println!("no camera {name}: interior {interior:.2} top {:+.2} {:+.2} bottom {:+.2} {:+.2}", d(0), d(1), d(ACTIVE_H - 2), d(ACTIVE_H - 1));
    }
    if std::env::args().nth(1).as_deref() == Some("base") { return; }
    if std::env::args().nth(1).as_deref() == Some("cols") {
        for geometry in [false, true] {
            for tube in [TubeKind::Plumbicon, TubeKind::Vidicon] {
                for (name, level) in [("capped", 0u8), ("grey", 128u8), ("white", 255u8)] {
                    let p = CameraParams { tube, geometry, ..Default::default() };
                    let mut cam = CameraTube::seeded(&p, 11).expect("tube");
                    let f = flat(level);
                    let mut out = None;
                    for _ in 0..6 { out = Some(decode_ideal(&cam.encode_baseband(&f))); }
                    let o = out.unwrap();
                    let col = |x: usize| (ACTIVE_H / 4..3 * ACTIVE_H / 4).map(|r| o.rgb[(r * ACTIVE_W + x) * 3 + 1] as f64).sum::<f64>() / (ACTIVE_H / 2) as f64;
                    let interior = (ACTIVE_W / 4..3 * ACTIVE_W / 4).map(col).sum::<f64>() / (ACTIVE_W / 2) as f64;
                    let l: Vec<String> = (0..8).map(|x| format!("{:+.1}", col(x) - interior)).collect();
                    let r: Vec<String> = (ACTIVE_W - 8..ACTIVE_W).map(|x| format!("{:+.1}", col(x) - interior)).collect();
                    println!("geom={geometry:<5} {tube:?} {name:<6} interior {interior:.1}  left {}  right {}", l.join(" "), r.join(" "));
                }
            }
        }
        return;
    }
    for geometry in [false, true] {
        for &tube in &tubes {
            for (name, level) in [("capped", 0u8), ("grey", 128u8), ("white", 255u8)] {
                let p = CameraParams { tube, geometry, ..Default::default() };
                let mut cam = CameraTube::seeded(&p, 11).expect("tube");
                let f = flat(level);
                let mut out = None;
                for _ in 0..6 {
                    out = Some(decode_ideal(&cam.encode_baseband(&f)));
                }
                let m = row_means(&out.unwrap());
                let interior: f64 = m[ACTIVE_H / 4..3 * ACTIVE_H / 4].iter().map(|v| v[1]).sum::<f64>()
                    / (ACTIVE_H / 2) as f64;
                let d = |r: usize| m[r][1] - interior;
                println!(
                    "geom={geometry:<5} {tube:?} {name:<6} interior G={interior:7.2}  top rows {:+6.2} {:+6.2} {:+6.2} {:+6.2}  bottom rows {:+6.2} {:+6.2} {:+6.2} {:+6.2}  black={:?}",
                    d(0), d(1), d(2), d(3),
                    d(ACTIVE_H - 4), d(ACTIVE_H - 3), d(ACTIVE_H - 2), d(ACTIVE_H - 1),
                    cam.black().map(|b| (b * 1000.0).round() / 1000.0),
                );
            }
        }
    }
}
