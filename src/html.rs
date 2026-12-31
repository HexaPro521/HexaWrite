//! Makes one web page of a text, with its pictures inside.

use crate::model::*;
use std::fmt::Write;

fn safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn color(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
/// Font names come from files, so only plain ones are used.
fn font(f: &str) -> String {
    let f: String = f.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let rest = match f.as_str() {
        "Times New Roman" | "Georgia" | "Cambria" | "Garamond" => "serif",
        "Courier New" | "Consolas" => "monospace",
        _ => "sans-serif",
    };
    format!("'{f}',{rest}")
}
fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}
fn picture(p: &Picture) -> Option<String> {
    let kind = match image::guess_format(&p.bytes).ok()? {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpeg",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::WebP => "webp",
        image::ImageFormat::Bmp => "bmp",
        _ => return None,
    };
    Some(format!("data:image/{kind};base64,{}", base64(&p.bytes)))
}

fn letters(p: &Para, text: &str, s: &Style, notes: &mut Vec<String>) -> String {
    if let Some(n) = &s.note {
        notes.push(n.clone());
        let i = notes.len();
        return format!("<sup><a href=\"#note{i}\" id=\"to{i}\">{i}</a></sup>");
    }
    let mut css = String::new();
    // Headings are bold by themselves.
    match s.bold {
        Some(true) => css += "font-weight:bold;",
        Some(false) => css += "font-weight:normal;",
        None => {}
    }
    match s.italic {
        Some(true) => css += "font-style:italic;",
        Some(false) => css += "font-style:normal;",
        None => {}
    }
    match (s.underline, s.strike) {
        (true, true) => css += "text-decoration:underline line-through;",
        (true, false) => css += "text-decoration:underline;",
        (false, true) => css += "text-decoration:line-through;",
        _ => {}
    }
    if let Some(z) = s.size {
        let _ = write!(css, "font-size:{z}pt;");
    }
    if let Some(f) = &s.font {
        let _ = write!(css, "font-family:{};", font(f));
    }
    if let Some(c) = s.color {
        let _ = write!(css, "color:{};", color(c));
    }
    if let Some(c) = s.mark {
        let _ = write!(css, "background:{};", color(c));
    }
    let mut t = safe(text).replace('\u{b}', "<br>");
    if p.kind != Kind::Code {
        t = t.replace('\t', "&emsp;");
    }
    if !css.is_empty() {
        t = format!("<span style=\"{css}\">{t}</span>");
    }
    match s.raise {
        0 => {}
        1.. => t = format!("<sup>{t}</sup>"),
        _ => t = format!("<sub>{t}</sub>"),
    }
    // Only addresses that lead to a page or a letter: no code.
    if let Some(l) = s.link.as_ref().filter(|l| ["http://", "https://", "mailto:"].iter().any(|k| l.to_lowercase().starts_with(k))) {
        t = format!("<a href=\"{}\">{t}</a>", safe(l));
    }
    t
}

