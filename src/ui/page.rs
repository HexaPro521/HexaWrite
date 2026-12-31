//! The paper: draws the lines and handles the pointer, the keys and the keyboard of a phone.

use super::app::{Act, App};
use super::theme;
use crate::edit::{self, Pos};
use crate::fonts::Face;
use crate::layout::Paper;
use crate::model::*;
use crate::pdf;
use eframe::egui::{self, Color32, CursorIcon, Event, EventFilter, FontFamily, FontId, Id, ImeEvent, Key, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

const GAP: f32 = 18.0;
/// Points on the screen for a point on paper, at 100 %.
const FULL: f32 = 96.0 / 72.0;

pub fn id() -> Id {
    Id::unique("paper")
}
fn family(f: Face) -> FontFamily {
    FontFamily::Name(format!("paper{}", f.0).into())
}
/// The fonts of the program and those of the paper.
pub fn fonts() -> egui::FontDefinitions {
    let mut f = hexa_ui::fonts();
    let rest = f.families[&FontFamily::Proportional].clone();
    for face in Face::all() {
        let name = face.name();
        f.font_data.insert(name.clone(), Arc::new(egui::FontData::from_static(face.file())));
        let mut all = vec![name];
        all.extend(rest.iter().cloned());
        f.families.insert(family(face), all);
    }
    f
}
/// egui measures sizes differently. This makes its letters as wide as they are on paper.
fn factor(ui: &Ui, f: Face) -> f32 {
    let id = Id::unique(("factor", f.0));
    if let Some(k) = ui.data(|d| d.get_temp(id)) {
        return k;
    }
    let g = ui.painter().layout_no_wrap("n".repeat(100), FontId::new(64.0, family(f)), Color32::WHITE);
    let k = f.width('n') * 6400.0 / g.size().x.max(1.0);
    ui.data_mut(|d| d.insert_temp(id, k));
    k
}
fn color(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
/// Letters on dark paper: dark colours become light.
fn ink(c: Rgb, night: bool) -> Color32 {
    let l = (c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11) / 255.0;
    if !night || l > 0.6 {
        return color(c);
    }
    // Strong colours stay what they are, only lighter.
    let strong = (c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])) as f32 / 255.0;
    let t = (0.86 - l) / (1.0 - l) * (1.0 - 0.55 * strong);
    let m = |v: u8| (v as f32 + (255.0 - v as f32) * t) as u8;
    Color32::from_rgb(m(c[0]), m(c[1]), m(c[2]))
}

