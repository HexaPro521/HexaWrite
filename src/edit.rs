//! Changes to a text. Places in it are (paragraph, character) pairs.

use crate::model::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub para: usize,
    pub ch: usize,
}
impl Pos {
    pub fn new(para: usize, ch: usize) -> Self {
        Self { para, ch }
    }
}

fn at(d: &mut Document, i: usize) -> &mut Para {
    Arc::make_mut(&mut d.paras[i])
}
pub fn end(d: &Document) -> Pos {
    let p = d.paras.len() - 1;
    Pos::new(p, d.paras[p].len())
}
/// Keeps a place valid after the text changed underneath it.
pub fn clamp(d: &Document, p: Pos) -> Pos {
    let para = p.para.min(d.paras.len() - 1);
    Pos::new(para, p.ch.min(d.paras[para].len()))
}

/// Splits so that a run starts exactly at `ch`; returns that run's index.
fn split_run(p: &mut Para, ch: usize) -> usize {
    let mut at = 0;
    for i in 0..p.runs.len() {
        let n = p.runs[i].text.chars().count();
        if ch == at {
            return i;
        }
        if ch < at + n {
            let byte = p.runs[i].text.char_indices().nth(ch - at).unwrap().0;
            let tail = p.runs[i].text.split_off(byte);
            let style = p.runs[i].style.clone();
            p.runs.insert(i + 1, Run { text: tail, style });
            return i + 1;
        }
        at += n;
    }
    p.runs.len()
}
/// Merges equal neighbours and drops empty runs, keeping at least one.
pub fn tidy(p: &mut Para) {
    let fallback = p.runs.first().map(|r| r.style.clone()).unwrap_or_default().beside();
    let mut out: Vec<Run> = vec![];
    for r in p.runs.drain(..) {
        if r.text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(l) if l.style == r.style && r.style.note.is_none() => l.text.push_str(&r.text),
            _ => out.push(r),
        }
    }
    if out.is_empty() {
        out.push(Run { text: String::new(), style: fallback });
    }
    p.runs = out;
}

/// Style that typing at `p` would use: that of the character before it.
pub fn style_at(d: &Document, p: Pos) -> Style {
    let para = &d.paras[p.para];
    let mut at = 0;
    let mut found = &para.runs[para.runs.len() - 1].style;
    for r in &para.runs {
        let n = r.text.chars().count();
        if p.ch <= at + n && (p.ch > at || p.ch == 0) {
            found = &r.style;
            break;
        }
        at += n;
    }
    // Typing after a link does not make it longer.
    let after = found.link.is_some() && (p.ch == 0 || p.ch == at + para.runs.iter().find(|r| std::ptr::eq(&r.style, found)).map_or(0, |r| r.text.chars().count()));
    let mut s = found.clone().beside();
    if after {
        s.link = None;
    }
    s
}

/// Puts text in. A line break in it starts a new paragraph.
pub fn insert(d: &mut Document, pos: Pos, text: &str, style: &Style) -> Pos {
    let mut pos = pos;
    if d.paras[pos.para].picture.is_some() {
        pos = split(d, pos);
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let note = style.note.is_some() && text.chars().eq([NOTE]);
    let style = if note { style.clone() } else { style.clone().beside() };
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            pos = split(d, pos);
        }
        let line: String = line.chars().filter(|c| (note || *c != NOTE) && !c.is_control() || matches!(c, '\t' | '\u{b}')).collect();
        if line.is_empty() {
            continue;
        }
        let p = at(d, pos.para);
        let i = split_run(p, pos.ch);
        pos.ch += line.chars().count();
        p.runs.insert(i, Run { text: line, style: style.clone() });
        tidy(p);
    }
    pos
}

