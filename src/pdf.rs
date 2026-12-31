//! Writes the pages as a PDF, with the same lines as on the screen.

use crate::fonts::Face;
use crate::layout::{Cache, Layout, PAD, Paper, layout};
use crate::model::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::Write;

fn pack(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    e.write_all(b).expect("memory does not fail");
    e.finish().expect("memory does not fail")
}
/// The parts of the file, each with its number.
struct File {
    out: Vec<u8>,
    at: Vec<usize>,
}
impl File {
    fn new() -> File {
        File { out: b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec(), at: vec![] }
    }
    /// Reserves a number.
    fn id(&mut self) -> usize {
        self.at.push(0);
        self.at.len()
    }
    fn put(&mut self, id: usize, dict: &str) {
        self.at[id - 1] = self.out.len();
        let _ = write!(self.out, "{id} 0 obj\n{dict}\nendobj\n");
    }
    fn stream(&mut self, id: usize, dict: &str, data: &[u8]) {
        self.at[id - 1] = self.out.len();
        let _ = write!(self.out, "{id} 0 obj\n<<{dict}/Length {}>>\nstream\n", data.len());
        self.out.extend_from_slice(data);
        self.out.extend_from_slice(b"\nendstream\nendobj\n");
    }
    fn packed(&mut self, id: usize, dict: &str, data: &[u8]) {
        self.stream(id, &format!("{dict}/Filter/FlateDecode"), &pack(data));
    }
    fn finish(mut self, root: usize, info: usize) -> Vec<u8> {
        let start = self.out.len();
        let n = self.at.len() + 1;
        let _ = write!(self.out, "xref\n0 {n}\n0000000000 65535 f \n");
        for a in &self.at {
            let _ = write!(self.out, "{a:010} 00000 n \n");
        }
        let _ = write!(self.out, "trailer\n<</Size {n}/Root {root} 0 R/Info {info} 0 R>>\nstartxref\n{start}\n%%EOF\n");
        self.out
    }
}
/// Text that is not shown on a page, such as names of chapters.
fn string(t: &str) -> String {
    let mut o = String::from("<FEFF");
    t.encode_utf16().for_each(|u| o += &format!("{u:04X}"));
    o + ">"
}
fn color(c: Rgb) -> String {
    format!("{:.3} {:.3} {:.3}", c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0)
}

/// Letters that were used, by font.
type Used = BTreeMap<u8, BTreeMap<u16, char>>;
fn glyphs(used: &mut Used, f: Face, t: &str) -> String {
    let mut o = String::new();
    for c in t.chars() {
        let g = f.glyph(c).map_or(0, |g| g.0);
        used.entry(f.0).or_default().entry(g).or_insert(c);
        let _ = write!(o, "{g:04X}");
    }
    o
}

/// Letters that the fonts do not have. They become empty boxes in a PDF.
pub fn missing(d: &Document) -> BTreeSet<char> {
    let f = Face::new("Arial", false, false);
    d.paras.iter().flat_map(|p| p.runs.iter()).flat_map(|r| r.text.chars().chain(r.style.note.iter().flat_map(|n| n.chars()))).filter(|c| *c != NOTE && !c.is_control() && !matches!(*c as u32, 0x200b..=0x200f | 0xfe00..=0xfe0f) && f.glyph(*c).is_none()).collect()
}

