//! Breaks a text into lines and pages. The window, the PDF and the page numbers all use this one result.

use crate::edit::Pos;
use crate::model::*;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// Room for each step to the right, and around the text of a cell.
pub const STEP: f32 = 22.0;
pub const PAD: (f32, f32) = (5.0, 3.5);
/// How far apart the stops of the tab key are.
const TAB: f32 = 36.0;
const SPACE_FOR_NUMBER: f32 = 18.0;

/// Letters of one look that are drawn together.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Characters of the paragraph.
    pub from: usize,
    pub text: String,
    pub run: usize,
    pub x: f32,
    pub w: f32,
}
#[derive(Clone, Debug)]
pub struct Line {
    /// From the top of the paragraph.
    pub y: f32,
    pub h: f32,
    /// From the top of the line to where the letters stand.
    pub base: f32,
    pub from: usize,
    pub to: usize,
    /// The left edge of each character, and the right one of the last.
    pub xs: Vec<f32>,
    pub pieces: Vec<Piece>,
}
/// A paragraph in lines. Horizontal places count from the left edge of its column.
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub lines: Vec<Line>,
    pub h: f32,
    pub before: f32,
    pub after: f32,
    pub looks: Vec<Look>,
    /// The bullet or number, and where it stands.
    pub marker: Option<(String, f32)>,
    pub indent: f32,
    /// Place and size of a picture.
    pub picture: Option<(f32, f32, f32)>,
}

/// A line on its page.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub para: usize,
    pub line: usize,
    pub page: usize,
    /// The left edge of its column, and its top.
    pub x: f32,
    pub y: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Boxed {
    pub cell: Cell,
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub blocks: Vec<Arc<Block>>,
    pub rows: Vec<Row>,
    /// The rows of each paragraph.
    pub of: Vec<Range<usize>>,
    pub cells: Vec<Boxed>,
    pub pages: usize,
    pub w: f32,
    pub h: f32,
}

/// Where the lines go: on pages, or in one long column for reading on a phone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paper {
    Pages,
    Column(f32),
}

/// Paragraphs that did not change keep their lines.
#[derive(Default)]
pub struct Cache {
    blocks: HashMap<(usize, u32, u64), (Arc<Para>, Arc<Block>)>,
    base: (String, u32),
}

fn breaks_after(c: char) -> bool {
    matches!(c, ' ' | '\t' | '-' | '–' | '—' | '\u{200b}' | '/') || wide(c)
}
/// Signs that may stand at the start of a line without a space before them.
fn wide(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFF60)
}

