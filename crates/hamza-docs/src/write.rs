//! New Word (DOCX) and Excel (XLSX) files, built in memory. Output is deterministic (no
//! timestamps inside), so the same input always gives the same bytes.
//!
//! - DOCX from light Markdown: `#`/`##`/`###` headings, `-`/`*` bullets, blank-line separated
//!   paragraphs, `**bold**`.
//! - XLSX: text cells are always stored as text (never formulas, even when they start with
//!   `=`), numbers as numbers, booleans as booleans; the first row can be bold.

use std::io::Write;

use flate2::Crc;
use flate2::write::DeflateEncoder;

use crate::DocError;

/// Most characters accepted for a DOCX body.
pub const MAX_BODY_CHARS: usize = 200_000;
/// Most sheets, and cells across all sheets, accepted for an XLSX workbook.
pub const MAX_SHEETS: usize = 20;
pub const MAX_CELLS: usize = 200_000;
/// Columns per row (Excel's limit is 16 384; more is never useful here).
pub const MAX_COLUMNS: usize = 200;

fn io_err(e: std::io::Error) -> DocError {
    DocError::Failed(format!("cannot build the file: {}", e.kind()))
}

/// In-memory ZIP archive (deflate, no ZIP64: our outputs stay far below 4 GB).
struct ZipWriter {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl ZipWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            central: Vec::new(),
            count: 0,
        }
    }

    fn add(&mut self, name: &str, data: &[u8]) -> Result<(), DocError> {
        let mut crc = Crc::new();
        crc.update(data);
        let mut enc = DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data).map_err(io_err)?;
        let packed = enc.finish().map_err(io_err)?;
        let too_big = || DocError::Failed("the file would be too large".into());
        let size = u32::try_from(data.len()).map_err(|_| too_big())?;
        let csize = u32::try_from(packed.len()).map_err(|_| too_big())?;
        let offset = u32::try_from(self.out.len()).map_err(|_| too_big())?;
        let name_len = u16::try_from(name.len()).map_err(|_| too_big())?;
        self.count = self.count.checked_add(1).ok_or_else(too_big)?;
        // Fixed date 1980-01-01 00:00 keeps the bytes deterministic.
        let (time, date) = (0u16, 0x0021u16);

        let mut local = Vec::with_capacity(30 + name.len());
        local.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes()); // version needed
        local.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
        local.extend_from_slice(&8u16.to_le_bytes()); // deflate
        local.extend_from_slice(&time.to_le_bytes());
        local.extend_from_slice(&date.to_le_bytes());
        local.extend_from_slice(&crc.sum().to_le_bytes());
        local.extend_from_slice(&csize.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&name_len.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // extra
        local.extend_from_slice(name.as_bytes());
        self.out.extend_from_slice(&local);
        self.out.extend_from_slice(&packed);

        let c = &mut self.central;
        c.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        c.extend_from_slice(&20u16.to_le_bytes()); // made by
        c.extend_from_slice(&20u16.to_le_bytes()); // needed
        c.extend_from_slice(&0x0800u16.to_le_bytes());
        c.extend_from_slice(&8u16.to_le_bytes());
        c.extend_from_slice(&time.to_le_bytes());
        c.extend_from_slice(&date.to_le_bytes());
        c.extend_from_slice(&crc.sum().to_le_bytes());
        c.extend_from_slice(&csize.to_le_bytes());
        c.extend_from_slice(&size.to_le_bytes());
        c.extend_from_slice(&name_len.to_le_bytes());
        c.extend_from_slice(&[0u8; 8]); // extra, comment, disk, internal attrs
        c.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        c.extend_from_slice(&offset.to_le_bytes());
        c.extend_from_slice(name.as_bytes());
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<u8>, DocError> {
        let cd_offset = u32::try_from(self.out.len())
            .map_err(|_| DocError::Failed("the file would be too large".into()))?;
        let cd_size = u32::try_from(self.central.len())
            .map_err(|_| DocError::Failed("the file would be too large".into()))?;
        self.out.extend_from_slice(&self.central);
        self.out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        self.out.extend_from_slice(&[0u8; 4]); // disk numbers
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&cd_size.to_le_bytes());
        self.out.extend_from_slice(&cd_offset.to_le_bytes());
        self.out.extend_from_slice(&0u16.to_le_bytes()); // comment
        Ok(self.out)
    }
}