pub fn write(d: &Document, title: &str) -> Vec<u8> {
    let mut out = String::new();
    let mut notes = vec![];
    // Lists that are open, the outer one first.
    let mut lists: Vec<List> = vec![];
    let close = |out: &mut String, lists: &mut Vec<List>| {
        if let Some(l) = lists.pop() {
            *out += if l == List::Number { "</li></ol>\n" } else { "</li></ul>\n" };
        }
    };
    let mut table: Option<Cell> = None;
    // The table of contents leads to the headings, which come in the same order.
    let heads: Vec<(usize, String)> = d.paras.iter().enumerate().filter(|(_, p)| p.kind.level().is_some() && !p.contents).map(|(i, p)| (i, p.title())).collect();
    let mut next = 0;
    for (i, p) in d.paras.iter().enumerate() {
        if table != p.cell {
            while !lists.is_empty() {
                close(&mut out, &mut lists);
            }
            let tag = |c: Cell| if c.row == 0 && d.tables.get(&c.table).is_some_and(|t| t.head) { "th" } else { "td" };
            if let Some(c) = table {
                let _ = write!(out, "</{}>", tag(c));
                match p.cell {
                    Some(n) if n.table == c.table && n.row == c.row => {}
                    Some(n) if n.table == c.table => out += "</tr>\n<tr>",
                    _ => out += "</tr></table></div>\n",
                }
            }
            if let Some(n) = p.cell {
                if table.is_none_or(|c| c.table != n.table) {
                    out += "<div class=\"wide\"><table><tr>";
                }
                let w = d.tables.get(&n.table).map(|t| &t.cols).filter(|c| n.row == 0 && c.iter().sum::<f32>() > 0.0).and_then(|c| Some(c.get(n.col as usize)? / c.iter().sum::<f32>() * 100.0));
                let _ = write!(out, "<{}{}>", tag(n), w.map_or(String::new(), |w| format!(" style=\"width:{w:.0}%\"")));
            }
            table = p.cell;
        }
        let level = p.level as usize;
        if p.list == List::None {
            while !lists.is_empty() {
                close(&mut out, &mut lists);
            }
        } else {
            while lists.len() > level + 1 || lists.len() == level + 1 && lists[level] != p.list {
                close(&mut out, &mut lists);
            }
            if lists.len() == level + 1 {
                out += "</li>\n<li>";
            }
            while lists.len() < level + 1 {
                out += match (p.list, lists.len() == level) {
                    (List::Number, true) => "<ol><li>",
                    (List::Number, false) => "<ol><li class=\"skip\">",
                    (_, true) => "<ul><li>",
                    _ => "<ul><li class=\"skip\">",
                };
                lists.push(p.list);
            }
        }
        let align = match p.align {
            Align::Left => "",
            Align::Center => "text-align:center;",
            Align::Right => "text-align:right;",
            Align::Justify => "text-align:justify;",
        };
        let mut css = align.to_string();
        if p.list == List::None && p.level > 0 {
            let _ = write!(css, "margin-left:{}em;", p.level as u32 * 2);
        }
        if (p.line - LINE).abs() > 0.01 {
            let _ = write!(css, "line-height:{:.2};", p.line * 1.3);
        }
        for (k, v) in [("top", p.before), ("bottom", p.after)] {
            if let Some(v) = v {
                let _ = write!(css, "margin-{k}:{v}pt;");
            }
        }
        let css = if css.is_empty() { css } else { format!(" style=\"{css}\"") };
        if let Some(s) = p.picture {
            if let Some(src) = d.pictures.get(&s.id).and_then(|p| picture(p)) {
                let _ = writeln!(out, "<p{css}><img src=\"{src}\" alt=\"\" style=\"width:{}pt\"></p>", s.w);
            }
            continue;
        }
        if p.contents {
            // Pages have no numbers here.
            let t = p.title();
            let t = t.rsplit_once('\t').map_or(t.as_str(), |x| x.0);
            let to = heads[next..].iter().position(|h| h.1.trim() == t.trim());
            let _ = match to {
                Some(k) => {
                    next += k + 1;
                    writeln!(out, "<p class=\"contents\"{css}><a href=\"#part{}\">{}</a></p>", heads[next - 1].0, safe(t))
                }
                None => writeln!(out, "<p class=\"contents\"{css}>{}</p>", safe(t)),
            };
            continue;
        }
        let mut t: String = p.runs.iter().map(|r| letters(p, &r.text, &r.style, &mut notes)).collect();
        if p.is_empty() {
            t += "<br>";
        }
        let _ = match p.kind {
            Kind::Text if p.list != List::None => write!(out, "{t}"),
            Kind::Text => writeln!(out, "<p{css}>{t}</p>"),
            Kind::Title => writeln!(out, "<h1{css}>{t}</h1>"),
            Kind::Subtitle => writeln!(out, "<p class=\"sub\"{css}>{t}</p>"),
            Kind::Head1 => writeln!(out, "<h2 id=\"part{i}\"{css}>{t}</h2>"),
            Kind::Head2 => writeln!(out, "<h3 id=\"part{i}\"{css}>{t}</h3>"),
            Kind::Head3 => writeln!(out, "<h4 id=\"part{i}\"{css}>{t}</h4>"),
            Kind::Quote => writeln!(out, "<blockquote{css}>{t}</blockquote>"),
            Kind::Code => writeln!(out, "<pre{css}>{t}</pre>"),
        };
    }
    while !lists.is_empty() {
        close(&mut out, &mut lists);
    }
    if table.is_some() {
        out += "</td></tr></table></div>\n";
    }
    if !notes.is_empty() {
        out += "<hr>\n";
        for (i, n) in notes.iter().enumerate() {
            let i = i + 1;
            let _ = writeln!(out, "<p class=\"note\" id=\"note{i}\"><a href=\"#to{i}\">{i}</a> {}</p>", safe(n).replace('\n', "<br>"));
        }
    }
    let title = d.paras.iter().find(|p| p.kind == Kind::Title && !p.is_empty()).map_or(title.to_string(), |p| p.title());
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>
:root {{ color-scheme: light; background: #fff; color: #000 }}
body {{ font: {}pt/1.5 {}; max-width: 46em; margin: 0 auto; padding: 2em 1.2em; overflow-wrap: break-word }}
p, ul, ol, table, pre, blockquote {{ margin: 0 0 .75em }}
h1, h2, h3, h4 {{ line-height: 1.25; margin: 1.2em 0 .5em }} h1 {{ font-size: 2.2em; margin-top: 0 }} h2 {{ font-size: 1.65em }} h3 {{ font-size: 1.3em }} h4 {{ font-size: 1.1em }}
.sub {{ font-size: 1.3em; opacity: .7 }} .contents {{ margin: 0 0 .3em }} .note {{ font-size: .85em }} .skip {{ list-style: none }}
blockquote {{ font-style: italic; padding-left: 1em; border-left: 3px solid #8888 }}
pre {{ font-family: 'Courier New', monospace; white-space: pre-wrap; margin: 0 }}
img {{ max-width: 100%; height: auto }} .wide {{ overflow-x: auto }}
table {{ border-collapse: collapse; width: 100% }} td, th {{ border: 1px solid #8888; padding: .35em .6em; vertical-align: top; text-align: left }} td > p, th > p {{ margin: 0 }}
sup, sub {{ line-height: 0 }}
</style>\n</head>\n<body>\n{out}</body>\n</html>\n",
        safe(&title),
        d.size,
        font(&d.font),
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit;
    #[test]
    fn everything_is_there() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
        let mut d = crate::docx::tests::sample();
        let t = String::from_utf8(write(&d, "x")).unwrap();
        for part in [
            "<title>The title</title>", "<h1>The title</h1>", "Who wrote it</p>", "First part</h2>", "font-weight:bold;\">bold<", "<sub>2</sub>", "&lt;more&gt;",
            "href=\"https://example.org/?a=1&amp;b=2\"", "<ol><li>One", "Two<ul><li>Inside</li></ul>\n</li>\n<li>Three</li></ol>", "let x = 1;</pre>", "&emsp;and a tab<br>and a line",
            "id=\"note1\"", "See &lt;page&gt; 2 &amp; 3", "Two<br>lines", "src=\"data:image/png;base64,iVBOR", "Ann", "</tr></table></div>",
        ] {
            assert!(t.contains(part), "{part}\n{}", &t[..t.len().min(6000)]);
        }
        assert_eq!(t.matches("<tr>").count(), 2);
        for tag in ["p", "li", "ul", "ol", "span", "td", "th", "tr", "table", "div", "a", "h2"] {
            let open = t.matches(&format!("<{tag}>")).count() + t.matches(&format!("<{tag} ")).count();
            assert_eq!(open, t.matches(&format!("</{tag}>")).count(), "{tag}");
        }
        // Links to code are left out, whatever a file says.
        d = Document::from_text("a");
        edit::restyle(&mut d, edit::Pos::new(0, 0), edit::Pos::new(0, 1), &|s: &mut Style| s.link = Some(" JavaScript:alert(1)".into()));
        assert!(!String::from_utf8(write(&d, "<x>")).unwrap().to_lowercase().contains("javascript"));
    }
}
