//! Questions, messages and help.

use super::app::{App, Next};
#[cfg(not(target_arch = "wasm32"))]
use super::recovery::Recovery;
use super::theme;
use crate::model::{PAPERS, Page};
#[cfg(target_arch = "wasm32")]
use super::web::Recovery;
use eframe::egui::{self, Id, Key, Modal, RichText, Ui};
use hexa_ui::{WRITE, primary};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Dialog {
    #[default]
    None,
    Message(String),
    Unsaved(Next),
    Recover(Vec<PathBuf>),
    Help,
    /// The address that is being written.
    Link(String),
    /// The text of a footnote. `old`: the place behind one that is there already.
    Note { old: Option<crate::edit::Pos>, text: String },
    /// Paper, font and size of the whole text.
    Page(Box<(Page, String, f32)>),
    /// The headings, on a phone.
    Heads,
    /// Words, and how often each is used.
    Often(std::sync::Arc<[(String, usize)]>),
}

const HELP: &[(&str, &str)] = &[
    ("Bold, italic, underlined", "Ctrl+B, Ctrl+I, Ctrl+U"),
    ("Headings, plain text", "Ctrl+Alt+1 to 3, Ctrl+Alt+0"),
    ("Left, centred, right, justified", "Ctrl+L, Ctrl+E, Ctrl+R, Ctrl+J"),
    ("Start a list", "Type - or 1. and a space"),
    ("Leave a list", "Enter on an empty point"),
    ("Move a point in or out", "Tab, Shift+Tab at its start"),
    ("New line in the same paragraph", "Shift+Enter"),
    ("New page", "Ctrl+Enter"),
    ("Link", "Ctrl+K. Ctrl and click opens it."),
    ("Footnote", "Ctrl+Alt+F. Click its number or its text to change it."),
    ("Next cell of a table", "Tab. After the last one comes a new row."),
    ("Width of a column", "Drag the line between two columns"),
    ("Size of a picture", "Click it and drag its corner"),
    ("Choose a word, a paragraph", "Double click, triple click"),
    ("Find and replace", "Ctrl+F, then F3 for the next one"),
    ("Undo, redo", "Ctrl+Z, Ctrl+Y"),
    ("Zoom", "Ctrl and the mouse wheel, Ctrl+Plus, Ctrl+Minus"),
    ("New, open, save, save as", "Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S"),
    ("Export a PDF", "Ctrl+P"),
];

