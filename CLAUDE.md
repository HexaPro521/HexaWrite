# HexaWrite

HexaWrite is a word processor for Windows, Android, Linux and the browser, written in Rust with egui/eframe.
It is one of the Hexa apps, which look and work alike. `README.md` says what it can do.

## Code
- `model.rs`: the text. Paragraphs in one row; cells of tables are paragraphs that know their table, row and column.
  `edit.rs`: all changes, by places (paragraph, character). `layout.rs`: lines, pages, and where a point is.
- `fonts.rs`: twelve files in `assets/fonts` as wide as Arial, Times New Roman and Courier New, cut down to Latin, Greek,
  Cyrillic and signs. `pdf.rs`: PDFs, and small parts that the screen draws in the same way.
- `docx.rs`: Word files. `io.rs`: `.hexawrite` and the choice by ending. `samples.rs`: templates.
- `ui/app.rs`: state and commands. `ui/page.rs`: draws the paper; pointer, keys and phone keyboard. `ui/panels.rs`: menus and bars.
- `desktop.rs` starts it on a computer, `ui/web.rs` with `web/bridge.js` in the browser.

## Checks
- Run `cargo test` before every commit and, after touching `#[cfg]` lines or web code, build the website.
- `tests/ui.rs` uses the real interface off-screen. `pages_look_right` leaves the same text as PDF and Word file in
  `target/tmp`; `draw_a_file` turns another program's PDF of it into pictures to compare.
- Website: `web/build.sh` writes `dist/web`.

## Rules
- Every change of the text goes through `App::change`, or it cannot be undone. `Document::fix` keeps the order that the
  layout relies on: complete tables, and a paragraph after each one.
- Screen and PDF use the same `Layout`. Widths come from the font files, never from egui.
- A Word file is opened as a copy and never written over, because it can hold things that HexaWrite does not know.
- What a Word file can say and HexaWrite can show must survive reading and writing: extend `word_files_come_back`.
- Its files end in `.hexawrite`.
- The look comes from `vendor/hexa-ui`, a copy of the shared `Software\Shared\hexa-ui`. Never edit the copy: change the
  shared one and run `Software\Shared\sync.ps1`. Without that folder, leave the shared look as it is and say so.
- For colours use `hexa_ui::Palette` or this app's own theme constants. Dark is the default and greys stay neutral.
- It must work on phones: below 620 points (`hexa_ui::narrow`) nothing may stick out, everything works by touch, and the
  `phone` test stays green.
- The Android app is its website in a small shell (`Software\Shared\android`); `release.ps1 -For android` makes it.
- Releases and the website are made only with `Software\release.ps1`. Raise the version in `Cargo.toml` first.
- Commit every finished change once its tests pass. Push and publish only when asked.
- The `target` folder holds only build output.
- The code is public, under 0BSD (`LICENSE`): commit no private data, addresses or keys. After changing a library or font, run
  `python -X utf8 Shared/licence/make.py <App>` in the `Software` folder, which renews `THIRD-PARTY.txt`.
- On the web, eframe draws with `glow` (see `Cargo.toml`), not wgpu, whose WebGL drawing stays empty in Safari on the iPhone simulator.
