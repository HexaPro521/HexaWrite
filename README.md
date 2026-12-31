# HexaWrite

A word processor for Windows, Linux, Android and the browser, written in Rust: letters, reports and everything else made of text.

    cargo build --release          # target/release/hexawrite
    hexawrite letter.hexawrite

## What it does

- **Text**: title, headings, quotes and code; fonts, sizes, colours, marker, raised and lowered letters; left, centred,
  right and justified; lists with points and numbers in several levels.
- **Pages**: exactly as they will be printed, in A4, Letter and other sizes, with text and numbers above and below.
  On a phone the text is one column as wide as the screen.
- **Pictures, tables, links**: change a picture or a column by dragging. Tab walks through a table and adds rows.
- **Contents**: the headings on the left lead to their place, and become the chapters of a PDF. **Insert > Contents** makes a
  list of them with the numbers of their pages, which is renewed when you export.
- **Footnotes**: **Insert > Footnote** or Ctrl+Alt+F. They count themselves and stand at the bottom of their page. Click the number
  or the text to change one. They are kept in Word files; endnotes from there become footnotes.
- **Find and replace**, count of words, four templates, dark paper for the evening.
- **Files**: its own `.hexawrite`. Opens Word files (`.docx`) and plain text; makes Word files, PDFs, web pages and plain text.
- **View > Words used often** counts words and leads to them in the text.
  Undo for 300 steps; unsaved work is stored every 15 seconds and offered after a crash.

Press F1 for the mouse and keys. Files never leave the computer.

## Limits

- Word files are opened as a copy. Comments, text boxes, drawings, columns and tracked changes are left out;
  all pages get the size and edges of the last part. Old `.doc` files cannot be read.
- It has three fonts, as wide as Arial, Times New Roman and Courier New. Others keep their name in the file and are shown
  with one of these. Their letters are Latin, Greek and Cyrillic. The screen borrows others from the system, but they are
  missing in a PDF, and HexaWrite says so.
- Arabic, Hebrew and other scripts from right to left are not laid out correctly.
- No spelling check or comments yet. The text of a footnote has one look, and is not found by the search.

## Tests

    cargo test

## Licence

0BSD, see `LICENSE`: use, change, share and sell it freely. The fonts Arimo, Tinos and Cousine are under the Apache
License 2.0 (`assets/fonts`). `THIRD-PARTY.txt` lists the libraries.