struct View {
    rect: Rect,
    scale: f32,
    /// Size of a page on the screen.
    page: Vec2,
    many: bool,
}
impl View {
    fn origin(&self, page: usize) -> Pos2 {
        if self.many { pos2(self.rect.center().x - self.page.x / 2.0, self.rect.top() + GAP + page as f32 * (self.page.y + GAP)) } else { self.rect.min }
    }
    fn at(&self, page: usize, x: f32, y: f32) -> Pos2 {
        self.origin(page) + vec2(x, y) * self.scale
    }
    fn back(&self, p: Pos2, pages: usize) -> (usize, f32, f32) {
        let n = if self.many { ((p.y - self.rect.top() - GAP / 2.0) / (self.page.y + GAP)).floor().clamp(0.0, pages as f32 - 1.0) as usize } else { 0 };
        let d = (p - self.origin(n)) / self.scale;
        (n, d.x, d.y)
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let pal = theme::get(ui.ctx());
    let room = ui.max_rect();
    let phone = app.narrow && !app.settings.pages;
    let zoom = app.settings.zoom;
    let scale = if app.narrow && app.settings.pages { (room.width() - 8.0) / app.doc.page.w * zoom } else { FULL * zoom };
    app.paper = if phone { Paper::Column((room.width() / scale).max(120.0)) } else { Paper::Pages };
    app.screen = room.height() / scale;
    let l = app.layout();
    let (pages, page) = (l.pages, vec2(l.w, l.h) * scale);
    let size = if phone { vec2(room.width(), page.y.max(room.height())) } else { vec2((page.x + if app.narrow { 0.0 } else { 40.0 }).max(room.width()), GAP + pages as f32 * (page.y + GAP)) };
    let night = app.settings.night;
    let paper = if night { Color32::from_gray(0x26) } else { Color32::WHITE };
    ui.painter().rect_filled(room, 0.0, if phone { paper } else { pal.bg });

    let mut area = ScrollArea::both().id_salt("paper").auto_shrink(false);
    // The same words stay in sight when the zoom changes.
    let last = Id::unique("paper-scale");
    let old: Option<(f32, f32)> = ui.data(|d| d.get_temp(last));
    if let Some((s, y)) = old && s != scale {
        area = area.vertical_scroll_offset(y * scale / s);
    }
    let out = area.show_viewport(ui, |ui, _| {
        // By touch, dragging moves the paper.
        let sense = if hexa_ui::touched(ui.ctx()) { Sense::click() } else { Sense::click_and_drag() };
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let r = ui.interact(rect, id(), sense);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MultilineTextInput, true, "Text"));
        let v = View { rect, scale, page, many: !phone };
        pointer(app, ui, &r, &v);
        keyboard(app, ui, &r);
        let l = app.layout();
        let pages = l.pages;
        paint(app, ui, &v, &pal, paper);
        cursor(app, ui, &r, &v, &pal);
        app.page = v.back(ui.clip_rect().center(), pages).0;
    });
    let y = out.state.unclamped_offset().y;
    ui.data_mut(|d| d.insert_temp(last, (scale, y)));
}

/// The line between two columns under the pointer.
fn border(app: &App, page: usize, x: f32, y: f32, near: f32) -> Option<(u64, usize)> {
    app.lines().cells.iter().find(|c| c.page == page && y >= c.y && y < c.y + c.h && (x - c.x - c.w).abs() < near && (c.cell.col as usize + 1) < app.doc.tables.get(&c.cell.table).map_or(0, |t| t.cols.len())).map(|c| (c.cell.table, c.cell.col as usize))
}
/// Page and place of a picture.
fn frame(app: &App, para: usize) -> Option<(usize, Rect)> {
    let l = app.lines();
    let r = l.rows.get(l.of.get(para)?.start)?;
    let (x, w, h) = l.blocks[para].picture?;
    Some((r.page, Rect::from_min_size(pos2(r.x + x, r.y), vec2(w, h))))
}

