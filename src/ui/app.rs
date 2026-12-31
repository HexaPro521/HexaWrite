//! What the program knows and can do, without drawing it.

use super::dialogs::Dialog;
#[cfg(not(target_arch = "wasm32"))]
use super::recovery::Recovery;
#[cfg(target_arch = "wasm32")]
use super::web::{self, Recovery};
use crate::edit::{self, Grid, Pos};
use crate::layout::{Cache, Layout, Paper, layout};
use crate::model::*;
use crate::{docx, io, pdf, samples};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const TOAST_TIME: f64 = 3.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// None follows the system.
    pub dark: Option<bool>,
    pub motion: Option<bool>,
    pub zoom: f32,
    /// The headings on the left.
    pub outline: bool,
    /// On a phone: whole pages instead of one column as wide as the screen.
    pub pages: bool,
    /// Dark paper. Files and PDFs stay as they are.
    pub night: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { dark: Some(true), motion: None, zoom: 1.0, outline: true, pages: false, night: false }
    }
}

/// What waits until unsaved work is saved or given up.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    New,
    /// One of the texts to start from.
    Sample(usize),
    /// None asks for a file.
    Open(Option<PathBuf>),
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    Word,
    Pdf,
    Text,
    Web,
}

/// What the pointer is doing on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Select,
    /// Moves the line between a column and the next one.
    Column { table: u64, col: usize },
    /// Changes the size of a picture.
    Picture(usize),
    /// Moves one end of the chosen text, by touch.
    Handle { end: bool },
}

#[derive(Default)]
pub struct Find {
    pub open: bool,
    /// The field takes the keys with the next picture.
    pub focus: bool,
    pub what: String,
    pub with: String,
    pub case: bool,
    pub all: Vec<(Pos, Pos)>,
    of: Option<(u64, String, bool)>,
}

#[derive(Clone)]
struct State {
    doc: Document,
    rev: u64,
    at: (Pos, Pos),
}
/// Changes with the same key, one after the other, are undone together.
pub const TYPING: u64 = 1;
pub const ERASING: u64 = 2;

pub struct App {
    pub doc: Document,
    /// Where the next letter goes, and the other end of the chosen text.
    pub cur: Pos,
    pub anchor: Pos,
    /// The column that the arrow keys up and down try to keep.
    goal: Option<f32>,
    /// The look of the next letter, when it was changed without choosing text.
    pub next: Option<Style>,
    /// Letters that the keyboard of the system is still thinking about.
    pub draft: String,

    lay: Layout,
    laid: Option<(u64, Paper)>,
    cache: Cache,
    pub paper: Paper,
    pub act: Option<Act>,
    /// The cursor should come into sight.
    pub reveal: bool,
    /// The page that is in sight, and how many fit on the screen.
    pub page: usize,
    pub screen: f32,
    pub blink: f64,
    pub pics: HashMap<u64, (Arc<Picture>, eframe::egui::TextureHandle)>,
    /// What was copied, with its look.
    clip: Option<(String, Vec<Para>, Vec<(u64, Arc<Picture>)>)>,
    pub find: Find,
    words: Option<(u64, usize)>,

    undo: Vec<State>,
    redo: Vec<State>,
    last_key: Option<u64>,
    pub rev: u64,
    next_rev: u64,
    saved: u64,

    pub path: Option<PathBuf>,
    /// The name of a file of another kind that was opened.
    from: Option<String>,
    pub settings: Settings,
    stored: Settings,
    #[cfg(not(target_arch = "wasm32"))]
    settings_file: Option<PathBuf>,
    pub recovery: Option<Recovery>,
    pub dialog: Dialog,
    pub narrow: bool,
    pub toast: Option<(String, f64)>,
    pub now: f64,
    pub quit: bool,
    /// The browser asks for a file after the frame: these endings.
    pub pick: Option<String>,
    pub graphics: String,
}