/// Breaks one paragraph. `w`: of its column.
fn block(d: &Document, p: &Para, w: f32, marker: Option<String>) -> Block {
    let m = p.kind.manner(d.size);
    let looks: Vec<Look> = p.runs.iter().map(|r| d.look(p, &r.style)).collect();
    let mut indent = p.level as f32 * STEP + match p.kind {
        Kind::Quote => 18.0,
        Kind::Code => 8.0,
        _ => 0.0,
    };
    let marker = marker.map(|t| {
        let x = indent + 4.0;
        indent += SPACE_FOR_NUMBER + 4.0;
        (t, x)
    });
    let indent = indent.min(w * 0.7);
    let mut b = Block { before: p.before.unwrap_or(m.before), after: p.after.unwrap_or(m.after), marker, indent, ..Default::default() };
    let room = (w - indent - if p.kind == Kind::Quote { 18.0 } else { 0.0 }).max(20.0);
    if let Some((s, pic)) = p.picture.and_then(|s| Some((s, d.pictures.get(&s.id)?))) {
        let pw = s.w.min(room);
        let h = (pw * pic.h as f32 / pic.w as f32).min(d.page.h - d.page.top - d.page.bottom);
        let pw = pw.min(h * pic.w as f32 / pic.h as f32);
        let x = indent + match p.align {
            Align::Center => (room - pw) / 2.0,
            Align::Right => room - pw,
            _ => 0.0,
        };
        b.lines.push(Line { y: 0.0, h, base: h, from: 0, to: 0, xs: vec![x], pieces: vec![] });
        (b.h, b.picture) = (h, Some((x, pw, h)));
        b.looks = looks;
        return b;
    }

    // All letters with their runs and widths.
    let mut cs: Vec<(char, usize, f32)> = vec![];
    for (i, r) in p.runs.iter().enumerate() {
        let l = looks[i];
        cs.extend(r.text.chars().map(|c| (c, i, if matches!(c, '\t' | '\u{b}') { 0.0 } else { l.face.width(c) * l.size })));
    }
    // The number of the page stands at the right edge of the contents.
    let lead = if p.contents { cs.iter().rposition(|c| c.0 == '\t') } else { None };
    let mut from = 0;
    let mut y = 0.0;
    loop {
        // As many letters as fit, back to the last good place for a break.
        let (mut x, mut to, mut good, mut forced) = (0f32, from, None, false);
        let mut ws = vec![];
        while to < cs.len() {
            let (c, _, w) = cs[to];
            if c == '\u{b}' {
                ws.push(0.0);
                to += 1;
                forced = true;
                break;
            }
            let w = if lead == Some(to) { (room - x - cs[to + 1..].iter().map(|c| c.2).sum::<f32>()).max(6.0) } else if c == '\t' { TAB - x % TAB } else { w };
            if x + w > room + 0.01 && c != ' ' && to > from {
                to = good.unwrap_or(to);
                break;
            }
            if wide(c) && to > from {
                good = Some(to);
            }
            ws.push(w);
            x += w;
            to += 1;
            if breaks_after(c) {
                good = Some(to);
            }
        }
        let last = to >= cs.len();
        ws.truncate(to - from);
        // Spaces at the end hang out of the line.
        let mut ink = to;
        while ink > from && matches!(cs[ink - 1].0, ' ' | '\u{b}') {
            ink -= 1;
        }
        let used: f32 = ws[..ink - from].iter().sum();
        let free = (room - used).max(0.0);
        let mut shift = indent;
        match p.align {
            Align::Center => shift += free / 2.0,
            Align::Right => shift += free,
            Align::Justify if !last && !forced => {
                let gaps: Vec<usize> = (from..ink).filter(|i| cs[*i].0 == ' ').collect();
                // Nothing in front of a tab moves.
                let after = (from..ink).rev().find(|i| cs[*i].0 == '\t').unwrap_or(from);
                let gaps: Vec<usize> = gaps.into_iter().filter(|g| *g >= after).collect();
                for g in &gaps {
                    ws[g - from] += free / gaps.len() as f32;
                }
            }
            _ => {}
        }
        let mut xs = Vec::with_capacity(to - from + 1);
        let mut x = shift;
        for w in &ws {
            xs.push(x);
            x += w;
        }
        xs.push(x);
        // Height of the highest letters. An empty line is as high as what would be typed.
        let runs: Vec<usize> = if to > from { cs[from..to].iter().map(|c| c.1).collect() } else { vec![cs.last().map_or(0, |c| c.1)] };
        let (mut up, mut down) = (0f32, 0f32);
        let mut seen = usize::MAX;
        for r in runs {
            if r != seen {
                seen = r;
                let (u, w) = looks[r].face.height();
                let big = if p.runs[r].style.raise != 0 { 1.35 } else { 1.0 };
                (up, down) = (up.max(u * looks[r].size * big), down.max(w * looks[r].size * big));
            }
        }
        let h = (up + down) * p.line;
        let mut pieces: Vec<Piece> = vec![];
        let mut i = from;
        while i < ink {
            let (c, run, _) = cs[i];
            if lead == Some(i) {
                let (dot, x, end) = (looks[run].face.width('.') * looks[run].size, xs[i - from], xs[i + 1 - from] - 4.0);
                let n = ((end - x - 4.0) / dot).floor().max(0.0);
                // Counted from the right, the dots of all lines stand below each other.
                pieces.push(Piece { from: i, text: ".".repeat(n as usize), run, x: end - n * dot, w: n * dot });
                i += 1;
                continue;
            }
            if matches!(c, ' ' | '\t' | '\u{b}' | '\u{200b}') {
                i += 1;
                continue;
            }
            let start = i;
            while i < ink && cs[i].1 == run && !matches!(cs[i].0, ' ' | '\t' | '\u{b}' | '\u{200b}') {
                i += 1;
            }
            pieces.push(Piece { from: start, text: cs[start..i].iter().map(|c| c.0).collect(), run, x: xs[start - from], w: xs[i - from] - xs[start - from] });
        }
        b.lines.push(Line { y, h, base: h - (up + down) * (p.line - 1.0) * 0.5 - down, from, to, xs, pieces });
        y += h;
        from = to;
        if last && !(forced && to == cs.len()) {
            break;
        }
        if last {
            // A line break at the very end opens one more, empty line.
            let l = b.lines.last().unwrap().clone();
            b.lines.push(Line { y, from: to, to, xs: vec![indent], pieces: vec![], ..l });
            y += h;
            break;
        }
    }
    b.h = y;
    b.looks = looks;
    b
}

