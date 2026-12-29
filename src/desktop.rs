//! Starts the program on Windows, macOS and Linux.

use eframe::egui;
use hexawrite::ui::{Gui, app::App, gpu};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub fn main() -> eframe::Result {
    hexawrite::ui::motion::detect();
    let data = data_dir();
    let mut app = App::new(data);
    if let Some(f) = std::env::args_os().nth(1) {
        app.open(&PathBuf::from(f));
    }
    let view = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([760.0, 480.0])
        .with_title("HexaWrite")
        .with_app_id("hexawrite")
        .with_icon(hexa_ui::window_icon(&hexa_ui::WRITE))
        .with_drag_and_drop(true);
    // The window takes the app only once a graphics system works.
    let app = Rc::new(RefCell::new(Some(app)));
    let tries = gpu::attempts();
    let mut result = Ok(());
    for (i, backends) in tries.iter().enumerate() {
        #[allow(unused_mut)]
        let mut options = eframe::NativeOptions {
            viewport: view.clone(),
            centered: true,
            wgpu_options: gpu::config(*backends, i + 1 == tries.len()),
            ..Default::default()
        };
        // The standard Quit command would close the app without asking to save.
        // Without that menu, Cmd+Q reaches the app like any other shortcut.
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            options.event_loop_builder = Some(Box::new(|b| {
                b.with_default_menu(false);
            }));
        }
        let slot = app.clone();
        result = eframe::run_native(
            "HexaWrite",
            options,
            Box::new(move |cc| {
                let mut app = slot.borrow_mut().take().ok_or("the app is already running")?;
                if let Some(r) = &cc.wgpu_render_state {
                    app.graphics = gpu::describe(&r.adapter.get_info());
                }
                Ok(Box::new(Gui::new(cc, app)))
            }),
        );
        if result.is_ok() || app.borrow().is_none() {
            break;
        }
    }
    if let Err(e) = &result {
        // Release builds have no console, so say it in a window.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("HexaWrite")
            .set_description(format!("HexaWrite cannot draw its window. Updating the graphics driver may help.\n\n{e}"))
            .show();
    }
    result
}

/// Folder for settings and recovery files.
fn data_dir() -> Option<PathBuf> {
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    Some(base?.join("HexaWrite"))
}
