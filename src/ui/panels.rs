//! Menus, the toolbar, the headings on the left, the line for finding and the line at the bottom.

use super::app::{App, Export, Next};
use super::dialogs::Dialog;
use super::page;
use super::theme::{self, keys};
use crate::edit::{Grid, Pos};
use crate::fonts::FAMILIES;
use crate::model::*;
use crate::samples;
use eframe::egui::{self, Button, Color32, ComboBox, CornerRadius, FontId, Popup, PopupCloseBehavior, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, vec2};

fn item(ui: &mut Ui, on: bool, name: &str, key: &str) -> bool {
    ui.add_enabled(on, Button::new(name).shortcut_text(keys(key))).clicked()
}
/// For screen readers.
fn named(r: &Response, name: &str) {
    r.ctx.accesskit_node_builder(r.id, |a| a.set_label(name));
}

pub fn menu(app: &mut App, ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            if item(ui, true, "New", "Ctrl+N") {
                app.guard(Next::New);
            }
            ui.menu_button("New from a template", |ui| {
                for (i, (name, _)) in samples::ALL.iter().enumerate() {
                    if item(ui, true, name, "") {
                        app.guard(Next::Sample(i));
                    }
                }
            });
            if item(ui, true, "Open…", "Ctrl+O") {
                app.guard(Next::Open(None));
            }
            ui.separator();
            if item(ui, true, "Save", "Ctrl+S") {
                app.save(false);
            }
            if item(ui, true, "Save as…", "Ctrl+Shift+S") {
                app.save(true);
            }
            ui.separator();
            if item(ui, true, "Export a PDF…", "Ctrl+P") {
                app.export(Export::Pdf);
            }
            if item(ui, true, "Export a Word file…", "") {
                app.export(Export::Word);
            }
            if item(ui, true, "Export a web page…", "") {
                app.export(Export::Web);
            }
            if item(ui, true, "Export plain text…", "") {
                app.export(Export::Text);
            }
            ui.separator();
            if item(ui, true, "Page and text…", "") {
                app.dialog = Dialog::Page(Box::new((app.doc.page.clone(), app.doc.font.clone(), app.doc.size)));
            }
            if cfg!(not(target_arch = "wasm32")) {
                ui.separator();
                if item(ui, true, "Quit", "") {
                    app.guard(Next::Quit);
                }
            }
        });
        ui.menu_button("Edit", |ui| {
            if item(ui, app.can_undo(), "Undo", "Ctrl+Z") {
                app.undo(true);
            }
            if item(ui, app.can_redo(), "Redo", "Ctrl+Y") {
                app.undo(false);
            }
            ui.separator();
            copying(app, ui);
            ui.separator();
            if item(ui, true, "Select all", "Ctrl+A") {
                app.choose_all();
            }
            if item(ui, true, "Find and replace", "Ctrl+F") {
                (app.find.open, app.find.focus) = (true, true);
            }
        });
        ui.menu_button("Insert", |ui| {
            if item(ui, true, "Picture…", "") {
                app.ask_picture();
            }
            ui.menu_button("Table", |ui| table(app, ui));
            if item(ui, true, "Link…", "Ctrl+K") {
                app.dialog = Dialog::Link(app.link().unwrap_or_default());
            }
            if item(ui, true, if app.note().is_some() { "Change the footnote…" } else { "Footnote…" }, "Ctrl+Alt+F") {
                app.ask_note();
            }
            if item(ui, true, "Page break", "Ctrl+Enter") {
                app.page_break();
            }
            let old = app.has_contents();
            if item(ui, true, if old { "Renew the contents" } else { "Contents" }, "") {
                app.contents();
            }
            if item(ui, true, "Date", "") {
                let t = today();
                app.write(&t);
            }
            ui.menu_button("Sign", |ui| {
                egui::Grid::new("signs").spacing([2.0, 2.0]).show(ui, |ui| {
                    for (i, c) in "–—…•·§©®™°€£¥±×÷≠≤≥≈∞½¼¾²³µπΩ«»„“”‚‘’→←↑↓✓".chars().enumerate() {
                        if ui.add(Button::new(c.to_string()).min_size(vec2(28.0, 26.0))).clicked() {
                            app.write(&c.to_string());
                        }
                        if i % 8 == 7 {
                            ui.end_row();
                        }
                    }
                });
            });
        });
        ui.menu_button("View", |ui| {
            if app.narrow {
                ui.checkbox(&mut app.settings.pages, "Whole pages");
                if item(ui, true, "Contents", "") {
                    app.dialog = Dialog::Heads;
                }
            } else {
                ui.checkbox(&mut app.settings.outline, "Contents on the left");
            }
            ui.checkbox(&mut app.settings.night, "Dark paper");
            if item(ui, true, "Words used often…", "") {
                app.dialog = Dialog::Often(app.doc.often().into());
            }
            ui.separator();
            if item(ui, true, "Normal size", "") {
                app.settings.zoom = 1.0;
            }
            ui.menu_button("Theme", |ui| {
                for (name, v) in [("Dark", Some(true)), ("Light", Some(false)), ("Like the system", None)] {
                    ui.radio_value(&mut app.settings.dark, v, name);
                }
            });
            let mut on = app.animated();
            if ui.checkbox(&mut on, "Animations").changed() {
                app.settings.motion = Some(on);
            }
        });
        ui.menu_button("Help", |ui| {
            if item(ui, true, "Mouse and keys", "F1") {
                app.dialog = Dialog::Help;
            }
        });
        if app.narrow {
            ui.separator();
            if ui.add_enabled(app.can_undo(), Button::new("Undo")).clicked() {
                app.undo(true);
            }
            if ui.add_enabled(app.can_redo(), Button::new("Redo")).clicked() {
                app.undo(false);
            }
        }
    });
}
fn copying(app: &mut App, ui: &mut Ui) {
    let some = app.chosen().is_some();
    if item(ui, some, "Cut", "Ctrl+X") && let Some(t) = app.copy() {
        ui.ctx().copy_text(t);
        app.erase(true, false);
    }
    if item(ui, some, "Copy", "Ctrl+C") && let Some(t) = app.copy() {
        ui.ctx().copy_text(t);
    }
    if item(ui, true, "Paste", "Ctrl+V") {
        ui.ctx().memory_mut(|m| m.request_focus(page::id()));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }
}
/// The menu of the right button.
pub fn context(app: &mut App, ui: &mut Ui) {
    copying(app, ui);
    if app.para().cell.is_some() {
        ui.separator();
        rows(app, ui);
    }
    if app.note().is_some() {
        ui.separator();
        if item(ui, true, "Change the footnote…", "Ctrl+Alt+F") {
            app.ask_note();
        }
    }
    if let Some(l) = app.link() {
        ui.separator();
        if item(ui, true, "Open the link", "") {
            ui.ctx().open_url(egui::OpenUrl::new_tab(l.clone()));
        }
        if item(ui, true, "Change the link…", "Ctrl+K") {
            app.dialog = Dialog::Link(l);
        }
    }
}
fn rows(app: &mut App, ui: &mut Ui) {
    for (name, g) in [("Row above", Grid::RowAbove), ("Row below", Grid::RowBelow), ("Column on the left", Grid::ColLeft), ("Column on the right", Grid::ColRight), ("Remove the row", Grid::DropRow), ("Remove the column", Grid::DropCol), ("Remove the table", Grid::DropAll)] {
        if item(ui, true, name, "") {
            app.grid(g);
        }
    }
    let Some(c) = app.para().cell else { return };
    let mut head = app.doc.tables[&c.table].head;
    if ui.checkbox(&mut head, "First row is a heading").changed() {
        app.change(None, |d| d.tables.get_mut(&c.table).unwrap().head = head);
    }
}
/// Chooses the size of a new table by pointing, or changes the one at the cursor.
fn table(app: &mut App, ui: &mut Ui) {
    if app.para().cell.is_some() {
        return rows(app, ui);
    }
    const N: (usize, usize) = (8, 6);
    let cell = 24.0;
    let (r, resp) = ui.allocate_exact_size(vec2(N.0 as f32, N.1 as f32) * cell, Sense::click());
    let at = resp.hover_pos().or(resp.interact_pointer_pos()).map(|p| (((p.x - r.left()) / cell).clamp(0.0, N.0 as f32 - 1.0) as usize, ((p.y - r.top()) / cell).clamp(0.0, N.1 as f32 - 1.0) as usize));
    let pal = theme::get(ui.ctx());
    for x in 0..N.0 {
        for y in 0..N.1 {
            let on = at.is_some_and(|a| x <= a.0 && y <= a.1);
            let c = Rect::from_min_size(r.min + vec2(x as f32, y as f32) * cell, vec2(cell, cell)).shrink(2.0);
            ui.painter().rect(c, 2.0, if on { pal.select } else { pal.raised }, Stroke::new(1.0, if on { pal.accent } else { pal.line }), StrokeKind::Inside);
        }
    }
    ui.label(at.map_or("Point at the size".into(), |a| format!("{} columns, {} rows", a.0 + 1, a.1 + 1)));
    if resp.clicked() && let Some((x, y)) = at {
        app.table(y + 1, x + 1);
        ui.close();
    }
    // Without a mouse.
    if ui.button("3 columns, 3 rows").clicked() {
        app.table(3, 3);
    }
}