impl App {
    pub fn new(data: Option<PathBuf>) -> App {
        #[allow(unused_mut)]
        let mut app = App {
            doc: Document::default(),
            cur: Pos::default(),
            anchor: Pos::default(),
            goal: None,
            next: None,
            draft: String::new(),
            lay: Layout::default(),
            laid: None,
            cache: Cache::default(),
            paper: Paper::Pages,
            act: None,
            reveal: false,
            page: 0,
            screen: 600.0,
            blink: 0.0,
            pics: HashMap::new(),
            clip: None,
            find: Find::default(),
            words: None,
            undo: vec![],
            redo: vec![],
            last_key: None,
            rev: 1,
            next_rev: 2,
            saved: 1,
            path: None,
            from: None,
            settings: Settings::default(),
            stored: Settings::default(),
            #[cfg(not(target_arch = "wasm32"))]
            settings_file: None,
            recovery: None,
            dialog: Dialog::None,
            narrow: false,
            toast: None,
            now: 0.0,
            quit: false,
            pick: None,
            graphics: String::new(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = data {
            let file = dir.join("settings.json");
            app.settings = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            app.stored = app.settings.clone();
            app.settings_file = Some(file);
            let dir = dir.join("recovery");
            let left = Recovery::orphans(&dir);
            if !left.is_empty() {
                app.dialog = Dialog::Recover(left);
            }
            app.recovery = Recovery::new(&dir);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = data;
        app
    }

    pub fn title(&self) -> String {
        format!("{}{} - HexaWrite", if self.dirty() { "● " } else { "" }, self.name())
    }
    pub fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).or(self.from.clone()).unwrap_or("Untitled".into())
    }
    fn stem(&self) -> String {
        Path::new(&self.name()).file_stem().map_or("Untitled".into(), |n| n.to_string_lossy().to_string())
    }
    pub fn dirty(&self) -> bool {
        self.rev != self.saved
    }
    pub fn animated(&self) -> bool {
        self.settings.motion.unwrap_or(!super::motion::reduced())
    }
    pub fn say(&mut self, t: impl Into<String>) {
        self.toast = Some((super::theme::keys(&t.into()), self.now + TOAST_TIME));
    }
    pub fn error(&mut self, t: impl Into<String>) {
        self.dialog = Dialog::Message(t.into());
    }
    pub fn store_settings(&mut self) {
        // Not while the zoom is being dragged.
        if self.settings == self.stored {
            return;
        }
        self.stored = self.settings.clone();
        #[cfg(target_arch = "wasm32")]
        web::save_settings(&serde_json::to_string(&self.settings).unwrap_or_default());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = &self.settings_file {
            let _ = io::write_atomic(f, &serde_json::to_vec_pretty(&self.settings).unwrap_or_default());
        }
    }

    // Changes ------------------------------------------------------------------

    /// Every change of the text goes through here, so that it can be undone.
    pub fn change<R>(&mut self, key: Option<u64>, f: impl FnOnce(&mut Document) -> R) -> R {
        if key.is_none() || key != self.last_key {
            self.undo.push(State { doc: self.doc.clone(), rev: self.rev, at: (self.cur, self.anchor) });
            if self.undo.len() > 300 {
                self.undo.remove(0);
            }
        }
        self.last_key = key;
        self.redo.clear();
        let r = f(&mut self.doc);
        self.rev = self.next_rev;
        self.next_rev += 1;
        (self.cur, self.anchor) = (edit::clamp(&self.doc, self.cur), edit::clamp(&self.doc, self.anchor));
        r
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(s) = from.pop() else { return };
        to.push(State { doc: std::mem::replace(&mut self.doc, s.doc), rev: self.rev, at: (self.cur, self.anchor) });
        self.rev = s.rev;
        self.go_to(s.at.0, false);
        self.anchor = edit::clamp(&self.doc, s.at.1);
    }
    /// The lines and pages of the text as it is now.
    pub fn layout(&mut self) -> &Layout {
        if self.laid != Some((self.rev, self.paper)) {
            self.lay = layout(&self.doc, self.paper, &mut self.cache);
            self.laid = Some((self.rev, self.paper));
        }
        &self.lay
    }
    /// Without making it anew.
    pub fn lines(&self) -> &Layout {
        &self.lay
    }
    pub fn words(&mut self) -> usize {
        match self.words {
            Some((r, n)) if r == self.rev => n,
            _ => {
                let n = self.doc.words();
                self.words = Some((self.rev, n));
                n
            }
        }
    }

    // The cursor -----------------------------------------------------------------

    pub fn chosen(&self) -> Option<(Pos, Pos)> {
        (self.cur != self.anchor).then(|| (self.cur.min(self.anchor), self.cur.max(self.anchor)))
    }
    /// From where to where a change goes: the chosen text, or just the cursor.
    pub fn range(&self) -> (Pos, Pos) {
        (self.cur.min(self.anchor), self.cur.max(self.anchor))
    }
    pub fn go_to(&mut self, p: Pos, choose: bool) {
        self.cur = edit::clamp(&self.doc, p);
        if !choose {
            self.anchor = self.cur;
        }
        (self.goal, self.next, self.last_key, self.reveal, self.blink) = (None, None, None, true, self.now);
    }
    /// After typing: the same step goes on.
    fn put(&mut self, p: Pos) {
        let key = self.last_key;
        let next = self.next.take();
        self.go_to(p, false);
        (self.last_key, self.next) = (key, next);
    }
    pub fn vertical(&mut self, down: bool, choose: bool, screens: bool) {
        let cur = self.cur;
        let start = self.goal;
        let screen = self.screen;
        let l = self.layout();
        let x = start.unwrap_or_else(|| l.cursor(cur).1);
        let mut p = cur;
        let top = l.cursor(cur);
        loop {
            match l.vertical(p, x, down) {
                Some(q) => p = q,
                None if p == cur => {
                    p = l.edge(cur, down);
                    break;
                }
                None => break,
            }
            let c = l.cursor(p);
            if !screens || (c.0 as f32 * l.h.min(1e6) + c.2 - top.0 as f32 * l.h.min(1e6) - top.2).abs() > screen * 0.85 {
                break;
            }
        }
        self.go_to(p, choose);
        self.goal = Some(x);
    }
    pub fn edge(&mut self, end: bool, choose: bool) {
        let cur = self.cur;
        let p = self.layout().edge(cur, end);
        self.go_to(p, choose);
    }
    pub fn choose_all(&mut self) {
        let e = edit::end(&self.doc);
        self.anchor = Pos::default();
        self.go_to(e, true);
        self.reveal = false;
    }

    // Typing ---------------------------------------------------------------------

    /// The look of the next letter.
    pub fn style(&self) -> Style {
        self.next.clone().unwrap_or_else(|| match self.chosen() {
            // Of the first chosen letter.
            Some((a, z)) => edit::styles(&self.doc, a, z)[0].1.clone(),
            None => edit::style_at(&self.doc, self.cur),
        })
    }
    pub fn look(&self) -> Look {
        self.doc.look(&self.doc.paras[self.range().0.para], &self.style())
    }
    pub fn para(&self) -> &Para {
        &self.doc.paras[self.cur.para]
    }
    pub fn write(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        let (style, (a, z)) = (self.style(), self.range());
        let key = if a == z { Some(TYPING) } else { None };
        let p = self.change(key, |d| {
            let at = if a == z { a } else { edit::delete(d, a, z) };
            edit::insert(d, at, t, &style)
        });
        self.last_key = Some(TYPING);
        self.put(p);
        if t == " " {
            self.magic();
            // Undo goes back word by word.
            self.last_key = None;
        }
    }
    /// A dash or a number at the start of a line begins a list.
    fn magic(&mut self) {
        let p = self.para();
        if p.list != List::None || p.kind != Kind::Text || p.picture.is_some() || self.cur.ch > 3 {
            return;
        }
        let start: String = p.text().chars().take(self.cur.ch).collect();
        let list = match start.as_str() {
            "- " | "* " => List::Bullet,
            "1. " | "1) " => List::Number,
            _ => return,
        };
        let cur = self.cur;
        let p = self.change(None, |d| {
            let p = edit::delete(d, Pos::new(cur.para, 0), cur);
            Arc::make_mut(&mut d.paras[p.para]).list = list;
            p
        });
        self.put(p);
    }
    pub fn enter(&mut self, style: bool) {
        let (a, z) = self.range();
        let p = &self.doc.paras[a.para];
        if a == z && p.is_empty() && p.picture.is_none() && (p.list != List::None || p.level > 0) {
            // An empty point ends the list.
            self.change(None, |d| edit::back(d, Pos::new(a.para, 0)));
            return;
        }
        if style {
            return self.write("\u{b}");
        }
        let look = self.style();
        let p = self.change(None, |d| {
            let at = if a == z { a } else { edit::delete(d, a, z) };
            let p = edit::split(d, at);
            let q = Arc::make_mut(&mut d.paras[p.para]);
            // The look goes on in the next line, but not that of a heading.
            if q.is_empty() && q.picture.is_none() && !(q.kind == Kind::Text && d.paras[at.para].kind != Kind::Text) {
                Arc::make_mut(&mut d.paras[p.para]).runs[0].style = Style { link: None, ..look };
            }
            p
        });
        self.go_to(p, false);
    }
    pub fn erase(&mut self, back: bool, word: bool) {
        let (a, z) = self.range();
        let cur = self.cur;
        let p = if a != z {
            self.change(None, |d| edit::delete(d, a, z))
        } else if word {
            let to = if back { edit::word_left(&self.doc, cur) } else { edit::word_right(&self.doc, cur) };
            // Never across the edge of a paragraph.
            if to.para != cur.para {
                return self.erase(back, false);
            }
            self.change(Some(ERASING), |d| edit::delete(d, cur, to))
        } else {
            if (back && cur == Pos::default() && self.para().list == List::None && self.para().level == 0) || (!back && cur == edit::end(&self.doc) && self.para().picture.is_none()) {
                return;
            }
            self.change(Some(ERASING), |d| if back { edit::back(d, cur) } else { edit::forward(d, cur) })
        };
        self.put(p);
    }
    pub fn tab(&mut self, back: bool) {
        let p = self.para();
        if let Some(c) = p.cell {
            let i = self.cur.para;
            let other = |p: &Arc<Para>| p.cell != Some(c);
            let to = if back { self.doc.paras[..i].iter().rposition(other) } else { self.doc.paras[i..].iter().position(other).map(|n| i + n) };
            match to {
                Some(t) if self.doc.paras[t].cell.is_some_and(|e| e.table == c.table) => self.go_to(Pos::new(t, if back { self.doc.paras[t].len() } else { 0 }), false),
                // After the last cell comes a new row.
                _ if !back => self.grid(Grid::RowBelow),
                _ => {}
            }
        } else if self.chosen().is_some() || (p.list != List::None && self.cur.ch == 0) || back {
            self.indent(!back);
        } else {
            self.write("\t");
        }
    }
    pub fn copy(&mut self) -> Option<String> {
        let (a, z) = self.chosen()?;
        let t = edit::slice_text(&self.doc, a, z);
        let paras = edit::slice(&self.doc, a, z);
        let pics = paras.iter().filter_map(|p| p.picture).filter_map(|s| Some((s.id, self.doc.pictures.get(&s.id)?.clone()))).collect();
        self.clip = Some((t.clone(), paras, pics));
        // An empty clipboard would give nothing to paste.
        Some(if t.is_empty() { " ".into() } else { t })
    }
    pub fn paste(&mut self, t: &str) {
        let (a, z) = self.range();
        let same = |x: &str| x.replace("\r\n", "\n");
        let rich = self.clip.clone().filter(|c| same(&c.0) == same(t) || (c.0.is_empty() && t == " "));
        let style = self.style();
        let p = self.change(None, |d| {
            let at = if a == z { a } else { edit::delete(d, a, z) };
            match rich {
                Some((_, mut paras, pics)) => {
                    // The picture may have gone, or belong to another text.
                    for (id, p) in pics {
                        let new = d.pictures.iter().find(|q| q.1.bytes == p.bytes).map_or(d.next, |q| *q.0);
                        d.next = d.next.max(new + 1);
                        d.pictures.insert(new, p);
                        paras.iter_mut().filter_map(|p| p.picture.as_mut()).filter(|s| s.id == id).for_each(|s| s.id = new);
                    }
                    edit::insert_paras(d, at, &paras)
                }
                None => edit::insert(d, at, t.strip_suffix('\n').unwrap_or(t), &style),
            }
        });
        self.go_to(p, false);
    }

    // Looks ------------------------------------------------------------------------

    pub fn restyle(&mut self, f: impl Fn(&mut Style)) {
        let (a, z) = self.range();
        if a == z {
            let mut s = self.style();
            f(&mut s);
            if self.para().is_empty() {
                let i = a.para;
                self.change(None, |d| Arc::make_mut(&mut d.paras[i]).runs[0].style = s.clone());
            }
            self.next = Some(s);
            return;
        }
        self.change(None, |d| edit::restyle(d, a, z, f));
    }
    /// Whether all chosen letters are like this.
    pub fn every(&self, f: impl Fn(&Look, &Style) -> bool) -> bool {
        match self.chosen() {
            Some((a, z)) if self.next.is_none() => edit::styles(&self.doc, a, z).iter().all(|(i, s)| f(&self.doc.look(&self.doc.paras[*i], s), s)),
            _ => f(&self.look(), &self.style()),
        }
    }
    pub fn is_bold(&self) -> bool {
        self.every(|l, _| l.face.0 % 2 == 1)
    }
    pub fn is_italic(&self) -> bool {
        self.every(|l, _| l.face.0 % 4 >= 2)
    }
    pub fn bold(&mut self) {
        let on = !self.is_bold();
        self.restyle(|s| s.bold = Some(on));
    }
    pub fn italic(&mut self) {
        let on = !self.is_italic();
        self.restyle(|s| s.italic = Some(on));
    }
    pub fn underline(&mut self) {
        let on = !self.every(|_, s| s.underline);
        self.restyle(|s| s.underline = on);
    }
    pub fn strike(&mut self) {
        let on = !self.every(|_, s| s.strike);
        self.restyle(|s| s.strike = on);
    }
    pub fn raise(&mut self, n: i8) {
        let on = !self.every(|_, s| s.raise == n);
        self.restyle(|s| s.raise = if on { n } else { 0 });
    }
    pub fn paras(&mut self, f: impl Fn(&mut Para)) {
        let (a, z) = self.range();
        self.change(None, |d| d.paras[a.para..=z.para].iter_mut().for_each(|p| f(Arc::make_mut(p))));
        self.blink = self.now;
    }
    pub fn kind(&mut self, k: Kind) {
        self.paras(|p| {
            // Room that was set by hand would not fit the new kind.
            (p.kind, p.before, p.after) = (k, None, if p.cell.is_some() { Some(0.0) } else { None });
            if k != Kind::Text {
                p.list = List::None;
            }
        });
    }
    pub fn list(&mut self, l: List) {
        let to = if self.para().list == l { List::None } else { l };
        self.paras(|p| p.list = if p.picture.is_none() { to } else { List::None });
    }
    pub fn indent(&mut self, more: bool) {
        self.paras(|p| p.level = if more { (p.level + 1).min(8) } else { p.level.saturating_sub(1) });
    }
    pub fn clean(&mut self) {
        self.restyle(|s| *s = Style { link: s.link.clone(), ..Default::default() });
    }

    // Things in the text -------------------------------------------------------------

    pub fn grid(&mut self, g: Grid) {
        let cur = self.cur;
        let p = self.change(None, |d| edit::grid(d, cur, g));
        self.go_to(p, false);
    }
    pub fn table(&mut self, rows: usize, cols: usize) {
        let cur = self.cur;
        let p = self.change(None, |d| edit::add_table(d, cur, rows, cols));
        self.go_to(p, false);
    }
    /// Puts the table of contents in, or renews it.
    pub fn contents(&mut self) {
        if self.doc.paras.iter().all(|p| p.kind.level().is_none() || p.is_empty()) {
            return self.say("The contents are made of the headings. Give some lines the look of a heading first");
        }
        if self.para().cell.is_some() && !self.has_contents() {
            return self.say("The contents cannot be inside a table");
        }
        let at = self.cur.para + (self.cur.ch > 0) as usize;
        let end = self.change(None, |d| edit::contents(d, at));
        self.go_to(Pos::new(end.min(self.doc.paras.len() - 1), 0), false);
    }
    pub fn has_contents(&self) -> bool {
        self.doc.paras.iter().any(|p| p.contents)
    }
    /// The numbers of the pages have to be right in what is given away.
    fn renew_contents(&mut self) {
        if !self.has_contents() {
            return;
        }
        let mut d = self.doc.clone();
        edit::contents(&mut d, 0);
        if d.paras != self.doc.paras {
            let first = d.paras.iter().position(|p| p.contents).unwrap_or(0);
            let (more, before) = (d.paras.len() as i64 - self.doc.paras.len() as i64, (self.cur, self.anchor));
            self.change(None, |x| *x = d);
            let moved = |p: Pos| if p.para > first { Pos::new((p.para as i64 + more).max(0) as usize, p.ch) } else { p };
            (self.cur, self.anchor) = (edit::clamp(&self.doc, moved(before.0)), edit::clamp(&self.doc, moved(before.1)));
        }
    }
    pub fn page_break(&mut self) {
        if self.para().cell.is_some() {
            return self.say("A new page cannot start inside a table");
        }
        let (a, z) = self.range();
        let p = self.change(None, |d| {
            let at = if a == z { a } else { edit::delete(d, a, z) };
            let p = if at.ch == 0 && !d.paras[at.para].is_empty() { at } else { edit::split(d, at) };
            Arc::make_mut(&mut d.paras[p.para]).fresh = true;
            p
        });
        self.go_to(p, false);
    }
    pub fn picture(&mut self, bytes: Vec<u8>) {
        let pic = match Picture::read(bytes) {
            Ok(p) => p,
            Err(e) => return self.error(e),
        };
        let g = &self.doc.page;
        // Two thirds of a page at most, and not larger than it is.
        let w = (pic.w as f32 * 0.75).min(g.w - g.left - g.right).min((g.h - g.top - g.bottom) * 0.66 * pic.w as f32 / pic.h as f32).max(8.0);
        let (a, z) = self.range();
        let p = self.change(None, |d| {
            let id = d.next;
            d.next += 1;
            d.pictures.insert(id, Arc::new(pic));
            let at = if a == z { a } else { edit::delete(d, a, z) };
            edit::insert_paras(d, at, &[Para { picture: Some(Shown { id, w }), ..Default::default() }])
        });
        self.go_to(p, false);
    }
    pub fn ask_picture(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.pick = Some("image/*".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &io::PICTURES).pick_file() {
            self.arrive(&p, true);
        }
    }
    /// The link at the cursor.
    pub fn link(&self) -> Option<String> {
        let (a, z) = self.range();
        let s = |p| edit::styles(&self.doc, p, p)[0].1.link.clone();
        if a != z { edit::styles(&self.doc, a, z).iter().find_map(|s| s.1.link.clone()) } else { self.link_at(a).map(|l| l.2).or_else(|| s(a)) }
    }
    /// The whole link that a place is in.
    pub fn link_at(&self, p: Pos) -> Option<(Pos, Pos, String)> {
        let mut at = 0;
        let runs = &self.doc.paras[p.para].runs;
        for (i, r) in runs.iter().enumerate() {
            let n = r.text.chars().count();
            if r.style.link.is_some() && p.ch >= at && p.ch <= at + n {
                let same = |r: &&Run| r.style.link == runs[i].style.link;
                let before: usize = runs[..i].iter().rev().take_while(same).map(|r| r.text.chars().count()).sum();
                let after: usize = runs[i..].iter().take_while(same).map(|r| r.text.chars().count()).sum();
                return Some((Pos::new(p.para, at - before), Pos::new(p.para, at + after), r.style.link.clone()?));
            }
            at += n;
        }
        None
    }
    pub fn set_link(&mut self, to: &str) {
        let to = to.trim();
        let full = if to.is_empty() || to.contains(':') { to.to_string() } else if to.contains('@') { format!("mailto:{to}") } else { format!("https://{to}") };
        let link = (!to.is_empty()).then_some(full);
        let (mut a, mut z) = self.range();
        if a == z {
            match self.link_at(a) {
                Some((s, e, _)) => (a, z) = (s, e),
                None if link.is_none() => return,
                None => {
                    // Without chosen text, the address itself is written.
                    let style = Style { link, ..self.style() };
                    let p = self.change(None, |d| edit::insert(d, a, to, &style));
                    return self.go_to(p, false);
                }
            }
        }
        self.change(None, |d| edit::restyle(d, a, z, |s| s.link = link.clone()));
    }

    /// The footnote right at the cursor: the place behind it, and its text.
    pub fn note(&self) -> Option<(Pos, String)> {
        let p = &self.doc.paras[self.cur.para];
        p.notes().find(|n| n.0 + 1 == self.cur.ch).or_else(|| p.notes().find(|n| n.0 == self.cur.ch)).map(|n| (Pos::new(self.cur.para, n.0 + 1), n.1.to_string()))
    }
    /// Asks for the text of a new footnote, or of the one at the cursor.
    pub fn ask_note(&mut self) {
        let (old, text) = self.note().map_or((None, String::new()), |n| (Some(n.0), n.1));
        self.dialog = super::dialogs::Dialog::Note { old, text };
    }
    pub fn open_note(&mut self, n: usize) {
        let at = self.doc.notes().nth(n).map(|n| (n.0, n.1));
        if let Some((para, ch)) = at {
            self.go_to(Pos::new(para, ch + 1), false);
            self.reveal = false;
            self.ask_note();
        }
    }
    pub fn set_note(&mut self, old: Option<Pos>, text: &str) {
        // A new note stands behind the chosen words.
        let at = old.unwrap_or(self.range().1);
        if self.doc.paras[at.para].picture.is_some() {
            return self.say("A footnote needs text in front of it");
        }
        if old.is_none() && text.trim().is_empty() {
            return;
        }
        let p = self.change(None, |d| edit::note(d, at, old.is_some(), text.trim()));
        self.go_to(p, false);
    }

    // Finding ------------------------------------------------------------------------

    pub fn search(&mut self) {
        let key = (self.rev, self.find.what.clone(), self.find.case);
        if self.find.of.as_ref() != Some(&key) {
            self.find.all = edit::find(&self.doc, &self.find.what, self.find.case);
            self.find.of = Some(key);
        }
    }
    /// The next match, or the one before.
    pub fn find_next(&mut self, back: bool) {
        self.search();
        let (a, z) = self.range();
        let all = &self.find.all;
        let hit = if back { all.iter().rfind(|m| m.0 < a).or(all.last()) } else { all.iter().find(|m| m.0 >= z).or(all.first()) };
        if let Some(&(s, e)) = hit {
            self.anchor = s;
            self.go_to(e, true);
        }
    }
    pub fn replace(&mut self, all: bool) {
        self.search();
        let with = self.find.with.clone();
        if all {
            let list = self.find.all.clone();
            if list.is_empty() {
                return;
            }
            self.change(None, |d| {
                for (a, z) in list.iter().rev() {
                    let s = edit::styles(d, *a, *z)[0].1.clone();
                    edit::delete(d, *a, *z);
                    edit::insert(d, *a, &with, &s);
                }
            });
            self.say(format!("{} replaced", list.len()));
            return;
        }
        if let Some((a, z)) = self.chosen().filter(|c| self.find.all.contains(c)) {
            let p = self.change(None, |d| {
                let s = edit::styles(d, a, z)[0].1.clone();
                edit::delete(d, a, z);
                edit::insert(d, a, &with, &s)
            });
            self.go_to(p, false);
        }
        self.find_next(false);
    }
    /// The headings: level, text, paragraph.
    pub fn heads(&self) -> Vec<(usize, String, usize)> {
        self.doc.paras.iter().enumerate().filter(|(_, p)| !p.is_empty()).filter_map(|(i, p)| {
            let l = if p.kind == Kind::Title { 1 } else { p.kind.level()? };
            Some((l, p.title(), i))
        }).collect()
    }

    // Files ----------------------------------------------------------------------------

    /// Asks first if work would be lost.
    pub fn guard(&mut self, next: Next) {
        if self.dirty() { self.dialog = Dialog::Unsaved(next) } else { self.go(next) }
    }
    pub fn go(&mut self, next: Next) {
        self.dialog = Dialog::None;
        match next {
            Next::New => self.set(Document::default(), None),
            Next::Sample(i) => self.set(samples::ALL[i].1(), None),
            Next::Open(Some(p)) => self.open(&p),
            Next::Open(None) => self.ask_open(),
            Next::Quit => self.quit = true,
        }
    }
    pub fn set(&mut self, d: Document, path: Option<PathBuf>) {
        (self.doc, self.path, self.from) = (d, path, None);
        (self.undo, self.redo) = (vec![], vec![]);
        self.rev = self.next_rev;
        self.next_rev += 1;
        self.saved = self.rev;
        self.go_to(Pos::default(), false);
        self.act = None;
        self.cache = Cache::default();
        self.pics.clear();
        if let Some(r) = &self.recovery {
            r.clear();
        }
    }
    fn read(p: &Path) -> Result<Vec<u8>, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = p;
            Ok(web::take_file())
        }
        #[cfg(not(target_arch = "wasm32"))]
        std::fs::read(p).map_err(|e| e.to_string())
    }
    pub fn open(&mut self, p: &Path) {
        let own = io::extension(p) == io::EXT;
        match Self::read(p).and_then(|b| io::open(p, &b)) {
            Ok(d) => {
                self.set(d, own.then(|| p.into()));
                if !own {
                    // The other file stays as it is.
                    self.from = p.file_name().map(|n| n.to_string_lossy().to_string());
                    self.say("Opened a copy. Saving makes a HexaWrite file, File > Export a Word file.");
                }
            }
            Err(e) => self.error(format!("Cannot open {}.\n{e}", p.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    /// A file that was dropped or picked. Pictures go into the text.
    pub fn arrive(&mut self, p: &Path, ask: bool) {
        if io::PICTURES.contains(&io::extension(p).as_str()) {
            return match Self::read(p) {
                Ok(b) => self.picture(b),
                Err(e) => self.error(e),
            };
        }
        if ask { self.guard(Next::Open(Some(p.into()))) } else { self.open(p) }
    }
    pub fn ask_open(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.pick = Some(io::TEXTS.map(|e| format!(".{e}")).join(","));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = rfd::FileDialog::new().add_filter("Texts", &io::TEXTS).pick_file() {
            self.open(&p);
        }
    }
    /// Returns whether the file was written.
    pub fn save(&mut self, elsewhere: bool) -> bool {
        let p = match &self.path {
            Some(p) if !elsewhere => p.clone(),
            _ => match ask_save(&self.stem(), "HexaWrite texts", io::EXT) {
                Some(p) => p,
                None => return false,
            },
        };
        self.save_to(&p)
    }
    fn put_file(p: &Path, b: &[u8]) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            web::save_file(p, b);
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        io::write_atomic(p, b)
    }
    pub fn save_to(&mut self, p: &Path) -> bool {
        match io::encode(&self.doc).and_then(|b| Self::put_file(p, &b)) {
            Ok(()) => {
                self.saved = self.rev;
                self.path = Some(p.into());
                if let Some(r) = &self.recovery {
                    r.clear();
                }
                self.say(format!("Saved {}", self.name()));
                true
            }
            Err(e) => {
                self.error(e);
                false
            }
        }
    }
    /// Shows where a word is.
    pub fn find_word(&mut self, w: &str) {
        (self.find.open, self.find.what, self.find.case) = (true, w.into(), false);
        self.find_next(false);
    }
    pub fn export(&mut self, kind: Export) {
        let (name, ext) = match kind {
            Export::Word => ("Word files", "docx"),
            Export::Pdf => ("PDF files", "pdf"),
            Export::Text => ("Plain text", "txt"),
            Export::Web => ("Web pages", "html"),
        };
        if let Some(p) = ask_save(&self.stem(), name, ext) {
            self.export_to(kind, &p);
        }
    }
    pub fn export_to(&mut self, kind: Export, p: &Path) {
        self.renew_contents();
        let b = match kind {
            Export::Word => docx::write(&self.doc),
            Export::Pdf => Ok(pdf::write(&self.doc, &self.stem())),
            Export::Text => Ok(io::text(&self.doc)),
            Export::Web => Ok(crate::html::write(&self.doc, &self.stem())),
        };
        let lost = if kind == Export::Pdf { pdf::missing(&self.doc) } else { Default::default() };
        match b.and_then(|b| Self::put_file(p, &b)) {
            Ok(()) if !lost.is_empty() => {
                let some: String = lost.iter().take(12).flat_map(|c| [*c, ' ']).collect();
                self.error(format!("The PDF was made, but these signs are missing in it, because HexaWrite's fonts do not have them:\n{some}\n\nExport a Word file to keep them."));
            }
            Ok(()) => self.say(format!("Made {}", p.file_name().unwrap_or_default().to_string_lossy())),
            Err(e) => self.error(e),
        }
    }
    pub fn autosave(&mut self) {
        let (rev, now) = (self.rev, self.now);
        if !self.dirty() || !self.recovery.as_ref().is_some_and(|r| r.rev != rev && now - r.at > 15.0) {
            return;
        }
        let Ok(b) = io::encode(&self.doc) else { return };
        if let Some(r) = &mut self.recovery
            && r.store(&b)
        {
            (r.rev, r.at) = (rev, now);
        }
    }
    pub fn recover(&mut self, file: &Path) {
        match Recovery::read(file).and_then(|b| io::decode(&b)) {
            Ok(d) => {
                self.set(d, None);
                // It is not saved anywhere the user knows.
                self.saved = 0;
                Recovery::discard(file);
            }
            Err(e) => self.error(format!("This work cannot be recovered: {e}")),
        }
    }
}

fn ask_save(name: &str, kind: &str, ext: &str) -> Option<PathBuf> {
    let name = format!("{name}.{ext}");
    #[cfg(target_arch = "wasm32")]
    {
        let _ = kind;
        Some(name.into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let p = rfd::FileDialog::new().add_filter(kind, &[ext]).set_file_name(name).save_file()?;
        Some(if io::extension(&p) == ext {
            p
        } else {
            let mut n = p.into_os_string();
            n.push(format!(".{ext}"));
            n.into()
        })
    }
}