/// Enter: the rest of the paragraph becomes a new one.
pub fn split(d: &mut Document, pos: Pos) -> Pos {
    let style = style_at(d, pos);
    let last = pos.ch == d.paras[pos.para].len();
    let p = at(d, pos.para);
    let mut next = p.clone();
    next.fresh = false;
    if p.picture.is_some() {
        next = Para { cell: p.cell, align: p.align, ..Default::default() };
    } else {
        let i = split_run(p, pos.ch);
        next.runs = p.runs.split_off(i);
        for q in [&mut *p, &mut next] {
            if q.runs.is_empty() {
                q.runs.push(Run { text: String::new(), style: style.clone() });
            }
            tidy(q);
        }
        // Plain text follows a heading.
        if last && !matches!(p.kind, Kind::Text | Kind::Quote | Kind::Code) {
            next = Para { cell: p.cell, line: p.line, ..Default::default() };
        }
    }
    d.paras.insert(pos.para + 1, Arc::new(next));
    Pos::new(pos.para + 1, 0)
}

/// Makes the table of contents, or makes it anew where it is. `at`: the paragraph it goes in front of.
/// Without headings, only an old one is taken away. Returns the paragraph behind it.
pub fn contents(d: &mut Document, at: usize) -> usize {
    let old = d.paras.iter().position(|p| p.contents);
    let fresh = old.is_some_and(|i| d.paras[i].fresh);
    d.paras.retain(|p| !p.contents);
    let at = old.unwrap_or(at).min(d.paras.len());
    let heads = |d: &Document| d.paras.iter().enumerate().filter(|(_, p)| !p.contents && !p.is_empty()).filter_map(|(i, p)| Some((i, p.kind.level()?, p.title()))).collect::<Vec<_>>();
    let all = heads(d);
    let mut end = at;
    if !all.is_empty() {
        let mut title = Para { contents: true, fresh, after: Some(6.0), ..Para::new("Contents") };
        (title.runs[0].style.bold, title.runs[0].style.size) = (Some(true), Some((d.size * 1.3).round()));
        let line = |level: usize| Para { contents: true, level: level.saturating_sub(1) as u8, after: Some(2.0), ..Default::default() };
        end += all.len() + 1;
        d.paras.splice(at..at, std::iter::once(title).chain(all.iter().map(|h| line(h.1))).map(Arc::new));
        // The contents themselves move the headings, so the pages are looked up again.
        let mut last = vec![];
        for _ in 0..4 {
            let l = crate::layout::layout(d, crate::layout::Paper::Pages, &mut Default::default());
            let texts: Vec<String> = heads(d).iter().map(|(i, _, t)| format!("{}\t{}", t.replace(['\t', '\u{b}'], " "), l.rows[l.of[*i].start].page + 1)).collect();
            if texts == last {
                break;
            }
            for (i, t) in texts.iter().enumerate() {
                super::edit::at(d, at + 1 + i).runs = vec![Run { text: t.clone(), style: Style::default() }];
            }
            last = texts;
        }
    }
    d.fix();
    end
}

/// Joins a paragraph with the next one.
fn join(d: &mut Document, i: usize) {
    let next = d.paras.remove(i + 1);
    let p = at(d, i);
    if p.is_empty() && p.picture.is_none() {
        // An empty line in front leaves no trace.
        let (cell, fresh) = (p.cell, p.fresh);
        *p = (*next).clone();
        (p.cell, p.fresh) = (cell, fresh);
        return;
    }
    p.runs.extend(next.runs.iter().cloned());
    tidy(p);
}
fn trim(p: &mut Para, from: usize, to: usize) {
    if from >= to {
        return;
    }
    let i = split_run(p, from);
    let j = split_run(p, to);
    let keep = p.runs[i.min(p.runs.len() - 1)].style.clone();
    p.runs.drain(i..j);
    if p.runs.is_empty() {
        p.runs.push(Run { text: String::new(), style: keep });
    }
    tidy(p);
}