fn pointer(app: &mut App, ui: &mut Ui, r: &egui::Response, v: &View) {
    let pages = app.layout().pages;
    let touch = hexa_ui::touched(ui.ctx());
    let shift = ui.input(|i| i.modifiers.shift);
    // Handles come first, because they lie above the text.
    if let Some((page, f)) = app.chosen().is_none().then(|| frame(app, app.cur.para)).flatten() {
        let at = v.at(page, f.max.x, f.max.y);
        let h = ui.interact(Rect::from_center_size(at, Vec2::splat(if touch { 40.0 } else { 18.0 })), id().with("size"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeNwSe);
        let para = app.cur.para;
        if h.drag_started() {
            app.act = Some(Act::Picture(para));
        }
        if h.dragged() && let Some(p) = h.interact_pointer_pos() {
            let c = app.para().align;
            let left = v.at(page, f.min.x, 0.0).x;
            let mid = v.at(page, f.center().x, 0.0).x;
            let g = &app.doc.page;
            let most = g.w - g.left - g.right;
            let w = match c {
                Align::Center => (p.x - mid) * 2.0,
                _ => p.x - left,
            } / v.scale;
            let key = Some(h.id.value());
            app.change(key, |d| {
                if let Some(s) = &mut Arc::make_mut(&mut d.paras[para]).picture {
                    s.w = w.clamp(12.0, most);
                }
            });
        }
    }
    if touch && let Some((a, z)) = app.chosen() {
        for (end, p) in [(false, a), (true, z)] {
            let (page, x, y, h) = app.lines().cursor(p);
            let at = v.at(page, x, if end { y + h } else { y }) + vec2(0.0, if end { 9.0 } else { -9.0 });
            let g = ui.interact(Rect::from_center_size(at, Vec2::splat(40.0)), id().with(("end", end)), Sense::drag());
            if g.drag_started() {
                app.act = Some(Act::Handle { end });
                // The end that is held is the one that moves.
                (app.anchor, app.cur) = if end { (a, z) } else { (z, a) };
            }
            if g.dragged() && let Some(q) = g.interact_pointer_pos() {
                let (page, x, y) = v.back(q - vec2(0.0, if end { 22.0 } else { -22.0 }), pages);
                let p = app.lines().hit(page, x, y);
                if p != app.anchor {
                    app.go_to(p, true);
                    app.reveal = false;
                }
            }
        }
    }
    let Some(at) = r.interact_pointer_pos().or(r.hover_pos()) else {
        app.act = None;
        return;
    };
    let (page, x, y) = v.back(at, pages);
    let line = (!touch).then(|| border(app, page, x, y, 4.0 / v.scale)).flatten();
    let link = |app: &App| {
        let l = app.lines();
        let p = l.hit(page, x, y);
        let (_, cx, cy, h) = l.cursor(p);
        app.link_at(p).filter(|_| (cx - x).abs() < 14.0 && y >= cy && y < cy + h).map(|l| l.2)
    };
    if r.hovered() {
        let g = &app.doc.page;
        let open = ui.input(|i| i.modifiers.command) && link(app).is_some();
        ui.ctx().set_cursor_icon(if line.is_some() || matches!(app.act, Some(Act::Column { .. })) { CursorIcon::ResizeColumn } else if open { CursorIcon::PointingHand } else if v.many && (x < 0.0 || x > g.w) { CursorIcon::Default } else { CursorIcon::Text });
    }
    let clicked = r.clicked();
    let note = app.lines().note_at(page, x, y).filter(|_| line.is_none() && !shift);
    if r.hovered() && note.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if clicked && app.chosen().is_none() && let Some(n) = note {
        app.act = None;
        return app.open_note(n);
    }
    let pressed = !touch && r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed());
    if clicked || pressed {
        r.request_focus();
    }
    if pressed {
        if let Some((table, col)) = line {
            app.act = Some(Act::Column { table, col });
            return;
        }
        if ui.input(|i| i.modifiers.command) && let Some(l) = link(app) {
            ui.ctx().open_url(egui::OpenUrl::new_tab(l));
            return;
        }
        app.act = Some(Act::Select);
        app.draft.clear();
        let p = app.lines().hit(page, x, y);
        app.go_to(p, shift);
        app.reveal = false;
    }
    if r.dragged() {
        match app.act {
            Some(Act::Column { table, col }) => {
                let Some(c) = app.lines().cells.iter().find(|c| c.cell.table == table && c.cell.col as usize == col).copied() else { return };
                let all: f32 = app.lines().cells.iter().filter(|e| e.cell.table == table && e.cell.row == 0).map(|e| e.w).sum();
                let key = Some(id().with(("column", table, col)).value());
                let now = app.doc.tables[&table].cols.clone();
                let sum: f32 = now.iter().sum();
                let both = now[col] + now[col + 1];
                let least = (24.0 / all * sum).min(both / 2.0);
                let w = ((x - c.x) / all * sum).clamp(least, both - least);
                if (w - now[col]).abs() > 1e-4 {
                    app.change(key, |d| {
                        let t = &mut d.tables.get_mut(&table).unwrap().cols;
                        (t[col], t[col + 1]) = (w, both - w);
                    });
                }
            }
            Some(Act::Select) => {
                let p = app.lines().hit(page, x, y);
                if p != app.cur {
                    app.go_to(p, true);
                }
                // Text beyond the edge comes into sight.
                let clip = ui.clip_rect();
                let off = if at.y < clip.top() + 8.0 { clip.top() + 8.0 - at.y } else if at.y > clip.bottom() - 8.0 { clip.bottom() - 8.0 - at.y } else { 0.0 };
                app.reveal = false;
                if off != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, off.clamp(-24.0, 24.0)));
                    ui.ctx().request_repaint();
                }
            }
            _ => {}
        }
    }
    if touch && clicked {
        app.draft.clear();
        let p = app.lines().hit(page, x, y);
        app.go_to(p, shift);
    }
    if r.triple_clicked() {
        let n = app.cur.para;
        app.anchor = Pos::new(n, 0);
        app.go_to(Pos::new(n, app.doc.paras[n].len()), true);
        app.reveal = false;
    } else if r.double_clicked() || (touch && r.long_touched()) {
        let p = app.lines().hit(page, x, y);
        let (a, z) = edit::word_at(&app.doc, p);
        app.anchor = a;
        app.go_to(z, true);
        app.reveal = false;
    }
    if !ui.input(|i| i.pointer.any_down()) {
        app.act = None;
    }
    r.context_menu(|ui| super::panels::context(app, ui));
}