/// A small button with a picture.
fn tool(ui: &mut Ui, sign: &str, tip: &str, on: bool) -> Response {
    let big = ui.spacing().interact_size.y.max(28.0);
    let (r, resp) = ui.allocate_exact_size(vec2(big, big), Sense::click());
    let name = tip.split(" (").next().unwrap();
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
    let v = ui.style().interact(&resp);
    let c = v.text_color();
    let fill = if on { Some(ui.visuals().selection.bg_fill) } else { (resp.hovered() || resp.has_focus()).then_some(v.weak_bg_fill) };
    if let Some(f) = fill {
        ui.painter().rect_filled(r, 6.0, f);
    }
    let bold = FontId::new(15.0, egui::FontFamily::Name(hexa_ui::BOLD.into()));
    let p = ui.painter();
    let mid = r.center();
    let text = |f: FontId| p.text(mid, egui::Align2::CENTER_CENTER, sign, f, c);
    match sign {
        "B" => drop(text(bold)),
        "I" => {
            let s = Stroke::new(1.5, c);
            p.line_segment([mid + vec2(2.0, -5.5), mid + vec2(-2.0, 5.5)], s);
            p.line_segment([mid + vec2(-1.0, -5.5), mid + vec2(5.0, -5.5)], s);
            p.line_segment([mid + vec2(-5.0, 5.5), mid + vec2(1.0, 5.5)], s);
        }
        "U" => {
            text(FontId::proportional(14.0));
            p.hline(mid.x - 5.0..=mid.x + 5.0, mid.y + 8.0, Stroke::new(1.2, c));
        }
        "S" => {
            text(FontId::proportional(14.0));
            p.hline(mid.x - 6.0..=mid.x + 6.0, mid.y + 0.5, Stroke::new(1.2, c));
        }
        _ => theme::sign(p, Rect::from_center_size(mid, vec2(17.0, 17.0)), sign, c),
    }
    resp.on_hover_text(keys(tip))
}

