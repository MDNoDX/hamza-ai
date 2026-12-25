//! Text from Office Open XML spreadsheets (XLSX) and decks (PPTX), read straight from the
//! archive parts. Formulas are not evaluated: a cell shows the value Excel saved, or `=formula`
//! when no value was saved. Dates are shown as Excel's serial numbers (styles are not read).

use std::collections::HashMap;

use quick_xml::XmlVersion;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::reader::Reader;

use crate::DocError;
use crate::zip::Zip;

/// Columns kept per spreadsheet row.
const MAX_COLUMNS: usize = 200;

fn xml_err(_: quick_xml::Error) -> DocError {
    DocError::Failed("the file's XML is damaged".into())
}

/// The text an entity reference stands for (`&amp;`, `&#x41;`, ...).
fn entity(r: &BytesRef<'_>) -> String {
    if let Ok(Some(c)) = r.resolve_char_ref() {
        return c.to_string();
    }
    match r.as_ref() {
        "lt" => "<",
        "gt" => ">",
        "amp" => "&",
        "apos" => "'",
        "quot" => "\"",
        _ => "",
    }
    .to_string()
}

fn attr(e: &BytesStart<'_>, key: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == key)
        .and_then(|a| a.normalized_value(XmlVersion::Implicit1_0).ok())
        .map(|v| v.into_owned())
}

fn local(e: &BytesStart<'_>) -> String {
    e.local_name().as_ref().to_string()
}

fn part(zip: &Zip, name: &str) -> Result<Option<String>, DocError> {
    Ok(zip
        .read(name)?
        .map(|b| String::from_utf8_lossy(&b).into_owned()))
}