pub fn write(d: &Document, title: &str) -> Vec<u8> {
    let l = layout(d, Paper::Pages, &mut Cache::default());
    let mut f = File::new();
    let (root, pages, info, res) = (f.id(), f.id(), f.id(), f.id());
    let mut used = Used::new();
    let mut pics: HashMap<u64, usize> = HashMap::new();
    let mut kids = vec![];
    let mut heads = vec![];
    for n in 0..l.pages {
        let (page, body) = (f.id(), f.id());
        kids.push(page);
        let mut links = vec![];
        let c = content(d, &l, n, &mut used, &mut pics, &mut f, &mut links);
        for r in l.rows.iter().filter(|r| r.page == n && r.line == 0) {
            if let Some(v) = d.paras[r.para].kind.level() && !d.paras[r.para].is_empty() {
                heads.push((v, d.paras[r.para].title(), page, d.page.h - r.y));
            }
        }
        f.packed(body, "", c.as_bytes());
        let notes: String = links.iter().map(|(x, y, w, h, to): &(f32, f32, f32, f32, String)| format!("<</Type/Annot/Subtype/Link/Border[0 0 0]/Rect[{x:.2} {:.2} {:.2} {:.2}]/A<</S/URI/URI({})>>>>", y, x + w, y + h, uri(to))).collect();
        f.put(page, &format!("<</Type/Page/Parent {pages} 0 R/MediaBox[0 0 {:.2} {:.2}]/Resources {res} 0 R/Contents {body} 0 R/Annots[{notes}]>>", d.page.w, d.page.h));
    }
    let mut fonts = String::new();
    for (face, all) in &used {
        let id = font(&mut f, Face(*face), all);
        let _ = write!(fonts, "/F{face} {id} 0 R");
    }
    let images: String = pics.iter().map(|(id, n)| format!("/P{id} {n} 0 R")).collect();
    f.put(res, &format!("<</Font<<{fonts}>>/XObject<<{images}>>>>"));
    f.put(pages, &format!("<</Type/Pages/Count {}/Kids[{}]>>", kids.len(), kids.iter().map(|k| format!("{k} 0 R ")).collect::<String>()));
    let marks = outline(&mut f, &heads);
    f.put(root, &format!("<</Type/Catalog/Pages {pages} 0 R{}>>", marks.map_or(String::new(), |m| format!("/Outlines {m} 0 R/PageMode/UseOutlines"))));
    f.put(info, &format!("<</Title {}/Creator {}>>", string(title), string("HexaWrite")));
    f.finish(root, info)
}
fn uri(t: &str) -> String {
    t.bytes().map(|b| match b {
        b'(' | b')' | b'\\' => format!("%{b:02X}"),
        0x21..=0x7e => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

fn content(d: &Document, l: &Layout, n: usize, used: &mut Used, pics: &mut HashMap<u64, usize>, f: &mut File, links: &mut Vec<(f32, f32, f32, f32, String)>) -> String {
    let h = d.page.h;
    let mut o = String::new();
    let rect = |o: &mut String, x: f32, y: f32, w: f32, t: f32, c: Rgb| *o += &format!("{} rg {x:.2} {:.2} {w:.2} {t:.2} re f\n", color(c), h - y - t);
    for c in l.cells.iter().filter(|c| c.page == n) {
        if c.cell.row == 0 && d.tables[&c.cell.table].head {
            rect(&mut o, c.x, c.y, c.w, c.h, HEAD_FILL);
        }
        let _ = writeln!(o, "{} RG 0.5 w {:.2} {:.2} {:.2} {:.2} re S", color(GRID), c.x, h - c.y - c.h, c.w, c.h);
    }
    let mut text = |o: &mut String, face: Face, size: f32, c: Rgb, x: f32, y: f32, t: &str| {
        let g = glyphs(used, face, t);
        let _ = writeln!(o, "BT {} rg /F{} {size:.2} Tf {x:.3} {:.3} Td <{g}> Tj ET", color(c), face.0, h - y);
    };
    let from = l.rows.partition_point(|r| r.page < n);
    let to = l.rows.partition_point(|r| r.page <= n);
    // Behind the letters.
    for r in &l.rows[from..to] {
        let (p, line) = (&d.paras[r.para], l.line(r));
        if let Some((x, y, w, t)) = back(d, l, r.para, r.line) {
            rect(&mut o, r.x + x, r.y + y, w, t, CODE_FILL);
        }
        if p.kind == Kind::Quote {
            rect(&mut o, r.x + l.blocks[r.para].indent - 10.0, r.y, 2.0, line.h, GRID);
        }
        for (a, z, y, t, m) in marks(p, &l.blocks[r.para], line) {
            rect(&mut o, r.x + a, r.y + y, z - a, t, m);
        }
    }
    for r in &l.rows[from..to] {
        let (p, b, line) = (&d.paras[r.para], &l.blocks[r.para], l.line(r));
        let base = r.y + line.base;
        if let Some((x, w, t)) = b.picture {
            let id = p.picture.unwrap().id;
            let _ = match pics.get(&id).copied().or_else(|| picture(f, &d.pictures[&id])) {
                Some(num) => {
                    pics.insert(id, num);
                    writeln!(o, "q {w:.2} 0 0 {t:.2} {:.2} {:.2} cm /P{id} Do Q", r.x + x, h - r.y - t)
                }
                None => Ok(()),
            };
            continue;
        }
        if r.line == 0 && let Some((t, x)) = &b.marker {
            let k = b.looks[0];
            text(&mut o, Face::new(&d.font, false, false), k.size, k.color, r.x + x, base, t);
        }
        for q in &line.pieces {
            let (k, s) = (b.looks[q.run], &p.runs[q.run].style);
            let y = base - rise(k.size, s.raise);
            text(&mut o, k.face, k.size, k.color, r.x + q.x, y, &q.text);
        }
        for (a, z, y, c) in strokes(p, b, line) {
            rect(&mut o, r.x + a, r.y + y, z - a, 0.7, c);
        }
        for (a, z, i) in stretches(p, line, |s| s.link.is_some()) {
            links.push((r.x + a, h - r.y - line.h, z - a, line.h, p.runs[i].style.link.clone().unwrap()));
        }
    }
    for r in l.rules.iter().filter(|r| r.0 == n) {
        rect(&mut o, r.1, r.2, NOTE_RULE, 0.5, GRID);
    }
    for t in l.feet.iter().filter(|t| t.page == n) {
        let (p, b) = &l.notes[t.note];
        let line = &b.lines[t.line];
        for q in &line.pieces {
            let k = b.looks[q.run];
            text(&mut o, k.face, k.size, k.color, t.x + q.x, t.y + line.base - rise(k.size, p.runs[q.run].style.raise), &q.text);
        }
    }
    for (t, y) in edges(d, n) {
        let face = Face::new(&d.font, false, false);
        let w: f32 = t.chars().map(|c| face.width(c) * EDGE_SIZE).sum();
        text(&mut o, face, EDGE_SIZE, [0x5C; 3], (d.page.w - w) / 2.0, y, &t);
    }
    o
}

// What the screen draws in the same way ---------------------------------------------

pub const GRID: Rgb = [0x9A; 3];
pub const HEAD_FILL: Rgb = [0xEE; 3];
pub const CODE_FILL: Rgb = [0xF2; 3];
/// How long the line above the footnotes is.
pub const NOTE_RULE: f32 = 120.0;
pub const EDGE_SIZE: f32 = 9.0;
/// How far raised letters stand above the line.
pub fn rise(size: f32, raise: i8) -> f32 {
    match raise {
        1 => size * 0.55,
        -1 => -size * 0.2,
        _ => 0.0,
    }
}
/// The text above and below each page, and where it stands.
pub fn edges(d: &Document, page: usize) -> Vec<(String, f32)> {
    let g = &d.page;
    let mut out = vec![];
    if !g.header.is_empty() {
        out.push((g.header.clone(), g.top * 0.5 + 3.0));
    }
    let foot = match (g.footer.is_empty(), g.numbers) {
        (false, true) => format!("{}  ·  {}", g.footer, page + 1),
        (true, true) => format!("{}", page + 1),
        _ => g.footer.clone(),
    };
    if !foot.is_empty() {
        out.push((foot, g.h - g.bottom * 0.5 + 3.0));
    }
    out
}
/// The grey behind code: a part of one line, which joins with those around it.
pub fn back(d: &Document, l: &Layout, para: usize, line: usize) -> Option<(f32, f32, f32, f32)> {
    let p = &d.paras[para];
    if p.kind != Kind::Code {
        return None;
    }
    let b = &l.blocks[para];
    let w = match p.cell {
        Some(c) => l.cells.iter().find(|x| x.cell == c).map_or(100.0, |x| x.w - 2.0 * PAD.0),
        None if l.h.is_finite() && l.w == d.page.w => d.page.w - d.page.left - d.page.right,
        None => l.w - 28.0,
    };
    let x = (b.indent - 8.0).max(0.0);
    Some((x, -0.3, w - x, b.lines[line].h + 0.6))
}
/// Neighbouring letters of a line whose style fits, with their first run.
pub fn stretches(p: &Para, l: &crate::layout::Line, f: impl Fn(&Style) -> bool) -> Vec<(f32, f32, usize)> {
    let mut out = vec![];
    let mut at = 0;
    // Spaces that hang out at the end have no line under them.
    let ink = l.pieces.last().map_or(l.from, |p| p.from + p.len);
    for (i, r) in p.runs.iter().enumerate() {
        let n = r.text.chars().count();
        let (a, z) = (at.max(l.from), (at + n).min(ink));
        at += n;
        if a < z && f(&r.style) {
            out.push((l.xs[a - l.from], l.xs[z - l.from], i));
        }
    }
    out
}
/// Marked letters: left, right, top, height, colour.
pub fn marks(p: &Para, b: &crate::layout::Block, l: &crate::layout::Line) -> Vec<(f32, f32, f32, f32, Rgb)> {
    stretches(p, l, |s| s.mark.is_some()).into_iter().map(|(a, z, i)| {
        let k = b.looks[i];
        let (up, down) = k.face.height();
        (a, z, l.base - up * k.size - rise(k.size, p.runs[i].style.raise), (up + down) * k.size, p.runs[i].style.mark.unwrap())
    }).collect()
}
/// Lines under and through letters: left, right, top, colour.
pub fn strokes(p: &Para, b: &crate::layout::Block, l: &crate::layout::Line) -> Vec<(f32, f32, f32, Rgb)> {
    let mut out = vec![];
    for (a, z, i) in stretches(p, l, |s| s.underline || s.link.is_some()) {
        out.push((a, z, l.base + b.looks[i].size * 0.1, b.looks[i].color));
    }
    for (a, z, i) in stretches(p, l, |s| s.strike) {
        out.push((a, z, l.base - b.looks[i].size * 0.27 - rise(b.looks[i].size, p.runs[i].style.raise), b.looks[i].color));
    }
    out
}

fn font(f: &mut File, face: Face, all: &BTreeMap<u16, char>) -> usize {
    let (id, cid, desc, file, map) = (f.id(), f.id(), f.id(), f.id(), f.id());
    let name = face.name();
    let w: String = all.keys().map(|g| format!("{g}[{:.0}]", face.glyph_width(*g) * 1000.0)).collect();
    f.put(id, &format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{cid} 0 R]/ToUnicode {map} 0 R>>"));
    f.put(cid, &format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {desc} 0 R/CIDToGIDMap/Identity/DW 600/W[{w}]>>"));
    let (up, down) = face.height();
    let italic = face.0 % 4 >= 2;
    let flags = 4 + if face.0 >= 8 { 1 } else { 0 } + if (4..8).contains(&face.0) { 2 } else { 0 } + if italic { 64 } else { 0 };
    f.put(desc, &format!("<</Type/FontDescriptor/FontName/{name}/Flags {flags}/FontBBox[-500 -300 1500 1000]/ItalicAngle {}/Ascent {:.0}/Descent {:.0}/CapHeight 700/StemV {}/FontFile2 {file} 0 R>>", if italic { -12 } else { 0 }, up * 1000.0, -down * 1000.0, if face.0 % 2 == 1 { 140 } else { 80 }));
    f.packed(file, &format!("/Length1 {}", face.file().len()), face.file());
    // So that text can be copied and searched.
    let mut m = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /U def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
    for part in all.iter().collect::<Vec<_>>().chunks(100) {
        let _ = writeln!(m, "{} beginbfchar", part.len());
        for (g, c) in part {
            let mut u = String::new();
            c.encode_utf16(&mut [0; 2]).iter().for_each(|x| u += &format!("{x:04X}"));
            let _ = writeln!(m, "<{g:04X}> <{u}>");
        }
        m += "endbfchar\n";
    }
    m += "endcmap CMapName currentdict /CMap defineresource pop end end";
    f.packed(map, "", m.as_bytes());
    id
}
fn picture(f: &mut File, p: &Picture) -> Option<usize> {
    let id = f.id();
    let dict = format!("/Type/XObject/Subtype/Image/Width {}/Height {}/BitsPerComponent 8", p.w, p.h);
    let jpeg = image::guess_format(&p.bytes).ok() == Some(image::ImageFormat::Jpeg);
    let img = p.decode();
    // Photos stay as they are.
    if jpeg && let Some(i) = &img && matches!(i.color(), image::ColorType::Rgb8 | image::ColorType::L8) && !p.bytes.windows(5).take(4000).any(|w| w == b"Adobe") {
        let space = if i.color() == image::ColorType::L8 { "Gray" } else { "RGB" };
        f.stream(id, &format!("{dict}/ColorSpace/Device{space}/Filter/DCTDecode"), &p.bytes);
        return Some(id);
    }
    let Some(img) = img.map(|i| i.to_rgba8()) else {
        f.put(id, "null");
        return None;
    };
    let mut more = String::new();
    if img.pixels().any(|p| p[3] < 255) {
        let mask = f.id();
        let a: Vec<u8> = img.pixels().map(|p| p[3]).collect();
        f.packed(mask, &format!("{dict}/ColorSpace/DeviceGray"), &a);
        more = format!("/SMask {mask} 0 R");
    }
    let rgb: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    f.packed(id, &format!("{dict}/ColorSpace/DeviceRGB{more}"), &rgb);
    Some(id)
}
/// Headings become the chapters that PDF programs list.
fn outline(f: &mut File, heads: &[(usize, String, usize, f32)]) -> Option<usize> {
    if heads.is_empty() {
        return None;
    }
    let root = f.id();
    let ids: Vec<usize> = heads.iter().map(|_| f.id()).collect();
    // The heading above each one.
    let mut open: Vec<usize> = vec![];
    let up: Vec<Option<usize>> = heads.iter().enumerate().map(|(i, h)| {
        open.retain(|o| heads[*o].0 < h.0);
        let u = open.last().copied();
        open.push(i);
        u
    }).collect();
    let kids = |of: Option<usize>| -> Vec<usize> { (0..heads.len()).filter(|i| up[*i] == of).collect() };
    let mut lists: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
    (0..heads.len()).for_each(|i| lists.entry(up[i]).or_default().push(i));
    for all in lists.values() {
        for (k, &i) in all.iter().enumerate() {
            let (_, t, page, y) = &heads[i];
            let mut s = format!("<</Title {}/Parent {} 0 R/Dest[{page} 0 R/XYZ 0 {:.1} 0]", string(t), up[i].map_or(root, |u| ids[u]), y + 6.0);
            if k > 0 {
                let _ = write!(s, "/Prev {} 0 R", ids[all[k - 1]]);
            }
            if let Some(n) = all.get(k + 1) {
                let _ = write!(s, "/Next {} 0 R", ids[*n]);
            }
            if let Some(c) = lists.get(&Some(i)) {
                let _ = write!(s, "/First {} 0 R/Last {} 0 R/Count {}", ids[c[0]], ids[c[c.len() - 1]], c.len());
            }
            f.put(ids[i], &(s + ">>"));
        }
    }
    let top = kids(None);
    f.put(root, &format!("<</Type/Outlines/First {} 0 R/Last {} 0 R/Count {}>>", ids[top[0]], ids[top[top.len() - 1]], heads.len()));
    Some(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Looks at the PDF with another program's eyes.
    #[test]
    fn pages_look_right() {
        let d = crate::docx::tests::sample();
        let b = write(&d, "Tést");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("sample.pdf"), &b).unwrap();
        std::fs::write(dir.join("sample.docx"), crate::docx::write(&d).unwrap()).unwrap();
        assert_eq!(draw(b, &dir.join("sample")), 2);
    }
    /// Draws the pages of a file into pictures.
    fn draw(b: Vec<u8>, to: &std::path::Path) -> usize {
        let pdf = hayro::hayro_syntax::Pdf::new(b).unwrap();
        let size = hayro::PixmapSettings { x_scale: 1.3, y_scale: 1.3, bg_color: hayro::vello_cpu::color::palette::css::WHITE };
        for (i, p) in pdf.pages().iter().enumerate() {
            let m = hayro::render(p, &hayro::RenderCache::new(), &Default::default(), &Default::default(), &size);
            let dark = m.data().iter().filter(|p| (p.r as u32 + p.g as u32 + p.b as u32) < 300).count();
            assert!(dark > 100, "page {i}: {dark}");
            std::fs::write(format!("{}{i}.png", to.display()), m.into_png().unwrap()).unwrap();
        }
        pdf.pages().len()
    }
    /// To compare with other programs: `HEXA_PDF=file.pdf cargo test draw_a_file -- --ignored`
    #[test]
    #[ignore]
    fn draw_a_file() {
        let p = std::env::var("HEXA_PDF").unwrap();
        println!("{} pages", draw(std::fs::read(&p).unwrap(), std::path::Path::new(&p.replace(".pdf", "-"))));
    }
    #[test]
    fn missing_letters_are_found() {
        let d = Document::from_text("Grüße, Привет, 漢 😀 → • “x”");
        assert_eq!(missing(&d).into_iter().collect::<String>(), "漢😀");
    }
}