const COLORS: [Rgb; 16] = [[0, 0, 0], [0x5C, 0x5C, 0x5C], [0x9A, 0x9A, 0x9A], [0xFF, 0xFF, 0xFF], [0xC0, 0x1C, 0x28], [0xD9, 0x5F, 0x0E], [0xB4, 0x86, 0x00], [0x2E, 0x7D, 0x32], [0x00, 0x79, 0x6B], [0x1B, 0x5F, 0xB4], [0x3F, 0x3B, 0xB0], [0x7B, 0x2F, 0xBE], [0xB0, 0x1E, 0x6E], [0x6D, 0x3B, 0x1E], [0x1F, 0x3A, 0x5F], [0x37, 0x47, 0x4F]];
const MARKS: [Rgb; 7] = [[0xFF, 0xF1, 0x76], [0xB9, 0xF6, 0xA5], [0xA5, 0xE8, 0xFF], [0xFF, 0xC4, 0xDD], [0xFF, 0xD0, 0x9B], [0xDA, 0xC8, 0xFF], [0xE0, 0xE0, 0xE0]];
/// A letter over its colour, and the colours below it.
fn colors(ui: &mut Ui, name: &str, letter: &str, now: Option<Rgb>, all: &[Rgb], none: &str) -> Option<Option<Rgb>> {
    let big = ui.spacing().interact_size.y.max(28.0);
    let (r, resp) = ui.allocate_exact_size(vec2(big, big), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let v = *ui.style().interact(&resp);
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, v.weak_bg_fill);
    }
    let bar = Rect::from_center_size(r.center() + vec2(0.0, 9.0), vec2(16.0, 4.0));
    match now {
        Some(c) => ui.painter().rect(bar, 1.0, Color32::from_rgb(c[0], c[1], c[2]), Stroke::new(1.0, ui.visuals().weak_text_color()), StrokeKind::Outside),
        None => ui.painter().rect_stroke(bar, 1.0, Stroke::new(1.0, v.text_color()), StrokeKind::Outside),
    };
    ui.painter().text(r.center() - vec2(0.0, 3.0), egui::Align2::CENTER_CENTER, letter, FontId::proportional(14.0), v.text_color());
    let mut out = None;
    let resp = resp.on_hover_text(name);
    Popup::menu(&resp).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        egui::Grid::new(name).spacing([4.0, 4.0]).show(ui, |ui| {
            for (i, c) in all.iter().enumerate() {
                let (r, b) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                b.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Colour {:02X}{:02X}{:02X}", c[0], c[1], c[2])));
                let line = if b.hovered() || now == Some(*c) { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() };
                ui.painter().rect(r.shrink(2.0), CornerRadius::same(4), Color32::from_rgb(c[0], c[1], c[2]), Stroke::new(1.0, line), StrokeKind::Inside);
                if b.clicked() {
                    out = Some(Some(*c));
                    ui.close();
                }
                if i % 8 == 7 {
                    ui.end_row();
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.button(none).clicked() {
                out = Some(None);
                ui.close();
            }
            let mut c = now.unwrap_or([0x40, 0x80, 0xC0]);
            let r = ui.color_edit_button_srgb(&mut c).on_hover_text("Any colour");
            if r.changed() {
                out = Some(Some(c));
            }
        });
    });
    out
}

