//! The look and the shared methods of all Hexa apps.
//!
//! An app calls [`install`] once at the start and [`strip`] first in each frame. Colours for things
//! it draws itself come from [`Palette`]. Everything else is the standard look of egui's controls.

pub mod apps;
mod fonts;
pub mod icon;

pub use apps::*;
pub use fonts::{BOLD, ICONS, fonts};

use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Mesh, Painter, Rect, Response, Stroke, TextStyle, Theme, Ui, pos2, vec2};

/// The colours of the interface. The greys are neutral, so that they do not tint pictures, and the
/// same in every app; only `accent` and `select` differ.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Behind the document, and inside text fields.
    pub bg: Color32,
    /// Toolbars and side panels.
    pub panel: Color32,
    /// Menus and dialogs.
    pub window: Color32,
    /// Buttons, and the same under the pointer and pressed.
    pub raised: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    /// Behind selected things.
    pub select: Color32,
    pub error: Color32,
}

const fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
const fn hex(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

impl Palette {
    pub const fn dark(app: &App) -> Self {
        Self {
            dark: true,
            bg: hex(0x1B1B1D),
            panel: hex(0x262628),
            window: hex(0x2D2D30),
            raised: hex(0x3A3A3E),
            hover: hex(0x48484D),
            active: hex(0x56565C),
            line: hex(0x404045),
            text: hex(0xE4E4E7),
            dim: hex(0xA1A1AA),
            accent: rgb(app.on_dark),
            select: rgb(mix([0x26, 0x26, 0x28], app.on_dark, 32)),
            error: hex(0xFF7B72),
        }
    }
    pub const fn light(app: &App) -> Self {
        Self {
            dark: false,
            bg: hex(0xFFFFFF),
            panel: hex(0xF4F4F5),
            window: hex(0xFFFFFF),
            raised: hex(0xE6E6E9),
            hover: hex(0xD9D9DE),
            active: hex(0xCBCBD2),
            line: hex(0xD4D4D8),
            text: hex(0x1F1F23),
            dim: hex(0x5F5F68),
            accent: rgb(app.on_light),
            select: rgb(mix([0xFF; 3], app.on_light, 22)),
            error: hex(0xB3261E),
        }
    }
    pub const fn new(app: &App, dark: bool) -> Self {
        if dark { Self::dark(app) } else { Self::light(app) }
    }
}

/// Sets the colours, sizes and spacing for the dark and the light theme.
pub fn install(ctx: &Context, app: &App) {
    for (theme, dark) in [(Theme::Dark, true), (Theme::Light, false)] {
        let p = Palette::new(app, dark);
        ctx.style_mut_of(theme, |s| {
            for (style, font) in [
                (TextStyle::Small, FontId::proportional(11.5)),
                (TextStyle::Body, FontId::proportional(13.0)),
                (TextStyle::Button, FontId::proportional(13.0)),
                (TextStyle::Monospace, FontId::monospace(13.0)),
                (TextStyle::Heading, FontId::new(18.0, FontFamily::Name(BOLD.into()))),
            ] {
                s.text_styles.insert(style, font);
            }
            let v = &mut s.visuals;
            *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            v.panel_fill = p.panel;
            v.window_fill = p.window;
            v.window_stroke = Stroke::new(1.0, p.line);
            v.window_corner_radius = CornerRadius::same(10);
            v.menu_corner_radius = CornerRadius::same(8);
            v.extreme_bg_color = p.bg;
            v.text_edit_bg_color = Some(p.bg);
            v.faint_bg_color = rgb(mix(raw(p.panel), raw(p.raised), 40));
            v.code.bg_color = p.raised;
            v.weak_text_color = Some(p.dim);
            v.hyperlink_color = p.accent;
            v.error_fg_color = p.error;
            v.selection.bg_fill = p.select;
            v.selection.stroke = Stroke::new(1.0, p.text);
            v.text_cursor.stroke = Stroke::new(2.0, p.accent);
            v.slider_trailing_fill = true;
            let w = &mut v.widgets;
            for (state, fill, line) in [
                (&mut w.noninteractive, p.panel, Stroke::new(1.0, p.line)),
                (&mut w.inactive, p.raised, Stroke::NONE),
                (&mut w.hovered, p.hover, Stroke::NONE),
                (&mut w.active, p.active, Stroke::NONE),
                (&mut w.open, p.hover, Stroke::NONE),
            ] {
                state.bg_fill = fill;
                state.weak_bg_fill = fill;
                state.bg_stroke = line;
                state.fg_stroke = Stroke::new(1.0, p.text);
                state.corner_radius = CornerRadius::same(5);
                state.expansion = 0.0;
            }
        });
    }
    ctx.all_styles_mut(|s| s.interaction.selectable_labels = false);
    touch(ctx, false);
}

const fn raw(c: Color32) -> Rgb {
    [c.r(), c.g(), c.b()]
}

/// Larger targets for fingers, or the normal size for a mouse.
pub fn touch(ctx: &Context, on: bool) {
    ctx.all_styles_mut(|s| {
        let s = &mut s.spacing;
        s.item_spacing = if on { vec2(7.0, 6.0) } else { vec2(6.0, 5.0) };
        s.button_padding = if on { vec2(10.0, 7.0) } else { vec2(8.0, 4.0) };
        s.interact_size.y = if on { 32.0 } else { 22.0 };
        s.icon_width = if on { 20.0 } else { 14.0 };
    });
}

/// Whether the window is as narrow as a phone. Apps then show one thing at a time.
pub fn narrow(ctx: &Context) -> bool {
    ctx.content_rect().width() < 620.0
}

/// Makes room for fingers once the screen is touched or as narrow as a phone. Call it with each picture.
pub fn follow_touch(ctx: &Context) {
    let id = egui::Id::unique("hexa-touch");
    let was = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let on = was || narrow(ctx) || ctx.input(|i| i.any_touches());
    if on != was {
        ctx.data_mut(|d| d.insert_temp(id, on));
        touch(ctx, on);
    }
}

/// Whether fingers are used, see [`follow_touch`].
pub fn touched(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("hexa-touch"))).unwrap_or(false)
}