/// The bullets and numbers in front of paragraphs.
pub fn markers(d: &Document) -> Vec<Option<String>> {
    let mut count = [0usize; 9];
    let mut last: Option<Option<Cell>> = None;
    d.paras.iter().map(|p| {
        if p.list == List::None || last != Some(p.cell) {
            count = [0; 9];
        }
        last = Some(p.cell);
        let l = p.level.min(8) as usize;
        match p.list {
            List::None => None,
            List::Bullet => {
                count[l + 1..].fill(0);
                Some(["•", "◦", "▪"][l % 3].into())
            }
            List::Number => {
                count[l] += 1;
                count[l + 1..].fill(0);
                let n = count[l];
                Some(match l % 3 {
                    0 => format!("{n}."),
                    1 => format!("{}.", letters(n)),
                    _ => format!("{}.", roman(n)),
                })
            }
        }
    }).collect()
}
fn letters(mut n: usize) -> String {
    let mut s = String::new();
    while n > 0 {
        s.insert(0, (b'a' + ((n - 1) % 26) as u8) as char);
        n = (n - 1) / 26;
    }
    s
}
fn roman(mut n: usize) -> String {
    let mut s = String::new();
    for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
        while n >= v {
            s += r;
            n -= v;
        }
    }
    s
}

pub fn layout(d: &Document, paper: Paper, cache: &mut Cache) -> Layout {
    let base = (d.font.clone(), d.size.to_bits());
    if cache.base != base {
        cache.blocks.clear();
        cache.base = base;
    }
    let mut old = std::mem::take(&mut cache.blocks);
    let g = &d.page;
    let (pw, ph, left, top, bottom) = match paper {
        Paper::Pages => (g.w, g.h, g.left, g.top, g.h - g.bottom),
        Paper::Column(w) => (w, f32::INFINITY, 14.0, 14.0, f32::INFINITY),
    };
    let width = match paper {
        Paper::Pages => g.w - g.left - g.right,
        Paper::Column(w) => (w - 28.0).max(60.0),
    };
    let marks = markers(d);
    let mut make = |i: usize, w: f32| -> Arc<Block> {
        let p = &d.paras[i];
        let head = p.cell.is_some_and(|c| c.row == 0 && d.tables.get(&c.table).is_some_and(|t| t.head));
        // What the lines depend on besides the paragraph itself.
        let mut more = head as u64;
        for b in marks[i].iter().flat_map(|m| m.bytes()) {
            more = more.wrapping_mul(1_000_003).wrapping_add(b as u64 + 2);
        }
        if p.picture.is_some() {
            more ^= ((g.h - g.top - g.bottom).to_bits() as u64) << 20;
        }
        let key = (Arc::as_ptr(p) as usize, w.to_bits(), more);
        let e = old.remove(&key).or_else(|| cache.blocks.get(&key).cloned()).unwrap_or_else(|| (p.clone(), Arc::new(block(d, p, w, marks[i].clone()))));
        cache.blocks.insert(key, e.clone());
        e.1
    };
    let mut out = Layout { w: pw, ..Default::default() };
    let (mut page, mut y) = (0, top);
    // Room that the last paragraph wants below itself.
    let mut gap = 0f32;
    let mut i = 0;
    while i < d.paras.len() {
        let p = &d.paras[i];
        if let Some(c) = p.cell {
            let cols = &d.tables[&c.table].cols;
            let sum: f32 = cols.iter().sum();
            let ws: Vec<f32> = cols.iter().map(|w| w / sum * width).collect();
            y += gap;
            while let Some(row) = d.paras.get(i).and_then(|p| p.cell).filter(|e| e.table == c.table).map(|e| e.row) {
                let from = i;
                let mut high = 0f32;
                let mut hs = vec![PAD.1; ws.len()];
                while let Some(e) = d.paras.get(i).and_then(|p| p.cell).filter(|e| e.table == c.table && e.row == row) {
                    let b = make(i, (ws[e.col as usize] - 2.0 * PAD.0).max(12.0));
                    let h = &mut hs[e.col as usize];
                    let first = i == from || d.paras[i - 1].cell != Some(e);
                    *h += if first { 0.0 } else { b.before } + b.h + b.after;
                    high = high.max(*h + PAD.1);
                    out.blocks.push(b);
                    i += 1;
                }
                if y + high > bottom && y > top {
                    (page, y) = (page + 1, top);
                }
                let mut hs = vec![PAD.1; ws.len()];
                for k in from..i {
                    let e = d.paras[k].cell.unwrap();
                    let x = left + ws[..e.col as usize].iter().sum::<f32>();
                    let first = k == from || d.paras[k - 1].cell != Some(e);
                    if first {
                        out.cells.push(Boxed { cell: e, page, x, y, w: ws[e.col as usize], h: high });
                    }
                    let b = out.blocks[k].clone();
                    let h = &mut hs[e.col as usize];
                    *h += if first { 0.0 } else { b.before };
                    let start = out.rows.len();
                    out.rows.extend(b.lines.iter().enumerate().map(|(n, l)| Row { para: k, line: n, page, x: x + PAD.0, y: y + *h + l.y }));
                    out.of.push(start..out.rows.len());
                    *h += b.h + b.after;
                }
                y += high;
            }
            gap = 8.0;
            continue;
        }
        let b = make(i, width);
        if p.fresh && paper == Paper::Pages && (page > 0 || y > top) {
            (page, y, gap) = (page + 1, top, 0.0);
        }
        if y > top {
            y += gap + b.before;
        }
        // A heading stays with what follows it.
        if p.kind.level().is_some() && y > top && d.paras.get(i + 1).is_some_and(|n| n.cell.is_none() && !n.fresh) {
            let n = make(i + 1, width);
            if y + b.h + b.after + n.before + n.lines[0].h > bottom && b.h + n.lines[0].h < bottom - top {
                (page, y) = (page + 1, top);
            }
        }
        let start = out.rows.len();
        // `y` of the page that belongs to the top of the paragraph.
        let mut zero = y;
        for (n, l) in b.lines.iter().enumerate() {
            let here = zero + l.y;
            let left_over = b.lines.len() - n;
            // No single line of a paragraph alone on a page.
            let widow = left_over == 2 && n > 1 && here + l.h + b.lines[n + 1].h > bottom && b.lines.len() > 3;
            if (here + l.h > bottom || widow) && here > top {
                page += 1;
                zero = top - l.y;
            }
            out.rows.push(Row { para: i, line: n, page, x: left, y: zero + l.y });
        }
        y = zero + b.h;
        gap = b.after;
        // Paragraphs of a list stand closer together.
        if p.list != List::None && p.after.is_none() && d.paras.get(i + 1).is_some_and(|n| n.list != List::None) {
            gap = 2.0;
        }
        if p.kind == Kind::Code && d.paras.get(i + 1).is_some_and(|n| n.kind != Kind::Code) {
            gap = gap.max(8.0);
        }
        out.of.push(start..out.rows.len());
        out.blocks.push(b);
        i += 1;
    }
    out.pages = page + 1;
    out.h = if ph.is_finite() { ph } else { y + 40.0 };
    out
}