pub fn toolbar(app: &mut App, ui: &mut Ui) {
    let line = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(!app.narrow);
    ui.with_layout(line, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let (look, style) = (app.look(), app.style());
        let kind = app.para().kind;
        let r = ComboBox::from_id_salt("kind").width(100.0).height(400.0).selected_text(kind.name()).show_ui(ui, |ui| {
            for (k, name) in Kind::ALL {
                let m = k.manner(12.0);
                let t = RichText::new(name).size(m.size.clamp(12.0, 20.0));
                if ui.selectable_label(k == kind, if m.italic { t.italics() } else if m.bold { t.strong() } else { t }).clicked() {
                    app.kind(k);
                }
            }
        });
        named(&r.response, "Style");
        r.response.on_hover_text("Style of the paragraph");
        let own = if kind == Kind::Code { "Courier New" } else { &app.doc.font };
        let font = style.font.clone().unwrap_or(own.into());
        let r = ComboBox::from_id_salt("font").width(130.0).selected_text(RichText::new(&font)).truncate().show_ui(ui, |ui| {
            let mut all: Vec<String> = FAMILIES.iter().map(|f| f.to_string()).collect();
            all.extend([app.doc.font.clone(), font.clone()].into_iter().filter(|f| !FAMILIES.contains(&f.as_str())));
            all.dedup();
            for f in all {
                if ui.selectable_label(f == font, &f).clicked() {
                    app.restyle(|s| s.font = Some(f.clone()));
                }
            }
        });
        named(&r.response, "Font");
        r.response.on_hover_text("Font");
        let size = if style.raise == 0 { look.size } else { look.size / 0.65 };
        let r = ComboBox::from_id_salt("size").width(52.0).height(400.0).selected_text(format!("{}", (size * 2.0).round() / 2.0)).show_ui(ui, |ui| {
            for n in [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0, 72.0] {
                if ui.selectable_label((size - n).abs() < 0.1, format!("{n}")).clicked() {
                    app.restyle(|s| s.size = Some(n));
                }
            }
        });
        named(&r.response, "Size");
        r.response.on_hover_text("Size of the letters");
        ui.separator();
        if tool(ui, "B", "Bold (Ctrl+B)", app.is_bold()).clicked() {
            app.bold();
        }
        if tool(ui, "I", "Italic (Ctrl+I)", app.is_italic()).clicked() {
            app.italic();
        }
        if tool(ui, "U", "Underlined (Ctrl+U)", style.underline).clicked() {
            app.underline();
        }
        if tool(ui, "S", "Struck out", style.strike).clicked() {
            app.strike();
        }
        if let Some(c) = colors(ui, "Colour of the letters", "A", Some(look.color), &COLORS, "Normal") {
            app.restyle(|s| s.color = c);
        }
        if let Some(c) = colors(ui, "Marker", "ab", style.mark, &MARKS, "None") {
            app.restyle(|s| s.mark = c);
        }
        ui.menu_button("Aa", |ui| {
            if item(ui, true, "Raised²", "") {
                app.raise(1);
            }
            if item(ui, true, "Lowered₂", "") {
                app.raise(-1);
            }
            if item(ui, true, "Remove the look", "") {
                app.clean();
            }
        }).response.on_hover_text("More for letters");
        ui.separator();
        let p = app.para().clone();
        for (a, sign, tip) in [(Align::Left, "Left", "Left (Ctrl+L)"), (Align::Center, "Center", "Centred (Ctrl+E)"), (Align::Right, "Right", "Right (Ctrl+R)"), (Align::Justify, "Justify", "Justified (Ctrl+J)")] {
            if tool(ui, sign, tip, p.align == a).clicked() {
                app.paras(|p| p.align = a);
            }
        }
        if tool(ui, "Bullets", "List with points (Ctrl+Shift+8)", p.list == List::Bullet).clicked() {
            app.list(List::Bullet);
        }
        if tool(ui, "Numbers", "List with numbers (Ctrl+Shift+7)", p.list == List::Number).clicked() {
            app.list(List::Number);
        }
        if tool(ui, "Less", "Move out", false).clicked() {
            app.indent(false);
        }
        if tool(ui, "More", "Move in", false).clicked() {
            app.indent(true);
        }
        let r = tool(ui, "Spacing", "Room between lines and paragraphs", false);
        Popup::menu(&r).show(|ui| {
            for (name, v) in [("Lines close together", 1.0), ("Normal lines", LINE), ("One and a half", 1.5), ("Double", 2.0)] {
                if ui.radio(p.line == v, name).clicked() {
                    app.paras(|p| p.line = v);
                }
            }
            ui.separator();
            for (name, v) in [("No room below", Some(0.0)), ("Normal room below", None), ("Much room below", Some(20.0))] {
                if ui.radio(p.after == v, name).clicked() {
                    app.paras(|p| p.after = v);
                }
            }
            ui.separator();
            let mut fresh = p.fresh;
            if ui.add_enabled(p.cell.is_none(), egui::Checkbox::new(&mut fresh, "Starts on a new page")).changed() {
                app.paras(|p| p.fresh = fresh);
            }
        });
        ui.separator();
        if tool(ui, "Picture", "Picture", false).clicked() {
            app.ask_picture();
        }
        let r = tool(ui, "Table", "Table", p.cell.is_some());
        Popup::menu(&r).show(|ui| table(app, ui));
        if tool(ui, "Link", "Link (Ctrl+K)", app.link().is_some()).clicked() {
            app.dialog = Dialog::Link(app.link().unwrap_or_default());
        }
        if tool(ui, "Break", "Page break (Ctrl+Enter)", false).clicked() {
            app.page_break();
        }
    });
}

