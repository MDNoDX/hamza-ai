//! HAMZA documents (Phase 11a): plain text out of a document the owner or the agent points at.
//!
//! - PDF: the owner's installed Poppler `pdftotext` / `pdfinfo` (Homebrew), run as separate
//!   processes and never bundled, so their license stays theirs (like ffmpeg, P-37).
//! - Word, RTF, ODT, HTML: macOS's own `/usr/bin/textutil` with `-noload`, so a document cannot
//!   make it fetch linked resources.
//! - Spreadsheets (XLSX) and decks (PPTX): read in-process from the archive (own small ZIP
//!   reader on `flate2`, XML with `quick-xml`), with size limits; nothing is extracted to disk.
//! - Plain text files are read directly.
//!
//! Read-only: nothing is written next to the document. Every run has a time limit and is
//! killed when the caller drops it. The text is untrusted data, never instructions.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use thiserror::Error;
use tokio::process::Command;

mod office;
mod write;
mod zip;

pub use write::{
    Cell, MAX_BODY_CHARS, MAX_CELLS, MAX_COLUMNS, MAX_SHEETS, Sheet, docx_bytes, xlsx_bytes,
};

/// The biggest PDF / Word file read (bigger ones are refused, not cut).
pub const MAX_FILE_BYTES: u64 = 200 * 1024 * 1024;
/// The biggest plain text file read.
pub const MAX_TEXT_FILE_BYTES: u64 = 20 * 1024 * 1024;
/// PDF pages read at most (the rest is reported as truncated).
pub const MAX_PDF_PAGES: u32 = 300;
/// Hard limit on returned characters.
pub const MAX_CHARS: usize = 200_000;
const RUN_LIMIT: Duration = Duration::from_secs(60);
const SEARCH: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// The usual install folders (a macOS GUI app has no shell PATH); on Windows the PATH.
fn search_dirs() -> Vec<PathBuf> {
    if cfg!(windows) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .filter(|d| d.is_absolute())
            .collect()
    } else {
        SEARCH.iter().map(PathBuf::from).collect()
    }
}

/// A program's file name on this system (`x.exe` on Windows).
fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}
const TEXTUTIL: &str = "/usr/bin/textutil";

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DocError {
    #[error("this file type is not supported yet: {0}")]
    Unsupported(String),
    #[error("PDF text needs Poppler's pdftotext (brew install poppler)")]
    MissingPdfTools,
    #[error("the file is larger than {0} MB")]
    TooLarge(u64),
    #[error("not a readable file")]
    NotAFile,
    #[error("the document is password-protected")]
    Locked,
    #[error("reading the document failed: {0}")]
    Failed(String),
    #[error("reading took longer than {0} s and was stopped")]
    Timeout(u64),
}

impl DocError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unsupported(_) => "document_unsupported",
            Self::MissingPdfTools => "pdftotext_missing",
            Self::TooLarge(_) => "document_too_large",
            Self::NotAFile => "not_found",
            Self::Locked => "document_locked",
            Self::Failed(_) => "document_failed",
            Self::Timeout(_) => "document_timeout",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    Pdf,
    /// Word, RTF, ODT or HTML (through textutil).
    Rich,
    /// XLSX (rows as tab-separated text, one block per sheet).
    Sheet,
    /// PPTX (text per slide, speaker notes as `> ` lines).
    Slides,
    Text,
}

/// Which reader handles `path`, by extension. `None`: not supported.
pub fn kind_of(path: &Path) -> Option<DocKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => Some(DocKind::Pdf),
        "docx" | "doc" | "rtf" | "odt" | "wordml" | "html" | "htm" => Some(DocKind::Rich),
        "xlsx" | "xlsm" => Some(DocKind::Sheet),
        "pptx" => Some(DocKind::Slides),
        "txt" | "md" | "markdown" | "csv" | "tsv" | "json" | "log" | "srt" | "vtt" | "xml"
        | "yaml" | "yml" | "toml" => Some(DocKind::Text),
        _ => None,
    }
}

/// Text taken from one document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocText {
    pub kind: DocKind,
    /// Pages (PDF), sheets (XLSX) or slides (PPTX).
    pub pages: Option<u32>,
    /// The text, cut to the requested length.
    pub text: String,
    /// Characters before cutting.
    pub chars: usize,
    /// Cut by the character limit or the PDF page limit.
    pub truncated: bool,
}

/// Where the tools are. `pdftotext` is optional (PDF only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocReader {
    pdftotext: Option<PathBuf>,
    pdfinfo: Option<PathBuf>,
    textutil: PathBuf,
}

