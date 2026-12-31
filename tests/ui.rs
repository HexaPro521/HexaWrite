//! Uses the real program off-screen: with the mouse, the keys and by touch.
//! Pictures are left in target/tmp/shots.

use eframe::egui::{Event, Id, Key, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hexawrite::edit::{self, Pos};
use hexawrite::layout::Paper;
use hexawrite::model::*;
use hexawrite::ui::{Gui, app::App, app::Export, app::Next, dialogs::Dialog};
use std::path::{Path, PathBuf};

type H = Harness<'static, Gui>;
const CTRL: Modifiers = Modifiers::COMMAND;

fn start() -> H {
    let mut h = Harness::builder().with_step_dt(1.0 / 60.0).with_size(vec2(1280.0, 800.0)).wgpu().build_eframe(|cc| {
        let mut app = App::new(None);
        app.settings.motion = Some(false);
        Gui::new(cc, app)
    });
    h.run_steps(4);
    h
}
fn dir() -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots");
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn shot(h: &mut H, name: &str) {
    h.render().unwrap().save(dir().join(format!("{name}.png"))).unwrap();
}
fn app(h: &mut H) -> &mut App {
    &mut h.state_mut().app
}
fn press(h: &mut H, name: &str) {
    h.get_by_label(name).click();
    h.run_steps(3);
}
fn key(h: &mut H, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(2);
}
fn write(h: &mut H, t: &str) {
    for c in t.chars() {
        h.event(Event::Text(c.to_string()));
        h.run_steps(1);
    }
}
/// Where a place of the text is on the screen.
fn at(h: &mut H, p: Pos) -> Pos2 {
    let (page, x, y, hi) = app(h).lines().cursor(p);
    let r = h.ctx.read_response(Id::unique("paper")).unwrap().rect;
    let a = app(h);
    let s = a.settings.zoom * 96.0 / 72.0;
    let o = if a.paper == Paper::Pages { Pos2::new(r.center().x - a.doc.page.w * s / 2.0, r.top() + 18.0 + page as f32 * (a.doc.page.h * s + 18.0)) } else { r.min };
    o + vec2(x, y + hi / 2.0) * s
}
fn button(h: &mut H, p: Pos2, down: bool, m: Modifiers) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers: m });
    h.run_steps(1);
}
fn click(h: &mut H, p: Pos2) {
    button(h, p, true, Modifiers::NONE);
    button(h, p, false, Modifiers::NONE);
    h.run_steps(3);
}
fn drag(h: &mut H, a: Pos2, b: Pos2) {
    button(h, a, true, Modifiers::NONE);
    for i in 1..=6 {
        h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 6.0)));
        h.run_steps(1);
    }
    button(h, b, false, Modifiers::NONE);
    h.run_steps(30);
}
fn plain(h: &mut H) -> String {
    app(h).doc.plain()
}