/// `target` of a relationship, resolved against the folder of the part that points to it.
fn resolve(base_dir: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = base_dir.split('/').filter(|p| !p.is_empty()).collect();
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// Relationship id → target (resolved) from a `_rels/*.rels` part.
fn relationships(
    zip: &Zip,
    rels: &str,
    base_dir: &str,
) -> Result<Vec<(String, String, String)>, DocError> {
    let Some(xml) = part(zip, rels)? else {
        return Ok(Vec::new());
    };
    let mut reader = Reader::from_str(&xml);
    let mut out = Vec::new();
    loop {
        match reader.read_event().map_err(xml_err)? {
            Event::Start(e) | Event::Empty(e) if local(&e) == "Relationship" => {
                if let (Some(id), Some(target)) = (attr(&e, "Id"), attr(&e, "Target")) {
                    let kind = attr(&e, "Type").unwrap_or_default();
                    out.push((id, resolve(base_dir, &target), kind));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// Zero-based column of a cell reference like `AB12`.
fn column(cell_ref: &str) -> Option<usize> {
    let letters: Vec<u8> = cell_ref
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .collect();
    if letters.is_empty() {
        return None;
    }
    let mut n = 0usize;
    for b in letters {
        n = n
            .checked_mul(26)?
            .checked_add(usize::from(b.to_ascii_uppercase() - b'A') + 1)?;
    }
    Some(n - 1)
}

fn shared_strings(zip: &Zip) -> Result<Vec<String>, DocError> {
    let Some(xml) = part(zip, "xl/sharedStrings.xml")? else {
        return Ok(Vec::new());
    };
    let mut reader = Reader::from_str(&xml);
    let (mut out, mut cur) = (Vec::new(), String::new());
    let (mut in_t, mut phonetic) = (false, false);
    loop {
        match reader.read_event().map_err(xml_err)? {
            Event::Start(e) => match local(&e).as_str() {
                "si" => cur.clear(),
                "t" => in_t = true,
                "rPh" => phonetic = true,
                _ => {}
            },
            Event::Empty(e) if local(&e) == "si" => out.push(String::new()),
            Event::End(e) => match e.local_name().as_ref() {
                "si" => out.push(std::mem::take(&mut cur)),
                "t" => in_t = false,
                "rPh" => phonetic = false,
                _ => {}
            },
            Event::Text(t) if in_t && !phonetic => {
                cur.push_str(&t.xml_content(XmlVersion::Implicit1_0))
            }
            Event::GeneralRef(r) if in_t && !phonetic => cur.push_str(&entity(&r)),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// One worksheet as tab-separated rows (empty rows skipped). Stops adding rows past `budget`.
fn sheet_rows(
    xml: &str,
    shared: &[String],
    out: &mut String,
    budget: usize,
) -> Result<(), DocError> {
    let mut reader = Reader::from_str(xml);
    let mut row: Vec<String> = Vec::new();
    let (mut kind, mut col) = (String::new(), 0usize);
    let (mut value, mut formula, mut inline) = (String::new(), String::new(), String::new());
    #[derive(PartialEq)]
    enum In {
        None,
        V,
        F,
        T,
    }
    let mut inside = In::None;
    loop {
        match reader.read_event().map_err(xml_err)? {
            Event::Start(e) => match local(&e).as_str() {
                "row" => row.clear(),
                "c" => {
                    kind = attr(&e, "t").unwrap_or_default();
                    col = attr(&e, "r").and_then(|r| column(&r)).unwrap_or(row.len());
                    value.clear();
                    formula.clear();
                    inline.clear();
                }
                "v" => inside = In::V,
                "f" => inside = In::F,
                "t" => inside = In::T,
                _ => {}
            },
            Event::Empty(e) if local(&e) == "c" => {
                // A styled empty cell: nothing to show.
            }
            Event::Text(t) => {
                let s = t.xml_content(XmlVersion::Implicit1_0);
                match inside {
                    In::V => value.push_str(&s),
                    In::F => formula.push_str(&s),
                    In::T => inline.push_str(&s),
                    In::None => {}
                }
            }
            Event::GeneralRef(r) => {
                let s = entity(&r);
                match inside {
                    In::V => value.push_str(&s),
                    In::F => formula.push_str(&s),
                    In::T => inline.push_str(&s),
                    In::None => {}
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                "v" | "f" | "t" => inside = In::None,
                "c" => {
                    let shown = match kind.as_str() {
                        "s" => value
                            .trim()
                            .parse::<usize>()
                            .ok()
                            .and_then(|i| shared.get(i).cloned())
                            .unwrap_or_default(),
                        "b" => match value.trim() {
                            "1" => "TRUE".into(),
                            "0" => "FALSE".into(),
                            v => v.into(),
                        },
                        "inlineStr" => inline.clone(),
                        _ => value.clone(),
                    };
                    let shown = if shown.is_empty() && !formula.is_empty() {
                        format!("={formula}")
                    } else {
                        shown
                    };
                    if col < MAX_COLUMNS && !shown.is_empty() {
                        if row.len() <= col {
                            row.resize(col + 1, String::new());
                        }
                        // Tabs and newlines inside a cell would break the row layout.
                        row[col] = shown.replace(['\t', '\n', '\r'], " ");
                    }
                }
                "row" if row.iter().any(|c| !c.is_empty()) => {
                    out.push_str(&row.join("\t"));
                    out.push('\n');
                    if out.len() > budget {
                        return Ok(());
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(())
}

/// Text of every sheet, in workbook order, each under `# <sheet name>`. Returns the text and
/// the number of sheets.
pub fn xlsx_text(zip: &Zip, budget: usize) -> Result<(String, u32), DocError> {
    let shared = shared_strings(zip)?;
    let rels = relationships(zip, "xl/_rels/workbook.xml.rels", "xl")?;
    let mut sheets: Vec<(String, String)> = Vec::new();
    if let Some(xml) = part(zip, "xl/workbook.xml")? {
        let mut reader = Reader::from_str(&xml);
        loop {
            match reader.read_event().map_err(xml_err)? {
                Event::Start(e) | Event::Empty(e) if local(&e) == "sheet" => {
                    let name = attr(&e, "name").unwrap_or_default();
                    if let Some(target) = attr(&e, "r:id")
                        .and_then(|id| rels.iter().find(|(i, _, _)| *i == id))
                        .map(|(_, t, _)| t.clone())
                    {
                        sheets.push((name, target));
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    if sheets.is_empty() {
        // No workbook index: every worksheet part, in number order.
        let mut parts: Vec<(u32, String)> = zip
            .names()
            .filter_map(|n| {
                let num = n
                    .strip_prefix("xl/worksheets/sheet")?
                    .strip_suffix(".xml")?;
                Some((num.parse().ok()?, n.to_string()))
            })
            .collect();
        parts.sort();
        sheets = parts
            .into_iter()
            .map(|(i, p)| (format!("Sheet{i}"), p))
            .collect();
    }
    if sheets.is_empty() {
        return Err(DocError::Failed(
            "not a valid Office file (no sheets)".into(),
        ));
    }
    let mut out = String::new();
    for (name, path) in &sheets {
        if out.len() > budget {
            break;
        }
        let Some(xml) = part(zip, path)? else {
            continue;
        };
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("# {name}\n"));
        sheet_rows(&xml, &shared, &mut out, budget)?;
    }
    Ok((out, u32::try_from(sheets.len()).unwrap_or(u32::MAX)))
}

/// Paragraph text of one slide or notes part; slide-number fields are skipped.
fn drawing_text(xml: &str) -> Result<String, DocError> {
    let mut reader = Reader::from_str(xml);
    let (mut out, mut para) = (String::new(), String::new());
    let (mut in_t, mut field) = (false, 0usize);
    loop {
        match reader.read_event().map_err(xml_err)? {
            Event::Start(e) => match local(&e).as_str() {
                "t" => in_t = true,
                "fld" => field += 1,
                _ => {}
            },
            Event::Empty(e) if local(&e) == "br" => para.push('\n'),
            Event::End(e) => match e.local_name().as_ref() {
                "t" => in_t = false,
                "fld" => field = field.saturating_sub(1),
                "p" => {
                    let line = para.trim();
                    if !line.is_empty() {
                        out.push_str(line);
                        out.push('\n');
                    }
                    para.clear();
                }
                _ => {}
            },
            Event::Text(t) if in_t && field == 0 => {
                para.push_str(&t.xml_content(XmlVersion::Implicit1_0));
            }
            Event::GeneralRef(r) if in_t && field == 0 => para.push_str(&entity(&r)),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// Paragraphs of a Word document (`word/document.xml`, where text is in `t`) or an OpenDocument
/// text (`content.xml`, where text is anywhere in a `p` or `h`). For systems without textutil.
pub fn rich_text(zip: &Zip) -> Result<String, DocError> {
    let (xml, word) = match part(zip, "word/document.xml")? {
        Some(x) => (x, true),
        None => (
            part(zip, "content.xml")?
                .ok_or_else(|| DocError::Failed("the document has no text part".into()))?,
            false,
        ),
    };
    let mut reader = Reader::from_str(&xml);
    let mut out = String::new();
    let (mut run, mut para) = (0usize, 0usize);
    loop {
        match reader.read_event().map_err(xml_err)? {
            Event::Start(e) => match local(&e).as_str() {
                "t" => run += 1,
                "p" | "h" => para += 1,
                _ => {}
            },
            Event::Empty(e) => match local(&e).as_str() {
                "br" | "cr" | "line-break" | "p" | "h" => out.push('\n'),
                "tab" if para > 0 => out.push('\t'),
                "s" if para > 0 => out.push(' '),
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "t" => run = run.saturating_sub(1),
                "p" | "h" => {
                    para = para.saturating_sub(1);
                    out.push('\n');
                }
                _ => {}
            },
            Event::Text(t) if para > 0 && (run > 0 || !word) => {
                out.push_str(&t.xml_content(XmlVersion::Implicit1_0));
            }
            Event::GeneralRef(r) if para > 0 && (run > 0 || !word) => out.push_str(&entity(&r)),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// Text of every slide in deck order, each under `# <number>`, with speaker notes as `> `
/// lines. Returns the text and the number of slides.
pub fn pptx_text(zip: &Zip, budget: usize) -> Result<(String, u32), DocError> {
    let rels = relationships(zip, "ppt/_rels/presentation.xml.rels", "ppt")?;
    let mut slides: Vec<String> = Vec::new();
    if let Some(xml) = part(zip, "ppt/presentation.xml")? {
        let mut reader = Reader::from_str(&xml);
        loop {
            match reader.read_event().map_err(xml_err)? {
                Event::Start(e) | Event::Empty(e) if local(&e) == "sldId" => {
                    if let Some(t) = attr(&e, "r:id")
                        .and_then(|id| rels.iter().find(|(i, _, _)| *i == id))
                        .map(|(_, t, _)| t.clone())
                    {
                        slides.push(t);
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    if slides.is_empty() {
        let mut parts: Vec<(u32, String)> = zip
            .names()
            .filter_map(|n| {
                let num = n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?;
                Some((num.parse().ok()?, n.to_string()))
            })
            .collect();
        parts.sort();
        slides = parts.into_iter().map(|(_, p)| p).collect();
    }
    if slides.is_empty() {
        return Err(DocError::Failed(
            "not a valid Office file (no slides)".into(),
        ));
    }
    let notes_of: HashMap<&str, String> = slides
        .iter()
        .filter_map(|s| {
            let (dir, file) = s.rsplit_once('/')?;
            let rels = relationships(zip, &format!("{dir}/_rels/{file}.rels"), dir).ok()?;
            let notes = rels
                .into_iter()
                .find(|(_, _, kind)| kind.ends_with("/notesSlide"))?;
            Some((s.as_str(), notes.1))
        })
        .collect();
    let mut out = String::new();
    for (i, slide) in slides.iter().enumerate() {
        if out.len() > budget {
            break;
        }
        let Some(xml) = part(zip, slide)? else {
            continue;
        };
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("# {}\n", i + 1));
        out.push_str(&drawing_text(&xml)?);
        if let Some(notes) = notes_of.get(slide.as_str())
            && let Some(xml) = part(zip, notes)?
        {
            for line in drawing_text(&xml)?.lines() {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    Ok((out, u32::try_from(slides.len()).unwrap_or(u32::MAX)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip::make_zip;

    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

    fn xlsx() -> Zip {
        let workbook = format!(
            r#"<workbook xmlns:r="{REL}"><sheets>
                <sheet name="Xarajatlar" sheetId="1" r:id="rId2"/>
                <sheet name="R&amp;D" sheetId="2" r:id="rId1"/>
            </sheets></workbook>"#
        );
        let rels = r#"<Relationships>
            <Relationship Id="rId1" Type="x/worksheet" Target="worksheets/sheet2.xml"/>
            <Relationship Id="rId2" Type="x/worksheet" Target="/xl/worksheets/sheet1.xml"/>
        </Relationships>"#;
        let shared = r#"<sst><si><t>Oy</t></si><si><r><t>Jami </t></r><r><t>&amp; soliq</t></r>
            <rPh><t>ignored</t></rPh></si><si/></sst>"#;
        let sheet1 = r#"<worksheet><sheetData>
            <row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>1</v></c></row>
            <row r="2"><c r="A2" t="inlineStr"><is><t>Yanvar</t></is></c><c r="B2"><v>1250.5</v></c>
              <c r="C2"><f>B2*1.12</f></c><c r="D2" t="b"><v>1</v></c></row>
            <row r="3"><c r="A3" s="1"/></row>
        </sheetData></worksheet>"#;
        let sheet2 = r#"<worksheet><sheetData><row r="1"><c r="B1" t="str"><v>a&lt;b</v></c></row>
            </sheetData></worksheet>"#;
        Zip::open(make_zip(
            &[
                ("xl/workbook.xml", workbook.as_bytes()),
                ("xl/_rels/workbook.xml.rels", rels.as_bytes()),
                ("xl/sharedStrings.xml", shared.as_bytes()),
                ("xl/worksheets/sheet1.xml", sheet1.as_bytes()),
                ("xl/worksheets/sheet2.xml", sheet2.as_bytes()),
            ],
            true,
        ))
        .unwrap()
    }

    #[test]
    fn spreadsheet_rows_follow_the_workbook_order_and_cell_types() {
        let (text, sheets) = xlsx_text(&xlsx(), 100_000).unwrap();
        assert_eq!(sheets, 2);
        assert_eq!(
            text,
            "# Xarajatlar\nOy\t\tJami & soliq\nYanvar\t1250.5\t=B2*1.12\tTRUE\n\n# R&D\n\ta<b\n"
        );
    }

    #[test]
    fn columns_from_cell_references() {
        assert_eq!(column("A1"), Some(0));
        assert_eq!(column("Z9"), Some(25));
        assert_eq!(column("AA10"), Some(26));
        assert_eq!(column("12"), None);
    }

    #[test]
    fn relative_targets_resolve() {
        assert_eq!(
            resolve("ppt/slides", "../notesSlides/n1.xml"),
            "ppt/notesSlides/n1.xml"
        );
        assert_eq!(resolve("xl", "/xl/worksheets/s.xml"), "xl/worksheets/s.xml");
        assert_eq!(resolve("xl", "worksheets/s.xml"), "xl/worksheets/s.xml");
    }

    #[test]
    fn deck_text_in_presentation_order_with_notes() {
        let pres = format!(
            r#"<p:presentation xmlns:p="p" xmlns:r="{REL}"><p:sldIdLst>
                <p:sldId id="256" r:id="rId8"/><p:sldId id="257" r:id="rId7"/>
            </p:sldIdLst></p:presentation>"#
        );
        let rels = r#"<Relationships>
            <Relationship Id="rId7" Type="x/slide" Target="slides/slide1.xml"/>
            <Relationship Id="rId8" Type="x/slide" Target="slides/slide2.xml"/>
        </Relationships>"#;
        let slide = |body: &str| {
            format!(
                r#"<p:sld xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree><p:sp><p:txBody>{body}</p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#
            )
        };
        let s2 = slide(
            r#"<a:p><a:r><a:t>Reja</a:t></a:r></a:p><a:p><a:r><a:t>1-qadam</a:t></a:r><a:br/><a:r><a:t>2-qadam &amp; 3</a:t></a:r></a:p>"#,
        );
        let s1 = slide(r#"<a:p><a:r><a:t>Xulosa</a:t></a:r></a:p><a:p/>"#);
        let s2_rels = r#"<Relationships><Relationship Id="rId2" Type="http://x/relationships/notesSlide" Target="../notesSlides/notesSlide1.xml"/></Relationships>"#;
        let notes = r#"<p:notes xmlns:p="p" xmlns:a="a"><a:p><a:r><a:t>Sekin gapir</a:t></a:r></a:p>
            <a:p><a:fld type="slidenum"><a:t>1</a:t></a:fld></a:p></p:notes>"#;
        let z = Zip::open(make_zip(
            &[
                ("ppt/presentation.xml", pres.as_bytes()),
                ("ppt/_rels/presentation.xml.rels", rels.as_bytes()),
                ("ppt/slides/slide1.xml", s1.as_bytes()),
                ("ppt/slides/slide2.xml", s2.as_bytes()),
                ("ppt/slides/_rels/slide2.xml.rels", s2_rels.as_bytes()),
                ("ppt/notesSlides/notesSlide1.xml", notes.as_bytes()),
            ],
            false,
        ))
        .unwrap();
        let (text, slides) = pptx_text(&z, 100_000).unwrap();
        assert_eq!(slides, 2);
        assert_eq!(
            text,
            "# 1\nReja\n1-qadam\n2-qadam & 3\n> Sekin gapir\n\n# 2\nXulosa\n"
        );
    }

    #[test]
    fn archives_without_parts_are_refused() {
        let z = Zip::open(make_zip(&[("x.txt", b"x")], false)).unwrap();
        assert!(xlsx_text(&z, 100).is_err());
        assert!(pptx_text(&z, 100).is_err());
    }
}
