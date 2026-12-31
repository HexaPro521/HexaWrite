//! Draws the icons: a hexagon in the app's gradient with a white sign on it.

use crate::apps::{App, mix};

/// Whether a point is on the sign. The picture reaches from -1 to 1, with y pointing down.
fn sign(app: &App, u: f32, v: f32) -> bool {
    let (p, q) = (u.abs(), v.abs());
    let frame = |w: f32, h: f32, line: f32| p < w && q < h && (p > w - line || q > h - line);
    match app.name {
        // A cube seen from a corner: three sides with gaps between them.
        "HexaCAD" => {
            let gap = |x: f32, y: f32| {
                let t = u * x + v * y;
                t > -0.05 && (u * y - v * x).abs() < 0.045
            };
            p < 0.52 && p * 0.577 + q < 0.6 && !gap(0.0, 1.0) && !gap(-0.866, -0.5) && !gap(0.866, -0.5)
        }
        // Three questions, the first one answered.
        "HexaForms" => [-0.32f32, 0.0, 0.32].iter().enumerate().any(|(i, y)| {
            let (x, y) = ((u + 0.32).abs(), (v - y).abs());
            let line = u > -0.1 && u < 0.5 && y < 0.05;
            line || (x < 0.12 && y < 0.12 && (i == 0 || x > 0.055 || y > 0.055))
        }),
        // A page with a turned corner, and a signature on it.
        "HexaPDF" => {
            let page = p < 0.36 && q < 0.47 && u - v < 0.6;
            let ink = (v - 0.2 - 0.07 * (u * 22.0).sin()).abs() < 0.035 && p < 0.23;
            let text = (v + 0.2).abs() < 0.032 && u > -0.23 && u < 0.08 || (v + 0.06).abs() < 0.032 && p < 0.23;
            page && !ink && !text
        }
        // The buttons of a game controller.
        // Two people, one in front of the other.
        "HexaPlay" => {
            let one = |x: f32| (u - x).hypot(v + 0.16) < 0.13 || ((u - x).hypot((v - 0.27) * 0.95) < 0.235 && v < 0.27);
            one(-0.24) || one(0.24)
        }
        "HexaGames" => {
            let (x, y) = ((u + 0.24).abs(), q);
            (x < 0.08 && y < 0.25) || (y < 0.08 && x < 0.25) || (u - 0.22).hypot(v - 0.14) < 0.115 || (u - 0.43).hypot(v + 0.12) < 0.115
        }
        "HexaGrid" => frame(0.48, 0.42, 0.08) || (p < 0.48 && (v + 0.14).abs() < 0.04) || (q < 0.42 && (u + 0.14).abs() < 0.04) || (p < 0.48 && (v - 0.14).abs() < 0.04),
        // A star with four long points.
        "HexaAI" => p.sqrt() + q.sqrt() < 0.76 || ((u - 0.34).abs().sqrt() + (v + 0.34).abs().sqrt() < 0.42),
        // Three small hexagons, for the apps it holds.
        "HexaHub" => [(-0.27, 0.16), (0.27, 0.16), (0.0, -0.31)].iter().any(|(x, y)| {
            let (p, q) = ((u - x).abs(), (v - y).abs());
            p < 0.235 && p * 0.5 + q * 0.866 < 0.235
        }),
        // An envelope.
        "HexaMail" => {
            let flap = -0.34 + (0.52 - p) * 0.72;
            p < 0.52 && q < 0.38 && (v - flap).abs() > 0.045
        }
        // Three blocks and a place for the next one.
        "HexaMaker" => {
            let block = |x: f32, y: f32| (u - x).abs() < 0.19 && (v - y).abs() < 0.19;
            let (x, y) = ((u - 0.24).abs(), (v + 0.24).abs());
            block(-0.24, -0.24) || block(-0.24, 0.24) || block(0.24, 0.24) || (x < 0.055 && y < 0.19) || (y < 0.055 && x < 0.19)
        }
        "HexaMusic" => {
            let i = (u + 0.55) / 0.22;
            (0.0..5.0).contains(&i) && i.fract() < 0.58 && q < [0.2, 0.42, 0.55, 0.32, 0.16][i as usize]
        }
        "HexaNotes" => [(-0.36, 0.46), (-0.12, 0.46), (0.12, 0.46), (0.36, 0.1)].iter().any(|(y, right)| (v - y).abs() < 0.055 && u > -0.46 && u < *right),
        "HexaPhoto" => {
            let hill = |x: f32, top: f32| v < 0.38 && v > top && (u - x).abs() < (v - top) * 0.8;
            hill(-0.14, -0.16) || hill(0.24, 0.06) || (u - 0.26).hypot(v + 0.28) < 0.13
        }
        // A ball on a slope.
        "HexaSim" => {
            (p < 0.54 && v > u * 0.62 + 0.12 && v < 0.46) || (u - 0.02).hypot(v + 0.17) < 0.2
        }
        "HexaSlides" => {
            let y = v + 0.1;
            let board = p < 0.5 && y.abs() < 0.34 && (p > 0.42 || y.abs() > 0.26);
            board || (p < 0.045 && v > 0.2 && v < 0.5) || (p < 0.24 && (v - 0.48).abs() < 0.04)
        }
        // A spanner.
        "HexaTools" => {
            let (along, across) = ((u - v) * 0.7071, (u + v) * 0.7071);
            let jaw = |c: f32, way: f32| {
                let x = (along - c) * way;
                x.hypot(across) < 0.235 && !(x > -0.02 && across.abs() < 0.1)
            };
            (along.abs() < 0.3 && across.abs() < 0.095) || jaw(0.4, 1.0) || jaw(-0.4, -1.0)
        }
        // A television with two aerials.
        "HexaTV" => {
            let (y, w) = (v - 0.12, 0.5);
            let set = p < w && y.abs() < 0.34 && !(p < w - 0.09 && y.abs() < 0.25);
            set || (v < -0.2 && v > -0.52 && (p - (-0.2 - v) * 0.8).abs() < 0.05)
        }
        "HexaTypes" => (p < 0.06 && q < 0.44) || (p < 0.22 && q > 0.37 && q < 0.47),
        "HexaVideo" => u > -0.28 && u < 0.46 && q < (0.46 - u) * 0.6,
        "HexaView" => {
            let r = u.hypot(v);
            u * u + (q + 0.42).powi(2) < 0.72 * 0.72 && !(0.13..0.22).contains(&r)
        }
        // The nib of a pen.
        "HexaWrite" => {
            let nib = v > -0.3 && v < 0.54 && p < 0.29 * ((0.54 - v) / 0.6).min(1.0);
            let slit = p < 0.028 && v > 0.02 || u.hypot(v + 0.02) < 0.085;
            (nib && !slit) || (p < 0.22 && v > -0.52 && v < -0.37)
        }
        _ => false,
    }
}