pub fn show(app: &mut App, ctx: &egui::Context) {
    let d = app.dialog.clone();
    if d == Dialog::None {
        return;
    }
    let r = Modal::new(Id::unique("dialog")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(16)).show(ctx, |ui| {
        ui.set_max_width(hexa_ui::fit(ui.ctx(), 460.0));
        match &d {
            Dialog::Message(t) => {
                ui.label(t);
                ui.add_space(10.0);
                if primary(ui, &WRITE, "OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::Unsaved(next) => {
                ui.heading("Save your changes?");
                ui.label(format!("{} has changes that are not saved.", app.name()));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary(ui, &WRITE, "Save").clicked() {
                        app.dialog = Dialog::None;
                        if app.save(false) {
                            app.go(next.clone());
                        }
                    }
                    if ui.button("Don't save").clicked() {
                        app.go(next.clone());
                    }
                    if ui.button("Cancel").clicked() {
                        app.dialog = Dialog::None;
                    }
                });
            }
            Dialog::Recover(files) => recover(app, ui, files),
            Dialog::Help => {
                ui.heading("Mouse and keys");
                ui.add_space(4.0);
                let narrow = hexa_ui::narrow(ui.ctx());
                egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.6).show(ui, |ui| {
                    egui::Grid::new("help").num_columns(if narrow { 1 } else { 2 }).spacing([24.0, 6.0]).show(ui, |ui| {
                        for (what, how) in HELP {
                            ui.label(*what);
                            if narrow {
                                ui.end_row();
                            }
                            ui.label(RichText::new(theme::keys(how)).weak());
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Fonts that HexaWrite does not have are shown with one of about the same width. Their names stay in the file.").weak());
                ui.label(RichText::new(format!("HexaWrite {}  ·  {}", env!("CARGO_PKG_VERSION"), app.graphics)).weak().small());
                ui.add_space(8.0);
                if primary(ui, &WRITE, "Close").clicked() {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::Link(old) => {
                let mut t = old.clone();
                ui.heading("Link");
                ui.label("Address of a page, or an e-mail address");
                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(f32::INFINITY).hint_text("example.org"));
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                r.ctx.accesskit_node_builder(r.id, |a| a.set_label("Address"));
                ui.add_space(10.0);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                app.dialog = Dialog::Link(t.clone());
                ui.horizontal(|ui| {
                    if primary(ui, &WRITE, "OK").clicked() || enter {
                        app.dialog = Dialog::None;
                        app.set_link(&t);
                    }
                    if app.link().is_some() && ui.button("Remove the link").clicked() {
                        app.dialog = Dialog::None;
                        app.set_link("");
                    }
                    if ui.button("Cancel").clicked() {
                        app.dialog = Dialog::None;
                    }
                });
            }
            Dialog::Note { old, text } => {
                let mut t = text.clone();
                ui.heading("Footnote");
                let r = ui.add(egui::TextEdit::multiline(&mut t).desired_width(f32::INFINITY).desired_rows(4).hint_text("Stands at the bottom of the page"));
                if ui.ctx().memory(|m| m.focused()).is_none_or(|f| f == super::page::id()) {
                    r.request_focus();
                }
                r.ctx.accesskit_node_builder(r.id, |a| a.set_label("Text of the footnote"));
                ui.add_space(10.0);
                let enter = ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
                app.dialog = Dialog::Note { old: *old, text: t.clone() };
                ui.horizontal(|ui| {
                    if primary(ui, &WRITE, "OK").clicked() || enter {
                        app.dialog = Dialog::None;
                        app.set_note(*old, &t);
                    }
                    if old.is_some() && ui.button("Remove the footnote").clicked() {
                        app.dialog = Dialog::None;
                        app.set_note(*old, "");
                    }
                    if ui.button("Cancel").clicked() {
                        app.dialog = Dialog::None;
                    }
                });
            }
            Dialog::Page(b) => page(app, ui, b),
            Dialog::Heads => {
                ui.heading("Contents");
                egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.6).show(ui, |ui| {
                    if super::panels::heads(app, ui) {
                        app.dialog = Dialog::None;
                    }
                });
                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::Often(words) => {
                ui.heading("Words used often");
                ui.label(RichText::new("Words of four letters or more. Click one to look for it in the text.").weak());
                ui.add_space(6.0);
                if words.is_empty() {
                    ui.label("No word is used twice.");
                }
                let mut find = None;
                egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.55).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (w, n) in words.iter().take(100) {
                        ui.horizontal(|ui| {
                            ui.add_sized([44.0, 22.0], egui::Label::new(RichText::new(format!("{n}×")).weak()));
                            if ui.button(w).clicked() {
                                find = Some(w.clone());
                            }
                        });
                    }
                });
                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    app.dialog = Dialog::None;
                }
                if let Some(w) = find {
                    app.dialog = Dialog::None;
                    app.find_word(&w);
                }
            }
            Dialog::None => {}
        }
    });
    // Left work must be kept or thrown away on purpose.
    let same = std::mem::discriminant(&app.dialog) == std::mem::discriminant(&d);
    if r.should_close() && same && !matches!(d, Dialog::Recover(_)) {
        app.dialog = Dialog::None;
    }
}

