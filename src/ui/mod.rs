//! The user interface.

pub mod app;
pub mod dialogs;
#[cfg(not(target_arch = "wasm32"))]
pub mod gpu;
pub mod motion;
pub mod page;
pub mod panels;
#[cfg(not(target_arch = "wasm32"))]
pub mod recovery;
pub mod theme;
#[cfg(target_arch = "wasm32")]
pub mod web;

use crate::model::{Align, Kind, List};
use app::{App, Export, Next};
use eframe::egui::{self, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel, ViewportCommand};

pub struct Gui {
    pub app: App,
    title: String,
    dark: Option<Option<bool>>,
}

impl Gui {
    pub fn new(cc: &eframe::CreationContext, app: App) -> Gui {
        let ctx = &cc.egui_ctx;
        ctx.set_fonts(page::fonts());
        // Ctrl and plus make the paper larger, not the buttons.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        hexa_ui::install(ctx, &hexa_ui::WRITE);
        hexa_ui::motion(ctx, app.animated());
        Gui { app, title: String::new(), dark: None }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let app = &mut self.app;
        app.now = ctx.input(|i| i.time);
        let on = app.animated();
        if (ctx.global_style().animation_time > 0.0) != on {
            hexa_ui::motion(&ctx, on);
        }
        if self.dark != Some(app.settings.dark) {
            self.dark = Some(app.settings.dark);
            ctx.set_theme(match app.settings.dark {
                None => egui::ThemePreference::System,
                Some(true) => egui::ThemePreference::Dark,
                Some(false) => egui::ThemePreference::Light,
            });
        }
        if ctx.input(|i| i.viewport().close_requested()) && !app.quit {
            if app.dirty() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                app.guard(Next::Quit);
            } else {
                app.quit = true;
            }
        }
        #[cfg(target_arch = "wasm32")]
        web::update(app, &ctx);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
            app.arrive(f.path(), true);
        }
        if let Some((_, end)) = &app.toast {
            let left = (*end - app.now) as f32;
            if left < 0.0 { app.toast = None } else { ctx.request_repaint_after_secs(left + 0.05) }
        }
        app.autosave();
        if app.dirty() && app.recovery.is_some() {
            ctx.request_repaint_after_secs(8.0);
        }
        if app.dialog == dialogs::Dialog::None && !egui::Popup::is_any_open(&ctx) {
            keys(app, &ctx);
        }
        if app.find.open {
            app.search();
        }

        let p = theme::get(&ctx);
        let bar = |x: i8, y: i8| Frame::new().inner_margin(Margin::symmetric(x, y)).fill(p.panel);
        hexa_ui::follow_touch(&ctx);
        hexa_ui::strip(ui, &hexa_ui::WRITE);
        app.narrow = hexa_ui::narrow(&ctx);
        if app.narrow {
            Panel::top("menu").frame(bar(6, 2)).show(ui, |ui| hexa_ui::swipe(ui, "menu", |ui| panels::menu(app, ui)));
            Panel::top("tools").frame(bar(6, 4)).show(ui, |ui| hexa_ui::swipe(ui, "tools", |ui| panels::toolbar(app, ui)));
        } else {
            Panel::top("menu").frame(bar(6, 2)).show(ui, |ui| panels::menu(app, ui));
            Panel::top("tools").frame(bar(8, 5)).show(ui, |ui| panels::toolbar(app, ui));
        }
        if app.find.open {
            Panel::top("find").frame(bar(8, 5)).show(ui, |ui| panels::find(app, ui));
        }
        // With the keyboard of a phone, every line counts.
        if !(app.narrow && ctx.content_rect().height() < 420.0) {
            Panel::bottom("status").frame(bar(10, 0)).exact_size(if app.narrow { 38.0 } else { 28.0 }).show(ui, |ui| panels::status(app, ui));
        }
        if !app.narrow && app.settings.outline {
            Panel::left("outline").frame(bar(8, 8)).default_size(210.0).size_range(140.0..=420.0).show(ui, |ui| panels::outline(app, ui));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| {
            page::show(app, ui);
            panels::toast(app, ui);
        });
        dialogs::show(app, &ctx);
        #[cfg(target_arch = "wasm32")]
        web::can_go_back(app.dialog != dialogs::Dialog::None || app.find.open || egui::Popup::is_any_open(&ctx));

        if !ctx.input(|i| i.pointer.any_down()) {
            app.store_settings();
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(kinds) = app.pick.take() {
            web::pick(&ctx, &kinds);
        }
        let t = app.title();
        if t != self.title {
            #[cfg(target_arch = "wasm32")]
            web::state(&t, app.dirty());
            ctx.send_viewport_cmd(ViewportCommand::Title(t.clone()));
            self.title = t;
        }
        if app.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

impl eframe::App for Gui {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// Runs shortcuts.
fn keys(app: &mut App, ctx: &egui::Context) {
    let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
    let ctrl = Modifiers::COMMAND;
    let (shift, alt) = (ctrl | Modifiers::SHIFT, ctrl | Modifiers::ALT);
    if hit(shift, Key::S) {
        app.save(true);
    }
    if hit(ctrl, Key::S) {
        app.save(false);
    }
    if hit(ctrl, Key::O) {
        app.guard(Next::Open(None));
    }
    if hit(ctrl, Key::N) {
        app.guard(Next::New);
    }
    if hit(ctrl, Key::P) {
        app.export(Export::Pdf);
    }
    if hit(alt, Key::F) {
        app.ask_note();
    }
    if hit(ctrl, Key::F) || hit(ctrl, Key::H) {
        (app.find.open, app.find.focus) = (true, true);
        if let Some((a, z)) = app.chosen().filter(|(a, z)| a.para == z.para) {
            app.find.what = crate::edit::slice_text(&app.doc, a, z);
        }
    }
    if hit(Modifiers::SHIFT, Key::F3) {
        app.find_next(true);
    }
    if hit(Modifiers::NONE, Key::F3) {
        app.find_next(false);
    }
    if hit(Modifiers::NONE, Key::F1) {
        app.dialog = dialogs::Dialog::Help;
    }
    let zoom = ctx.input(|i| i.zoom_delta());
    if zoom != 1.0 {
        app.settings.zoom = (app.settings.zoom * zoom).clamp(0.3, 5.0);
    }
    for (keys, by) in [([Key::Plus, Key::Equals], 1.1), ([Key::Minus, Key::Minus], 1.0 / 1.1)] {
        if hit(ctrl, keys[0]) || hit(ctrl, keys[1]) {
            app.settings.zoom = (app.settings.zoom * by).clamp(0.3, 5.0);
        }
    }
    // The rest is about the text. A field has its own of these.
    if ctx.memory(|m| m.focused()).is_some_and(|f| f != page::id()) {
        return;
    }
    if hit(shift, Key::Z) || hit(ctrl, Key::Y) {
        app.undo(false);
    }
    if hit(ctrl, Key::Z) {
        app.undo(true);
    }
    if hit(ctrl, Key::A) {
        app.choose_all();
    }
    if hit(ctrl, Key::B) {
        app.bold();
    }
    if hit(ctrl, Key::I) {
        app.italic();
    }
    if hit(ctrl, Key::U) {
        app.underline();
    }
    if hit(ctrl, Key::K) {
        app.dialog = dialogs::Dialog::Link(app.link().unwrap_or_default());
    }
    for (k, a) in [(Key::L, Align::Left), (Key::E, Align::Center), (Key::R, Align::Right), (Key::J, Align::Justify)] {
        if hit(ctrl, k) {
            app.paras(|p| p.align = a);
        }
    }
    for (k, a) in [(Key::Num0, Kind::Text), (Key::Num1, Kind::Head1), (Key::Num2, Kind::Head2), (Key::Num3, Kind::Head3)] {
        if hit(alt, k) {
            app.kind(a);
        }
    }
    if hit(shift, Key::Num7) {
        app.list(List::Number);
    }
    if hit(shift, Key::Num8) {
        app.list(List::Bullet);
    }
}