/// Takes away what is between two places. Cells of tables are emptied, but stay.
pub fn delete(d: &mut Document, a: Pos, z: Pos) -> Pos {
    let (a, z) = (a.min(z), a.max(z));
    if a == z {
        return a;
    }
    if a.para == z.para {
        trim(at(d, a.para), a.ch, z.ch);
        return a;
    }
    let same = d.together(a.para, z.para);
    trim(at(d, z.para), 0, z.ch);
    if z.ch > 0 || !same {
        at(d, z.para).picture = None;
    }
    let n = d.paras[a.para].len();
    trim(at(d, a.para), a.ch, n);
    if a.ch == 0 && d.paras[a.para].picture.is_some() {
        let p = at(d, a.para);
        *p = Para { cell: p.cell, ..Default::default() };
    }
    if same {
        d.paras.drain(a.para + 1..z.para);
        if d.paras[a.para].picture.is_none() && d.paras[a.para + 1].picture.is_none() {
            join(d, a.para);
        }
    } else {
        let mut i = a.para + 1;
        let mut end = z.para;
        while i < end {
            let c = d.paras[i].cell;
            if c.is_none() || d.paras[i - 1].cell == c {
                d.paras.remove(i);
                end -= 1;
            } else {
                *at(d, i) = Para { cell: c, ..Default::default() };
                i += 1;
            }
        }
    }
    d.fix();
    clamp(d, a)
}
/// The backspace key.
pub fn back(d: &mut Document, p: Pos) -> Pos {
    if p.ch > 0 {
        return delete(d, Pos::new(p.para, p.ch - 1), p);
    }
    let para = &d.paras[p.para];
    if para.picture.is_some() {
        let q = at(d, p.para);
        *q = Para { cell: q.cell, ..Default::default() };
        d.fix();
        return p;
    }
    if para.list != List::None || para.level > 0 {
        let q = at(d, p.para);
        if q.list != List::None {
            q.list = List::None;
        } else {
            q.level -= 1;
        }
        return p;
    }
    if para.fresh {
        at(d, p.para).fresh = false;
        return p;
    }
    if p.para == 0 {
        return p;
    }
    if !d.together(p.para - 1, p.para) {
        // Nothing is joined with a table, but an empty line can go.
        if para.cell.is_none() && para.is_empty() && p.para + 1 < d.paras.len() && d.paras[p.para + 1].cell.is_none() {
            d.paras.remove(p.para);
            return Pos::new(p.para - 1, d.paras[p.para - 1].len());
        }
        return p;
    }
    if d.paras[p.para - 1].picture.is_some() {
        if d.paras[p.para].is_empty() {
            d.paras.remove(p.para);
        } else {
            d.paras.remove(p.para - 1);
            d.fix();
        }
        return Pos::new(p.para - 1, 0);
    }
    let ch = d.paras[p.para - 1].len();
    join(d, p.para - 1);
    Pos::new(p.para - 1, ch)
}
/// The delete key.
pub fn forward(d: &mut Document, p: Pos) -> Pos {
    if d.paras[p.para].picture.is_some() {
        return back(d, Pos::new(p.para, 0));
    }
    if p.ch < d.paras[p.para].len() {
        return delete(d, p, Pos::new(p.para, p.ch + 1));
    }
    if p.para + 1 < d.paras.len() && d.together(p.para, p.para + 1) {
        if d.paras[p.para + 1].picture.is_some() {
            d.paras.remove(p.para + 1);
            d.fix();
        } else {
            join(d, p.para);
        }
    }
    p
}

/// Applies `f` to each run in the range, and to empty paragraphs inside it.
pub fn restyle(d: &mut Document, a: Pos, z: Pos, mut f: impl FnMut(&mut Style)) {
    let (a, z) = (a.min(z), a.max(z));
    for i in a.para..=z.para {
        let p = at(d, i);
        let from = if i == a.para { a.ch } else { 0 };
        let to = if i == z.para { z.ch } else { p.len() };
        if p.is_empty() {
            f(&mut p.runs[0].style);
            continue;
        }
        let s = split_run(p, from);
        let e = split_run(p, to);
        for r in &mut p.runs[s..e] {
            let note = r.style.note.take();
            f(&mut r.style);
            // The number of a footnote stays raised.
            if note.is_some() {
                (r.style.note, r.style.raise) = (note, 1);
            }
        }
        tidy(p);
    }
}
/// The styles of all letters in the range.
pub fn styles(d: &Document, a: Pos, z: Pos) -> Vec<(usize, Style)> {
    let (a, z) = (a.min(z), a.max(z));
    let mut out = vec![];
    for i in a.para..=z.para {
        let mut n = 0;
        for r in &d.paras[i].runs {
            let len = r.text.chars().count();
            let (s, e) = (n, n + len);
            n = e;
            if (i > a.para || e > a.ch) && (i < z.para || s < z.ch) || (len == 0 && a.para != z.para) {
                out.push((i, r.style.clone()));
            }
        }
    }
    if out.is_empty() { vec![(a.para, style_at(d, a))] } else { out }
}