fn keyboard(app: &mut App, ui: &mut Ui, r: &egui::Response) {
    let ctx = ui.ctx().clone();
    let free = app.dialog == super::dialogs::Dialog::None && !egui::Popup::is_any_open(&ctx);
    let focus = ctx.memory(|m| m.focused());
    if !free {
        return;
    }
    // Typing always goes to the paper, unless a field is in use. On a phone this would call up the keyboard.
    if focus.is_none() && !hexa_ui::touched(&ctx) && !app.narrow && !ui.input(|i| i.pointer.any_down()) {
        r.request_focus();
    }
    if focus != Some(id()) {
        return;
    }
    ctx.memory_mut(|m| m.set_focus_lock_filter(id(), EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
    let events = ui.input(|i| i.events.clone());
    for e in events {
        match e {
            Event::Text(t) if app.draft.is_empty() => app.write(&t),
            Event::Paste(t) => app.paste(&t),
            Event::Copy => {
                if let Some(t) = app.copy() {
                    ctx.copy_text(t);
                }
            }
            Event::Cut => {
                if let Some(t) = app.copy() {
                    ctx.copy_text(t);
                    app.erase(true, false);
                }
            }
            Event::Ime(ImeEvent::Preedit { text, .. }) => {
                app.draft = text.trim_matches(['\n', '\r']).to_string();
                app.reveal = true;
            }
            Event::Ime(ImeEvent::Commit(t)) => {
                app.draft.clear();
                if t == "\n" || t == "\r" { app.enter(false) } else { app.write(&t) }
            }
            Event::Key { key, pressed: true, modifiers: m, .. } if app.draft.is_empty() => {
                let mac = theme::on_mac();
                let word = if mac { m.alt } else { m.ctrl };
                match key {
                    Key::ArrowLeft | Key::ArrowRight if mac && m.command => app.edge(key == Key::ArrowRight, m.shift),
                    Key::ArrowUp | Key::ArrowDown if mac && m.command => app.go_to(if key == Key::ArrowUp { Pos::default() } else { edit::end(&app.doc) }, m.shift),
                    Key::ArrowLeft | Key::ArrowRight => {
                        let left = key == Key::ArrowLeft;
                        let to = match app.chosen() {
                            // Without Shift, the chosen text is left at its edge.
                            Some((a, z)) if !m.shift && !word => if left { a } else { z },
                            _ => match (left, word) {
                                (true, true) => edit::word_left(&app.doc, app.cur),
                                (true, false) => edit::left(&app.doc, app.cur),
                                (false, true) => edit::word_right(&app.doc, app.cur),
                                (false, false) => edit::right(&app.doc, app.cur),
                            },
                        };
                        app.go_to(to, m.shift);
                    }
                    Key::ArrowUp | Key::ArrowDown => app.vertical(key == Key::ArrowDown, m.shift, false),
                    Key::PageUp | Key::PageDown => app.vertical(key == Key::PageDown, m.shift, true),
                    Key::Home if m.command => app.go_to(Pos::default(), m.shift),
                    Key::End if m.command => app.go_to(edit::end(&app.doc), m.shift),
                    Key::Home | Key::End => app.edge(key == Key::End, m.shift),
                    Key::Backspace => app.erase(true, word),
                    Key::Delete => app.erase(false, word),
                    Key::Enter if m.command => app.page_break(),
                    Key::Enter => app.enter(m.shift),
                    Key::Tab if !m.ctrl => app.tab(m.shift),
                    Key::Escape if app.find.open => app.find.open = false,
                    Key::Escape => app.anchor = app.cur,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn paint(app: &mut App, ui: &mut Ui, v: &View, pal: &hexa_ui::Palette, paper: Color32) {
    let ctx = ui.ctx().clone();
    let clip = ui.clip_rect();
    let night = app.settings.night;
    let pages = app.layout().pages;
    // Pictures are put on the graphics card when they are first seen.
    let mut need = vec![];
    let l = app.lines();
    let from = v.back(clip.min, pages).0;
    let to = v.back(clip.max, pages).0;
    let p = ui.painter().clone();
    let g = &app.doc.page;
    let grey = |c: Rgb| if night { Color32::from_gray(0x3A) } else { color(c) };
    let rect = |page: usize, x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(v.at(page, x, y), vec2(w, h) * v.scale);
    let size = |f: Face, s: f32| FontId::new(s * v.scale * factor(ui, f), family(f));
    let text = |page: usize, f: Face, s: f32, c: Color32, x: f32, y: f32, t: &str| {
        let g = p.layout_no_wrap(t.into(), size(f, s), c);
        // The letters stand on the line, whatever room the font asks for.
        let base = g.rows.first().map_or(0.0, |r| r.pos.y + r.row.glyphs.first().map_or(0.0, |g| g.pos.y));
        p.galley(v.at(page, x, y) - vec2(0.0, base), g, c);
    };
    let marked = app.chosen().map(|(a, z)| l.marked(a, z)).unwrap_or_default();
    let found: Vec<_> = if app.find.open { app.find.all.iter().filter(|m| m.0.para < l.of.len() && m.1.ch <= app.doc.paras[m.0.para].len()).flat_map(|m| l.marked(m.0, m.1)).collect() } else { vec![] };
    for n in from..=to {
        if v.many {
            let r = Rect::from_min_size(v.origin(n), v.page);
            p.rect_filled(r, 0.0, paper);
            p.rect_stroke(r, 0.0, Stroke::new(1.0, pal.line), StrokeKind::Outside);
        }
        for c in l.cells.iter().filter(|c| c.page == n) {
            let r = rect(n, c.x, c.y, c.w, c.h);
            if !r.intersects(clip) {
                continue;
            }
            if c.cell.row == 0 && app.doc.tables.get(&c.cell.table).is_some_and(|t| t.head) {
                p.rect_filled(r, 0.0, grey(pdf::HEAD_FILL));
            }
            p.rect_stroke(r, 0.0, Stroke::new(1.0, if night { Color32::from_gray(0x60) } else { color(pdf::GRID) }), StrokeKind::Middle);
        }
        let rows = &l.rows[l.rows.partition_point(|r| r.page < n)..l.rows.partition_point(|r| r.page <= n)];
        let seen: Vec<_> = rows.iter().filter(|r| rect(n, 0.0, r.y, 1.0, l.line(r).h).y_range().intersects(clip.expand(4.0).y_range())).collect();
        for r in &seen {
            let (q, b, line) = (&app.doc.paras[r.para], &l.blocks[r.para], l.line(r));
            if let Some((x, y, w, h)) = pdf::back(&app.doc, l, r.para, r.line) {
                p.rect_filled(rect(n, r.x + x, r.y + y, w, h), 0.0, grey(pdf::CODE_FILL));
            }
            if q.kind == Kind::Quote {
                p.rect_filled(rect(n, r.x + b.indent - 10.0, r.y, 2.0, line.h), 0.0, color(pdf::GRID));
            }
            for (a, z, y, h, c) in pdf::marks(q, b, line) {
                p.rect_filled(rect(n, r.x + a, r.y + y, z - a, h), 0.0, if night { color(c).gamma_multiply(0.45) } else { color(c) });
            }
        }
        for (_, x, y, w, h) in found.iter().filter(|m| m.0 == n) {
            p.rect_filled(rect(n, *x, *y, *w, *h), 2.0, Color32::from_rgba_unmultiplied(0xFF, 0xB0, 0x20, 110));
        }
        for (_, x, y, w, h) in marked.iter().filter(|m| m.0 == n) {
            p.rect_filled(rect(n, *x, *y, *w, *h), 0.0, pal.accent.gamma_multiply(if night { 0.35 } else { 0.55 }));
        }
        for r in &seen {
            let (q, b, line) = (&app.doc.paras[r.para], &l.blocks[r.para], l.line(r));
            let base = r.y + line.base;
            if let (Some((x, w, h)), Some(s)) = (b.picture, q.picture) {
                let r = rect(n, r.x + x, r.y, w, h);
                match app.pics.get(&s.id).filter(|t| app.doc.pictures.get(&s.id).is_some_and(|p| Arc::ptr_eq(p, &t.0))) {
                    Some((_, t)) => {
                        p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    None => need.push(s.id),
                }
                continue;
            }
            if r.line == 0 && let Some((t, x)) = &b.marker {
                text(n, Face::new(&app.doc.font, false, false), b.looks[0].size, ink(b.looks[0].color, night), r.x + x, base, t);
            }
            for c in &line.pieces {
                let (k, s) = (b.looks[c.run], &q.runs[c.run].style);
                text(n, k.face, k.size, ink(k.color, night), r.x + c.x, base - pdf::rise(k.size, s.raise), &c.text);
            }
            for (a, z, y, c) in pdf::strokes(q, b, line) {
                let mut s = rect(n, r.x + a, r.y + y, z - a, 0.7);
                s.max.y = s.max.y.max(s.min.y + 1.0);
                p.rect_filled(s, 0.0, ink(c, night));
            }
        }
        for r in l.rules.iter().filter(|r| r.0 == n) {
            let mut s = rect(n, r.1, r.2, pdf::NOTE_RULE, 0.5);
            s.max.y = s.max.y.max(s.min.y + 1.0);
            p.rect_filled(s, 0.0, color(pdf::GRID));
        }
        for f in l.feet.iter().filter(|f| f.page == n) {
            let (q, b) = &l.notes[f.note];
            let line = &b.lines[f.line];
            if !rect(n, f.x, f.y, 1.0, line.h).y_range().intersects(clip.y_range()) {
                continue;
            }
            for c in &line.pieces {
                let k = b.looks[c.run];
                text(n, k.face, k.size, ink(k.color, night), f.x + c.x, f.y + line.base - pdf::rise(k.size, q.runs[c.run].style.raise), &c.text);
            }
        }
        if v.many {
            for (t, y) in pdf::edges(&app.doc, n) {
                let f = Face::new(&app.doc.font, false, false);
                let w: f32 = t.chars().map(|c| f.width(c) * pdf::EDGE_SIZE).sum();
                text(n, f, pdf::EDGE_SIZE, ink([0x5C; 3], night), (g.w - w) / 2.0, y, &t);
            }
        }
    }
    // Something to start with.
    if app.doc.paras.len() == 1 && app.doc.paras[0].is_empty() && app.draft.is_empty() && app.doc.paras[0].picture.is_none() {
        let r = &l.rows[0];
        let k = app.doc.look(&app.doc.paras[0], &app.style());
        text(0, k.face, k.size, Color32::from_gray(0x90), r.x + l.blocks[0].indent, r.y + l.line(r).base, "Write here");
    }
    for n in need {
        let Some(pic) = app.doc.pictures.get(&n).cloned() else { continue };
        let mut img = pic.decode().unwrap_or_else(|| image::DynamicImage::new_rgb8(1, 1));
        let most = ctx.input(|i| i.max_texture_side).min(2048) as u32;
        if img.width().max(img.height()) > most {
            img = img.resize(most, most, image::imageops::FilterType::Triangle);
        }
        let img = img.to_rgba8();
        let c = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        let t = ctx.load_texture(format!("picture{n}"), c, egui::TextureOptions::LINEAR);
        app.pics.insert(n, (pic, t));
        ctx.request_repaint();
    }
}

fn cursor(app: &mut App, ui: &mut Ui, r: &egui::Response, v: &View, pal: &hexa_ui::Palette) {
    let (page, x, y, h) = app.lines().cursor(app.cur);
    let bar = Rect::from_min_max(v.at(page, x, y), v.at(page, x, y + h));
    if std::mem::take(&mut app.reveal) {
        ui.scroll_to_rect(bar.expand2(vec2(30.0, 40.0)), None);
    }
    let night = app.settings.night;
    let p = ui.painter();
    if let Some((page, f)) = app.chosen().is_none().then(|| frame(app, app.cur.para)).flatten() {
        let f = Rect::from_min_max(v.at(page, f.min.x, f.min.y), v.at(page, f.max.x, f.max.y));
        p.rect_stroke(f, 0.0, Stroke::new(2.0, pal.accent), StrokeKind::Outside);
        p.circle(f.max, 6.0, pal.accent, Stroke::new(1.5, Color32::WHITE));
    } else if r.has_focus() && app.chosen().is_none() {
        let k = app.look();
        let c = ink([0; 3], night);
        let mut at = bar.left_top();
        if !app.draft.is_empty() {
            let g = p.layout_no_wrap(app.draft.clone(), FontId::new(k.size * v.scale * factor(ui, k.face), family(k.face)), c);
            let s = Rect::from_min_size(at, vec2(g.size().x, bar.height()));
            p.rect_filled(s, 0.0, if night { Color32::from_gray(0x44) } else { Color32::from_gray(0xE4) });
            at.x += g.size().x;
            p.galley(s.min, g, c);
            p.hline(s.x_range(), s.bottom(), Stroke::new(1.0, c));
        }
        let time = app.now - app.blink;
        if !app.animated() || time % 1.06 < 0.53 {
            p.line_segment([at, pos2(at.x, bar.bottom())], Stroke::new(1.5, c));
        }
        if app.animated() {
            ui.ctx().request_repaint_after_secs((0.53 - time % 0.53) as f32 + 0.01);
        }
    }
    if hexa_ui::touched(ui.ctx()) && let Some((a, z)) = app.chosen() {
        for (end, q) in [(false, a), (true, z)] {
            let (page, x, y, h) = app.lines().cursor(q);
            let (t, b) = (v.at(page, x, y), v.at(page, x, y + h));
            p.line_segment([t, b], Stroke::new(2.0, pal.accent));
            p.circle_filled(if end { b + vec2(0.0, 7.0) } else { t - vec2(0.0, 7.0) }, 7.0, pal.accent);
        }
    }
    if r.has_focus() && app.dialog == super::dialogs::Dialog::None {
        // Tells the system where letters go, and calls up the keyboard of a phone.
        ui.ctx().output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput { purpose: egui::IMEPurpose::Normal, rect: ui.clip_rect(), cursor_rect: bar, should_interrupt_composition: false });
        });
    }
}
