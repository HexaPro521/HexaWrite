//! The web version: files and recovery through the browser.
//! The browser side is in `web/bridge.js`.

use super::app::App;
use super::dialogs::Dialog;
use super::{Gui, gpu};
use eframe::egui::Context;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/web/bridge.js")]
extern "C" {
    fn pick_file(kinds: &str, done: JsValue);
    fn download(name: &str, bytes: &[u8]);
    fn is_mac() -> bool;
    pub fn less_motion() -> bool;
    fn get_setting(key: &str) -> Option<String>;
    fn set_setting(key: &str, value: &str);
    fn set_state(title: &str, unsaved: bool);
    fn store_work(bytes: js_sys::Uint8Array);
    fn clear_work();
    fn discard_work(key: &str);
    async fn left_work() -> JsValue;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = hexawriteReady)]
    fn ready();
    #[wasm_bindgen(js_name = hexawriteFailed)]
    fn failed(why: &str);
}

/// Answers from the browser come later; the next picture handles them.
enum Arrived {
    /// `ask`: unsaved work was not checked yet.
    File { name: String, bytes: Vec<u8>, ask: bool },
    Problem(String),
}

thread_local! {
    static INBOX: RefCell<Vec<Arrived>> = const { RefCell::new(vec![]) };
    /// The file that `App::open` reads next.
    static FILE: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
    /// Work left by closed tabs: time and content.
    static LEFT: RefCell<HashMap<PathBuf, (String, Vec<u8>)>> = RefCell::new(HashMap::new());
    static MAC: bool = is_mac();
}

fn arrive(ctx: &Context, a: Arrived) {
    INBOX.with_borrow_mut(|i| i.push(a));
    ctx.request_repaint();
}

pub fn on_mac() -> bool {
    MAC.with(|m| *m)
}

pub fn pick(ctx: &Context, kinds: &str) {
    let ctx = ctx.clone();
    pick_file(kinds, Closure::once_into_js(move |name: String, bytes: Option<Vec<u8>>| {
        let a = match bytes {
            Some(bytes) => Arrived::File { name, bytes, ask: false },
            None => Arrived::Problem(format!("Cannot open {name}. The browser cannot read this file.")),
        };
        arrive(&ctx, a);
    }));
}

pub fn save_file(name: &Path, bytes: &[u8]) {
    download(&name.to_string_lossy(), bytes);
}

pub fn take_file() -> Vec<u8> {
    FILE.take()
}

pub fn save_settings(json: &str) {
    set_setting("hexawrite-settings", json);
}

/// Tells the Android app whether its back button has something to close here.
pub fn can_go_back(on: bool) {
    let _ = js_sys::Reflect::set(&js_sys::global(), &"hexaCanBack".into(), &on.into());
}

pub fn state(title: &str, unsaved: bool) {
    set_state(title, unsaved);
}

/// Handles dropped files and everything that arrived since the last picture.
pub fn update(app: &mut App, ctx: &Context) {
    if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
        let ctx = ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let name = f.path().to_string_lossy().to_string();
            let a = match f.bytes_async().await {
                Ok(bytes) => Arrived::File { name, bytes, ask: true },
                Err(e) => Arrived::Problem(format!("Cannot open {name}.\n{e}")),
            };
            arrive(&ctx, a);
        });
    }
    for a in INBOX.take() {
        match a {
            Arrived::File { name, bytes, ask } => {
                FILE.set(bytes);
                app.arrive(Path::new(&name), ask)
            }
            Arrived::Problem(t) => app.error(t),
        }
    }
}

/// Unsaved work is stored in the browser from time to time.
#[derive(Default)]
pub struct Recovery {
    pub rev: u64,
    pub at: f64,
}

impl Recovery {
    pub fn store(&self, bytes: &[u8]) -> bool {
        store_work(bytes.into());
        true
    }
    pub fn clear(&self) {
        clear_work();
    }
    pub fn read(doc: &Path) -> Result<Vec<u8>, String> {
        LEFT.with_borrow(|l| l.get(doc).map(|w| w.1.clone())).ok_or_else(|| "it is gone".into())
    }
    pub fn time(doc: &Path) -> Option<String> {
        LEFT.with_borrow(|l| l.get(doc).map(|w| w.0.clone()))
    }
    pub fn discard(doc: &Path) {
        LEFT.with_borrow_mut(|l| l.remove(doc));
        discard_work(&doc.to_string_lossy());
    }
}

pub fn start() {
    super::motion::detect();
    wasm_bindgen_futures::spawn_local(async {
        let mut app = App::new(None);
        app.settings = get_setting("hexawrite-settings").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        app.recovery = Some(Recovery::default());
        let list = js_sys::Array::from(&left_work().await).to_vec();
        for w in list.chunks_exact(3) {
            let (key, time) = (w[0].as_string().unwrap_or_default(), w[1].as_string().unwrap_or_default());
            LEFT.with_borrow_mut(|l| l.insert(key.into(), (time, js_sys::Uint8Array::new(&w[2]).to_vec())));
        }
        let mut left: Vec<PathBuf> = LEFT.with_borrow(|l| l.keys().cloned().collect());
        if !left.is_empty() {
            left.sort();
            app.dialog = Dialog::Recover(left);
        }
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("app"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("the page has a canvas");
        let r = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| {
                    app.graphics = cc.wgpu_render_state.as_ref().map(|r| gpu::describe(&r.adapter.get_info())).unwrap_or_default();
                    Ok(Box::new(Gui::new(cc, app)))
                }),
            )
            .await;
        match r {
            Ok(()) => ready(),
            Err(e) => {
                web_sys::console::error_1(&e);
                failed("HexaWrite cannot draw here. It needs WebGPU or WebGL 2; turn on hardware acceleration in the browser's settings.");
            }
        }
    });
}