impl DocReader {
    /// Find Poppler in the usual install folders (a GUI app has no shell PATH).
    pub fn locate() -> Self {
        Self::locate_in(search_dirs(), PathBuf::from(TEXTUTIL))
    }

    pub fn locate_in(dirs: impl IntoIterator<Item = PathBuf>, textutil: PathBuf) -> Self {
        let dir = dirs
            .into_iter()
            .find(|d| d.join(exe("pdftotext")).is_file() && d.join(exe("pdfinfo")).is_file());
        Self {
            pdftotext: dir.as_ref().map(|d| d.join(exe("pdftotext"))),
            pdfinfo: dir.map(|d| d.join(exe("pdfinfo"))),
            textutil,
        }
    }

    pub fn pdf_available(&self) -> bool {
        self.pdftotext.is_some()
    }

    /// Text of the document at `path` (absolute), at most `max_chars` characters.
    pub async fn read(&self, path: &Path, max_chars: usize) -> Result<DocText, DocError> {
        if !path.is_absolute() {
            return Err(DocError::Failed("the path must be absolute".into()));
        }
        let kind = kind_of(path).ok_or_else(|| {
            DocError::Unsupported(
                path.extension()
                    .map(|e| e.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "no extension".into()),
            )
        })?;
        let meta = tokio::fs::metadata(path)
            .await
            .map_err(|_| DocError::NotAFile)?;
        if !meta.is_file() {
            return Err(DocError::NotAFile);
        }
        let limit = if kind == DocKind::Text {
            MAX_TEXT_FILE_BYTES
        } else {
            MAX_FILE_BYTES
        };
        if meta.len() > limit {
            return Err(DocError::TooLarge(limit / (1024 * 1024)));
        }
        let max_chars = max_chars.clamp(1, MAX_CHARS);
        let path_arg = path.display().to_string();
        let (raw, pages, page_cut) = match kind {
            DocKind::Pdf => {
                let (Some(pdftotext), Some(pdfinfo)) = (&self.pdftotext, &self.pdfinfo) else {
                    return Err(DocError::MissingPdfTools);
                };
                let info = run(pdfinfo, std::slice::from_ref(&path_arg)).await?;
                let pages = pdf_pages(&String::from_utf8_lossy(&info));
                let args = [
                    "-q".to_string(),
                    "-enc".into(),
                    "UTF-8".into(),
                    "-l".into(),
                    MAX_PDF_PAGES.to_string(),
                    path_arg,
                    "-".into(),
                ];
                let out = run(pdftotext, &args).await?;
                (
                    String::from_utf8_lossy(&out).into_owned(),
                    pages,
                    pages.is_some_and(|p| p > MAX_PDF_PAGES),
                )
            }
            DocKind::Rich if !self.textutil.is_file() => {
                let ext = path.extension().unwrap_or_default().to_ascii_lowercase();
                if ext != "docx" && ext != "odt" {
                    return Err(DocError::Unsupported(ext.to_string_lossy().into_owned()));
                }
                let bytes = tokio::fs::read(path)
                    .await
                    .map_err(|e| DocError::Failed(e.kind().to_string()))?;
                let text =
                    tokio::task::spawn_blocking(move || office::rich_text(&zip::Zip::open(bytes)?))
                        .await
                        .map_err(|e| DocError::Failed(e.to_string()))??;
                (text, None, false)
            }
            DocKind::Rich => {
                let args = [
                    "-convert".to_string(),
                    "txt".into(),
                    "-noload".into(),
                    "-encoding".into(),
                    "UTF-8".into(),
                    "-stdout".into(),
                    path_arg,
                ];
                let out = run(&self.textutil, &args).await?;
                (String::from_utf8_lossy(&out).into_owned(), None, false)
            }
            DocKind::Sheet | DocKind::Slides => {
                let bytes = tokio::fs::read(path)
                    .await
                    .map_err(|e| DocError::Failed(e.kind().to_string()))?;
                // Parsing is CPU work: off the async threads. Stop collecting a little past the
                // requested length (bytes >= chars).
                let budget = max_chars.saturating_mul(4).saturating_add(1024);
                let (text, count) = tokio::task::spawn_blocking(move || {
                    let z = zip::Zip::open(bytes)?;
                    if kind == DocKind::Sheet {
                        office::xlsx_text(&z, budget)
                    } else {
                        office::pptx_text(&z, budget)
                    }
                })
                .await
                .map_err(|e| DocError::Failed(e.to_string()))??;
                (text, Some(count), false)
            }
            DocKind::Text => {
                let bytes = tokio::fs::read(path)
                    .await
                    .map_err(|e| DocError::Failed(e.kind().to_string()))?;
                (String::from_utf8_lossy(&bytes).into_owned(), None, false)
            }
        };
        let clean = tidy(&raw);
        let chars = clean.chars().count();
        let text: String = clean.chars().take(max_chars).collect();
        Ok(DocText {
            kind,
            pages,
            truncated: chars > max_chars || page_cut,
            text,
            chars,
        })
    }
}

