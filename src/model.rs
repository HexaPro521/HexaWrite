//! A text: paragraphs in one long row. Cells of tables are paragraphs too, which know their table, row and column.
//! Lengths are in points, 72 to an inch.

use crate::fonts::Face;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub type Rgb = [u8; 3];

/// How letters look. None: as the kind of paragraph says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub strike: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// Like a marker pen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<Rgb>,
    /// 1: raised and small, -1: lowered.
    #[serde(skip_serializing_if = "none")]
    pub raise: i8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The text of a footnote. Its run is the one sign `NOTE`, which is shown as the number of the note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
/// Stands in the text where the number of a footnote is.
pub const NOTE: char = '\u{fffc}';
impl Style {
    /// For letters next to a footnote: like it, but not raised and not a note.
    pub fn beside(mut self) -> Style {
        if self.note.take().is_some() {
            self.raise = 0;
        }
        self
    }
}
fn none(n: &i8) -> bool {
    *n == 0
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub text: String,
    #[serde(default)]
    pub style: Style,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Text,
    Title,
    Subtitle,
    Head1,
    Head2,
    Head3,
    Quote,
    Code,
}
/// What a kind of paragraph gives its letters, and the room above and below.
pub struct Manner {
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: Rgb,
    pub before: f32,
    pub after: f32,
}
impl Kind {
    pub const ALL: [(Kind, &str); 8] = [
        (Kind::Text, "Text"),
        (Kind::Title, "Title"),
        (Kind::Subtitle, "Subtitle"),
        (Kind::Head1, "Heading 1"),
        (Kind::Head2, "Heading 2"),
        (Kind::Head3, "Heading 3"),
        (Kind::Quote, "Quote"),
        (Kind::Code, "Code"),
    ];
    pub fn name(self) -> &'static str {
        Kind::ALL.iter().find(|k| k.0 == self).unwrap().1
    }
    /// 1 to 3 for headings.
    pub fn level(self) -> Option<usize> {
        match self {
            Kind::Head1 => Some(1),
            Kind::Head2 => Some(2),
            Kind::Head3 => Some(3),
            _ => None,
        }
    }
    /// `size`: of plain text.
    pub fn manner(self, size: f32) -> Manner {
        let m = |k: f32, bold, italic, color, before, after| Manner { size: (size * k * 2.0).round() / 2.0, bold, italic, color, before, after };
        match self {
            Kind::Text => m(1.0, false, false, [0; 3], 0.0, 8.0),
            Kind::Title => m(2.4, true, false, [0; 3], 0.0, 6.0),
            Kind::Subtitle => m(1.3, false, false, [0x5C; 3], 0.0, 12.0),
            Kind::Head1 => m(1.65, true, false, [0; 3], 12.0, 6.0),
            Kind::Head2 => m(1.3, true, false, [0; 3], 8.0, 4.0),
            Kind::Head3 => m(1.1, true, false, [0; 3], 6.0, 4.0),
            Kind::Quote => m(1.0, false, true, [0x3C; 3], 2.0, 10.0),
            Kind::Code => m(0.9, false, false, [0; 3], 0.0, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum List {
    #[default]
    None,
    Bullet,
    Number,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cell {
    pub table: u64,
    pub row: u16,
    pub col: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    /// Its number in the document.
    pub id: u64,
    /// Its width. The height follows.
    pub w: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Para {
    /// Never empty: an empty paragraph has one empty run, which knows how typing will look.
    pub runs: Vec<Run>,
    pub kind: Kind,
    pub align: Align,
    pub list: List,
    /// How far it is moved in: 0 to 8.
    pub level: u8,
    /// Height of the lines, 1.15 for most texts.
    pub line: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<f32>,
    /// Starts on a new page.
    pub fresh: bool,
    /// Belongs to the table of contents. Its last tab leads with dots to the right edge.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub contents: bool,
    /// A picture instead of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<Shown>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<Cell>,
}
pub const LINE: f32 = 1.15;
impl Default for Para {
    fn default() -> Self {
        Para { runs: vec![Run::default()], kind: Kind::Text, align: Align::Left, list: List::None, level: 0, line: LINE, before: None, after: None, fresh: false, contents: false, picture: None, cell: None }
    }
}
impl Para {
    pub fn new(text: &str) -> Para {
        Para { runs: vec![Run { text: text.into(), style: Style::default() }], ..Default::default() }
    }
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
    /// Without the numbers of footnotes, for lists of headings.
    pub fn title(&self) -> String {
        self.text().replace(NOTE, "")
    }
    /// Its footnotes: the character, and the text.
    pub fn notes(&self) -> impl Iterator<Item = (usize, &str)> {
        let mut at = 0;
        self.runs.iter().filter_map(move |r| {
            let from = at;
            at += r.text.chars().count();
            Some((from, r.style.note.as_deref()?))
        })
    }
    /// In characters.
    pub fn len(&self) -> usize {
        self.runs.iter().map(|r| r.text.chars().count()).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|r| r.text.is_empty())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Table {
    /// Widths of the columns, as parts of the whole.
    pub cols: Vec<f32>,
    /// The first row is a heading.
    pub head: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub w: u32,
    pub h: u32,
}
impl Picture {
    pub fn read(bytes: Vec<u8>) -> Result<Picture, String> {
        let r = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
        let (w, h) = r.into_dimensions().map_err(|_| "This picture has a format that HexaWrite does not know, or it is damaged.".to_string())?;
        if w == 0 || h == 0 || w as u64 * h as u64 > 100_000_000 {
            return Err("This picture is too large.".into());
        }
        Ok(Picture { bytes, w, h })
    }
    pub fn decode(&self) -> Option<image::DynamicImage> {
        image::load_from_memory(&self.bytes).ok()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub w: f32,
    pub h: f32,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    pub header: String,
    pub footer: String,
    /// The number of each page at the bottom.
    pub numbers: bool,
}
pub const A4: (f32, f32) = (595.3, 841.9);
pub const LETTER: (f32, f32) = (612.0, 792.0);
pub const PAPERS: [(&str, (f32, f32)); 4] = [("A4", A4), ("Letter", LETTER), ("A5", (419.5, 595.3)), ("Legal", (612.0, 1008.0))];
impl Default for Page {
    fn default() -> Self {
        Page { w: A4.0, h: A4.1, left: 71.0, right: 71.0, top: 71.0, bottom: 71.0, header: String::new(), footer: String::new(), numbers: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    pub paras: Vec<Arc<Para>>,
    pub tables: BTreeMap<u64, Table>,
    /// Stored next to the text in the file.
    #[serde(skip)]
    pub pictures: BTreeMap<u64, Arc<Picture>>,
    pub page: Page,
    pub font: String,
    pub size: f32,
    pub next: u64,
}
impl Default for Document {
    fn default() -> Self {
        Document { paras: vec![Arc::new(Para::default())], tables: BTreeMap::new(), pictures: BTreeMap::new(), page: Page::default(), font: "Arial".into(), size: 11.0, next: 1 }
    }
}

/// How letters look in the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub face: Face,
    pub size: f32,
    pub color: Rgb,
}
pub const LINK: Rgb = [0x1B, 0x5F, 0xB4];

impl Document {
    pub fn look(&self, p: &Para, s: &Style) -> Look {
        let m = p.kind.manner(self.size);
        let head = p.cell.is_some_and(|c| c.row == 0 && self.tables.get(&c.table).is_some_and(|t| t.head));
        let font = if p.kind == Kind::Code && s.font.is_none() { "Courier New" } else { s.font.as_deref().unwrap_or(&self.font) };
        let size = s.size.unwrap_or(m.size);
        Look {
            face: Face::new(font, s.bold.unwrap_or(m.bold || head), s.italic.unwrap_or(m.italic)),
            size: if s.raise == 0 { size } else { size * 0.65 },
            color: s.color.unwrap_or(if s.link.is_some() { LINK } else { m.color }),
        }
    }
    pub fn from_text(t: &str) -> Document {
        let paras = t.replace("\r\n", "\n").replace('\r', "\n").trim_end_matches('\n').split('\n').map(|l| Arc::new(Para { after: Some(0.0), ..Para::new(&l.replace(|c: char| c == NOTE || c.is_control() && c != '\t' && c != '\u{b}', "")) })).collect();
        Document { paras, ..Default::default() }
    }
    pub fn plain(&self) -> String {
        self.plain_from(1)
    }
    /// All footnotes: paragraph, character, text.
    pub fn notes(&self) -> impl Iterator<Item = (usize, usize, &str)> {
        self.paras.iter().enumerate().flat_map(|(i, p)| p.notes().map(move |(ch, t)| (i, ch, t)))
    }
    /// `n`: the number of the first footnote, which stands in brackets.
    pub fn plain_from(&self, mut n: usize) -> String {
        let mut out = String::new();
        for (i, p) in self.paras.iter().enumerate() {
            if i > 0 {
                let q = &self.paras[i - 1];
                // Cells of a row stand next to each other.
                let side = matches!((q.cell, p.cell), (Some(a), Some(b)) if a.table == b.table && a.row == b.row && a.col != b.col);
                out.push(if side { '\t' } else { '\n' });
            }
            for c in p.text().chars() {
                match c {
                    '\u{b}' => out.push('\n'),
                    NOTE => {
                        out += &format!("[{n}]");
                        n += 1;
                    }
                    c => out.push(c),
                }
            }
        }
        out
    }
    pub fn words(&self) -> usize {
        self.paras.iter().map(|p| p.text().split_whitespace().filter(|w| w.contains(char::is_alphanumeric)).count()).sum()
    }
    /// The words that are used most, with how often. Short ones, which every text is full of, are left out.
    pub fn often(&self) -> Vec<(String, usize)> {
        let mut all: std::collections::HashMap<String, usize> = Default::default();
        for p in self.paras.iter().filter(|p| !p.contents) {
            for w in p.text().split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’' && c != '-') {
                let w = w.trim_matches(['\'', '’', '-']);
                if w.chars().count() >= 4 && !w.chars().all(|c| c.is_numeric()) {
                    *all.entry(w.to_lowercase()).or_default() += 1;
                }
            }
        }
        let mut all: Vec<_> = all.into_iter().filter(|w| w.1 > 1).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        all
    }
    /// Rows of a table.
    pub fn rows(&self, table: u64) -> usize {
        self.paras.iter().filter_map(|p| p.cell).filter(|c| c.table == table).map(|c| c.row as usize + 1).max().unwrap_or(0)
    }
    /// Whether two paragraphs are in the same cell, or both in none.
    pub fn together(&self, a: usize, b: usize) -> bool {
        self.paras[a].cell == self.paras[b].cell
    }
    /// Makes sure of what the rest of the program relies on: runs, complete tables, and a paragraph after each table.
    pub fn fix(&mut self) {
        for p in &mut self.paras {
            if p.runs.is_empty() {
                Arc::make_mut(p).runs.push(Run::default());
            }
            // The sign and the note belong together.
            if p.runs.iter().any(|r| if r.style.note.is_some() { !r.text.chars().eq([NOTE]) } else { r.text.contains(NOTE) }) {
                for r in &mut Arc::make_mut(p).runs {
                    if r.style.note.is_some() && r.text.starts_with(NOTE) {
                        r.text = NOTE.into();
                    } else {
                        r.text = r.text.replace(NOTE, "");
                        r.style = std::mem::take(&mut r.style).beside();
                    }
                }
                crate::edit::tidy(Arc::make_mut(p));
            }
            if p.picture.is_some_and(|s| !self.pictures.contains_key(&s.id)) {
                Arc::make_mut(p).picture = None;
            }
        }
        // Each table is one block in the order of its cells.
        let mut out: Vec<Arc<Para>> = Vec::with_capacity(self.paras.len() + 1);
        let mut done = std::collections::BTreeSet::new();
        let mut i = 0;
        while i < self.paras.len() {
            let Some(c) = self.paras[i].cell else {
                out.push(self.paras[i].clone());
                i += 1;
                continue;
            };
            let from = i;
            while i < self.paras.len() && self.paras[i].cell.is_some_and(|d| d.table == c.table) {
                i += 1;
            }
            let cols = self.tables.get(&c.table).map_or(0, |t| t.cols.len());
            if cols == 0 || !done.insert(c.table) {
                // What is left of a table that is gone.
                out.extend(self.paras[from..i].iter().map(|p| Arc::new(Para { cell: None, ..(**p).clone() })));
                continue;
            }
            let own = &self.paras[from..i];
            let rows = own.iter().map(|p| p.cell.unwrap().row).max().unwrap() as usize + 1;
            let mut cells: Vec<Vec<Arc<Para>>> = vec![vec![]; rows * cols];
            for p in own {
                let d = p.cell.unwrap();
                cells[d.row as usize * cols + (d.col as usize).min(cols - 1)].push(p.clone());
            }
            for (n, mut cell) in cells.into_iter().enumerate() {
                let at = Cell { table: c.table, row: (n / cols) as u16, col: (n % cols) as u16 };
                if cell.is_empty() {
                    cell.push(Arc::new(Para { cell: Some(at), ..Default::default() }));
                }
                for p in &mut cell {
                    if p.cell != Some(at) {
                        Arc::make_mut(p).cell = Some(at);
                    }
                }
                out.extend(cell);
            }
            // Two tables would stick together, and nothing could be written at the end.
            if self.paras.get(i).is_none_or(|p| p.cell.is_some()) {
                out.push(Arc::new(Para::default()));
            }
        }
        if out.is_empty() {
            out.push(Arc::new(Para::default()));
        }
        self.paras = out;
        self.tables.retain(|t, _| done.contains(t));
        let used: std::collections::BTreeSet<u64> = self.paras.iter().filter_map(|p| p.picture).map(|s| s.id).collect();
        self.pictures.retain(|p, _| used.contains(p));
        self.next = self.next.max(self.tables.keys().chain(self.pictures.keys()).max().map_or(1, |m| m + 1));
    }
    /// Checks a file. Broken ones could stop the program.
    pub fn check(&mut self) -> Result<(), String> {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && v >= lo && v <= hi;
        let g = &self.page;
        let page = ok(g.w, 100.0, 5000.0) && ok(g.h, 100.0, 5000.0) && [g.left, g.right, g.top, g.bottom].iter().all(|m| ok(*m, 0.0, 2000.0)) && g.w - g.left - g.right >= 36.0 && g.h - g.top - g.bottom >= 36.0;
        let paras = self.paras.iter().all(|p| {
            ok(p.line, 0.5, 10.0)
                && p.level <= 8
                && [p.before, p.after].iter().flatten().all(|v| ok(*v, 0.0, 1000.0))
                && p.picture.is_none_or(|s| ok(s.w, 1.0, 5000.0))
                && p.cell.is_none_or(|c| c.row < 5000 && c.col < 64)
                && p.runs.iter().all(|r| r.style.size.is_none_or(|s| ok(s, 1.0, 400.0)) && !r.text.contains('\n'))
        });
        let tables = self.tables.values().all(|t| t.cols.len() <= 64 && t.cols.iter().all(|c| ok(*c, 0.001, 10000.0)));
        if !page || !paras || !tables || !ok(self.size, 4.0, 100.0) || self.paras.len() > 1_000_000 {
            return Err("The file is damaged.".into());
        }
        self.fix();
        Ok(())
    }
}
