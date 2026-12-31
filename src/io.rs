//! Files: the app's own `.hexawrite`, a zip with `document.json` and the pictures, and those of other programs.

use crate::model::{Document, Picture};
use crate::{docx, edit};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::Arc;
use zip::write::SimpleFileOptions;

pub const EXT: &str = hexa_ui::WRITE.ext;
/// What can be opened, and what can be put into a text.
pub const TEXTS: [&str; 5] = [EXT, "docx", "docm", "txt", "md"];
pub const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
/// Raised when older versions could no longer read the files.
const VERSION: u64 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
struct File<D> {
    app: String,
    version: u64,
    document: D,
}

pub fn extension(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn encode(d: &Document) -> Result<Vec<u8>, String> {
    let run = || -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        z.start_file("document.json", SimpleFileOptions::default())?;
        z.write_all(&serde_json::to_vec(&File { app: "HexaWrite".into(), version: VERSION, document: d })?)?;
        for (id, p) in &d.pictures {
            z.start_file(format!("pictures/{id}"), SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored))?;
            z.write_all(&p.bytes)?;
        }
        Ok(z.finish()?.into_inner())
    };
    run().map_err(|e| format!("The file could not be made: {e}"))
}
pub fn decode(b: &[u8]) -> Result<Document, String> {
    let bad = |_| "This is not a HexaWrite file, or it is damaged.".to_string();
    let mut z = zip::ZipArchive::new(Cursor::new(b)).map_err(|_| bad(()))?;
    let mut text = vec![];
    z.by_name("document.json").map_err(|_| bad(()))?.take(300_000_000).read_to_end(&mut text).map_err(|_| bad(()))?;
    let head: File<serde_json::Value> = serde_json::from_slice(&text).map_err(|_| bad(()))?;
    if head.version > VERSION {
        return Err("This file was made by a newer version of HexaWrite.".into());
    }
    let mut d: Document = serde_json::from_value(head.document).map_err(|e| format!("The file is damaged: {e}"))?;
    let ids: std::collections::BTreeSet<u64> = d.paras.iter().filter_map(|p| p.picture).map(|s| s.id).collect();
    for id in ids {
        let mut b = vec![];
        if z.by_name(&format!("pictures/{id}")).is_ok_and(|f| f.take(300_000_000).read_to_end(&mut b).is_ok())
            && let Ok(p) = Picture::read(b)
        {
            d.pictures.insert(id, Arc::new(p));
        }
    }
    d.check()?;
    Ok(d)
}
/// Opens every kind of text, by the ending of its name.
pub fn open(name: &Path, b: &[u8]) -> Result<Document, String> {
    match extension(name).as_str() {
        "docx" | "docm" => docx::read(b),
        "doc" | "rtf" | "odt" => Err("HexaWrite cannot read this kind of file. Save it as .docx in the program that made it.".into()),
        "txt" | "md" | "log" | "" => {
            let t = match b {
                [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
                [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
                // Old files of Windows.
                _ => std::str::from_utf8(b).map_or_else(|_| b.iter().map(|c| *c as char).collect(), str::to_string),
            };
            let mut d = Document::from_text(&t);
            d.check()?;
            Ok(d)
        }
        _ => decode(b),
    }
}
/// For programs that only know letters.
pub fn text(d: &Document) -> Vec<u8> {
    let t = edit::slice_text(d, Default::default(), edit::end(d)) + "\n" + &d.notes().enumerate().map(|(i, n)| format!("{}[{}] {}\n", if i == 0 { "\n" } else { "" }, i + 1, n.2)).collect::<String>();
    if cfg!(windows) { t.replace('\n', "\r\n").into_bytes() } else { t.into_bytes() }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    let run = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    };
    run().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        match e.kind() {
            std::io::ErrorKind::PermissionDenied => "This file cannot be written. It may be open in another program or read-only.".to_string(),
            _ => format!("The file cannot be written: {e}"),
        }
    })
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_come_back() {
        let d = docx::tests::sample();
        assert_eq!(decode(&encode(&d).unwrap()).unwrap(), d);
        assert_eq!(open(Path::new("a.docx"), &docx::write(&d).unwrap()).unwrap().plain(), d.plain());
        assert_eq!(open(Path::new("a.TXT"), b"a\r\n\xFC").unwrap().plain(), "a\nü");
        for b in [&b"x"[..], &encode(&d).unwrap()[..500]] {
            assert!(decode(b).is_err() && open(Path::new("x.docx"), b).is_err());
        }
        assert!(open(Path::new("a.odt"), b"").is_err());
    }
}