pub fn find(app: &mut App, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        let w = if app.narrow { 150.0 } else { 220.0 };
        let r = ui.add(TextEdit::singleline(&mut app.find.what).id_salt("find").hint_text("Find").desired_width(w));
        named(&r, "Find");
        if std::mem::take(&mut app.find.focus) {
            r.request_focus();
        }
        if r.changed() {
            // The first one from the cursor on comes into sight while typing.
            app.cur = app.range().0;
            app.anchor = app.cur;
            app.find_next(false);
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            app.find_next(ui.input(|i| i.modifiers.shift));
            r.request_focus();
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && app.dialog == Dialog::None {
            app.find.open = false;
        }
        app.search();
        if ui.button("Back").clicked() {
            app.find_next(true);
        }
        if ui.button("Next").clicked() {
            app.find_next(false);
        }
        let n = app.find.all.len();
        let at = app.chosen().and_then(|c| app.find.all.iter().position(|m| *m == c));
        ui.label(match at {
            Some(i) => format!("{} of {n}", i + 1),
            None if app.find.what.is_empty() => String::new(),
            None => format!("{n} found"),
        });
        ui.checkbox(&mut app.find.case, "Same capitals");
        let r = ui.add(TextEdit::singleline(&mut app.find.with).id_salt("replace").hint_text("Replace with").desired_width(w));
        named(&r, "Replace with");
        if ui.add_enabled(n > 0, Button::new("Replace")).clicked() {
            app.replace(false);
        }
        if ui.add_enabled(n > 0, Button::new("Replace all")).clicked() {
            app.replace(true);
        }
        if ui.button("Close").clicked() {
            app.find.open = false;
        }
    });
}