/// The part between two places, with its look.
pub fn slice(d: &Document, a: Pos, z: Pos) -> Vec<Para> {
    let (a, z) = (a.min(z), a.max(z));
    let mut out: Vec<Para> = d.paras[a.para..=z.para].iter().map(|p| (**p).clone()).collect();
    let last = out.len() - 1;
    let n = out[last].len();
    trim(&mut out[last], z.ch, n);
    trim(&mut out[0], 0, a.ch);
    out
}
pub fn slice_text(d: &Document, a: Pos, z: Pos) -> String {
    Document { paras: slice(d, a, z).into_iter().map(Arc::new).collect(), ..Default::default() }.plain_from(d.notes().take_while(|n| (n.0, n.1) < (a.min(z).para, a.min(z).ch)).count() + 1)
}
/// Puts a footnote in, or gives an old one in front of `pos` a new text. An empty text takes it away.
pub fn note(d: &mut Document, pos: Pos, old: bool, text: &str) -> Pos {
    if old {
        let a = Pos::new(pos.para, pos.ch - 1);
        if text.is_empty() {
            return delete(d, a, pos);
        }
        let p = at(d, pos.para);
        let i = split_run(p, a.ch);
        if p.runs[i].style.note.is_some() {
            p.runs[i].style.note = Some(text.into());
        }
        return pos;
    }
    if text.is_empty() {
        return pos;
    }
    let style = Style { note: Some(text.into()), raise: 1, link: None, underline: false, ..style_at(d, pos) };
    insert(d, pos, &NOTE.to_string(), &style)
}
/// Puts copied paragraphs in. Their tables become plain paragraphs.
pub fn insert_paras(d: &mut Document, pos: Pos, paras: &[Para]) -> Pos {
    let mut pos = pos;
    for (i, p) in paras.iter().enumerate() {
        if i > 0 {
            pos = split(d, pos);
        }
        let q = at(d, pos.para);
        if i > 0 && i + 1 < paras.len() || q.is_empty() && q.picture.is_none() {
            let cell = q.cell;
            let rest = std::mem::take(&mut q.runs);
            *q = Para { cell, fresh: false, runs: rest, ..p.clone() };
            q.picture = None;
        }
        if let Some(s) = p.picture {
            if !d.pictures.contains_key(&s.id) {
                continue;
            }
            if !d.paras[pos.para].is_empty() {
                pos = split(d, pos);
            }
            at(d, pos.para).picture = Some(s);
            if i + 1 == paras.len() {
                pos = split(d, pos);
            }
            continue;
        }
        for r in &p.runs {
            pos = insert(d, pos, &r.text, &r.style);
        }
    }
    d.fix();
    clamp(d, pos)
}