#[test]
fn write_a_text() {
    let mut h = start();
    write(&mut h, "My report");
    key(&mut h, CTRL | Modifiers::ALT, Key::Num1);
    key(&mut h, Modifiers::NONE, Key::Enter);
    write(&mut h, "This is ");
    key(&mut h, CTRL, Key::B);
    write(&mut h, "bold");
    key(&mut h, CTRL, Key::B);
    write(&mut h, " and this not.");
    key(&mut h, Modifiers::NONE, Key::Enter);
    write(&mut h, "- one");
    key(&mut h, Modifiers::NONE, Key::Enter);
    write(&mut h, "two");
    key(&mut h, Modifiers::NONE, Key::Enter);
    key(&mut h, Modifiers::NONE, Key::Tab);
    write(&mut h, "inside");
    key(&mut h, Modifiers::NONE, Key::Enter);
    key(&mut h, Modifiers::NONE, Key::Enter);
    key(&mut h, Modifiers::NONE, Key::Enter);
    write(&mut h, "End");
    assert_eq!(plain(&mut h), "My report\nThis is bold and this not.\none\ntwo\ninside\nEnd");
    let d = app(&mut h).doc.clone();
    assert_eq!((d.paras[0].kind, d.paras[1].kind), (Kind::Head1, Kind::Text));
    assert_eq!(d.paras[1].runs.iter().map(|r| r.style.bold == Some(true)).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!(d.paras[2..].iter().map(|p| (p.list, p.level)).collect::<Vec<_>>(), [(List::Bullet, 0), (List::Bullet, 0), (List::Bullet, 1), (List::None, 0)]);
    shot(&mut h, "written");
    // All the way back and forth again.
    let mut n = 0;
    while app(&mut h).can_undo() {
        key(&mut h, CTRL, Key::Z);
        n += 1;
    }
    assert!(plain(&mut h).is_empty() && !app(&mut h).dirty() && n > 8, "{n}");
    while app(&mut h).can_redo() {
        key(&mut h, CTRL, Key::Y);
    }
    assert_eq!(app(&mut h).doc, d);
}

#[test]
fn choose_with_mouse_and_keys() {
    let mut h = start();
    app(&mut h).set(Document::from_text("Hello big world\nsecond line\nthird"), None);
    h.run_steps(3);
    let (a, b) = (at(&mut h, Pos::new(0, 6)), at(&mut h, Pos::new(0, 9)));
    drag(&mut h, a, b);
    assert_eq!(app(&mut h).range(), (Pos::new(0, 6), Pos::new(0, 9)));
    key(&mut h, CTRL, Key::I);
    assert!(app(&mut h).is_italic());
    write(&mut h, "x");
    assert_eq!(plain(&mut h), "Hello x world\nsecond line\nthird");
    let p = at(&mut h, Pos::new(1, 8));
    for _ in 0..2 {
        button(&mut h, p, true, Modifiers::NONE);
        button(&mut h, p, false, Modifiers::NONE);
    }
    assert_eq!(app(&mut h).range(), (Pos::new(1, 7), Pos::new(1, 11)));
    h.run_steps(30);
    // Copied text keeps its look here.
    app(&mut h).bold();
    h.event(Event::Cut);
    h.run_steps(2);
    assert_eq!(plain(&mut h), "Hello x world\nsecond \nthird");
    key(&mut h, CTRL, Key::End);
    h.event(Event::Paste("line".into()));
    h.run_steps(2);
    let d = &app(&mut h).doc;
    assert!(d.plain().ends_with("thirdline") && d.paras[2].runs[1].style.bold == Some(true));
    key(&mut h, Modifiers::NONE, Key::Home);
    key(&mut h, Modifiers::SHIFT, Key::ArrowUp);
    assert_eq!(app(&mut h).range(), (Pos::new(1, 0), Pos::new(2, 0)));
    key(&mut h, CTRL, Key::ArrowRight);
    key(&mut h, CTRL, Key::Backspace);
    key(&mut h, CTRL, Key::A);
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(plain(&mut h), "");
}

#[test]
fn tables_and_pictures() {
    let mut h = start();
    write(&mut h, "Before");
    app(&mut h).table(2, 3);
    h.run_steps(2);
    for t in ["a", "b", "c", "d", "e", "f"] {
        write(&mut h, t);
        key(&mut h, Modifiers::NONE, Key::Tab);
    }
    // Tab after the last cell made a third row.
    assert_eq!(plain(&mut h), "Before\na\tb\tc\nd\te\tf\n\t\t\n");
    // The line between two columns.
    let c = app(&mut h).lines().cells[0];
    let a = at(&mut h, Pos::new(1, 0));
    let s = 96.0 / 72.0;
    let edge = a + vec2(c.w - 5.0, 0.0) * s;
    drag(&mut h, edge, edge + vec2(60.0, 0.0));
    let t = app(&mut h).doc.tables.values().next().unwrap().cols.clone();
    assert!(t[0] > 1.2 && t[1] < 0.8 && t[2] == 1.0, "{t:?}");
    let mut png = vec![];
    image::RgbImage::from_fn(400, 200, |x, y| image::Rgb([(x / 2) as u8, y as u8, 140])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    key(&mut h, CTRL, Key::End);
    app(&mut h).picture(png);
    h.run_steps(4);
    let n = app(&mut h).doc.paras.iter().position(|p| p.picture.is_some()).unwrap();
    assert_eq!(app(&mut h).doc.paras[n].picture.unwrap().w, 300.0);
    app(&mut h).go_to(Pos::new(n, 0), false);
    h.run_steps(3);
    shot(&mut h, "table");
    let l = app(&mut h).lines();
    let (x, w, hi) = l.blocks[n].picture.unwrap();
    let r = l.rows[l.of[n].start];
    let left = at(&mut h, Pos::new(n, 0));
    let corner = Pos2::new(left.x + w * s, left.y + hi / 2.0 * s);
    assert!(x == 0.0 && r.page == 0);
    drag(&mut h, corner, corner - vec2(100.0, 50.0));
    let w = app(&mut h).doc.paras[n].picture.unwrap().w;
    assert!((w - 225.0).abs() < 6.0, "{w}");
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert!(app(&mut h).doc.pictures.is_empty());
}

#[test]
fn find_and_replace() {
    let mut h = start();
    app(&mut h).set(Document::from_text("cat dog Cat\ncat"), None);
    key(&mut h, CTRL, Key::F);
    write(&mut h, "cat");
    assert_eq!((app(&mut h).find.all.len(), app(&mut h).range().1), (3, Pos::new(0, 3)));
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(app(&mut h).range(), (Pos::new(0, 8), Pos::new(0, 11)));
    shot(&mut h, "find");
    app(&mut h).find.with = "cow".into();
    press(&mut h, "Replace");
    assert_eq!(plain(&mut h), "cat dog cow\ncat");
    press(&mut h, "Replace all");
    assert_eq!(plain(&mut h), "cow dog cow\ncow");
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!app(&mut h).find.open);
    write(&mut h, "!");
    assert!(plain(&mut h).contains('!'));
}

#[test]
fn contents_with_pages() {
    let mut h = start();
    let a = app(&mut h);
    let mut d = hexawrite::model::Document::from_text("My book\nFirst part\nwords\nDetails\nwords\nSecond part\nwords");
    use hexawrite::model::Kind;
    for (i, k) in [(0, Kind::Title), (1, Kind::Head1), (3, Kind::Head2), (5, Kind::Head1)] {
        std::sync::Arc::make_mut(&mut d.paras[i]).kind = k;
    }
    std::sync::Arc::make_mut(&mut d.paras[5]).fresh = true;
    a.set(d, None);
    a.go_to(Pos::new(0, 7), false);
    a.contents();
    let text = |a: &App| a.doc.paras.iter().filter(|p| p.contents).map(|p| p.text()).collect::<Vec<_>>();
    assert_eq!(text(a), ["Contents", "First part\t1", "Details\t1", "Second part\t2"]);
    assert_eq!((a.doc.paras[1].text().as_str(), a.cur), ("Contents", Pos::new(5, 0)));
    // All numbers end at the right edge.
    let room = a.doc.page.w - a.doc.page.left - a.doc.page.right;
    let l = a.layout().clone();
    for i in 2..5 {
        let line = &l.blocks[i].lines[0];
        assert!(l.blocks[i].lines.len() == 1 && (line.xs.last().unwrap() - room).abs() < 0.1, "{i}");
        assert!(line.pieces.iter().any(|p| p.text.starts_with("....")));
    }
    h.run_steps(3);
    shot(&mut h, "contents");
    // A new page in front changes the number when the text is given away, and the cursor stays in its text.
    let a = app(&mut h);
    a.go_to(Pos::new(8, 0), false);
    std::sync::Arc::make_mut(&mut a.doc.paras[5]).fresh = true;
    let f = dir().join("contents.docx");
    a.export_to(hexawrite::ui::app::Export::Word, &f);
    assert_eq!(text(a), ["Contents", "First part\t2", "Details\t2", "Second part\t3"]);
    assert_eq!(a.cur, Pos::new(8, 0));
    let b = hexawrite::docx::read(&std::fs::read(&f).unwrap()).unwrap();
    assert_eq!(b.paras.iter().map(|p| p.contents).collect::<Vec<_>>(), a.doc.paras.iter().map(|p| p.contents).collect::<Vec<_>>());
    // Renewed, there is still only one; undone, none.
    a.contents();
    assert_eq!(text(a).len(), 4);
    for _ in 0..3 { a.undo(true) }
    assert!(text(a).is_empty());
}
#[test]
fn footnotes() {
    let mut h = start();
    write(&mut h, "Bees dance");
    key(&mut h, Modifiers::COMMAND | Modifiers::ALT, Key::F);
    assert!(!app(&mut h).find.open);
    write(&mut h, "Karl von Frisch, 1927");
    h.run_steps(2);
    press(&mut h, "OK");
    write(&mut h, " to talk.");
    assert_eq!(plain(&mut h), "Bees dance[1] to talk.");
    assert_eq!(app(&mut h).doc.notes().next().unwrap().2, "Karl von Frisch, 1927");
    h.run_steps(20);
    shot(&mut h, "footnote");
    // A click on the number opens it, and so does one on the text below.
    let p = at(&mut h, Pos::new(0, 10)) + vec2(3.0, -4.0);
    click(&mut h, p);
    assert!(matches!(&app(&mut h).dialog, Dialog::Note { old: Some(_), text } if text.starts_with("Karl")));
    shot(&mut h, "footnote-dialog");
    press(&mut h, "Cancel");
    app(&mut h).settings.zoom = 0.6;
    h.run_steps(30);
    let f = app(&mut h).lines().feet[0];
    let r = h.ctx.read_response(Id::unique("paper")).unwrap().rect;
    let (w, s) = (app(&mut h).doc.page.w, 0.6 * 96.0 / 72.0);
    let p = Pos2::new(r.center().x - w * s / 2.0, r.top() + 18.0) + vec2(f.x + 30.0, f.y + 5.0) * s;
    shot(&mut h, "footnote-page");
    click(&mut h, p);
    assert!(matches!(app(&mut h).dialog, Dialog::Note { old: Some(_), .. }));
    press(&mut h, "Remove the footnote");
    assert_eq!(plain(&mut h), "Bees dance to talk.");
    app(&mut h).undo(true);
    assert_eq!(plain(&mut h), "Bees dance[1] to talk.");
}

#[test]
fn dialogs_and_files() {
    let mut h = start();
    app(&mut h).go(Next::Sample(1));
    h.run_steps(4);
    shot(&mut h, "report");
    press(&mut h, "Results");
    let n = app(&mut h).cur.para;
    assert_eq!(app(&mut h).doc.paras[n].text(), "Results");
    // A link.
    key(&mut h, CTRL, Key::End);
    key(&mut h, CTRL, Key::K);
    h.run_steps(2);
    write(&mut h, "example.org");
    shot(&mut h, "link");
    press(&mut h, "OK");
    assert_eq!(app(&mut h).link().as_deref(), Some("https://example.org"));
    assert!(plain(&mut h).ends_with("example.org"));
    let g = app(&mut h).doc.page.clone();
    let (f, z) = (app(&mut h).doc.font.clone(), app(&mut h).doc.size);
    app(&mut h).dialog = Dialog::Page(Box::new((g, f, z)));
    h.run_steps(3);
    press(&mut h, "Wide");
    shot(&mut h, "page");
    press(&mut h, "OK");
    assert!(app(&mut h).doc.page.w > app(&mut h).doc.page.h);
    let d = dir();
    let p = d.join("saved.hexawrite");
    assert!(app(&mut h).save_to(&p) && !app(&mut h).dirty());
    for (k, n) in [(Export::Word, "saved.docx"), (Export::Pdf, "saved.pdf"), (Export::Text, "saved.txt"), (Export::Web, "saved.html")] {
        app(&mut h).export_to(k, &d.join(n));
        assert_eq!(app(&mut h).dialog, Dialog::None);
    }
    let doc = app(&mut h).doc.clone();
    write(&mut h, "x");
    app(&mut h).guard(Next::Open(Some(p.clone())));
    h.run_steps(3);
    assert!(matches!(app(&mut h).dialog, Dialog::Unsaved(_)));
    press(&mut h, "Don't save");
    assert_eq!(app(&mut h).doc, doc);
    // A Word file is opened as a copy.
    app(&mut h).open(&d.join("saved.docx"));
    let a = app(&mut h);
    assert!(a.path.is_none() && a.name() == "saved.docx" && a.doc.plain() == doc.plain());
    app(&mut h).open(Path::new("nothing.hexawrite"));
    assert!(matches!(app(&mut h).dialog, Dialog::Message(_)));
}

#[test]
fn looks_from_the_toolbar() {
    let mut h = start();
    app(&mut h).set(hexawrite::samples::ALL[0].1(), None);
    app(&mut h).export_to(Export::Web, &dir().join("example.html"));
    h.run_steps(2);
    key(&mut h, CTRL, Key::A);
    press(&mut h, "Bold");
    press(&mut h, "Centred");
    press(&mut h, "Struck out");
    let d = app(&mut h).doc.clone();
    assert!(d.paras.iter().all(|p| p.align == Align::Center && p.runs.iter().all(|r| r.style.bold == Some(true) && r.style.strike)));
    press(&mut h, "Struck out");
    press(&mut h, "Colour of the letters");
    press(&mut h, "Colour C01C28");
    press(&mut h, "Marker");
    press(&mut h, "Colour FFF176");
    let s = app(&mut h).style();
    assert_eq!((s.color, s.mark, s.strike), (Some([0xC0, 0x1C, 0x28]), Some([0xFF, 0xF1, 0x76]), false));
    press(&mut h, "Table");
    press(&mut h, "3 columns, 3 rows");
    assert_eq!(app(&mut h).doc.tables.len(), 1);
    app(&mut h).settings.night = true;
    app(&mut h).settings.dark = Some(false);
    h.run_steps(3);
    shot(&mut h, "looks");
}

#[test]
fn a_long_text_is_fast_enough() {
    let mut h = start();
    let t: String = (0..6000).map(|i| format!("Paragraph {i} {}\n", "with some words to fill a few lines of the page ".repeat(6))).collect();
    app(&mut h).set(Document::from_text(&t), None);
    h.run_steps(2);
    assert!(app(&mut h).lines().pages > 200);
    key(&mut h, CTRL, Key::End);
    let clock = std::time::Instant::now();
    for _ in 0..20 {
        write(&mut h, "x");
    }
    let each = clock.elapsed().as_secs_f32() / 20.0;
    println!("a letter takes {:.0} ms", each * 1000.0);
    assert!(each < 0.25, "{each}");
    let a = app(&mut h);
    assert_eq!(a.page + 1, a.lines().pages);
}

fn touch(h: &mut H, p: Pos2) {
    for (phase, down) in [(TouchPhase::Start, true), (TouchPhase::End, false)] {
        h.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(1), phase, pos: p, force: None });
        h.event(Event::PointerMoved(p));
        h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
}
#[test]
fn phone() {
    let mut h = start();
    h.set_size(vec2(390.0, 844.0));
    app(&mut h).go(Next::Sample(1));
    h.run_steps(4);
    for n in ["File", "Undo", "Bold", "Larger"] {
        let r = h.get_by_label(n).rect();
        assert!(r.left() >= 0.0, "{n} sticks out: {r}");
    }
    let l = app(&mut h).lines();
    assert!(l.pages == 1 && l.w <= 390.0 / 96.0 * 72.0 + 1.0);
    // Two taps on a word choose it.
    let p = at(&mut h, Pos::new(3, 2));
    touch(&mut h, p);
    let p = at(&mut h, Pos::new(3, 2));
    touch(&mut h, p);
    assert_eq!(app(&mut h).chosen(), Some((Pos::new(3, 0), Pos::new(3, 3))));
    shot(&mut h, "phone");
    // Letters come from the keyboard of the system in this way.
    h.event(Event::Ime(eframe::egui::ImeEvent::Commit("Tell".into())));
    h.run_steps(3);
    assert!(app(&mut h).doc.paras[3].text().starts_with("Tell in three"));
    app(&mut h).settings.pages = true;
    h.run_steps(4);
    shot(&mut h, "phone-pages");
    app(&mut h).dialog = Dialog::Heads;
    h.run_steps(3);
    shot(&mut h, "phone-contents");
    let g = (Page::default(), "Arial".to_string(), 11.0);
    app(&mut h).dialog = Dialog::Page(Box::new(g));
    h.run_steps(3);
    let r = h.get_by_label("Bottom edge").rect();
    assert!(r.right() <= 390.0, "{r}");
    shot(&mut h, "phone-page");
}
#[test]
fn words_used_often() {
    let mut h = start();
    write(&mut h, "Really good. It is really nice, and it's REALLY big: good, 2026 2026.");
    let w = app(&mut h).doc.often();
    assert_eq!(w, [("really".to_string(), 3), ("good".to_string(), 2)]);
    app(&mut h).dialog = Dialog::Often(w.into());
    h.run_steps(3);
    shot(&mut h, "often");
    press(&mut h, "good");
    let a = app(&mut h);
    assert!(a.dialog == Dialog::None && a.find.open && a.find.all.len() == 2);
    assert_eq!(a.chosen().map(|(a, z)| z.ch - a.ch), Some(4));
}
#[test]
fn nothing_breaks_with_wild_keys() {
    let mut h = start();
    let mut seed = 7u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) % n
    };
    app(&mut h).set(hexawrite::samples::ALL[1].1(), None);
    for i in 0..700 {
        let keys = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown, Key::Home, Key::End, Key::Backspace, Key::Delete, Key::Enter, Key::Tab, Key::Z, Key::Y, Key::B, Key::PageDown, Key::PageUp];
        let k = keys[next(15) as usize];
        let m = [Modifiers::NONE, Modifiers::SHIFT, CTRL, Modifiers::NONE][next(4) as usize];
        match next(9) {
            0 => app(&mut h).table(2, 2),
            1 => app(&mut h).list(List::Number),
            2 => {
                if let Some(t) = app(&mut h).copy() {
                    app(&mut h).paste(&t);
                }
            }
            3 => app(&mut h).grid([edit::Grid::RowAbove, edit::Grid::ColRight, edit::Grid::DropRow, edit::Grid::DropCol][next(4) as usize]),
            4 => h.event(Event::Text("w ".into())),
            _ => h.key_press_modifiers(m, k),
        }
        h.run_steps(1);
        let a = app(&mut h);
        let mut d = a.doc.clone();
        assert!(d.check().is_ok(), "{i}");
        assert!(a.cur == edit::clamp(&a.doc, a.cur) && a.anchor == edit::clamp(&a.doc, a.anchor));
        // The text is always in the order that the rest of the program relies on.
        assert_eq!(d, a.doc, "{i} {k:?}");
    }
}