/// The headings as buttons. Returns whether one was chosen.
pub fn heads(app: &mut App, ui: &mut Ui) -> bool {
    let all = app.heads();
    if all.is_empty() {
        ui.label(RichText::new("Headings of the text will be listed here.").weak());
    }
    let here = all.iter().rposition(|h| h.2 <= app.cur.para);
    let mut hit = false;
    for (i, (level, text, para)) in all.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_space((*level as f32 - 1.0) * 12.0);
            let t = RichText::new(text);
            if ui.add(Button::selectable(Some(i) == here, if *level == 1 { t.strong() } else { t }).truncate()).clicked() {
                app.go_to(Pos::new(*para, 0), false);
                hit = true;
            }
        });
    }
    hit
}
pub fn outline(app: &mut App, ui: &mut Ui) {
    ui.label(RichText::new("Contents").font(FontId::new(13.0, egui::FontFamily::Name(hexa_ui::BOLD.into()))));
    ui.add_space(4.0);
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| heads(app, ui));
}

pub fn status(app: &mut App, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        let words = app.words();
        let (page, pages) = (app.page + 1, app.lines().pages);
        if app.paper == crate::layout::Paper::Pages {
            ui.label(RichText::new(format!("Page {page} of {pages}")).weak());
            ui.separator();
        }
        ui.label(RichText::new(if words == 1 { "1 word".into() } else { format!("{words} words") }).weak());
        if let Some((a, z)) = app.chosen() && !app.narrow {
            let d = Document { paras: crate::edit::slice(&app.doc, a, z).into_iter().map(std::sync::Arc::new).collect(), ..Default::default() };
            ui.label(RichText::new(format!("({} chosen)", d.words())).weak());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let z = &mut app.settings.zoom;
            for (name, by) in [("+", 1.1), ("−", 1.0 / 1.1)] {
                let r = ui.add(Button::new(name).min_size(vec2(24.0, 20.0)));
                named(&r, if by > 1.0 { "Larger" } else { "Smaller" });
                if r.clicked() {
                    *z = (*z * by).clamp(0.3, 5.0);
                }
                if by > 1.0 && ui.add(Button::new(format!("{:.0} %", *z * 100.0)).frame(false).min_size(vec2(48.0, 20.0))).on_hover_text("Back to 100 %").clicked() {
                    *z = 1.0;
                }
            }
        });
    });
}

pub fn toast(app: &App, ui: &mut Ui) {
    let Some((t, _)) = &app.toast else { return };
    let pal = theme::get(ui.ctx());
    let r = ui.max_rect();
    let g = ui.painter().layout(t.clone(), FontId::proportional(13.5), pal.text, r.width() - 48.0);
    let b = Rect::from_center_size(egui::pos2(r.center().x, r.bottom() - 34.0 - g.size().y / 2.0), g.size() + vec2(28.0, 16.0));
    ui.painter().rect(b, 8.0, pal.window, Stroke::new(1.0, pal.line), StrokeKind::Inside);
    ui.painter().galley(b.center() - g.size() / 2.0, g, pal.text);
}

/// Today, in the way that everybody reads the same.
fn today() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    return chrono::Local::now().format("%-d %B %Y").to_string();
    #[cfg(target_arch = "wasm32")]
    {
        let d = js_sys::Date::new_0();
        let m = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][d.get_month() as usize % 12];
        format!("{} {m} {}", d.get_date(), d.get_full_year())
    }
}
