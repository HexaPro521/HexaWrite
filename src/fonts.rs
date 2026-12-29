//! The letters: three families that are as wide as Arial, Times New Roman and Courier New, so that pages of Word files
//! break where they should. Widths are read here, so that the screen and the PDF always agree.

use std::sync::OnceLock;
use ttf_parser::GlyphId;

/// Names in the list, and what stands in for them.
pub const FAMILIES: [&str; 3] = ["Arial", "Times New Roman", "Courier New"];
const NAMES: [&str; 3] = ["Arimo", "Tinos", "Cousine"];

/// One of the twelve files: the family, and its bold and italic forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Face(pub u8);
macro_rules! file {
    ($n:literal) => {
        include_bytes!(concat!("../assets/fonts/", $n, ".ttf"))
    };
}
static FILES: [&[u8]; 12] = [
    file!("Arimo-Regular"), file!("Arimo-Bold"), file!("Arimo-Italic"), file!("Arimo-BoldItalic"),
    file!("Tinos-Regular"), file!("Tinos-Bold"), file!("Tinos-Italic"), file!("Tinos-BoldItalic"),
    file!("Cousine-Regular"), file!("Cousine-Bold"), file!("Cousine-Italic"), file!("Cousine-BoldItalic"),
];
struct Metrics {
    face: ttf_parser::Face<'static>,
    /// Widths of the first letters, for speed.
    fast: Vec<f32>,
    up: f32,
    down: f32,
}

/// Which family stands in for a font.
pub fn family(name: &str) -> usize {
    let n = name.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| n.contains(w));
    if has(&["courier", "mono", "consol", "code", "cousine", "typewriter"]) {
        2
    } else if !n.contains("sans") && has(&["times", "serif", "georgia", "garamond", "cambria", "book", "palatino", "tinos", "roman", "minion", "caslon", "baskerville", "century", "constantia", "didot"]) {
        1
    } else {
        0
    }
}

impl Face {
    pub fn new(font: &str, bold: bool, italic: bool) -> Face {
        Face((family(font) * 4) as u8 + bold as u8 + 2 * italic as u8)
    }
    pub fn all() -> impl Iterator<Item = Face> {
        (0..12).map(Face)
    }
    pub fn file(self) -> &'static [u8] {
        FILES[self.0 as usize]
    }
    pub fn name(self) -> String {
        format!("{}-{}", NAMES[self.0 as usize / 4], ["Regular", "Bold", "Italic", "BoldItalic"][self.0 as usize % 4])
    }
    fn metrics(self) -> &'static Metrics {
        static ALL: [OnceLock<Metrics>; 12] = [const { OnceLock::new() }; 12];
        ALL[self.0 as usize].get_or_init(|| {
            let face = ttf_parser::Face::parse(self.file(), 0).expect("the font is part of the program");
            let em = face.units_per_em() as f32;
            let fast = (0..0x250u32).map(|c| char::from_u32(c).and_then(|c| face.glyph_index(c)).and_then(|g| face.glyph_hor_advance(g)).map_or(-1.0, |w| w as f32 / em)).collect();
            Metrics { fast, up: face.ascender() as f32 / em, down: -face.descender() as f32 / em, face }
        })
    }
    pub fn glyph(self, c: char) -> Option<GlyphId> {
        self.metrics().face.glyph_index(c)
    }
    /// Width of a letter, for a size of 1.
    pub fn width(self, c: char) -> f32 {
        let m = self.metrics();
        let w = match m.fast.get(c as usize) {
            Some(w) => *w,
            None => m.face.glyph_index(c).and_then(|g| m.face.glyph_hor_advance(g)).map_or(-1.0, |w| w as f32 / m.face.units_per_em() as f32),
        };
        // The system draws what these fonts do not have. Signs of East Asia and small pictures are wide.
        if w >= 0.0 { w } else if (c as u32) >= 0x1100 { 1.0 } else { 0.6 }
    }
    pub fn glyph_width(self, g: u16) -> f32 {
        let m = self.metrics();
        m.face.glyph_hor_advance(GlyphId(g)).unwrap_or(0) as f32 / m.face.units_per_em() as f32
    }
    /// Above and below the line that letters stand on.
    pub fn height(self) -> (f32, f32) {
        let m = self.metrics();
        (m.up, m.down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fonts_are_as_wide_as_their_models() {
        // Known widths of Arial, Times New Roman and Courier New.
        let w = |f, b, c| (Face::new(f, b, false).width(c) * 1000.0).round();
        assert_eq!([w("Arial", false, 'A'), w("Arial", true, 'a'), w("Calibri", false, ' ')], [667.0, 556.0, 278.0]);
        assert_eq!([w("Times New Roman", false, 'A'), w("Georgia", true, 'm')], [722.0, 833.0]);
        assert_eq!(w("Consolas", false, 'i'), 600.0);
        assert_eq!((family("MS Sans Serif"), family("Liberation Serif"), family("")), (0, 1, 0));
        for f in Face::all() {
            assert!(f.glyph('ß').is_some() && f.glyph('Ж').is_some() && f.glyph('€').is_some() && f.glyph('•').is_some(), "{}", f.name());
        }
    }
}