/// The icon as red, green, blue and opacity. `scale` 1 fills the picture; phones that cut icons to
/// a shape need about 0.62. With `full`, the gradient covers everything behind the sign.
pub fn draw(app: &App, size: usize, scale: f32, full: bool) -> Vec<u8> {
    const N: usize = 4;
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (mut inside, mut white) = (0, 0);
            for i in 0..N * N {
                let at = |n: usize, k: usize| ((n * N + k) as f32 + 0.5) / (size * N) as f32 * 2.0 - 1.0;
                let (u, v) = (at(x, i % N) / scale, at(y, i / N) / scale);
                if full || (u.abs() < 0.866 * 0.98 && u.abs() * 0.5 + v.abs() * 0.866 < 0.866 * 0.98) {
                    inside += 1;
                    white += sign(app, u, v) as usize;
                }
            }
            let t = (x + y) as u32 * 100 / (2 * size as u32);
            let c = mix(app.from, app.to, t);
            let c = if inside == 0 { c } else { mix(c, [255; 3], (white * 100 / inside) as u32) };
            out.extend([c[0], c[1], c[2], (inside * 255 / (N * N)) as u8]);
        }
    }
    out
}

pub fn rgba(app: &App, size: usize) -> Vec<u8> {
    draw(app, size, 1.0, false)
}