/// Text made safe for XML: escaped, and characters XML 1.0 forbids dropped.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

const XML_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const NS_SS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

fn core_props(title: &str) -> String {
    format!(
        r#"{XML_HEAD}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>HAMZA</dc:creator></cp:coreProperties>"#,
        esc(title)
    )
}

fn package_rels(main: &str) -> String {
    format!(
        r#"{XML_HEAD}<Relationships xmlns="{NS_PKG_REL}"><Relationship Id="rId1" Type="{NS_REL}/officeDocument" Target="{main}"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
    )
}

// ------------------------------------------------------------------------------------------
// DOCX

/// Runs of one paragraph: `**bold**` toggles bold; tabs become Word tabs.
fn runs(text: &str) -> String {
    let mut out = String::new();
    for (i, part) in text.split("**").enumerate() {
        if part.is_empty() {
            continue;
        }
        let props = if i % 2 == 1 {
            "<w:rPr><w:b/></w:rPr>"
        } else {
            ""
        };
        for (j, piece) in part.split('\t').enumerate() {
            if j > 0 {
                out.push_str(&format!("<w:r>{props}<w:tab/></w:r>"));
            }
            if !piece.is_empty() {
                out.push_str(&format!(
                    r#"<w:r>{props}<w:t xml:space="preserve">{}</w:t></w:r>"#,
                    esc(piece)
                ));
            }
        }
    }
    out
}

fn paragraph(style: Option<&str>, text: &str) -> String {
    let props = style
        .map(|s| format!(r#"<w:pPr><w:pStyle w:val="{s}"/></w:pPr>"#))
        .unwrap_or_default();
    format!("<w:p>{props}{}</w:p>", runs(text))
}

const DOCX_STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri" w:eastAsia="Calibri"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="240"/></w:pPr><w:rPr><w:b/><w:sz w:val="48"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="36"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="30"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="60"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="ListBullet"><w:name w:val="List Bullet"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/><w:ind w:left="720" w:hanging="360"/></w:pPr></w:style>"#;

/// A Word document: `title` as the Title paragraph (and document title), then `body` in light
/// Markdown.
pub fn docx_bytes(title: &str, body: &str) -> Result<Vec<u8>, DocError> {
    if body.chars().count() > MAX_BODY_CHARS {
        return Err(DocError::Failed(format!(
            "the text is longer than {MAX_BODY_CHARS} characters"
        )));
    }
    let title = title.replace(['\r', '\n'], " ");
    let title = title.trim();
    let mut xml = String::new();
    if !title.is_empty() {
        xml.push_str(&paragraph(Some("Title"), title));
    }
    let mut para: Vec<&str> = Vec::new();
    let flush = |para: &mut Vec<&str>, xml: &mut String| {
        if !para.is_empty() {
            xml.push_str(&paragraph(None, &para.join(" ")));
            para.clear();
        }
    };
    for line in body.lines() {
        let t = line.trim();
        let heading = [
            ("### ", "Heading3"),
            ("## ", "Heading2"),
            ("# ", "Heading1"),
        ]
        .into_iter()
        .find_map(|(p, s)| t.strip_prefix(p).map(|rest| (s, rest)));
        if t.is_empty() {
            flush(&mut para, &mut xml);
        } else if let Some((style, rest)) = heading {
            flush(&mut para, &mut xml);
            xml.push_str(&paragraph(Some(style), rest.trim()));
        } else if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            flush(&mut para, &mut xml);
            xml.push_str(&paragraph(
                Some("ListBullet"),
                &format!("•\t{}", item.trim()),
            ));
        } else {
            para.push(t);
        }
    }
    flush(&mut para, &mut xml);
    if xml.is_empty() {
        xml.push_str("<w:p/>");
    }

    let mut z = ZipWriter::new();
    z.add(
        "[Content_Types].xml",
        format!(
            r#"{XML_HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#
        )
        .as_bytes(),
    )?;
    z.add("_rels/.rels", package_rels("word/document.xml").as_bytes())?;
    z.add("docProps/core.xml", core_props(title).as_bytes())?;
    z.add(
        "word/_rels/document.xml.rels",
        format!(
            r#"{XML_HEAD}<Relationships xmlns="{NS_PKG_REL}"><Relationship Id="rId1" Type="{NS_REL}/styles" Target="styles.xml"/></Relationships>"#
        )
        .as_bytes(),
    )?;
    z.add(
        "word/styles.xml",
        format!(r#"{XML_HEAD}<w:styles xmlns:w="{NS_W}">{DOCX_STYLES}</w:styles>"#).as_bytes(),
    )?;
    z.add(
        "word/document.xml",
        format!(
            r#"{XML_HEAD}<w:document xmlns:w="{NS_W}" xmlns:r="{NS_REL}"><w:body>{xml}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
        )
        .as_bytes(),
    )?;
    z.finish()
}

// ------------------------------------------------------------------------------------------
// XLSX

/// One spreadsheet cell.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Bool(bool),
}

/// One sheet: its name and rows of cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
}