fn page(app: &mut App, ui: &mut Ui, old: &(Page, String, f32)) {
    let (mut g, mut font, mut size) = old.clone();
    ui.heading("Page and text");
    ui.add_space(4.0);
    let mm = 72.0 / 25.4;
    egui::Grid::new("page").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
        let wide = g.w > g.h;
        let (short, long) = (g.w.min(g.h), g.w.max(g.h));
        let now = PAPERS.iter().find(|p| (p.1.0 - short).abs() < 2.0 && (p.1.1 - long).abs() < 2.0);
        ui.label("Paper");
        egui::ComboBox::from_id_salt("paper size").selected_text(now.map_or(format!("{:.0} x {:.0} mm", g.w / mm, g.h / mm), |p| p.0.into())).show_ui(ui, |ui| {
            for (name, (w, h)) in PAPERS {
                if ui.selectable_label(now.is_some_and(|n| n.0 == name), name).clicked() {
                    (g.w, g.h) = if wide { (h, w) } else { (w, h) };
                }
            }
        });
        ui.end_row();
        ui.label("Direction");
        ui.horizontal(|ui| {
            for (name, w) in [("Upright", false), ("Wide", true)] {
                if ui.radio(wide == w, name).clicked() && wide != w {
                    (g.w, g.h) = (g.h, g.w);
                }
            }
        });
        ui.end_row();
        let edge = |ui: &mut Ui, name: &str, v: &mut f32, most: f32| {
            let mut m = *v / mm;
            let r = ui.add(egui::DragValue::new(&mut m).range(0.0..=(most / mm).max(0.0)).speed(0.5).max_decimals(0).suffix(" mm")).on_hover_text(name);
            r.ctx.accesskit_node_builder(r.id, |a| a.set_label(name));
            if r.changed() {
                *v = m * mm;
            }
        };
        ui.label("Left, right edge");
        ui.horizontal(|ui| {
            let (w, l, r) = (g.w - 60.0, g.left, g.right);
            edge(ui, "Left edge", &mut g.left, w - r);
            edge(ui, "Right edge", &mut g.right, w - l);
        });
        ui.end_row();
        ui.label("Top, bottom edge");
        ui.horizontal(|ui| {
            let (h, t, b) = (g.h - 80.0, g.top, g.bottom);
            edge(ui, "Top edge", &mut g.top, h - b);
            edge(ui, "Bottom edge", &mut g.bottom, h - t);
        });
        ui.end_row();
        for (name, v) in [("Above each page", &mut g.header), ("Below each page", &mut g.footer)] {
            ui.label(name);
            let r = ui.add(egui::TextEdit::singleline(v).desired_width(200.0));
            r.ctx.accesskit_node_builder(r.id, |a| a.set_label(name));
            ui.end_row();
        }
        ui.label("");
        ui.checkbox(&mut g.numbers, "Page numbers");
        ui.end_row();
        ui.label("Font of the text");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("base font").selected_text(font.clone()).show_ui(ui, |ui| {
                for f in crate::fonts::FAMILIES {
                    ui.selectable_value(&mut font, f.to_string(), f);
                }
            });
            ui.add(egui::DragValue::new(&mut size).range(6.0..=40.0).speed(0.1).max_decimals(1).suffix(" pt"));
        });
        ui.end_row();
    });
    // Smaller paper with wide edges would leave no room to write.
    for (side, (a, b)) in [(g.w, (&mut g.left, &mut g.right)), (g.h, (&mut g.top, &mut g.bottom))] {
        if side - *a - *b < 72.0 {
            (*a, *b) = (side * 0.12, side * 0.12);
        }
    }
    ui.add_space(10.0);
    app.dialog = Dialog::Page(Box::new((g.clone(), font.clone(), size)));
    ui.horizontal(|ui| {
        if primary(ui, &WRITE, "OK").clicked() {
            app.dialog = Dialog::None;
            if (&app.doc.page, &app.doc.font, app.doc.size) != (&g, &font, size) {
                app.change(None, |d| (d.page, d.font, d.size) = (g, font, size));
            }
        }
        if ui.button("Cancel").clicked() {
            app.dialog = Dialog::None;
        }
    });
}

fn recover(app: &mut App, ui: &mut Ui, files: &[PathBuf]) {
    ui.heading("Recover unsaved work?");
    ui.label("HexaWrite did not close normally. This work was not saved:");
    ui.add_space(6.0);
    let mut left = files.to_vec();
    let mut open = None;
    for f in files {
        ui.horizontal(|ui| {
            ui.label(Recovery::time(f).unwrap_or_else(|| "Unknown time".into()));
            // One document fits into a window, so the others stay for the next start.
            if primary(ui, &WRITE, "Open").clicked() {
                open = Some(f.clone());
            }
            if ui.button("Delete").clicked() {
                Recovery::discard(f);
                left.retain(|x| x != f);
            }
        });
    }
    ui.add_space(8.0);
    let later = ui.button("Later").clicked();
    if let Some(f) = open {
        app.dialog = Dialog::None;
        app.recover(&f);
    } else if later || left.is_empty() {
        app.dialog = Dialog::None;
    } else {
        app.dialog = Dialog::Recover(left);
    }
}
