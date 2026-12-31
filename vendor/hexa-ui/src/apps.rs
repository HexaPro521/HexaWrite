//! What tells the apps apart: name, file type and colours. Uses no other crate, so that the icon
//! maker can share it.

pub type Rgb = [u8; 3];

#[derive(Debug, PartialEq)]
pub struct App {
    pub name: &'static str,
    /// The extension of the app's own files, without a dot. Empty for apps that have none.
    pub ext: &'static str,
    /// Extensions that earlier versions gave the same files. They can still be opened.
    pub old_ext: &'static [&'static str],
    /// The gradient, from its light end to its deep end.
    pub from: Rgb,
    pub to: Rgb,
    /// One colour out of the gradient that can be read as text, on dark and on light.
    pub on_dark: Rgb,
    pub on_light: Rgb,
}

const fn c(n: u32) -> Rgb {
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}
const fn app(name: &'static str, ext: &'static str, old_ext: &'static [&'static str], [from, to, on_dark, on_light]: [u32; 4]) -> App {
    App { name, ext, old_ext, from: c(from), to: c(to), on_dark: c(on_dark), on_light: c(on_light) }
}

pub const CAD: App = app("HexaCAD", "hexacad", &[], [0xB4D2F2, 0x35506E, 0x9CC5EE, 0x2F5D8A]);
/// Questions, answers and what they add up to.
pub const FORMS: App = app("HexaForms", "hexaforms", &[], [0xFFB4A2, 0xB4234A, 0xFF8FA3, 0xA61E42]);
pub const GAMES: App = app("HexaGames", "", &[], [0x67E8F9, 0xC026D3, 0xE879F9, 0xA21CAF]);
pub const GRID: App = app("HexaGrid", "hexagrid", &["hexa"], [0x9BDB2F, 0x15803D, 0x4ADE80, 0x15733A]);
/// Starts the others. Silver, so that their colours stand out.
pub const HUB: App = app("HexaHub", "", &[], [0xD4D4D8, 0x3F3F46, 0xD4D4D8, 0x52525B]);
/// E-mail, a calendar and contacts.
pub const MAIL: App = app("HexaMail", "", &[], [0xB6C2FF, 0x0F766E, 0xA5B4FC, 0x0F766E]);
/// Makes apps out of buttons, texts and a little code.
pub const MAKER: App = app("HexaMaker", "hexamaker", &[], [0x86EFAC, 0x3730A3, 0x86EFAC, 0x3730A3]);
pub const MUSIC: App = app("HexaMusic", "hexamusic", &["hexa"], [0xF98BC5, 0xBE185D, 0xF472B6, 0xB3165A]);
pub const NOTES: App = app("HexaNotes", "hexanotes", &[], [0xFAC02E, 0xB45309, 0xFBBF24, 0x8A5300]);
pub const PHOTO: App = app("HexaPhoto", "hexaphoto", &["hexa"], [0x4CCBF8, 0x0369A1, 0x38BDF8, 0x03619A]);
/// Edits PDF files.
pub const PDF: App = app("HexaPDF", "", &[], [0xF4E9EA, 0xB3123A, 0xFF9DAB, 0xB3123A]);
/// Games for several people, over a relay.
pub const PLAY: App = app("HexaPlay", "", &[], [0xFFC977, 0x7C2BD9, 0xFFB77A, 0x7C2BD9]);
/// Physics to play with.
pub const SIM: App = app("HexaSim", "hexasim", &[], [0xF5E663, 0x0E8A5F, 0xD9E45A, 0x4D6B0A]);
pub const SLIDES: App = app("HexaSlides", "hexaslides", &["hexa"], [0xFDA04B, 0xC81E1E, 0xFB8C4B, 0xB32D12]);
/// Many small helpers.
pub const TOOLS: App = app("HexaTools", "", &[], [0xFFD08A, 0x334155, 0xFFC46B, 0x7A4A0A]);
/// Live television from the internet.
pub const TV: App = app("HexaTV", "", &[], [0xFF8A7A, 0x1E2A78, 0xFF9E8F, 0x3A3FA8]);
/// Edits plain text, which has its own file types.
pub const TYPES: App = app("HexaTypes", "", &[], [0x8F9BFF, 0x3B2FC0, 0x9AA5FF, 0x4338CA]);
pub const VIDEO: App = app("HexaVideo", "hexavideo", &["hexv"], [0xD09BFF, 0x6B21A8, 0xC48BFD, 0x7A22C9]);
/// Only shows files.
pub const VIEW: App = app("HexaView", "", &[], [0x35D9C2, 0x0F5F6E, 0x2DD4BF, 0x0C6E66]);

/// Letters and reports.
pub const WRITE: App = app("HexaWrite", "hexawrite", &[], [0xF2D3B3, 0x7A3E1D, 0xE8B48C, 0x7A3E1D]);

/// Not built from this look, but HexaHub shows it next to the others.
pub const AI: App = app("HexaAI", "", &[], [0x8FE3FF, 0x2446B8, 0x6AA8FF, 0x2446B8]);

pub const ALL: [&App; 20] = [&CAD, &FORMS, &GAMES, &GRID, &HUB, &MAIL, &MAKER, &MUSIC, &NOTES, &PDF, &PHOTO, &PLAY, &SIM, &SLIDES, &TOOLS, &TV, &TYPES, &VIDEO, &VIEW, &WRITE];

impl App {
    /// Whether an extension names the app's own kind of file, in its current or an earlier form.
    pub fn is_own(&self, ext: &str) -> bool {
        !self.ext.is_empty() && (ext.eq_ignore_ascii_case(self.ext) || self.old_ext.iter().any(|o| ext.eq_ignore_ascii_case(o)))
    }
}

/// `t` percent of the way from one colour to another.
pub const fn mix(a: Rgb, b: Rgb, t: u32) -> Rgb {
    const fn one(a: u8, b: u8, t: u32) -> u8 {
        ((a as u32 * (100 - t) + b as u32 * t + 50) / 100) as u8
    }
    [one(a[0], b[0], t), one(a[1], b[1], t), one(a[2], b[2], t)]
}
