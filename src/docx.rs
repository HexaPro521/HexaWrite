//! Word files (`.docx`): writes everything a text can have here, and reads what can be shown here.

use crate::fonts;
use crate::model::*;
use roxmltree::{Document as Xml, Node, ParsingOptions};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;
use zip::write::SimpleFileOptions;

type Res<T> = Result<T, String>;
const MAX: u64 = 300 << 20;

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o += "&amp;",
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '"' => o += "&quot;",
            c if c.is_control() && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}
fn hex(c: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
/// Points to twentieths of a point.
fn tw(v: f32) -> i32 {
    (v * 20.0).round() as i32
}
const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture""#;
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn style_id(k: Kind) -> &'static str {
    match k {
        Kind::Text => "Normal",
        Kind::Title => "Title",
        Kind::Subtitle => "Subtitle",
        Kind::Head1 => "Heading1",
        Kind::Head2 => "Heading2",
        Kind::Head3 => "Heading3",
        Kind::Quote => "Quote",
        Kind::Code => "HexaCode",
    }
}
fn style_name(k: Kind) -> &'static str {
    match k {
        Kind::Text => "Normal",
        Kind::Title => "Title",
        Kind::Subtitle => "Subtitle",
        Kind::Head1 => "heading 1",
        Kind::Head2 => "heading 2",
        Kind::Head3 => "heading 3",
        Kind::Quote => "Quote",
        Kind::Code => "Code",
    }
}