impl Layout {
    pub fn line(&self, r: &Row) -> &Line {
        &self.blocks[r.para].lines[r.line]
    }
    /// The row that a place is in. At a break it belongs to the lower line.
    pub fn row_of(&self, p: Pos) -> usize {
        let of = self.of[p.para].clone();
        let b = &self.blocks[p.para];
        let n = b.lines.iter().rposition(|l| l.from <= p.ch).unwrap_or(0);
        of.start + n
    }
    /// Page, place and height of the cursor.
    pub fn cursor(&self, p: Pos) -> (usize, f32, f32, f32) {
        let r = &self.rows[self.row_of(p)];
        let l = self.line(r);
        (r.page, r.x + l.xs[(p.ch - l.from).min(l.xs.len() - 1)], r.y, l.h)
    }
    fn at(&self, row: usize, x: f32) -> Pos {
        let r = &self.rows[row];
        let l = self.line(r);
        let x = x - r.x;
        let mut i = 0;
        while i + 1 < l.xs.len() && x > (l.xs[i] + l.xs[i + 1]) / 2.0 {
            i += 1;
        }
        // The end of a broken line is the start of the next one.
        if i > 0 && l.from + i == l.to && r.line + 1 < self.blocks[r.para].lines.len() {
            i -= 1;
        }
        Pos::new(r.para, l.from + i)
    }
    /// The place nearest to a point on a page.
    pub fn hit(&self, page: usize, x: f32, y: f32) -> Pos {
        let cell = self.cells.iter().find(|c| c.page == page && x >= c.x && x < c.x + c.w && y >= c.y && y < c.y + c.h);
        let from = self.rows.partition_point(|r| r.page < page);
        let to = self.rows.partition_point(|r| r.page <= page);
        let mut best = (f32::MAX, from.min(self.rows.len() - 1));
        for (i, r) in self.rows[from..to].iter().enumerate() {
            if let Some(c) = cell
                && !self.in_cell(r, c)
            {
                continue;
            }
            let h = self.line(r).h;
            let dy = (r.y - y).max(y - r.y - h).max(0.0);
            // Beside a table, the nearest column.
            let dx = if cell.is_none() { self.cells.iter().find(|c| c.page == page && self.in_cell(r, c)).map_or(0.0, |c| (c.x - x).max(x - c.x - c.w).max(0.0)) } else { 0.0 };
            if dy + dx * 0.01 < best.0 {
                best = (dy + dx * 0.01, from + i);
            }
        }
        self.at(best.1, x)
    }
    fn in_cell(&self, r: &Row, c: &Boxed) -> bool {
        r.page == c.page && r.x >= c.x && r.x < c.x + c.w && r.y >= c.y && r.y < c.y + c.h
    }
    /// One line up or down, near `x`. None at the top or the bottom.
    pub fn vertical(&self, p: Pos, x: f32, down: bool) -> Option<Pos> {
        let i = self.row_of(p);
        let r = &self.rows[i];
        // A line that starts below this one ends, and of those the nearest.
        let key = |s: &Row| (s.page as f32 * 1e5) + s.y;
        let (top, end) = (key(r), key(r) + self.line(r).h - 0.5);
        let range = if down { i + 1..self.rows.len().min(i + 400) } else { i.saturating_sub(400)..i };
        let fits = |s: &&Row| if down { key(s) >= end } else { key(s) + self.line(s).h - 0.5 <= top };
        let near = self.rows[range.clone()].iter().filter(fits).map(|s| if down { key(s) } else { -(key(s) + self.line(s).h) }).fold(f32::MAX, f32::min);
        let mut best: Option<(f32, usize)> = None;
        for (n, s) in self.rows[range.clone()].iter().enumerate().filter(|(_, s)| fits(s)) {
            let k = if down { key(s) } else { -(key(s) + self.line(s).h) };
            if k - near > 6.0 {
                continue;
            }
            let l = self.line(s);
            let off = (s.x + l.xs[0] - x).max(x - s.x - l.xs[l.xs.len() - 1]).max(0.0);
            if best.is_none_or(|b| off < b.0) {
                best = Some((off, range.start + n));
            }
        }
        best.map(|b| self.at(b.1, x))
    }
    /// The start or the end of the line.
    pub fn edge(&self, p: Pos, end: bool) -> Pos {
        let r = &self.rows[self.row_of(p)];
        let l = self.line(r);
        let more = r.line + 1 < self.blocks[r.para].lines.len();
        Pos::new(p.para, if !end { l.from } else if more && l.to > l.from { l.to - 1 } else { l.to })
    }
    /// The parts of lines between two places: page, left, top, width, height.
    pub fn marked(&self, a: Pos, z: Pos) -> Vec<(usize, f32, f32, f32, f32)> {
        let mut out = vec![];
        for i in self.of[a.para].start..self.of[z.para].end {
            let r = &self.rows[i];
            let l = self.line(r);
            let s = if r.para == a.para { a.ch.max(l.from) } else { l.from };
            let e = if r.para == z.para { z.ch.min(l.to) } else { l.to };
            if s > e || (s == e && l.to > l.from) || (s == e && r.para == z.para && l.to > l.from) {
                continue;
            }
            let (x0, x1) = (l.xs[s - l.from], l.xs[e - l.from]);
            // The end of the paragraph is chosen too, which a bit of colour shows.
            let more = if r.para < z.para && e == l.to { 4.0 } else { 0.0 };
            out.push((r.page, r.x + x0, r.y, x1 - x0 + more, l.h));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit;
    fn lay(d: &Document) -> Layout {
        layout(d, Paper::Pages, &mut Cache::default())
    }
    fn words(n: usize) -> String {
        (0..n).map(|i| format!("word{i} ")).collect()
    }

    #[test]
    fn lines_fill_the_width() {
        for align in [Align::Left, Align::Center, Align::Right, Align::Justify] {
            let mut d = Document::from_text(words(300).trim_end());
            Arc::make_mut(&mut d.paras[0]).align = align;
            let l = lay(&d);
            let b = &l.blocks[0];
            let w = d.page.w - d.page.left - d.page.right;
            assert!(b.lines.len() > 20);
            for (i, n) in b.lines.iter().enumerate() {
                let (first, last) = (&n.pieces[0], n.pieces.last().unwrap());
                assert!(first.x >= -0.01 && last.x + last.w <= w + 0.1, "{align:?} {i}");
                if i + 1 < b.lines.len() {
                    assert_eq!(n.to, b.lines[i + 1].from);
                    match align {
                        Align::Justify => assert!((last.x + last.w - w).abs() < 0.1),
                        Align::Right => assert!((last.x + last.w - w).abs() < 0.1),
                        Align::Center => assert!((first.x - (w - last.x - last.w)).abs() < 0.1),
                        Align::Left => assert!(first.x == 0.0 && last.x + last.w > w - 50.0),
                    }
                }
            }
            let all: String = b.lines.iter().flat_map(|l| &l.pieces).map(|p| p.text.as_str()).collect();
            assert_eq!(all, d.plain().replace(' ', ""));
        }
    }
    #[test]
    fn long_texts_get_pages() {
        let mut d = Document::from_text(&(0..60).map(|_| words(60) + "\n").collect::<String>());
        for p in &mut d.paras {
            Arc::make_mut(p).after = None;
        }
        Arc::make_mut(&mut d.paras[30]).fresh = true;
        let l = lay(&d);
        assert!(l.pages > 5);
        let bottom = d.page.h - d.page.bottom;
        let mut last = (0, 0.0);
        for r in &l.rows {
            assert!(r.y >= d.page.top - 0.01 && r.y + l.line(r).h <= bottom + 0.01, "{r:?}");
            assert!((r.page, r.y) > last);
            last = (r.page, r.y);
        }
        let r = l.rows[l.of[30].start];
        assert!(r.y == d.page.top && r.page > l.rows[l.of[29].start].page);
        // The same again from memory, and after one change only that paragraph is new.
        let mut c = Cache::default();
        let a = layout(&d, Paper::Pages, &mut c);
        edit::insert(&mut d, Pos::new(3, 0), "x", &Style::default());
        let b = layout(&d, Paper::Pages, &mut c);
        let same = a.blocks.iter().zip(&b.blocks).filter(|(a, b)| Arc::ptr_eq(a, b)).count();
        assert_eq!(same, d.paras.len() - 1);
        let one = layout(&d, Paper::Column(300.0), &mut c);
        assert!(one.pages == 1 && one.h > 3000.0);
    }
    #[test]
    fn odd_texts_do_not_stop_it() {
        for t in ["", " ", "\t\t\t", "a\u{b}", "\u{b}\u{b}", "漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字", "😀😀"] {
            let mut d = Document::default();
            edit::insert(&mut d, Pos::default(), t, &Style::default());
            edit::insert(&mut d, Pos::default(), &"x".repeat(500), &Style::default());
            for a in [Align::Left, Align::Justify] {
                Arc::make_mut(&mut d.paras[0]).align = a;
                let l = lay(&d);
                let e = edit::end(&d);
                for ch in 0..=e.ch {
                    let (page, x, y, h) = l.cursor(Pos::new(0, ch));
                    assert!(x.is_finite() && h > 5.0);
                    l.hit(page, x, y + h / 2.0);
                }
            }
        }
    }
    #[test]
    fn the_cursor_goes_everywhere() {
        let mut d = Document::from_text(&format!("{}\nshort\n{}", words(80), words(50)));
        edit::add_table(&mut d, Pos::new(1, 0), 2, 2);
        edit::insert(&mut d, Pos::new(2, 0), &words(20), &Style::default());
        let l = lay(&d);
        for (i, p) in d.paras.iter().enumerate() {
            for ch in 0..=p.len() {
                let at = Pos::new(i, ch);
                let (page, x, y, h) = l.cursor(at);
                assert_eq!(l.hit(page, x + 0.01, y + h / 2.0), at);
            }
        }
        // Down from the first line reaches the end, up comes back.
        let (mut p, mut n) = (Pos::default(), 0);
        while let Some(q) = l.vertical(p, 80.0, true) {
            assert!(q > p, "{p:?} {q:?}");
            (p, n) = (q, n + 1);
        }
        assert_eq!(p.para, d.paras.len() - 1);
        while let Some(q) = l.vertical(p, 80.0, false) {
            assert!(q < p);
            (p, n) = (q, n - 1);
        }
        assert_eq!((p.para, n), (0, 0));
        // Down in the right column stays there.
        let q = l.vertical(Pos::new(3, 0), 400.0, true).unwrap();
        assert_eq!(d.paras[q.para].cell.unwrap().col, 1);
        assert_eq!(l.edge(Pos::new(0, 5), false), Pos::new(0, 0));
        let e = l.edge(Pos::new(0, 5), true);
        assert_eq!(l.row_of(e), 0);
        assert_eq!(l.marked(Pos::new(0, 0), Pos::new(1, 2)).len(), l.of[0].len() + 1);
    }
    #[test]
    fn lists_count() {
        let mut d = Document::from_text("a\nb\nc\nd\ne\nf");
        for (i, (l, v)) in [(List::Number, 0), (List::Number, 1), (List::Number, 1), (List::Number, 0), (List::None, 0), (List::Number, 0)].into_iter().enumerate() {
            let p = Arc::make_mut(&mut d.paras[i]);
            (p.list, p.level) = (l, v);
        }
        let m: Vec<String> = markers(&d).into_iter().map(Option::unwrap_or_default).collect();
        assert_eq!(m, ["1.", "a.", "b.", "2.", "", "1."]);
        assert_eq!((letters(27), roman(14)), ("aa".into(), "xiv".into()));
    }
}