/// Zero-based column → letters (`0` → `A`, `26` → `AA`).
fn column_name(mut n: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s.reverse();
    String::from_utf8_lossy(&s).into_owned()
}

/// Sheet names Excel accepts: no `[]:*?/\`, no leading/trailing `'`, ≤ 31 chars, unique
/// (case-insensitive).
fn sheet_names(sheets: &[Sheet]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (i, s) in sheets.iter().enumerate() {
        let clean: String = s
            .name
            .chars()
            .map(|c| {
                if "[]:*?/\\".contains(c) || c.is_control() {
                    '-'
                } else {
                    c
                }
            })
            .collect();
        let clean = clean.trim().trim_matches('\'').trim().to_string();
        let base: String = if clean.is_empty() {
            format!("Sheet{}", i + 1)
        } else {
            clean.chars().take(31).collect()
        };
        let mut name = base.clone();
        let mut n = 2;
        while out.iter().any(|o| o.to_lowercase() == name.to_lowercase()) {
            let suffix = format!(" ({n})");
            let keep = 31usize.saturating_sub(suffix.chars().count());
            name = format!("{}{suffix}", base.chars().take(keep).collect::<String>());
            n += 1;
        }
        out.push(name);
    }
    out
}

const XLSX_STYLES: &str = r#"<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>"#;