fn styles(d: &Document) -> String {
    let font = |f: &str| format!(r#"<w:rFonts w:ascii="{0}" w:hAnsi="{0}" w:eastAsia="{0}" w:cs="{0}"/>"#, esc(f));
    let mut s = format!(r#"{HEAD}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr>{}<w:sz w:val="{1}"/><w:szCs w:val="{1}"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>"#, font(&d.font), (d.size * 2.0).round());
    for (k, _) in Kind::ALL {
        let m = k.manner(d.size);
        let first = if k == Kind::Text { r#" w:default="1""# } else { "" };
        let _ = write!(s, r#"<w:style w:type="paragraph"{first} w:styleId="{}"><w:name w:val="{}"/>"#, style_id(k), style_name(k));
        if k != Kind::Text {
            s += r#"<w:basedOn w:val="Normal"/>"#;
            if !matches!(k, Kind::Quote | Kind::Code) {
                s += r#"<w:next w:val="Normal"/>"#;
            }
        }
        s += "<w:qFormat/><w:pPr>";
        if k.level().is_some() {
            s += "<w:keepNext/>";
        }
        s += match k {
            Kind::Quote => r#"<w:pBdr><w:left w:val="single" w:sz="12" w:space="8" w:color="9A9A9A"/></w:pBdr>"#,
            Kind::Code => r#"<w:shd w:val="clear" w:color="auto" w:fill="F2F2F2"/>"#,
            _ => "",
        };
        let _ = write!(s, r#"<w:spacing w:before="{}" w:after="{}" w:line="276" w:lineRule="auto"/>"#, tw(m.before), tw(m.after));
        s += match k {
            Kind::Quote => r#"<w:ind w:left="360" w:right="360"/>"#,
            Kind::Code => r#"<w:ind w:left="160"/>"#,
            _ => "",
        };
        if let Some(l) = k.level() {
            let _ = write!(s, r#"<w:outlineLvl w:val="{}"/>"#, l - 1);
        }
        s += "</w:pPr><w:rPr>";
        if k == Kind::Code {
            s += &font("Courier New");
        }
        s += if m.bold { "<w:b/><w:bCs/>" } else { "" };
        s += if m.italic { "<w:i/><w:iCs/>" } else { "" };
        if m.color != [0; 3] {
            let _ = write!(s, r#"<w:color w:val="{}"/>"#, hex(m.color));
        }
        let _ = write!(s, r#"<w:sz w:val="{0}"/><w:szCs w:val="{0}"/></w:rPr></w:style>"#, (m.size * 2.0).round());
    }
    s + r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#
}

struct Out {
    rels: Vec<(String, String, bool)>,
    pics: HashMap<u64, usize>,
    drawn: usize,
    /// How often numbering started anew.
    numbers: usize,
    notes: Vec<String>,
}

fn run_props(s: &Style, link: bool) -> String {
    let mut o = String::new();
    if let Some(f) = &s.font {
        let _ = write!(o, r#"<w:rFonts w:ascii="{0}" w:hAnsi="{0}" w:eastAsia="{0}" w:cs="{0}"/>"#, esc(f));
    }
    let on = |t: &str, v: Option<bool>| match v {
        Some(true) => format!("<w:{t}/><w:{t}Cs/>"),
        Some(false) => format!(r#"<w:{t} w:val="0"/><w:{t}Cs w:val="0"/>"#),
        None => String::new(),
    };
    o += &on("b", s.bold);
    o += &on("i", s.italic);
    o += if s.strike { "<w:strike/>" } else { "" };
    if let Some(c) = s.color.or(link.then_some(LINK)) {
        let _ = write!(o, r#"<w:color w:val="{}"/>"#, hex(c));
    }
    if let Some(z) = s.size {
        let _ = write!(o, r#"<w:sz w:val="{0}"/><w:szCs w:val="{0}"/>"#, (z * 2.0).round());
    }
    o += if s.underline || link { r#"<w:u w:val="single"/>"# } else { "" };
    if let Some(c) = s.mark {
        let _ = write!(o, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex(c));
    }
    o += match s.raise {
        1 => r#"<w:vertAlign w:val="superscript"/>"#,
        -1 => r#"<w:vertAlign w:val="subscript"/>"#,
        _ => "",
    };
    if o.is_empty() { o } else { format!("<w:rPr>{o}</w:rPr>") }
}
fn letters(t: &str) -> String {
    let mut o = String::new();
    for (i, line) in t.split('\u{b}').enumerate() {
        o += if i > 0 { "<w:br/>" } else { "" };
        for (k, part) in line.split('\t').enumerate() {
            o += if k > 0 { "<w:tab/>" } else { "" };
            if !part.is_empty() {
                let _ = write!(o, r#"<w:t xml:space="preserve">{}</w:t>"#, esc(part));
            }
        }
    }
    o
}

impl Out {
    fn para(&mut self, d: &Document, i: usize) -> String {
        let p = &d.paras[i];
        let mut o = String::from("<w:p><w:pPr>");
        if p.kind != Kind::Text {
            let _ = write!(o, r#"<w:pStyle w:val="{}"/>"#, style_id(p.kind));
        }
        o += if p.fresh { "<w:pageBreakBefore/>" } else { "" };
        if p.list != List::None {
            let before = i > 0 && d.paras[i - 1].list != List::None && d.together(i - 1, i);
            if p.list == List::Number && !before {
                self.numbers += 1;
            }
            // List 1 has the bullets, the others numbers.
            let id = if p.list == List::Bullet { 1 } else { self.numbers.max(1) + 1 };
            let _ = write!(o, r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{id}"/></w:numPr>"#, p.level);
        }
        if p.contents {
            let _ = write!(o, r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="{}"/></w:tabs>"#, tw(d.page.w - d.page.left - d.page.right));
        }
        let m = p.kind.manner(d.size);
        let close = p.list != List::None && p.after.is_none() && d.paras.get(i + 1).is_some_and(|n| n.list != List::None);
        let after = if close { 2.0 } else { p.after.unwrap_or(m.after) };
        if p.line != LINE || p.before.is_some() || after != m.after {
            let _ = write!(o, r#"<w:spacing w:before="{}" w:after="{}" w:line="{}" w:lineRule="auto"/>"#, tw(p.before.unwrap_or(m.before)), tw(after), (p.line * 240.0).round());
        }
        if p.level > 0 && p.list == List::None {
            let _ = write!(o, r#"<w:ind w:left="{}"/>"#, tw(p.level as f32 * crate::layout::STEP + match p.kind {
                Kind::Quote => 18.0,
                Kind::Code => 8.0,
                _ => 0.0,
            }));
        }
        o += match p.align {
            Align::Left => "",
            Align::Center => r#"<w:jc w:val="center"/>"#,
            Align::Right => r#"<w:jc w:val="right"/>"#,
            Align::Justify => r#"<w:jc w:val="both"/>"#,
        };
        o += "</w:pPr>";
        o = o.replace("<w:pPr></w:pPr>", "");
        if let Some((s, pic)) = p.picture.and_then(|s| Some((s, d.pictures.get(&s.id)?))) {
            o += &self.picture(s, pic);
        }
        let head = p.cell.is_some_and(|c| c.row == 0 && d.tables.get(&c.table).is_some_and(|t| t.head));
        for r in p.runs.iter().filter(|r| !r.text.is_empty()) {
            let mut style = r.style.clone();
            if head && style.bold.is_none() {
                style.bold = Some(true);
            }
            if let Some(n) = &style.note {
                self.notes.push(n.replace('\n', "\u{b}"));
                let _ = write!(o, r#"<w:r>{}<w:footnoteReference w:id="{}"/></w:r>"#, run_props(&style, false), self.notes.len());
                continue;
            }
            let t = format!("<w:r>{}{}</w:r>", run_props(&style, r.style.link.is_some()), letters(&r.text));
            match &r.style.link {
                Some(l) => {
                    self.rels.push((format!("{REL}/hyperlink"), l.clone(), true));
                    let _ = write!(o, r#"<w:hyperlink r:id="rId{}">{t}</w:hyperlink>"#, self.rels.len());
                }
                None => o += &t,
            }
        }
        o + "</w:p>"
    }
    fn picture(&mut self, s: Shown, p: &Picture) -> String {
        let id = *self.pics.entry(s.id).or_insert_with(|| {
            self.rels.push((format!("{REL}/image"), format!("media/picture{}.{}", s.id, ending(&p.bytes)), false));
            self.rels.len()
        });
        self.drawn += 1;
        let (w, h) = ((s.w * 12700.0) as i64, (s.w * p.h as f32 / p.w as f32 * 12700.0) as i64);
        let n = self.drawn;
        format!(
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{n}" name="Picture {n}"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{n}" name="Picture {n}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId{id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        )
    }
}
fn ending(b: &[u8]) -> &'static str {
    match image::guess_format(b) {
        Ok(image::ImageFormat::Jpeg) => "jpeg",
        Ok(image::ImageFormat::Gif) => "gif",
        Ok(image::ImageFormat::Bmp) => "bmp",
        Ok(image::ImageFormat::WebP) => "webp",
        _ => "png",
    }
}

pub fn write(d: &Document) -> Res<Vec<u8>> {
    let mut out = Out { rels: vec![], pics: HashMap::new(), drawn: 0, numbers: 0, notes: vec![] };
    for t in ["styles", "numbering"] {
        out.rels.push((format!("{REL}/{t}"), format!("{t}.xml"), false));
    }
    let mut body = String::new();
    let g = &d.page;
    let width = g.w - g.left - g.right;
    let mut i = 0;
    while i < d.paras.len() {
        let Some(c) = d.paras[i].cell else {
            body += &out.para(d, i);
            i += 1;
            continue;
        };
        let t = &d.tables[&c.table];
        let sum: f32 = t.cols.iter().sum();
        let ws: Vec<i32> = t.cols.iter().map(|w| tw(w / sum * width)).collect();
        let line = |n: &str| format!(r#"<w:{n} w:val="single" w:sz="4" w:space="0" w:color="9A9A9A"/>"#);
        let _ = write!(body, r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblBorders>{}</w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="70" w:type="dxa"/><w:left w:w="100" w:type="dxa"/><w:bottom w:w="70" w:type="dxa"/><w:right w:w="100" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#, ws.iter().sum::<i32>(), ["top", "left", "bottom", "right", "insideH", "insideV"].map(line).concat());
        for w in &ws {
            let _ = write!(body, r#"<w:gridCol w:w="{w}"/>"#);
        }
        body += "</w:tblGrid>";
        let inside = |i: usize| d.paras.get(i).and_then(|p| p.cell).filter(|e| e.table == c.table);
        while let Some(row) = inside(i) {
            body += if row.row == 0 && t.head { "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>" } else { "<w:tr><w:trPr><w:cantSplit/></w:trPr>" };
            while let Some(cell) = inside(i).filter(|e| e.row == row.row) {
                let _ = write!(body, r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>{}</w:tcPr>"#, ws[cell.col as usize], if row.row == 0 && t.head { r#"<w:shd w:val="clear" w:color="auto" w:fill="EEEEEE"/>"# } else { "" });
                while inside(i) == Some(cell) {
                    body += &out.para(d, i);
                    i += 1;
                }
                body += "</w:tc>";
            }
            body += "</w:tr>";
        }
        body += "</w:tbl>";
    }
    let mut parts: Vec<(String, Vec<u8>)> = vec![];
    let mut sect = String::new();
    let small = r#"<w:rPr><w:color w:val="5C5C5C"/><w:sz w:val="18"/></w:rPr>"#;
    for (tag, root, text, number) in [("header", "hdr", &g.header, false), ("footer", "ftr", &g.footer, g.numbers)] {
        if text.is_empty() && !number {
            continue;
        }
        let mut p = String::from(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#);
        if !text.is_empty() {
            let _ = write!(p, "<w:r>{small}{}</w:r>", letters(&if number { format!("{text}  ·  ") } else { text.clone() }));
        }
        if number {
            let _ = write!(p, r#"<w:r>{small}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{small}<w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r>{small}<w:fldChar w:fldCharType="separate"/></w:r><w:r>{small}<w:t>1</w:t></w:r><w:r>{small}<w:fldChar w:fldCharType="end"/></w:r>"#);
        }
        parts.push((format!("word/{tag}1.xml"), format!("{HEAD}<w:{root} {NS}>{p}</w:p></w:{root}>").into_bytes()));
        out.rels.push((format!("{REL}/{tag}"), format!("{tag}1.xml"), false));
        let _ = write!(sect, r#"<w:{tag}Reference w:type="default" r:id="rId{}"/>"#, out.rels.len());
    }
    if !out.notes.is_empty() {
        let small = format!(r#"<w:sz w:val="{}"/>"#, (d.size * 0.85 * 2.0).round());
        let mut t = String::new();
        // Word wants these two in front: the lines above the notes.
        for (id, k) in [(-1, "separator"), (0, "continuationSeparator")] {
            let _ = write!(t, r#"<w:footnote w:type="{k}" w:id="{id}"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:{k}/></w:r></w:p></w:footnote>"#);
        }
        for (i, n) in out.notes.iter().enumerate() {
            let _ = write!(t, r#"<w:footnote w:id="{}"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:rPr>{small}<w:vertAlign w:val="superscript"/></w:rPr><w:footnoteRef/></w:r><w:r><w:rPr>{small}</w:rPr>{}</w:r></w:p></w:footnote>"#, i + 1, letters(&format!(" {n}")));
        }
        parts.push(("word/footnotes.xml".into(), format!("{HEAD}<w:footnotes {NS}>{t}</w:footnotes>").into_bytes()));
        out.rels.push((format!("{REL}/footnotes"), "footnotes.xml".into(), false));
    }
    let turned = if g.w > g.h { r#" w:orient="landscape""# } else { "" };
    let _ = write!(sect, r#"<w:pgSz w:w="{}" w:h="{}"{turned}/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/>"#, tw(g.w), tw(g.h), tw(g.top), tw(g.right), tw(g.bottom), tw(g.left), tw(g.top * 0.5), tw(g.bottom * 0.5));
    let doc = format!("{HEAD}<w:document {NS}><w:body>{body}<w:sectPr>{sect}</w:sectPr></w:body></w:document>");

    // One kind of list with bullets, one with numbers. Each list with numbers counts on its own.
    let level = |l: usize, fmt: &str, text: String| format!(r#"<w:lvl w:ilvl="{l}"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/><w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="{}"/></w:pPr></w:lvl>"#, tw(l as f32 * crate::layout::STEP + 22.0), tw(18.0));
    let bullets: String = (0..9).map(|l| level(l, "bullet", ["•", "◦", "▪"][l % 3].into())).collect();
    let numbers: String = (0..9).map(|l| level(l, ["decimal", "lowerLetter", "lowerRoman"][l % 3], format!("%{}.", l + 1))).collect();
    let mut num = format!(r#"{HEAD}<w:numbering {NS}><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/>{bullets}</w:abstractNum><w:abstractNum w:abstractNumId="1"><w:multiLevelType w:val="multilevel"/>{numbers}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#);
    for n in 0..out.numbers.max(1) {
        let _ = write!(num, r#"<w:num w:numId="{}"><w:abstractNumId w:val="1"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="1"/></w:lvlOverride></w:num>"#, n + 2);
    }
    num += "</w:numbering>";

    let mut types = format!(r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#);
    for e in ["png", "jpeg", "gif", "bmp", "webp"] {
        let _ = write!(types, r#"<Default Extension="{e}" ContentType="image/{e}"/>"#);
    }
    let kind = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let mut over = vec![("document".to_string(), "document.main"), ("styles".into(), "styles"), ("numbering".into(), "numbering")];
    for (p, _) in &parts {
        over.push((p[5..p.len() - 4].to_string(), if p.contains("header") { "header" } else if p.contains("footnotes") { "footnotes" } else { "footer" }));
    }
    for (p, k) in over {
        let _ = write!(types, r#"<Override PartName="/word/{p}.xml" ContentType="{kind}.{k}+xml"/>"#);
    }
    types += "</Types>";
    let rels = |l: &[(String, String, bool)]| {
        let mut o = format!(r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
        for (i, (t, to, out)) in l.iter().enumerate() {
            let _ = write!(o, r#"<Relationship Id="rId{}" Type="{t}" Target="{}"{}/>"#, i + 1, esc(to), if *out { r#" TargetMode="External""# } else { "" });
        }
        o + "</Relationships>"
    };
    parts.extend([
        ("[Content_Types].xml".into(), types.into_bytes()),
        ("_rels/.rels".into(), rels(&[(format!("{REL}/officeDocument"), "word/document.xml".into(), false)]).into_bytes()),
        ("word/document.xml".into(), doc.into_bytes()),
        ("word/_rels/document.xml.rels".into(), rels(&out.rels).into_bytes()),
        ("word/styles.xml".into(), styles(d).into_bytes()),
        ("word/numbering.xml".into(), num.into_bytes()),
    ]);
    for id in out.pics.keys() {
        let p = &d.pictures[id];
        parts.push((format!("word/media/picture{id}.{}", ending(&p.bytes)), p.bytes.clone()));
    }
    parts.sort_by_key(|p| (p.0 != "[Content_Types].xml", p.0.clone()));
    let run = || -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (name, b) in &parts {
            z.start_file(name.as_str(), SimpleFileOptions::default())?;
            z.write_all(b)?;
        }
        Ok(z.finish()?.into_inner())
    };
    run().map_err(|e| format!("The Word file could not be made: {e}"))
}

// Reading ------------------------------------------------------------------------

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;
fn part(z: &mut Zip, name: &str) -> Option<Vec<u8>> {
    let mut b = vec![];
    z.by_name(name).ok()?.take(MAX).read_to_end(&mut b).ok()?;
    Some(b)
}
fn text(z: &mut Zip, name: &str) -> Option<String> {
    let b = part(z, name)?;
    let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b);
    if b.starts_with(&[0xFF, 0xFE]) {
        return Some(String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()));
    }
    Some(String::from_utf8_lossy(b).into_owned())
}
fn xml(s: &str) -> Res<Xml<'_>> {
    Xml::parse_with_options(s, ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("This Word file is damaged: {e}"))
}
fn is(n: &Node, name: &str) -> bool {
    n.tag_name().name() == name
}
fn attr<'a>(n: &Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}
fn child<'a, 'i>(n: &Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| is(c, name))
}
fn val<'a>(n: &Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(n, name).and_then(|c| attr(&c, "val"))
}
/// Twentieths of a point.
fn dx(n: &Node, name: &str) -> Option<f32> {
    attr(n, name)?.parse::<f32>().ok().map(|v| v / 20.0)
}
fn switch(n: &Node, name: &str) -> Option<bool> {
    child(n, name).map(|c| !matches!(attr(&c, "val"), Some("0" | "false" | "off" | "none")))
}
fn rgb(s: &str) -> Option<Rgb> {
    let n = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn pen(name: &str) -> Option<Rgb> {
    Some(match name {
        "yellow" => [255, 255, 0],
        "green" => [0, 255, 0],
        "cyan" => [0, 255, 255],
        "magenta" => [255, 0, 255],
        "blue" => [0, 0, 255],
        "red" => [255, 0, 0],
        "darkBlue" => [0, 0, 128],
        "darkCyan" => [0, 128, 128],
        "darkGreen" => [0, 128, 0],
        "darkMagenta" => [128, 0, 128],
        "darkRed" => [128, 0, 0],
        "darkYellow" => [128, 128, 0],
        "darkGray" => [128, 128, 128],
        "lightGray" => [192, 192, 192],
        "black" => [0, 0, 0],
        _ => return None,
    })
}

/// What a style or a run says about letters.
#[derive(Clone, Default)]
struct Rp {
    bold: Option<bool>,
    italic: Option<bool>,
    under: Option<bool>,
    strike: Option<bool>,
    size: Option<f32>,
    font: Option<String>,
    color: Option<Option<Rgb>>,
    mark: Option<Option<Rgb>>,
    raise: Option<i8>,
    hidden: Option<bool>,
}
#[derive(Clone, Default)]
struct Pp {
    before: Option<f32>,
    after: Option<f32>,
    line: Option<f32>,
    left: Option<f32>,
    align: Option<Align>,
    num: Option<(String, u8)>,
    fresh: Option<bool>,
    /// A tab that leads with dots to the right, as contents have.
    dots: Option<bool>,
}
#[derive(Clone, Default)]
struct Named {
    name: String,
    base: Option<String>,
    r: Rp,
    p: Pp,
}
struct Reader {
    styles: HashMap<String, Named>,
    normal: Option<String>,
    rp: Rp,
    pp: Pp,
    /// List and level: whether it is numbered, and how far in.
    lists: HashMap<(String, u8), (bool, f32)>,
    /// Fonts of the theme: for headings and for the text.
    theme: [Option<String>; 2],
    rels: HashMap<String, String>,
    doc: Document,
    pics: HashMap<String, u64>,
    media: HashMap<String, Vec<u8>>,
    /// Texts of footnotes and endnotes, by kind and number.
    notes: HashMap<(bool, String), String>,
}

fn over(a: &mut Rp, b: &Rp) {
    macro_rules! take { ($($f:ident),*) => { $(if b.$f.is_some() { a.$f = b.$f.clone(); })* } }
    take!(bold, italic, under, strike, size, font, color, mark, raise, hidden);
}
fn over_p(a: &mut Pp, b: &Pp) {
    macro_rules! take { ($($f:ident),*) => { $(if b.$f.is_some() { a.$f = b.$f.clone(); })* } }
    take!(before, after, line, left, align, num, fresh, dots);
}

impl Reader {
    fn rpr(&self, n: Option<Node>) -> Rp {
        let Some(n) = n else { return Rp::default() };
        let font = child(&n, "rFonts").and_then(|f| {
            let theme = attr(&f, "asciiTheme").and_then(|t| self.theme[if t.starts_with("major") { 0 } else { 1 }].clone());
            theme.or_else(|| attr(&f, "ascii").or(attr(&f, "hAnsi")).map(str::to_string))
        });
        let shade = child(&n, "shd").and_then(|s| attr(&s, "fill")).map(|f| rgb(f).filter(|c| *c != [255; 3]));
        Rp {
            bold: switch(&n, "b"),
            italic: switch(&n, "i"),
            under: switch(&n, "u"),
            strike: switch(&n, "strike").or(switch(&n, "dstrike")),
            size: val(&n, "sz").and_then(|v| v.parse::<f32>().ok()).map(|v| (v / 2.0).clamp(1.0, 400.0)),
            font,
            color: val(&n, "color").map(rgb),
            mark: val(&n, "highlight").map(pen).or(shade),
            raise: val(&n, "vertAlign").map(|v| match v {
                "superscript" => 1,
                "subscript" => -1,
                _ => 0,
            }),
            hidden: switch(&n, "vanish"),
        }
    }
    fn ppr(&self, n: Option<Node>) -> Pp {
        let Some(n) = n else { return Pp::default() };
        let s = child(&n, "spacing");
        let auto = |k| s.and_then(|s| attr(&s, k)).is_some_and(|v| matches!(v, "1" | "true"));
        let line = s.and_then(|s| {
            let l = attr(&s, "line")?.parse::<f32>().ok()?;
            match attr(&s, "lineRule") {
                // Points instead of a share of the letters.
                Some("exact" | "atLeast") => Some(LINE),
                _ => Some((l / 240.0).clamp(0.5, 10.0)),
            }
        });
        let ind = child(&n, "ind");
        Pp {
            before: if auto("beforeAutospacing") { Some(14.0) } else { s.and_then(|s| dx(&s, "before")) },
            after: if auto("afterAutospacing") { Some(14.0) } else { s.and_then(|s| dx(&s, "after")) },
            line,
            left: ind.and_then(|i| dx(&i, "left").or(dx(&i, "start"))),
            align: val(&n, "jc").map(|v| match v {
                "center" => Align::Center,
                "right" | "end" => Align::Right,
                "both" | "distribute" => Align::Justify,
                _ => Align::Left,
            }),
            num: child(&n, "numPr").map(|p| (val(&p, "numId").unwrap_or("0").to_string(), val(&p, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0u8).min(8))),
            fresh: switch(&n, "pageBreakBefore"),
            dots: child(&n, "tabs").map(|t| t.children().any(|t| matches!(attr(&t, "val"), Some("right" | "end")) && attr(&t, "leader") == Some("dot"))),
        }
    }
    /// All that a style says, with the styles it is based on, and its kind.
    fn style(&self, id: Option<&str>) -> (Kind, Rp, Pp) {
        let (mut r, mut p, mut kind) = (self.rp.clone(), self.pp.clone(), Kind::Text);
        let mut chain = vec![];
        let mut id = id.or(self.normal.as_deref());
        while let Some(s) = id.and_then(|i| self.styles.get(i)) {
            chain.push(s);
            id = s.base.as_deref();
            if chain.len() > 20 {
                break;
            }
        }
        for s in chain.iter().rev() {
            over(&mut r, &s.r);
            over_p(&mut p, &s.p);
        }
        for s in chain {
            let k = match s.name.as_str() {
                "title" => Kind::Title,
                "subtitle" => Kind::Subtitle,
                "quote" | "intense quote" | "block text" => Kind::Quote,
                "code" | "html preformatted" | "macro text" => Kind::Code,
                n => match n.strip_prefix("heading ").and_then(|n| n.parse::<usize>().ok()) {
                    Some(1) => Kind::Head1,
                    Some(2) => Kind::Head2,
                    Some(_) => Kind::Head3,
                    None => continue,
                },
            };
            kind = k;
            break;
        }
        (kind, r, p)
    }
    fn blocks(&mut self, n: Node, cell: Option<Cell>, deep: usize) {
        if deep > 40 {
            return;
        }
        for c in n.children() {
            match c.tag_name().name() {
                "p" => self.para(c, cell),
                "tbl" if cell.is_none() => self.table(c, deep),
                // A table in a table: only its text.
                "tbl" => c.descendants().filter(|t| is(t, "tc")).for_each(|t| self.blocks(t, cell, deep + 1)),
                "sdt" | "sdtContent" | "customXml" | "ins" | "smartTag" => self.blocks(c, cell, deep + 1),
                _ => {}
            }
        }
    }
    fn table(&mut self, t: Node, deep: usize) {
        let rows: Vec<Node> = t.descendants().filter(|r| is(r, "tr") && r.ancestors().find(|a| is(a, "tbl")) == Some(t)).collect();
        let span = |c: &Node| child(c, "tcPr").and_then(|p| val(&p, "gridSpan")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 64);
        let cells = |r: &Node<'_, '_>| r.descendants().filter(|c| is(c, "tc") && c.ancestors().find(|a| is(a, "tr")) == Some(*r)).map(|c| c.id()).collect::<Vec<_>>();
        let xml = t.document();
        let mut cols: Vec<f32> = child(&t, "tblGrid").map(|g| g.children().filter(|c| is(c, "gridCol")).map(|c| dx(&c, "w").unwrap_or(50.0).clamp(4.0, 5000.0)).collect()).unwrap_or_default();
        let most = rows.iter().map(|r| cells(r).iter().map(|c| span(&xml.get_node(*c).unwrap())).sum::<usize>()).max().unwrap_or(0).min(64);
        cols.truncate(64);
        while cols.len() < most {
            cols.push(cols.last().copied().unwrap_or(50.0));
        }
        if most == 0 || rows.len() > 5000 {
            return;
        }
        let id = self.doc.next;
        self.doc.next += 1;
        let head = rows[0].children().find(|c| is(c, "trPr")).and_then(|p| switch(&p, "tblHeader")).unwrap_or(false);
        self.doc.tables.insert(id, Table { cols, head });
        for (r, row) in rows.iter().enumerate() {
            let mut col = 0;
            for c in cells(row) {
                let c = xml.get_node(c).unwrap();
                if col < 64 {
                    self.blocks(c, Some(Cell { table: id, row: r as u16, col: col as u16 }), deep + 1);
                }
                col += span(&c);
            }
        }
    }
    fn para(&mut self, n: Node, cell: Option<Cell>) {
        let pr = child(&n, "pPr");
        let (kind, base, mut pp) = self.style(pr.and_then(|p| val(&p, "pStyle")));
        over_p(&mut pp, &self.ppr(pr));
        let m = kind.manner(self.doc.size);
        let near = |a: f32, b: f32| (a - b).abs() < 0.3;
        let list = pp.num.as_ref().and_then(|(id, l)| self.lists.get(&(id.clone(), *l)).map(|x| (*x, *l)));
        let mut p = Para {
            kind,
            align: pp.align.unwrap_or_default(),
            line: pp.line.map_or(1.0, |l| if near(l * 10.0, LINE * 10.0) { LINE } else { l }),
            before: pp.before.map(|v| v.clamp(0.0, 1000.0)).or(Some(0.0)).filter(|v| !near(*v, m.before)),
            after: pp.after.map(|v| v.clamp(0.0, 1000.0)).or(Some(0.0)).filter(|v| !near(*v, m.after)),
            fresh: pp.fresh == Some(true) && cell.is_none(),
            contents: pp.dots == Some(true) && cell.is_none(),
            cell,
            ..Default::default()
        };
        match list {
            Some(((ordered, _), l)) => (p.list, p.level) = (if ordered { List::Number } else { List::Bullet }, l),
            None => {
                let own = match kind {
                    Kind::Quote => 18.0,
                    Kind::Code => 8.0,
                    _ => 0.0,
                };
                p.level = ((pp.left.unwrap_or(0.0) - own) / crate::layout::STEP).round().clamp(0.0, 8.0) as u8;
            }
        }
        // A picture ends the paragraph in front of it.
        let mut all = vec![Para { runs: vec![], ..p.clone() }];
        self.runs(n, &base, None, &mut all, 0);
        p.runs.clear();
        let some = all.len() > 1;
        for (i, mut q) in all.into_iter().enumerate() {
            if some && q.picture.is_none() && q.runs.iter().all(|r| r.text.trim().is_empty()) && i != 0 {
                continue;
            }
            if i > 0 {
                q.list = List::None;
            }
            if q.runs.is_empty() {
                let mut look = base.clone();
                over(&mut look, &self.rpr(pr.and_then(|p| child(&p, "rPr"))));
                q.runs.push(Run { text: String::new(), style: self.styled(&look, kind) });
            }
            crate::edit::tidy(&mut q);
            if some && i == 0 && q.picture.is_none() && q.is_empty() && !q.fresh {
                continue;
            }
            self.doc.paras.push(Arc::new(q));
        }
    }
    /// Only what differs from the kind of paragraph.
    fn styled(&self, r: &Rp, kind: Kind) -> Style {
        let m = kind.manner(self.doc.size);
        let family = |f: &str| fonts::family(f);
        let own = if kind == Kind::Code { "Courier New" } else { &self.doc.font };
        Style {
            bold: r.bold.or(Some(false)).filter(|b| *b != m.bold),
            italic: r.italic.or(Some(false)).filter(|b| *b != m.italic),
            underline: r.under == Some(true),
            strike: r.strike == Some(true),
            size: r.size.filter(|s| (s - m.size).abs() > 0.2),
            font: r.font.clone().filter(|f| f != own && !(family(f) == family(own) && kind == Kind::Code)),
            color: r.color.flatten().filter(|c| *c != m.color).or(if r.color == Some(None) || r.color.is_none() { (m.color != [0; 3]).then_some([0; 3]) } else { None }),
            mark: r.mark.flatten(),
            raise: r.raise.unwrap_or(0),
            link: None,
            note: None,
        }
    }
    fn runs(&mut self, n: Node, base: &Rp, link: Option<&str>, out: &mut Vec<Para>, deep: usize) {
        if deep > 40 {
            return;
        }
        let mut field = 0;
        for c in n.children() {
            match c.tag_name().name() {
                "r" => {
                    let mut look = base.clone();
                    let pr = child(&c, "rPr");
                    if let Some(s) = pr.and_then(|p| val(&p, "rStyle")).and_then(|s| self.styles.get(s)) {
                        over(&mut look, &s.r);
                    }
                    over(&mut look, &self.rpr(pr));
                    let kind = out[0].kind;
                    let mut style = self.styled(&look, kind);
                    if let Some(l) = link {
                        style.link = Some(l.into());
                        // Links have this look by themselves.
                        (style.underline, style.color) = (false, None);
                    }
                    let add = |out: &mut Vec<Para>, t: &str| {
                        if out.last().unwrap().picture.is_some() {
                            let next = Para { runs: vec![], picture: None, fresh: false, ..out.last().unwrap().clone() };
                            out.push(next);
                        }
                        out.last_mut().unwrap().runs.push(Run { text: t.into(), style: style.clone() });
                    };
                    if look.hidden == Some(true) {
                        continue;
                    }
                    for t in c.children() {
                        match t.tag_name().name() {
                            "fldChar" => match attr(&t, "fldCharType") {
                                Some("begin") => field = 1,
                                Some("separate" | "end") => field = 0,
                                _ => {}
                            },
                            _ if field == 1 => {}
                            "t" => add(out, &t.text().unwrap_or("").replace(['\n', '\r'], " ").replace(|c: char| c == NOTE || c.is_control() && c != '\t', "")),
                            "tab" => add(out, "\t"),
                            "noBreakHyphen" => add(out, "\u{2011}"),
                            "br" if attr(&t, "type") == Some("page") && out[0].cell.is_none() => {
                                let last = out.last().unwrap().clone();
                                out.push(Para { runs: vec![Run { text: String::new(), style: style.clone() }], picture: None, fresh: true, ..last });
                            }
                            "br" if attr(&t, "type") == Some("column") => {}
                            "br" | "cr" => add(out, "\u{b}"),
                            "sym" => {
                                if let Some(ch) = attr(&t, "char").and_then(|c| u32::from_str_radix(c, 16).ok()).map(|c| if (0xF000..0xF100).contains(&c) { 0x2022 } else { c }).and_then(char::from_u32) {
                                    add(out, &ch.to_string());
                                }
                            }
                            k @ ("footnoteReference" | "endnoteReference") => {
                                if let Some(n) = attr(&t, "id").and_then(|i| self.notes.get(&(k.starts_with('e'), i.to_string()))) {
                                    if out.last().unwrap().picture.is_some() {
                                        let next = Para { runs: vec![], picture: None, fresh: false, ..out.last().unwrap().clone() };
                                        out.push(next);
                                    }
                                    out.last_mut().unwrap().runs.push(Run { text: NOTE.into(), style: Style { note: Some(n.clone()), raise: 1, link: None, ..style.clone() } });
                                }
                            }
                            "drawing" | "pict" | "AlternateContent" | "object" => self.picture(t, out),
                            _ => {}
                        }
                    }
                }
                "hyperlink" => {
                    let to = attr(&c, "id").and_then(|i| self.rels.get(i)).cloned();
                    self.runs(c, base, to.as_deref().or(link), out, deep + 1);
                }
                "ins" | "smartTag" | "sdt" | "sdtContent" | "fldSimple" | "customXml" => self.runs(c, base, link, out, deep + 1),
                _ => {}
            }
        }
    }
    fn picture(&mut self, n: Node, out: &mut Vec<Para>) {
        for b in n.descendants() {
            let id = if is(&b, "blip") { attr(&b, "embed") } else if is(&b, "imagedata") { attr(&b, "id") } else { None };
            let Some(target) = id.and_then(|i| self.rels.get(i)).cloned() else { continue };
            let name = if let Some(t) = target.strip_prefix('/') { t.to_string() } else { format!("word/{}", target.trim_start_matches("./")) };
            let id = match self.pics.get(&name) {
                Some(id) => *id,
                None => {
                    let Some(p) = self.media.remove(&name).and_then(|b| Picture::read(b).ok()) else { continue };
                    let id = self.doc.next;
                    self.doc.next += 1;
                    self.doc.pictures.insert(id, Arc::new(p));
                    self.pics.insert(name, id);
                    id
                }
            };
            let extent = n.descendants().find(|e| is(e, "extent")).and_then(|e| attr(&e, "cx")).and_then(|v| v.parse::<f32>().ok()).map(|v| v / 12700.0);
            let w = extent.unwrap_or(self.doc.pictures[&id].w as f32 * 0.75).clamp(4.0, 3000.0);
            let last = out.last_mut().unwrap();
            if last.picture.is_none() && last.runs.iter().all(|r| r.text.trim().is_empty()) {
                last.runs.clear();
                last.picture = Some(Shown { id, w });
            } else {
                let next = Para { runs: vec![], picture: Some(Shown { id, w }), fresh: false, list: List::None, ..last.clone() };
                out.push(next);
            }
            // The same picture often comes twice, for old programs.
            return;
        }
    }
}

pub fn read(b: &[u8]) -> Res<Document> {
    let bad = "This is not a Word file, or it is damaged. Old .doc files have to be saved as .docx first.";
    let mut z = zip::ZipArchive::new(Cursor::new(b)).map_err(|_| bad.to_string())?;
    let body = text(&mut z, "word/document.xml").ok_or(bad)?;
    let mut r = Reader { styles: HashMap::new(), normal: None, rp: Rp::default(), pp: Pp::default(), lists: HashMap::new(), theme: [None, None], rels: HashMap::new(), doc: Document { paras: vec![], ..Default::default() }, pics: HashMap::new(), media: HashMap::new(), notes: HashMap::new() };
    if let Some(s) = text(&mut z, "word/theme/theme1.xml") && let Ok(d) = xml(&s) {
        for (i, k) in ["majorFont", "minorFont"].iter().enumerate() {
            r.theme[i] = d.descendants().find(|n| is(n, k)).and_then(|n| child(&n, "latin")).and_then(|l| attr(&l, "typeface")).filter(|t| !t.is_empty()).map(str::to_string);
        }
    }
    if let Some(s) = text(&mut z, "word/_rels/document.xml.rels") && let Ok(d) = xml(&s) {
        r.rels = d.descendants().filter(|n| is(n, "Relationship")).filter_map(|n| Some((attr(&n, "Id")?.to_string(), attr(&n, "Target")?.to_string()))).collect();
    }
    if let Some(s) = text(&mut z, "word/styles.xml") && let Ok(d) = xml(&s) {
        let root = d.root_element();
        if let Some(f) = child(&root, "docDefaults") {
            r.rp = r.rpr(child(&f, "rPrDefault").and_then(|n| child(&n, "rPr")));
            r.pp = r.ppr(child(&f, "pPrDefault").and_then(|n| child(&n, "pPr")));
        }
        for n in root.children().filter(|n| is(n, "style")) {
            let Some(id) = attr(&n, "styleId") else { continue };
            if attr(&n, "type") == Some("paragraph") && matches!(attr(&n, "default"), Some("1" | "true")) {
                r.normal = Some(id.into());
            }
            let s = Named { name: val(&n, "name").unwrap_or("").to_lowercase(), base: val(&n, "basedOn").map(str::to_string), r: r.rpr(child(&n, "rPr")), p: r.ppr(child(&n, "pPr")) };
            r.styles.insert(id.into(), s);
        }
    }
    let (_, plain, _) = r.style(None);
    r.doc.size = plain.size.unwrap_or(10.0).clamp(4.0, 100.0);
    r.doc.font = plain.font.unwrap_or("Times New Roman".into());
    if let Some(s) = text(&mut z, "word/numbering.xml") && let Ok(d) = xml(&s) {
        let root = d.root_element();
        let mut kinds: HashMap<String, Vec<(u8, bool, f32)>> = HashMap::new();
        for a in root.children().filter(|n| is(n, "abstractNum")) {
            let levels = a.children().filter(|n| is(n, "lvl")).map(|l| {
                let left = child(&l, "pPr").and_then(|p| child(&p, "ind")).and_then(|i| dx(&i, "left")).unwrap_or(0.0);
                (attr(&l, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0), !matches!(val(&l, "numFmt"), Some("bullet" | "none")), left)
            });
            kinds.insert(attr(&a, "abstractNumId").unwrap_or("").into(), levels.collect());
        }
        for n in root.children().filter(|n| is(n, "num")) {
            let id = attr(&n, "numId").unwrap_or("");
            for (l, o, x) in val(&n, "abstractNumId").and_then(|a| kinds.get(a)).into_iter().flatten() {
                r.lists.insert((id.into(), *l), (*o, *x));
            }
        }
    }
    let names: Vec<String> = z.file_names().flatten().filter(|n| n.starts_with("word/media/")).map(|n| n.into_owned()).collect();
    for n in names {
        if let Some(b) = part(&mut z, &n) {
            r.media.insert(n, b);
        }
    }
    for (end, name, tag) in [(false, "word/footnotes.xml", "footnote"), (true, "word/endnotes.xml", "endnote")] {
        let Some(s) = text(&mut z, name) else { continue };
        let Ok(x) = xml(&s) else { continue };
        for n in x.descendants().filter(|n| is(n, tag) && !matches!(attr(n, "type"), Some("separator" | "continuationSeparator" | "continuationNotice"))) {
            let line = |p: Node| p.descendants().filter_map(|t| match t.tag_name().name() {
                "t" => t.text().map(|t| t.replace(['\n', '\r'], " ").replace(|c: char| c.is_control() || c == NOTE, "")),
                "tab" if t.ancestors().all(|a| !is(&a, "tabs")) => Some(" ".into()),
                "br" | "cr" => Some("\n".into()),
                _ => None,
            }).collect::<String>();
            let all: Vec<String> = n.descendants().filter(|p| is(p, "p")).map(line).collect();
            let t = all.join("\n").trim().to_string();
            r.notes.insert((end, attr(&n, "id").unwrap_or("").into()), if t.is_empty() { "–".into() } else { t });
        }
    }
    let d = xml(&body)?;
    let Some(b) = d.descendants().find(|n| is(n, "body")) else { return Err(bad.into()) };
    r.blocks(b, None, 0);
    if let Some(s) = b.children().rfind(|n| is(n, "sectPr")) {
        let mut g = Page::default();
        if let Some(p) = child(&s, "pgSz") {
            (g.w, g.h) = (dx(&p, "w").unwrap_or(g.w), dx(&p, "h").unwrap_or(g.h));
        }
        if let Some(m) = child(&s, "pgMar") {
            let v = |k, old: f32| dx(&m, k).map_or(old, f32::abs);
            (g.left, g.right, g.top, g.bottom) = (v("left", 71.0), v("right", 71.0), v("top", 71.0), v("bottom", 71.0));
        }
        for (tag, footer) in [("headerReference", false), ("footerReference", true)] {
            let Some(id) = s.children().filter(|n| is(n, tag)).find(|n| attr(n, "type") != Some("first") && attr(n, "type") != Some("even")).and_then(|n| attr(&n, "id")) else { continue };
            let Some(t) = r.rels.get(id).and_then(|t| text(&mut z, &format!("word/{t}"))) else { continue };
            let Ok(x) = xml(&t) else { continue };
            let page = x.descendants().any(|n| is(&n, "instrText") && n.text().is_some_and(|t| t.contains("PAGE")) || is(&n, "fldSimple") && attr(&n, "instr").is_some_and(|i| i.contains("PAGE")));
            // Without the number that Word stored last.
            let words: String = x.descendants().filter(|n| is(n, "t")).filter_map(|n| n.text()).filter(|t| !page || t.trim().parse::<u32>().is_err()).collect::<Vec<_>>().join("");
            let words = words.trim().trim_end_matches('·').trim().to_string();
            g.numbers |= page;
            if footer { g.footer = words } else { g.header = words }
        }
        r.doc.page = g;
    }
    let mut d = r.doc;
    d.fix();
    if d.check().is_err() {
        // Strange sizes of the page should not keep the text from opening.
        d.page = Page::default();
        d.check()?;
    }
    Ok(d)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::edit::{self, Pos};

    /// A text with everything in it.
    pub fn sample() -> Document {
        let mut d = Document::from_text("The title\nWho wrote it\nFirst part\nPlain bold italic under gone H2O red marked link & <more>\nOne\nTwo\nInside\nThree\nquoted words\nlet x = 1;\nRight\nNew page\tand a tab\u{b}and a line\nEnd");
        for p in &mut d.paras {
            Arc::make_mut(p).after = None;
        }
        let set = |d: &mut Document, i: usize, f: &dyn Fn(&mut Para)| f(Arc::make_mut(&mut d.paras[i]));
        for (i, k) in [(0, Kind::Title), (1, Kind::Subtitle), (2, Kind::Head1), (8, Kind::Quote), (9, Kind::Code)] {
            set(&mut d, i, &|p| p.kind = k);
        }
        for i in 4..8 {
            set(&mut d, i, &|p| (p.list, p.level) = (if i == 6 { List::Bullet } else { List::Number }, (i == 6) as u8));
        }
        set(&mut d, 10, &|p| (p.align, p.line, p.before) = (Align::Right, 2.0, Some(20.0)));
        set(&mut d, 11, &|p| (p.fresh, p.align) = (true, Align::Justify));
        let t = d.paras[3].text();
        let mut on = |w: &str, f: &dyn Fn(&mut Style)| {
            let a = t[..t.find(w).unwrap()].chars().count();
            edit::restyle(&mut d, Pos::new(3, a), Pos::new(3, a + w.chars().count()), f);
        };
        on("bold", &|s| s.bold = Some(true));
        on("italic", &|s| (s.italic, s.font) = (Some(true), Some("Georgia".into())));
        on("under", &|s| s.underline = true);
        on("gone", &|s| s.strike = true);
        on("2", &|s| s.raise = -1);
        on("red", &|s| (s.color, s.size) = (Some([200, 0, 0]), Some(20.0)));
        on("marked", &|s| s.mark = Some([255, 240, 100]));
        on("link", &|s| s.link = Some("https://example.org/?a=1&b=2".into()));
        edit::note(&mut d, Pos::new(3, 5), false, "See <page> 2 & 3");
        edit::note(&mut d, Pos::new(4, 3), false, "Two\nlines");
        edit::add_table(&mut d, Pos::new(10, 5), 2, 3);
        for (i, w) in ["Name", "Number", "Note", "Ann", "12", "long text in a cell that needs more than one line"].iter().enumerate() {
            edit::insert(&mut d, Pos::new(11 + i, 0), w, &Style::default());
        }
        let mut png = vec![];
        image::RgbImage::from_fn(60, 30, |x, y| image::Rgb([x as u8 * 4, y as u8 * 8, 120])).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let id = d.next;
        d.next += 1;
        d.pictures.insert(id, Arc::new(Picture::read(png).unwrap()));
        let at = d.paras.len() - 1;
        d.paras.insert(at, Arc::new(Para { picture: Some(Shown { id, w: 150.0 }), align: Align::Center, ..Default::default() }));
        d.page.header = "My header".into();
        d.page.footer = "Draft".into();
        d.page.numbers = true;
        assert_eq!(d.check(), Ok(()));
        d
    }

    #[test]
    fn word_files_come_back() {
        let d = sample();
        let b = read(&write(&d).unwrap()).unwrap();
        assert_eq!(b.plain(), d.plain());
        for (i, (x, y)) in d.paras.iter().zip(&b.paras).enumerate() {
            let mut x = (**x).clone();
            let mut y = (**y).clone();
            // The heading of a table is bold in Word, and list items are written closer together.
            if x.cell.is_some_and(|c| c.row == 0) {
                y.runs.iter_mut().for_each(|r| r.style.bold = None);
            }
            if x.list != List::None {
                y.after = x.after;
            }
            x.picture = x.picture.map(|s| Shown { id: 0, ..s });
            y.picture = y.picture.map(|s| Shown { id: 0, w: s.w.round() });
            (x.cell, y.cell) = (x.cell.map(|c| Cell { table: 0, ..c }), y.cell.map(|c| Cell { table: 0, ..c }));
            assert_eq!(x, y, "{i}");
        }
        assert_eq!((b.pictures.len(), b.tables.values().next().unwrap().head), (1, true));
        assert_eq!((b.page.header.as_str(), b.page.footer.as_str(), b.page.numbers), ("My header", "Draft", true));
        assert!((b.page.w - d.page.w).abs() < 0.1 && b.font == d.font && b.size == d.size);
        assert_eq!(b.notes().map(|n| n.2).collect::<Vec<_>>(), ["See <page> 2 & 3", "Two\nlines"]);
        assert!(read(b"nonsense").is_err());
    }
    #[test]
    fn files_of_word_itself() {
        // The way Word writes: theme fonts, styles on styles, merged cells, fields, broken runs.
        let body = r#"<w:p><w:pPr><w:pStyle w:val="Berschrift1"/></w:pPr><w:r><w:t>Ti</w:t></w:r><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t>tle</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Page </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>7</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:del><w:r><w:delText>old</w:delText></w:r></w:del><w:ins><w:r><w:t>!</w:t></w:r></w:ins><w:r><w:br w:type="page"/><w:t>next</w:t></w:r></w:p>
<w:tbl><w:tblGrid><w:gridCol w:w="1000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>wide</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>inner</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:tc></w:tr></w:tbl>"#;
        let styles = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Standard"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Berschrift1"><w:name w:val="heading 1"/><w:basedOn w:val="Standard"/><w:rPr><w:color w:val="2F5496"/><w:sz w:val="32"/></w:rPr></w:style>"#;
        let theme = r#"<a:theme xmlns:a="x"><a:majorFont><a:latin typeface="Calibri Light"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/></a:minorFont></a:theme>"#;
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (n, t) in [("word/document.xml", format!("<w:document {NS}><w:body>{body}</w:body></w:document>")), ("word/styles.xml", format!("<w:styles {NS}>{styles}</w:styles>")), ("word/theme/theme1.xml", theme.into())] {
            z.start_file(n, SimpleFileOptions::default()).unwrap();
            z.write_all(t.as_bytes()).unwrap();
        }
        let d = read(&z.finish().unwrap().into_inner()).unwrap();
        assert_eq!(d.plain(), "Title\nPage 7!\nnext\nwide\t\n\tb\ninner\n");
        assert_eq!((d.font.as_str(), d.size), ("Calibri", 11.0));
        let h = &d.paras[0];
        assert_eq!((h.kind, h.runs.len()), (Kind::Head1, 1));
        assert_eq!((h.runs[0].style.bold, h.runs[0].style.color, h.runs[0].style.size), (Some(false), Some([0x2F, 0x54, 0x96]), Some(16.0)));
        assert!(d.paras[2].fresh && d.paras[1].runs[0].style == Style::default() && d.paras[1].after.is_none());
        assert_eq!(d.tables.values().next().unwrap().cols, [50.0, 100.0]);
    }
}
