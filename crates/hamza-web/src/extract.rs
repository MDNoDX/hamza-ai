//! Readable text from an HTML page: scripts, styles, forms, navigation and hidden parts are
//! dropped; the main content is found like a reading view does — the element whose paragraphs
//! hold the most text (then `main`, `article`, `body`) — and turned into text with paragraph
//! breaks; links inside it are kept as absolute http(s) URLs.

use std::collections::HashMap;

use dom_query::{Document, NodeId, NodeRef, Selection};
use reqwest::Url;
use serde::Serialize;

/// Most links kept per page.
pub const MAX_LINKS: usize = 60;
/// A `main`/`article` element is used as the content only if it has at least this much text.
const MIN_CONTENT_CHARS: usize = 200;

const DROP: &str = "script, style, noscript, template, svg, canvas, iframe, object, embed, \
                    form, button, select, textarea, input, nav, footer, aside, dialog, \
                    [hidden], [aria-hidden='true'], [role='navigation'], [role='search'], \
                    [role='contentinfo'], [role='dialog']";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub text: String,
    pub url: String,
}

/// Collapse runs of blank lines and trailing spaces.
pub fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            blank += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank > 0 { "\n\n" } else { "\n" });
        }
        blank = 0;
        out.push_str(line);
    }
    out
}

/// The element whose `<p>` children hold the most text (grandparents get half), if that is
/// enough to be an article.
fn densest(doc: &Document) -> Option<Selection<'_>> {
    let mut score: HashMap<NodeId, usize> = HashMap::new();
    let mut nodes: HashMap<NodeId, NodeRef<'_>> = HashMap::new();
    for p in doc.select("p").nodes() {
        let len = p.text().trim().chars().count();
        if len < 25 {
            continue;
        }
        if let Some(parent) = p.parent() {
            *score.entry(parent.id).or_default() += len;
            if let Some(grand) = parent.parent() {
                *score.entry(grand.id).or_default() += len / 2;
                nodes.insert(grand.id, grand);
            }
            nodes.insert(parent.id, parent);
        }
    }
    let (id, best) = score.into_iter().max_by_key(|(id, s)| (*s, *id))?;
    (best >= 2 * MIN_CONTENT_CHARS)
        .then(|| nodes.remove(&id))
        .flatten()
        .map(Selection::from)
}

/// Title, readable text and links of an HTML page fetched from `base`.
pub fn html_page(html: &str, base: &Url) -> (String, String, Vec<Link>) {
    let doc = Document::from(html);
    let title = doc
        .select_single("title")
        .text()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    doc.select(DROP).remove();
    let root = densest(&doc).or_else(|| {
        ["main", "[role='main']", "article", "body"]
            .into_iter()
            .map(|sel| doc.select_single(sel))
            .find(|s| {
                s.exists() && (s.is("body") || s.text().trim().chars().count() >= MIN_CONTENT_CHARS)
            })
    });
    let (text, anchors) = match root {
        Some(r) => (r.formatted_text().to_string(), r.select("a[href]")),
        None => (doc.formatted_text().to_string(), doc.select("a[href]")),
    };
    let mut links: Vec<Link> = Vec::new();
    for a in anchors.iter() {
        if links.len() >= MAX_LINKS {
            break;
        }
        let Some(href) = a.attr("href") else { continue };
        let Ok(mut url) = base.join(href.trim()) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        url.set_fragment(None);
        let url = url.to_string();
        if url == base.as_str() || links.iter().any(|l| l.url == url) {
            continue;
        }
        let text = a.text().split_whitespace().collect::<Vec<_>>().join(" ");
        links.push(Link {
            text: text.chars().take(200).collect(),
            url,
        });
    }
    (title, tidy(&text), links)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<!doctype html><html><head><title> Toshkent
        ob-havosi </title><style>p{color:red}</style><script>alert("x")</script></head>
        <body><nav><a href="/">Bosh sahifa</a></nav>
        <main><h1>Ertangi ob-havo</h1>
        <p>Ertaga Toshkentda havo ochiq bo'ladi. Kunduzi +12 daraja, kechasi +2 daraja kutilmoqda.
        Shamol sharqdan, sekundiga 3-5 metr. Bu matn asosiy qismda yetarlicha uzun bo'lishi uchun
        yana bir jumla qo'shilgan &amp; davom etadi.</p>
        <ul><li>Dushanba: +12</li><li>Seshanba: +9</li></ul>
        <p>Manba: <a href="https://meteo.uz/prognoz#bugun">meteo.uz</a>,
        <a href="/arxiv">arxiv</a>, <a href="javascript:void(0)">x</a>,
        <a href="mailto:a@b.uz">pochta</a>, <a href="/arxiv">yana arxiv</a></p>
        <div hidden>yashirin matn</div><form><input value="parol"></form></main>
        <footer>© 2026</footer></body></html>"#;

    #[test]
    fn main_content_text_and_links() {
        let base = Url::parse("https://ob-havo.example/toshkent").unwrap();
        let (title, text, links) = html_page(PAGE, &base);
        assert_eq!(title, "Toshkent ob-havosi");
        assert!(text.starts_with("Ertangi ob-havo"), "{text}");
        assert!(
            text.contains("yana bir jumla qo'shilgan & davom etadi."),
            "{text}"
        );
        assert!(text.contains("Dushanba: +12\nSeshanba: +9"), "{text}");
        for gone in [
            "alert",
            "color:red",
            "Bosh sahifa",
            "yashirin",
            "parol",
            "© 2026",
        ] {
            assert!(!text.contains(gone), "{gone} should be dropped: {text}");
        }
        assert_eq!(
            links,
            vec![
                Link {
                    text: "meteo.uz".into(),
                    url: "https://meteo.uz/prognoz".into()
                },
                Link {
                    text: "arxiv".into(),
                    url: "https://ob-havo.example/arxiv".into()
                },
            ]
        );
    }

    #[test]
    fn short_main_falls_back_to_body() {
        let base = Url::parse("https://x.example/").unwrap();
        let (title, text, _) = html_page(
            "<html><body><main>Kichik</main><div><p>Bir</p><p>Ikki</p></div></body></html>",
            &base,
        );
        assert_eq!(title, "");
        assert_eq!(text, "Kichik\n\nBir\n\nIkki");
    }

    #[test]
    fn the_paragraph_block_wins_over_long_menus() {
        let langs: String = (0..80)
            .map(|i| format!("<li><a href=\"/l{i}\">Til {i}</a></li>"))
            .collect();
        let para = "Toshkent — Oʻzbekistonning poytaxti va eng yirik shahri, mamlakatning siyosiy markazi.";
        let html = format!(
            "<html><body><main><div class=\"langs\"><ul>{langs}</ul></div>\
             <div id=\"content\"><p>{para}</p><p>{para}</p><p>{para}</p><p>{para}</p>\
             <p>{para}</p><p>{para}</p></div></main></body></html>"
        );
        let base = Url::parse("https://uz.example/wiki/Toshkent").unwrap();
        let (_, text, links) = html_page(&html, &base);
        assert!(text.starts_with("Toshkent — Oʻzbekistonning"), "{text}");
        assert!(!text.contains("Til 1"), "{text}");
        assert!(links.is_empty());
    }

    #[test]
    fn tidy_keeps_one_blank_line() {
        assert_eq!(tidy("a  \n\n\n\n b\nc\n\n"), "a\n\n b\nc");
    }
}