fn sheet_xml(sheet: &Sheet, bold_first_row: bool) -> String {
    let mut x = String::new();
    for (r, row) in sheet.rows.iter().enumerate() {
        let style = if bold_first_row && r == 0 {
            r#" s="1""#
        } else {
            ""
        };
        let mut cells = String::new();
        for (c, cell) in row.iter().take(MAX_COLUMNS).enumerate() {
            let at = format!("{}{}", column_name(c), r + 1);
            match cell {
                Cell::Empty => {}
                Cell::Text(t) => cells.push_str(&format!(
                    r#"<c r="{at}"{style} t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                    esc(t)
                )),
                Cell::Number(n) if n.is_finite() => {
                    cells.push_str(&format!(r#"<c r="{at}"{style}><v>{n}</v></c>"#))
                }
                Cell::Number(_) => {}
                Cell::Bool(b) => cells.push_str(&format!(
                    r#"<c r="{at}"{style} t="b"><v>{}</v></c>"#,
                    u8::from(*b)
                )),
            }
        }
        if !cells.is_empty() {
            x.push_str(&format!(r#"<row r="{}">{cells}</row>"#, r + 1));
        }
    }
    format!(r#"{XML_HEAD}<worksheet xmlns="{NS_SS}"><sheetData>{x}</sheetData></worksheet>"#)
}

/// An Excel workbook with the given sheets, in order.
pub fn xlsx_bytes(
    title: &str,
    sheets: &[Sheet],
    bold_first_row: bool,
) -> Result<Vec<u8>, DocError> {
    if sheets.is_empty() || sheets.len() > MAX_SHEETS {
        return Err(DocError::Failed(format!(
            "a workbook needs 1 to {MAX_SHEETS} sheets"
        )));
    }
    let cells: usize = sheets
        .iter()
        .flat_map(|s| &s.rows)
        .map(|r| r.len().min(MAX_COLUMNS))
        .sum();
    if cells > MAX_CELLS {
        return Err(DocError::Failed(format!(
            "a workbook takes at most {MAX_CELLS} cells"
        )));
    }
    let names = sheet_names(sheets);
    let mut types = String::new();
    let mut entries = String::new();
    let mut rels = String::new();
    for (i, name) in names.iter().enumerate() {
        let n = i + 1;
        types.push_str(&format!(
            r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        ));
        entries.push_str(&format!(
            r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
            esc(name)
        ));
        rels.push_str(&format!(
            r#"<Relationship Id="rId{n}" Type="{NS_REL}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
        ));
    }
    let styles_id = names.len() + 1;
    let mut z = ZipWriter::new();
    z.add(
        "[Content_Types].xml",
        format!(
            r#"{XML_HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>{types}</Types>"#
        )
        .as_bytes(),
    )?;
    z.add("_rels/.rels", package_rels("xl/workbook.xml").as_bytes())?;
    z.add("docProps/core.xml", core_props(title.trim()).as_bytes())?;
    z.add(
        "xl/workbook.xml",
        format!(
            r#"{XML_HEAD}<workbook xmlns="{NS_SS}" xmlns:r="{NS_REL}"><sheets>{entries}</sheets></workbook>"#
        )
        .as_bytes(),
    )?;
    z.add(
        "xl/_rels/workbook.xml.rels",
        format!(
            r#"{XML_HEAD}<Relationships xmlns="{NS_PKG_REL}">{rels}<Relationship Id="rId{styles_id}" Type="{NS_REL}/styles" Target="styles.xml"/></Relationships>"#
        )
        .as_bytes(),
    )?;
    z.add(
        "xl/styles.xml",
        format!(r#"{XML_HEAD}<styleSheet xmlns="{NS_SS}">{XLSX_STYLES}</styleSheet>"#).as_bytes(),
    )?;
    for (i, sheet) in sheets.iter().enumerate() {
        z.add(
            &format!("xl/worksheets/sheet{}.xml", i + 1),
            sheet_xml(sheet, bold_first_row).as_bytes(),
        )?;
    }
    z.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::office::xlsx_text;
    use crate::zip::Zip;

    #[test]
    fn columns_and_sheet_names() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(column_name(702), "AAA");
        let s = |n: &str| Sheet {
            name: n.into(),
            rows: vec![],
        };
        assert_eq!(
            sheet_names(&[
                s("Byudjet"),
                s("byudjet"),
                s("a/b:c"),
                s(""),
                s(&"x".repeat(40))
            ]),
            vec![
                "Byudjet".to_string(),
                "byudjet (2)".into(),
                "a-b-c".into(),
                "Sheet4".into(),
                "x".repeat(31)
            ]
        );
    }

    #[test]
    fn workbook_round_trips_through_the_reader_and_keeps_formulas_as_text() {
        let sheets = vec![
            Sheet {
                name: "Xarajatlar".into(),
                rows: vec![
                    vec![Cell::Text("Oy".into()), Cell::Text("Summa".into())],
                    vec![Cell::Text("Yanvar".into()), Cell::Number(1250.5)],
                    vec![Cell::Empty, Cell::Text("=SUM(B2)".into()), Cell::Bool(true)],
                    vec![Cell::Text("R&D <x>\u{1}".into()), Cell::Number(f64::NAN)],
                ],
            },
            Sheet {
                name: "Izoh".into(),
                rows: vec![vec![Cell::Text("Salom".into())]],
            },
        ];
        let bytes = xlsx_bytes("Byudjet", &sheets, true).unwrap();
        assert_eq!(bytes, xlsx_bytes("Byudjet", &sheets, true).unwrap());
        let z = Zip::open(bytes).unwrap();
        let (text, n) = xlsx_text(&z, 100_000).unwrap();
        assert_eq!(n, 2);
        assert_eq!(
            text,
            "# Xarajatlar\nOy\tSumma\nYanvar\t1250.5\n\t=SUM(B2)\tTRUE\nR&D <x>\n\n# Izoh\nSalom\n"
        );
        let sheet =
            String::from_utf8(z.read("xl/worksheets/sheet1.xml").unwrap().unwrap()).unwrap();
        assert!(!sheet.contains("<f>"), "text must never become a formula");
        assert!(sheet.contains(r#"<c r="A1" s="1" t="inlineStr">"#));
    }

    #[test]
    fn workbook_limits() {
        assert!(xlsx_bytes("x", &[], false).is_err());
        let big = Sheet {
            name: "a".into(),
            rows: vec![vec![Cell::Number(1.0); 100]; 2_001],
        };
        assert!(
            xlsx_bytes("x", &[big], false)
                .unwrap_err()
                .to_string()
                .contains("200000 cells")
        );
    }

    #[test]
    fn document_parts_and_markdown() {
        let bytes = docx_bytes(
            "Reja\n2027",
            "# Kirish\nBirinchi qator\ndavomi **muhim** gap.\n\n- bir\n* ikki\n\n## Xulosa\nTamom & <ok>",
        )
        .unwrap();
        let z = Zip::open(bytes).unwrap();
        let doc = String::from_utf8(z.read("word/document.xml").unwrap().unwrap()).unwrap();
        assert!(doc.contains(
            r#"<w:pStyle w:val="Title"/></w:pPr><w:r><w:t xml:space="preserve">Reja 2027</w:t>"#
        ));
        assert!(doc.contains(
            r#"<w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t xml:space="preserve">Kirish</w:t>"#
        ));
        assert!(doc.contains("Birinchi qator davomi </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">muhim</w:t>"));
        assert_eq!(doc.matches(r#"w:val="ListBullet""#).count(), 2);
        assert!(doc.contains("Tamom &amp; &lt;ok&gt;"));
        assert!(z.read("word/styles.xml").unwrap().is_some());
        assert!(docx_bytes("x", &"a".repeat(MAX_BODY_CHARS + 1)).is_err());
    }

    /// Writes sample files for outside checks: `HAMZA_WRITE_SAMPLES=/dir cargo test -p
    /// hamza-docs -- --ignored write_samples`.
    #[test]
    #[ignore = "needs HAMZA_WRITE_SAMPLES"]
    fn write_samples() {
        let Ok(dir) = std::env::var("HAMZA_WRITE_SAMPLES") else {
            return;
        };
        let dir = std::path::Path::new(&dir);
        std::fs::write(
            dir.join("sample.docx"),
            docx_bytes(
                "Oylik hisobot",
                "# Kirish\nBu **muhim** hisobot.\n\n- birinchi\n- ikkinchi\n\n## Xulosa\nTamom.",
            )
            .unwrap(),
        )
        .unwrap();
        let sheets = vec![Sheet {
            name: "Byudjet".into(),
            rows: vec![
                vec![Cell::Text("Oy".into()), Cell::Text("Summa".into())],
                vec![Cell::Text("Yanvar".into()), Cell::Number(100.0)],
                vec![Cell::Text("=1+1".into()), Cell::Bool(false)],
            ],
        }];
        std::fs::write(
            dir.join("sample.xlsx"),
            xlsx_bytes("Byudjet", &sheets, true).unwrap(),
        )
        .unwrap();
    }
}