pub fn left(d: &Document, p: Pos) -> Pos {
    if p.ch > 0 {
        Pos::new(p.para, p.ch - 1)
    } else if p.para > 0 {
        Pos::new(p.para - 1, d.paras[p.para - 1].len())
    } else {
        p
    }
}
pub fn right(d: &Document, p: Pos) -> Pos {
    if p.ch < d.paras[p.para].len() {
        Pos::new(p.para, p.ch + 1)
    } else if p.para + 1 < d.paras.len() {
        Pos::new(p.para + 1, 0)
    } else {
        p
    }
}
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\'' | '’')
}
fn chars(d: &Document, i: usize) -> Vec<char> {
    d.paras[i].runs.iter().flat_map(|r| r.text.chars()).collect()
}
pub fn word_left(d: &Document, p: Pos) -> Pos {
    if p.ch == 0 {
        return left(d, p);
    }
    let t = chars(d, p.para);
    let mut i = p.ch;
    while i > 0 && !is_word(t[i - 1]) {
        i -= 1;
    }
    while i > 0 && is_word(t[i - 1]) {
        i -= 1;
    }
    Pos::new(p.para, i)
}
pub fn word_right(d: &Document, p: Pos) -> Pos {
    let t = chars(d, p.para);
    if p.ch == t.len() {
        return right(d, p);
    }
    let mut i = p.ch;
    while i < t.len() && is_word(t[i]) {
        i += 1;
    }
    while i < t.len() && !is_word(t[i]) {
        i += 1;
    }
    Pos::new(p.para, i)
}
pub fn word_at(d: &Document, p: Pos) -> (Pos, Pos) {
    let t = chars(d, p.para);
    let (mut s, mut e) = (p.ch.min(t.len()), p.ch.min(t.len()));
    while s > 0 && is_word(t[s - 1]) {
        s -= 1;
    }
    while e < t.len() && is_word(t[e]) {
        e += 1;
    }
    if s == e && e < t.len() {
        e += 1;
    }
    (Pos::new(p.para, s), Pos::new(p.para, e))
}

/// Matches of `needle`, none spanning paragraphs.
pub fn find(d: &Document, needle: &str, case: bool) -> Vec<(Pos, Pos)> {
    // Folding one character to one keeps indices aligned with the original text.
    let fold = |c: char| if case { c } else { c.to_lowercase().next().unwrap_or(c) };
    let n: Vec<char> = needle.chars().map(fold).collect();
    let mut out = vec![];
    if n.is_empty() {
        return out;
    }
    for pi in 0..d.paras.len() {
        let t: Vec<char> = d.paras[pi].runs.iter().flat_map(|r| r.text.chars()).map(fold).collect();
        let mut i = 0;
        while i + n.len() <= t.len() {
            if t[i..i + n.len()] == n[..] {
                out.push((Pos::new(pi, i), Pos::new(pi, i + n.len())));
                i += n.len();
            } else {
                i += 1;
            }
        }
    }
    out
}

// Tables -------------------------------------------------------------------------

