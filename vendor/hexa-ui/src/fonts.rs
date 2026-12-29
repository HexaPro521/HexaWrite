//! The fonts of the interface: those of Windows where there are any, and Inter everywhere else.

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// The family of bold text.
pub const BOLD: &str = "bold";
/// The family of the Windows icon font. Empty of icons on other systems, unless the app adds some.
pub const ICONS: &str = "icons";

fn add(f: &mut FontDefinitions, name: &str, data: FontData, first: &[FontFamily], last: &[FontFamily]) {
    f.font_data.insert(name.into(), Arc::new(data));
    for family in first {
        f.families.entry(family.clone()).or_default().insert(0, name.into());
    }
    for family in last {
        f.families.entry(family.clone()).or_default().push(name.into());
    }
}

/// The fonts every app starts from. An app may add its own before handing them to egui.
pub fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let (text, mono, bold) = (FontFamily::Proportional, FontFamily::Monospace, FontFamily::Name(BOLD.into()));
    let icons = FontFamily::Name(ICONS.into());
    let base = f.families[&text].clone();
    f.families.insert(bold.clone(), base.clone());
    f.families.insert(icons.clone(), base);
    if !windows(&mut f, [&text, &mono, &bold, &icons]) {
        add(&mut f, "inter", FontData::from_static(include_bytes!("../fonts/Inter-Regular.ttf")), &[text], &[]);
        add(&mut f, "inter-bold", FontData::from_static(include_bytes!("../fonts/Inter-Bold.ttf")), &[bold], &[]);
    }
    f
}

#[cfg(not(windows))]
fn windows(_: &mut FontDefinitions, _: [&FontFamily; 4]) -> bool {
    false
}
#[cfg(windows)]
fn windows(f: &mut FontDefinitions, [text, mono, bold, icons]: [&FontFamily; 4]) -> bool {
    let dir = std::env::var_os("WINDIR").map_or_else(|| "C:\\Windows".into(), std::path::PathBuf::from).join("Fonts");
    let read = |file: &str| std::fs::read(dir.join(file)).ok().map(FontData::from_owned);
    let (Some(regular), Some(heavy)) = (read("segoeui.ttf"), read("segoeuib.ttf")) else { return false };
    add(f, "segoe", regular, &[text.clone()], &[mono.clone()]);
    add(f, "segoe-bold", heavy, &[bold.clone()], &[]);
    if let Some(d) = read("consola.ttf") {
        add(f, "consolas", d, &[mono.clone()], &[]);
    }
    // Signs that the fonts above lack.
    if let Some(d) = read("seguisym.ttf") {
        add(f, "segoe-symbols", d, &[], &[text.clone(), mono.clone(), bold.clone()]);
    }
    // Windows 11 has the first, Windows 10 the second.
    if let Some(d) = read("SegoeIcons.ttf").or_else(|| read("segmdl2.ttf")) {
        add(f, "segoe-icons", d, &[icons.clone()], &[]);
    }
    true
}
