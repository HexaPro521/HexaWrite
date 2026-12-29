//! Colours, and the small pictures on the buttons.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};
use hexa_ui::{Palette, WRITE};

pub fn get(ctx: &egui::Context) -> Palette {
    Palette::new(&WRITE, ctx.global_style().visuals.dark_mode)
}

pub fn on_mac() -> bool {
    #[cfg(target_arch = "wasm32")]
    return super::web::on_mac();
    #[cfg(not(target_arch = "wasm32"))]
    cfg!(target_os = "macos")
}
/// Shortcut names as this system writes them.
pub fn keys(t: &str) -> String {
    if on_mac() { t.replace("Ctrl", "Cmd") } else { t.into() }
}

/// Draws the sign of a button.
pub fn sign(p: &Painter, r: Rect, name: &str, c: Color32) {
    let s = Stroke::new(1.4, c);
    let k = r.width() / 16.0;
    let at = |x: f32, y: f32| -> Pos2 { pos2(r.left() + k * x, r.top() + k * y) };
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), s));
    };
    let rows = |all: &[(f32, f32, f32)]| all.iter().for_each(|(y, a, z)| line(&[(*a, *y), (*z, *y)]));
    match name {
        "Left" => rows(&[(3.0, 2.0, 14.0), (6.4, 2.0, 10.0), (9.8, 2.0, 14.0), (13.2, 2.0, 8.0)]),
        "Center" => rows(&[(3.0, 2.0, 14.0), (6.4, 4.0, 12.0), (9.8, 2.0, 14.0), (13.2, 5.0, 11.0)]),
        "Right" => rows(&[(3.0, 2.0, 14.0), (6.4, 6.0, 14.0), (9.8, 2.0, 14.0), (13.2, 8.0, 14.0)]),
        "Justify" => rows(&[(3.0, 2.0, 14.0), (6.4, 2.0, 14.0), (9.8, 2.0, 14.0), (13.2, 2.0, 14.0)]),
        "Bullets" => {
            rows(&[(3.6, 6.0, 14.5), (8.0, 6.0, 14.5), (12.4, 6.0, 14.5)]);
            [3.6, 8.0, 12.4].iter().for_each(|y| _ = p.circle_filled(at(2.6, *y), 1.5 * k, c));
        }
        "Numbers" => {
            rows(&[(3.6, 7.0, 14.5), (8.0, 7.0, 14.5), (12.4, 7.0, 14.5)]);
            line(&[(1.8, 2.6), (3.2, 1.6), (3.2, 6.4)]);
            line(&[(1.6, 9.8), (4.2, 9.8), (1.8, 14.2), (4.4, 14.2)]);
        }
        "Less" | "More" => {
            rows(&[(2.6, 2.0, 14.0), (13.4, 2.0, 14.0), (6.2, 8.0, 14.0), (9.8, 8.0, 14.0)]);
            if name == "More" { line(&[(2.0, 5.6), (4.8, 8.0), (2.0, 10.4)]) } else { line(&[(4.8, 5.6), (2.0, 8.0), (4.8, 10.4)]) }
        }
        "Spacing" => {
            rows(&[(3.0, 7.5, 14.5), (8.0, 7.5, 14.5), (13.0, 7.5, 14.5)]);
            line(&[(1.4, 4.6), (3.4, 2.4), (5.4, 4.6)]);
            line(&[(3.4, 2.4), (3.4, 13.6)]);
            line(&[(1.4, 11.4), (3.4, 13.6), (5.4, 11.4)]);
        }
        "Picture" => {
            line(&[(1.5, 2.8), (14.5, 2.8), (14.5, 13.2), (1.5, 13.2), (1.5, 2.8)]);
            line(&[(1.8, 12.0), (5.6, 7.4), (8.4, 10.6), (10.4, 8.6), (14.2, 12.4)]);
            p.circle_stroke(at(10.8, 5.8), 1.2 * k, s);
        }
        "Table" => {
            line(&[(1.5, 2.5), (14.5, 2.5), (14.5, 13.5), (1.5, 13.5), (1.5, 2.5)]);
            rows(&[(6.2, 1.5, 14.5), (9.8, 1.5, 14.5)]);
            line(&[(5.8, 2.5), (5.8, 13.5)]);
            line(&[(10.2, 2.5), (10.2, 13.5)]);
        }
        "Link" => {
            line(&[(6.6, 4.6), (4.0, 4.6), (1.6, 6.4), (1.6, 9.6), (4.0, 11.4), (6.6, 11.4)]);
            line(&[(9.4, 4.6), (12.0, 4.6), (14.4, 6.4), (14.4, 9.6), (12.0, 11.4), (9.4, 11.4)]);
            rows(&[(8.0, 5.0, 11.0)]);
        }
        "Break" => {
            line(&[(3.0, 1.5), (3.0, 5.5), (13.0, 5.5), (13.0, 1.5)]);
            line(&[(3.0, 14.5), (3.0, 10.5), (13.0, 10.5), (13.0, 14.5)]);
            rows(&[(8.0, 1.0, 4.0), (8.0, 6.5, 9.5), (8.0, 12.0, 15.0)]);
        }
        _ => {}
    }
}