/// Adds a table after a paragraph. Returns the place of its first cell.
pub fn add_table(d: &mut Document, pos: Pos, rows: usize, cols: usize) -> Pos {
    let id = d.next;
    d.next += 1;
    d.tables.insert(id, Table { cols: vec![1.0; cols], head: true });
    let mut i = pos.para;
    // Not inside another table: after it.
    if let Some(c) = d.paras[i].cell {
        while d.paras.get(i + 1).is_some_and(|p| p.cell.is_some_and(|e| e.table == c.table)) {
            i += 1;
        }
    }
    let first = if d.paras[i].is_empty() && d.paras[i].cell.is_none() && d.paras[i].picture.is_none() { i } else { i + 1 };
    let cells = (0..rows * cols).map(|n| Arc::new(Para { after: Some(0.0), cell: Some(Cell { table: id, row: (n / cols) as u16, col: (n % cols) as u16 }), ..Default::default() }));
    d.paras.splice(first..first, cells);
    d.fix();
    Pos::new(first, 0)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grid {
    RowAbove,
    RowBelow,
    ColLeft,
    ColRight,
    DropRow,
    DropCol,
    DropAll,
}
/// Changes the rows and columns around the place. Returns where the cursor goes.
pub fn grid(d: &mut Document, pos: Pos, what: Grid) -> Pos {
    let Some(c) = d.paras[pos.para].cell else { return pos };
    let (rows, cols) = (d.rows(c.table), d.tables[&c.table].cols.len());
    let what = match what {
        Grid::DropRow if rows == 1 => Grid::DropAll,
        Grid::DropCol if cols == 1 => Grid::DropAll,
        w => w,
    };
    let each = |d: &mut Document, f: &dyn Fn(&mut Cell)| {
        for p in d.paras.iter_mut().filter(|p| p.cell.is_some_and(|e| e.table == c.table)) {
            f(Arc::make_mut(p).cell.as_mut().unwrap());
        }
    };
    let mut to = c;
    match what {
        Grid::RowAbove | Grid::RowBelow => {
            if rows >= 4999 {
                return pos;
            }
            let new = c.row + (what == Grid::RowBelow) as u16;
            each(d, &|e| e.row += (e.row >= new) as u16);
            let at = d.paras.iter().position(|p| p.cell.is_some_and(|e| e.table == c.table && e.row > new)).unwrap_or_else(|| d.paras.iter().rposition(|p| p.cell.is_some_and(|e| e.table == c.table)).unwrap() + 1);
            d.paras.insert(at, Arc::new(Para { after: Some(0.0), cell: Some(Cell { row: new, col: 0, ..c }), ..Default::default() }));
            to = Cell { row: new, col: 0, ..c };
        }
        Grid::ColLeft | Grid::ColRight => {
            if cols >= 60 {
                return pos;
            }
            let new = c.col + (what == Grid::ColRight) as u16;
            each(d, &|e| e.col += (e.col >= new) as u16);
            let t = d.tables.get_mut(&c.table).unwrap();
            let w = t.cols[c.col as usize];
            t.cols.insert(new as usize, w);
            to = Cell { col: new, ..c };
        }
        Grid::DropRow => {
            d.paras.retain(|p| p.cell.is_none_or(|e| e.table != c.table || e.row != c.row));
            each(d, &|e| e.row -= (e.row > c.row) as u16);
            to.row = c.row.min(rows as u16 - 2);
        }
        Grid::DropCol => {
            d.paras.retain(|p| p.cell.is_none_or(|e| e.table != c.table || e.col != c.col));
            each(d, &|e| e.col -= (e.col > c.col) as u16);
            d.tables.get_mut(&c.table).unwrap().cols.remove(c.col as usize);
            to.col = c.col.min(cols as u16 - 2);
        }
        Grid::DropAll => {
            let first = d.paras.iter().position(|p| p.cell.is_some_and(|e| e.table == c.table)).unwrap();
            d.paras.retain(|p| p.cell.is_none_or(|e| e.table != c.table));
            d.fix();
            return clamp(d, Pos::new(first, 0));
        }
    }
    d.fix();
    Pos::new(d.paras.iter().position(|p| p.cell == Some(to)).unwrap_or(pos.para.min(d.paras.len() - 1)), 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(t: &str) -> Document {
        Document::from_text(t)
    }
    fn bold(s: &mut Style) {
        s.bold = Some(true);
    }

    #[test]
    fn typing_and_joining() {
        let mut d = doc("héllo");
        let p = insert(&mut d, Pos::new(0, 2), "X\nY", &Style::default());
        assert_eq!((d.plain().as_str(), p), ("héX\nYllo", Pos::new(1, 1)));
        assert_eq!(back(&mut d, Pos::new(1, 0)), Pos::new(0, 3));
        assert_eq!(d.plain(), "héXYllo");
        assert_eq!(forward(&mut d, Pos::new(0, 6)), Pos::new(0, 6));
        assert_eq!(d.plain(), "héXYll");
        // A list ends first, then the paragraphs join.
        let mut d = doc("a\nb");
        at(&mut d, 1).list = List::Bullet;
        back(&mut d, Pos::new(1, 0));
        assert!(d.paras.len() == 2 && d.paras[1].list == List::None);
    }
    #[test]
    fn deleting_keeps_styles() {
        let mut d = doc("one\ntwo\nthree");
        restyle(&mut d, Pos::new(2, 0), Pos::new(2, 5), bold);
        delete(&mut d, Pos::new(0, 1), Pos::new(2, 2));
        assert_eq!(d.plain(), "oree");
        assert_eq!(d.paras[0].runs.len(), 2);
        restyle(&mut d, Pos::new(0, 0), Pos::new(0, 4), |s| s.size = Some(40.0));
        for (a, z) in [(0, 4), (1, 3), (0, 1), (3, 4)] {
            let mut e = d.clone();
            delete(&mut e, Pos::new(0, a), Pos::new(0, z));
            let t: String = "oree".chars().enumerate().filter(|(i, _)| *i < a || *i >= z).map(|c| c.1).collect();
            assert_eq!(e.plain(), t);
            assert!(e.paras[0].runs.iter().all(|r| r.style.size == Some(40.0)));
        }
    }
    #[test]
    fn copies() {
        let mut d = doc("one\ntwo\nthree");
        assert_eq!(slice_text(&d, Pos::new(0, 1), Pos::new(2, 2)), "ne\ntwo\nth");
        at(&mut d, 1).kind = Kind::Head2;
        let s = slice(&d, Pos::new(0, 1), Pos::new(2, 2));
        let mut c = doc("[]");
        let p = insert_paras(&mut c, Pos::new(0, 1), &s);
        assert_eq!((c.plain().as_str(), p), ("[ne\ntwo\nth]", Pos::new(2, 2)));
        assert_eq!(c.paras[1].kind, Kind::Head2);
    }
    #[test]
    fn words_and_find() {
        let d = doc("Hello big world");
        assert_eq!(word_right(&d, Pos::new(0, 0)), Pos::new(0, 6));
        assert_eq!(word_left(&d, Pos::new(0, 15)), Pos::new(0, 10));
        assert_eq!(word_at(&d, Pos::new(0, 7)), (Pos::new(0, 6), Pos::new(0, 9)));
        assert_eq!(find(&d, "BIG", false), vec![(Pos::new(0, 6), Pos::new(0, 9))]);
        assert!(find(&d, "BIG", true).is_empty() && d.words() == 3);
    }
    #[test]
    fn enter_after_a_heading_gives_text() {
        let mut d = doc("Big");
        at(&mut d, 0).kind = Kind::Head1;
        split(&mut d, Pos::new(0, 3));
        assert_eq!((d.paras[0].kind, d.paras[1].kind), (Kind::Head1, Kind::Text));
        split(&mut d, Pos::new(0, 1));
        assert_eq!(d.paras[1].kind, Kind::Head1);
    }
    #[test]
    fn tables_stay_whole() {
        let mut d = doc("before\nafter");
        let p = add_table(&mut d, Pos::new(0, 3), 2, 3);
        assert_eq!((p, d.paras.len()), (Pos::new(1, 0), 8));
        for i in 0..6 {
            insert(&mut d, Pos::new(1 + i, 0), &format!("c{i}"), &Style::default());
        }
        assert_eq!(d.plain(), "before\nc0\tc1\tc2\nc3\tc4\tc5\nafter");
        // From outside into the middle: cells are emptied.
        let mut e = d.clone();
        delete(&mut e, Pos::new(0, 3), Pos::new(4, 1));
        assert_eq!(e.plain(), "bef\n\t\t\n3\tc4\tc5\nafter");
        // Around it: it goes.
        let mut e = d.clone();
        delete(&mut e, Pos::new(0, 3), Pos::new(7, 1));
        assert!(e.plain() == "beffter" && e.tables.is_empty());
        // Nothing joins with a cell.
        let mut e = d.clone();
        assert_eq!(back(&mut e, Pos::new(1, 0)), Pos::new(1, 0));
        assert_eq!(back(&mut e, Pos::new(7, 0)), Pos::new(7, 0));
        assert_eq!(e, d);
        let q = grid(&mut d, Pos::new(5, 0), Grid::ColLeft);
        assert_eq!((q, d.plain().as_str()), (Pos::new(6, 0), "before\nc0\t\tc1\tc2\nc3\t\tc4\tc5\nafter"));
        let q = grid(&mut d, Pos::new(1, 0), Grid::RowBelow);
        assert_eq!((q, d.plain().as_str()), (Pos::new(5, 0), "before\nc0\t\tc1\tc2\n\t\t\t\nc3\t\tc4\tc5\nafter"));
        grid(&mut d, Pos::new(1, 0), Grid::DropRow);
        grid(&mut d, Pos::new(1, 0), Grid::RowAbove);
        grid(&mut d, Pos::new(2, 0), Grid::DropCol);
        assert_eq!(d.plain(), "before\n\t\t\n\t\t\nc3\tc4\tc5\nafter");
        grid(&mut d, Pos::new(2, 0), Grid::DropAll);
        assert_eq!(d.plain(), "before\nafter");
        // At the very end there is a line to go on.
        let e2 = end(&d);
        add_table(&mut d, e2, 1, 1);
        assert!(d.paras.last().unwrap().cell.is_none());
    }
    #[test]
    fn pictures_are_like_one_letter() {
        let mut d = doc("a\nb");
        d.pictures.insert(5, Arc::new(Picture { bytes: vec![], w: 10, h: 10 }));
        d.next = 6;
        let p = insert_paras(&mut d, Pos::new(0, 1), &[Para { picture: Some(Shown { id: 5, w: 100.0 }), ..Default::default() }]);
        assert!(d.paras[1].picture.is_some() && p == Pos::new(2, 0), "{p:?}");
        let p = insert(&mut d, Pos::new(1, 0), "x", &Style::default());
        assert_eq!((p, d.plain().as_str()), (Pos::new(2, 1), "a\n\nx\n\nb"));
        back(&mut d, Pos::new(1, 0));
        assert!(d.pictures.is_empty() && d.paras.iter().all(|p| p.picture.is_none()));
    }

    #[test]
    fn footnotes() {
        let mut d = Document::from_text("one two");
        let p = note(&mut d, Pos::new(0, 7), false, "last");
        assert_eq!((p, d.plain().as_str()), (Pos::new(0, 8), "one two[1]"));
        note(&mut d, Pos::new(0, 3), false, "first");
        assert_eq!(d.plain(), "one[1] two[2]");
        assert_eq!(slice_text(&d, Pos::new(0, 5), Pos::new(0, 9)), "two[2]");
        // Typing next to a number does not go into it, and looks leave it a number.
        let s = style_at(&d, Pos::new(0, 4));
        assert_eq!((s.note.clone(), s.raise), (None, 0));
        insert(&mut d, Pos::new(0, 4), "!", &s);
        restyle(&mut d, Pos::new(0, 0), Pos::new(0, 10), |s| *s = Style { bold: Some(true), ..Default::default() });
        assert_eq!(d.plain(), "one[1]! two[2]");
        assert!(d.paras[0].runs.iter().filter(|r| r.style.note.is_some()).all(|r| r.style.raise == 1 && r.text == "\u{fffc}"));
        // Two notes with the same text stay two.
        note(&mut d, Pos::new(0, 4), false, "first");
        assert_eq!(d.plain(), "one[1][2]! two[3]");
        note(&mut d, Pos::new(0, 5), true, "other");
        assert_eq!(d.notes().map(|n| n.2).collect::<Vec<_>>(), ["first", "other", "last"]);
        note(&mut d, Pos::new(0, 5), true, "");
        back(&mut d, Pos::new(0, 4));
        assert_eq!((d.plain().as_str(), d.notes().count()), ("one! two[1]", 1));
        // Nothing of the note is left where it was alone.
        let mut d = Document::default();
        note(&mut d, Pos::default(), false, "x");
        back(&mut d, Pos::new(0, 1));
        assert_eq!(d.paras[0].runs[0].style, Style::default());
        // Signs from elsewhere are not notes.
        let mut d = Document::from_text("a\u{fffc}b");
        insert(&mut d, Pos::new(0, 1), "\u{fffc}c", &Style::default());
        assert_eq!(d.plain(), "acb");
    }
}