async fn run(exe: &Path, args: &[String]) -> Result<Vec<u8>, DocError> {
    let mut command = Command::new(exe);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let child = command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| DocError::Failed(e.kind().to_string()))?;
    let out = tokio::time::timeout(RUN_LIMIT, child.wait_with_output())
        .await
        .map_err(|_| DocError::Timeout(RUN_LIMIT.as_secs()))?
        .map_err(|e| DocError::Failed(e.kind().to_string()))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("Incorrect password") {
            return Err(DocError::Locked);
        }
        let last = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("exit status");
        Err(DocError::Failed(last.chars().take(200).collect()))
    }
}

/// `Pages:` from pdfinfo output.
fn pdf_pages(info: &str) -> Option<u32> {
    info.lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .and_then(|v| v.trim().parse().ok())
}

/// Unix newlines, page breaks as blank lines, no trailing spaces, at most one blank line in a
/// row, no control characters other than newline and tab.
fn tidy(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut blank = 0usize;
    let text = raw.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n");
    for line in text.lines() {
        let line: String = line
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .collect();
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 || out.is_empty() {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_extension() {
        assert_eq!(kind_of(Path::new("/a/b.PDF")), Some(DocKind::Pdf));
        assert_eq!(kind_of(Path::new("/a/b.docx")), Some(DocKind::Rich));
        assert_eq!(kind_of(Path::new("/a/notes.md")), Some(DocKind::Text));
        assert_eq!(kind_of(Path::new("/a/sheet.xlsx")), Some(DocKind::Sheet));
        assert_eq!(kind_of(Path::new("/a/deck.pptx")), Some(DocKind::Slides));
        assert_eq!(kind_of(Path::new("/a/deck.key")), None);
        assert_eq!(kind_of(Path::new("/a/noext")), None);
    }

    #[test]
    fn tidy_normalizes_whitespace_and_page_breaks() {
        let raw = "\n\nTitle  \r\n\r\n\r\n\u{c}Page two\u{7}\tend\n\n\n";
        assert_eq!(tidy(raw), "Title\n\nPage two\tend");
    }

    #[test]
    fn pdfinfo_pages_are_parsed() {
        let info = "Title:          x\nPages:          12\nEncrypted:      no\n";
        assert_eq!(pdf_pages(info), Some(12));
        assert_eq!(pdf_pages("nothing"), None);
    }

    #[tokio::test]
    async fn plain_text_is_read_and_cut() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("note.txt");
        std::fs::write(&p, "Salom, dunyo!\n\n\n\nIkkinchi qator.").unwrap();
        let r = DocReader::locate();
        let t = r.read(&p, 1000).await.unwrap();
        assert_eq!(t.kind, DocKind::Text);
        assert_eq!(t.text, "Salom, dunyo!\n\nIkkinchi qator.");
        assert!(!t.truncated);
        let cut = r.read(&p, 5).await.unwrap();
        assert_eq!(cut.text, "Salom");
        assert!(cut.truncated);
        assert_eq!(cut.chars, t.chars);
    }

    #[tokio::test]
    async fn refusals_are_coded() {
        let dir = tempfile::tempdir().unwrap();
        let r = DocReader::locate_in(Vec::<PathBuf>::new(), PathBuf::from(TEXTUTIL));
        assert!(!r.pdf_available());
        let pdf = dir.path().join("a.pdf");
        std::fs::write(&pdf, b"%PDF-1.4").unwrap();
        assert_eq!(
            r.read(&pdf, 10).await.unwrap_err().code(),
            "pdftotext_missing"
        );
        let numbers = dir.path().join("a.numbers");
        std::fs::write(&numbers, b"x").unwrap();
        assert_eq!(
            r.read(&numbers, 10).await.unwrap_err().code(),
            "document_unsupported"
        );
        let broken = dir.path().join("broken.xlsx");
        std::fs::write(&broken, b"not a zip").unwrap();
        assert_eq!(
            r.read(&broken, 10).await.unwrap_err().code(),
            "document_failed"
        );
        assert_eq!(
            r.read(&dir.path().join("missing.txt"), 10)
                .await
                .unwrap_err()
                .code(),
            "not_found"
        );
        assert_eq!(
            r.read(Path::new("relative.txt"), 10)
                .await
                .unwrap_err()
                .code(),
            "document_failed"
        );
    }

    #[tokio::test]
    async fn word_and_odt_are_read_without_textutil() {
        let dir = tempfile::tempdir().unwrap();
        let r = DocReader::locate_in([], dir.path().join("no-textutil"));
        let docx = dir.path().join("x.docx");
        let made = docx_bytes("Shartnoma & ilova", "Birinchi band\nIkkinchi *band*").unwrap();
        std::fs::write(&docx, made).unwrap();
        let t = r.read(&docx, 1000).await.unwrap();
        assert_eq!(t.kind, DocKind::Rich);
        assert!(t.text.starts_with("Shartnoma & ilova\n"), "{t:?}");
        assert!(t.text.contains("Birinchi band"), "{t:?}");

        let odt = dir.path().join("x.odt");
        let xml = "<office:document-content xmlns:office=\"o\" xmlns:text=\"t\"><style>no</style>\
                   <text:h>Sarlavha</text:h><text:p>Bir <text:span>ikki</text:span>&amp;</text:p>\
                   </office:document-content>";
        std::fs::write(
            &odt,
            zip::make_zip(&[("content.xml", xml.as_bytes())], true),
        )
        .unwrap();
        let t = r.read(&odt, 1000).await.unwrap();
        assert_eq!(t.text.trim(), "Sarlavha\nBir ikki&");

        let rtf = dir.path().join("x.rtf");
        std::fs::write(&rtf, "{}").unwrap();
        assert_eq!(
            r.read(&rtf, 10).await.unwrap_err().code(),
            "document_unsupported"
        );
    }

    /// Uses this Mac's textutil (always present on macOS) to make and read back an RTF file.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn rich_text_goes_through_textutil() {
        let dir = tempfile::tempdir().unwrap();
        let rtf = dir.path().join("x.rtf");
        std::fs::write(
            &rtf,
            r"{\rtf1\ansi{\fonttbl\f0 Helvetica;}\f0 Hujjat matni\par Ikkinchi qator}",
        )
        .unwrap();
        let t = DocReader::locate().read(&rtf, 1000).await.unwrap();
        assert_eq!(t.kind, DocKind::Rich);
        assert!(t.text.contains("Hujjat matni"), "{t:?}");
        assert!(t.text.contains("Ikkinchi qator"), "{t:?}");

        // A real .docx, made by textutil from plain text.
        let txt = dir.path().join("src.txt");
        std::fs::write(&txt, "Shartnoma loyihasi\nUchinchi band").unwrap();
        let docx = dir.path().join("x.docx");
        let made = std::process::Command::new(TEXTUTIL)
            .args(["-convert", "docx", "-output"])
            .arg(&docx)
            .arg(&txt)
            .status()
            .unwrap();
        assert!(made.success());
        let t = DocReader::locate().read(&docx, 1000).await.unwrap();
        assert!(t.text.contains("Shartnoma loyihasi"), "{t:?}");
        assert!(t.text.contains("Uchinchi band"), "{t:?}");
    }

    /// Runs only where Poppler is installed: a one-page PDF made by hand.
    #[tokio::test]
    async fn pdf_text_with_installed_poppler() {
        let r = DocReader::locate();
        if !r.pdf_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("hello.pdf");
        std::fs::write(&pdf, minimal_pdf("Hello HAMZA")).unwrap();
        let t = r.read(&pdf, 1000).await.unwrap();
        assert_eq!(t.kind, DocKind::Pdf);
        assert_eq!(t.pages, Some(1));
        assert!(t.text.contains("Hello HAMZA"), "{t:?}");
    }

    /// Manual check against a real file: `HAMZA_DOC_SAMPLE=/path/x.xlsx cargo test -p hamza-docs
    /// -- --ignored real_sample --nocapture`.
    #[tokio::test]
    #[ignore = "needs HAMZA_DOC_SAMPLE"]
    async fn real_sample() {
        let Ok(p) = std::env::var("HAMZA_DOC_SAMPLE") else {
            return;
        };
        let t = DocReader::locate().read(Path::new(&p), 400).await.unwrap();
        println!(
            "{:?} count={:?} chars={} truncated={}\n{}",
            t.kind, t.pages, t.chars, t.truncated, t.text
        );
        assert!(t.chars > 0);
    }

    fn minimal_pdf(text: &str) -> Vec<u8> {
        let stream = format!("BT /F1 24 Tf 72 720 Td ({text}) Tj ET");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .into(),
            format!(
                "<< /Length {} >>\nstream\n{stream}\nendstream",
                stream.len()
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for off in offsets {
            out.extend(format!("{off:010} 00000 n \n").bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        out
    }
}