/// The width of a dialog: `wide`, or what fits on a phone.
pub fn fit(ctx: &Context, wide: f32) -> f32 {
    wide.min(ctx.content_rect().width() - 48.0)
}

/// One line of tools that can be swiped sideways when it does not fit.
pub fn swipe<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| ui.horizontal(add).inner)
        .inner
}

/// The names along the bottom of a phone screen, of which one is open.
pub fn pages<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, all: &[(T, &str)]) {
    let w = ui.available_width() / all.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (t, name) in all {
            let on = *now == *t;
            let (r, resp) = ui.allocate_exact_size(vec2(w, 40.0), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, *name));
            let v = ui.visuals();
            if on {
                ui.painter().rect_filled(r.shrink2(vec2(3.0, 4.0)), 6.0, v.selection.bg_fill);
            }
            let c = if on { v.text_color() } else { v.weak_text_color() };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(13.5), c);
            if resp.clicked() {
                *now = *t;
            }
        }
    });
}

/// Turns the movement of menus, tooltips and scrolling on or off.
pub fn motion(ctx: &Context, on: bool) {
    ctx.all_styles_mut(|s| {
        s.animation_time = if on { 0.13 } else { 0.0 };
        s.scroll_animation = if on { egui::style::ScrollAnimation::duration(0.13) } else { egui::style::ScrollAnimation::none() };
    });
}

/// Fills an area with the app's gradient, from left to right.
pub fn gradient(p: &Painter, r: Rect, app: &App) {
    let mut m = Mesh::default();
    for (x, c) in [(r.left(), app.from), (r.right(), app.to)] {
        m.colored_vertex(pos2(x, r.top()), rgb(c));
        m.colored_vertex(pos2(x, r.bottom()), rgb(c));
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    p.add(m);
}

/// The coloured line along the top of the window. Call it before any other panel.
pub fn strip(ui: &mut Ui, app: &App) {
    egui::Panel::top("hexa-strip").frame(egui::Frame::NONE).exact_size(3.0).resizable(false).show_separator_line(false).show(ui, |ui| {
        gradient(ui.painter(), ui.max_rect(), app);
    });
}

/// The one button of a screen that most people want, in the app's gradient.
pub fn primary<'a>(ui: &mut Ui, app: &App, content: impl egui::IntoAtoms<'a>) -> Response {
    primary_sized(ui, app, content, vec2(84.0, 28.0))
}
/// As [`primary`], but at least this large.
pub fn primary_sized<'a>(ui: &mut Ui, app: &App, content: impl egui::IntoAtoms<'a>, size: egui::Vec2) -> Response {
    let back = ui.painter().add(egui::Shape::Noop);
    let normal = ui.visuals().widgets.clone();
    let w = &mut ui.visuals_mut().widgets;
    for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        state.fg_stroke.color = Color32::WHITE;
    }
    let mut content = content.into_atoms();
    if size.x > 84.0 {
        // The words of a large button stand in its middle, whatever the layout around it is.
        content.push_left(egui::Atom::grow());
        content.push_right(egui::Atom::grow());
    }
    let r = ui.add(egui::Button::new(content).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(size));
    ui.visuals_mut().widgets = normal;
    // Starts in the middle of the gradient, because white cannot be read on its light end.
    let from = if r.is_pointer_button_down_on() { 80 } else if r.hovered() { 45 } else { 60 };
    let from = mix(app.from, app.to, from);
    let mut edge = vec![];
    egui::epaint::tessellator::path::rounded_rectangle(&mut edge, egui::epaint::RoundedRect::new(r.rect, CornerRadius::same(6)));
    let mut m = Mesh::default();
    for q in &edge {
        let t = ((q.x - r.rect.left()) / r.rect.width() * 100.0).clamp(0.0, 100.0) as u32;
        m.colored_vertex(*q, rgb(mix(from, app.to, t)));
    }
    for i in 2..edge.len() as u32 {
        m.add_triangle(0, i - 1, i);
    }
    ui.painter().set(back, m);
    r
}

/// The window icon.
pub fn window_icon(app: &App) -> egui::IconData {
    egui::IconData { rgba: icon::rgba(app, 64), width: 64, height: 64 }
}

