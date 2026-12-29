// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
mod desktop;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    desktop::main()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    hexawrite::ui::web::start();
}
