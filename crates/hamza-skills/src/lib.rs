//! HAMZA skills: a skill is a `SKILL.md` text (front matter + instructions) that tells the model
//! how to do one kind of work well. It is only text: it runs nothing and grants nothing, every
//! tool still goes through `hamza-policy`. The owner turns each skill on; an imported or changed
//! file stays off until the owner has seen that exact text (its SHA-256).
//!
//! The core picks at most one skill per message, without a model: by `/name` or by the skill's
//! trigger phrases ([`choose`]).

mod builtin;
mod choose;
mod store;

use sha2::{Digest, Sha256};

pub use builtin::builtin;
pub use choose::{choose, named};
pub use store::{SkillStore, StoredSkill};

/// Longest instructions: they share a local model's 16K-token window with the conversation.
pub const MAX_BODY_CHARS: usize = 12_000;
pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_TITLE_CHARS: usize = 80;
/// The limit of the common SKILL.md format.
pub const MAX_DESCRIPTION_CHARS: usize = 1_024;
pub const MAX_TRIGGERS: usize = 40;
pub const MAX_TRIGGER_CHARS: usize = 60;
/// A larger file is not read at all.
pub const MAX_FILE_BYTES: u64 = 128 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkillError {
    #[error("the file has no name and description at the top")]
    NoHeader,
    #[error("the name may use only a-z, 0-9 and single hyphens (at most 64)")]
    BadName,
    #[error("the skill has no description or instructions")]
    Empty,
    #[error("the skill is too long")]
    TooLong,
    #[error("the skill contains hidden characters")]
    HiddenText,
    #[error("a skill with this name already exists")]
    NameTaken,
    #[error("no such skill")]
    NotFound,
    #[error("the skill file could not be read or written: {0}")]
    Io(String),
}

impl SkillError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoHeader => "skill_no_header",
            Self::BadName => "skill_bad_name",
            Self::Empty => "skill_empty",
            Self::TooLong => "skill_too_long",
            Self::HiddenText => "skill_hidden_text",
            Self::NameTaken => "skill_name_taken",
            Self::NotFound => "skill_not_found",
            Self::Io(_) => "skill_io",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// Also the folder name and the `/name` command.
    pub name: String,
    pub title: String,
    pub title_en: Option<String>,
    pub description: String,
    pub description_en: Option<String>,
    /// Phrases in the owner's message that call for this skill.
    pub triggers: Vec<String>,
    pub body: String,
    /// SHA-256 of the whole file.
    pub hash: String,
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_CHARS
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether the text holds characters the owner could not see when approving it: controls,
/// Unicode's Default_Ignorable_Code_Point set, blank fillers and interlinear marks. The emoji
/// style mark U+FE0F is fine right after a symbol.
fn has_hidden(text: &str) -> bool {
    let mut before = ' ';
    text.chars().any(|c| {
        let symbol =
            matches!(before, '©' | '®' | '\u{2100}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}');
        before = c;
        (c.is_control() && !matches!(c, '\n' | '\t')) || (hidden(c) && !(c == '\u{fe0f}' && symbol))
    })
}

fn hidden(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// Parse a `SKILL.md`: `---`, `key: value` lines, `---`, instructions. Unknown keys are ignored
/// (the format is shared with other assistants); nested values are not needed and skipped.
pub fn parse(file: &str) -> Result<Skill, SkillError> {
    let hash = hash(file);
    let text = file
        .strip_prefix('\u{feff}')
        .unwrap_or(file)
        .replace("\r\n", "\n");
    if has_hidden(&text) {
        return Err(SkillError::HiddenText);
    }
    let rest = text.strip_prefix("---\n").ok_or(SkillError::NoHeader)?;
    let (header, body) = rest.split_once("\n---").ok_or(SkillError::NoHeader)?;
    let body = match body.split_once('\n') {
        Some((tail, body)) if tail.trim().is_empty() => body.trim(),
        None if body.trim().is_empty() => "",
        _ => return Err(SkillError::NoHeader),
    };

    let fields = fields(header);
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let name = get("name").ok_or(SkillError::NoHeader)?;
    if !valid_name(&name) {
        return Err(SkillError::BadName);
    }
    let description = get("description").ok_or(SkillError::Empty)?;
    if body.is_empty() {
        return Err(SkillError::Empty);
    }
    let title = get("title").unwrap_or_else(|| name.replace('-', " "));
    let title_en = get("title_en");
    let description_en = get("description_en");
    let triggers: Vec<String> = get("triggers")
        .unwrap_or_default()
        .trim_matches(['[', ']'])
        .split(',')
        .map(|t| t.trim().trim_matches('"').to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    let long = |s: &str, max: usize| s.chars().count() > max;
    if long(body, MAX_BODY_CHARS)
        || long(&title, MAX_TITLE_CHARS)
        || long(&description, MAX_DESCRIPTION_CHARS)
        || title_en
            .as_deref()
            .is_some_and(|t| long(t, MAX_TITLE_CHARS))
        || description_en
            .as_deref()
            .is_some_and(|d| long(d, MAX_DESCRIPTION_CHARS))
        || triggers.len() > MAX_TRIGGERS
        || triggers.iter().any(|t| long(t, MAX_TRIGGER_CHARS))
    {
        return Err(SkillError::TooLong);
    }
    Ok(Skill {
        name,
        title,
        title_en,
        description,
        description_en,
        triggers,
        body: body.to_owned(),
        hash,
    })
}

/// `key: value` pairs; a value may go on in indented lines (`>` and `|` blocks included).
fn fields(header: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in header.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some((_, value)) = out.last_mut() {
                if !value.is_empty() {
                    value.push(' ');
                }
                value.push_str(line.trim());
            }
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let value = match value {
            ">" | "|" | ">-" | "|-" => "",
            _ => value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(value),
        };
        out.push((key.trim().to_owned(), value.to_owned()));
    }
    out
}

/// What the owner types in HAMZA's own form.
#[derive(Debug, Clone)]
pub struct Draft {
    pub name: String,
    pub title: String,
    pub description: String,
    pub triggers: Vec<String>,
    pub body: String,
}

/// The `SKILL.md` text of a draft; parsed back, so what is stored is what was checked.
pub fn render(draft: &Draft) -> Result<String, SkillError> {
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut file = format!(
        "---\nname: {}\ntitle: {}\ndescription: {}\n",
        line(&draft.name),
        line(&draft.title),
        line(&draft.description)
    );
    let triggers: Vec<String> = draft
        .triggers
        .iter()
        .map(|t| line(&t.replace(',', " ")))
        .filter(|t| !t.is_empty())
        .collect();
    if !triggers.is_empty() {
        file.push_str(&format!("triggers: {}\n", triggers.join(", ")));
    }
    file.push_str(&format!("---\n\n{}\n", draft.body.trim()));
    parse(&file)?;
    Ok(file)
}

pub fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(header: &str, body: &str) -> String {
        format!("---\n{header}\n---\n{body}\n")
    }

    #[test]
    fn reads_the_common_format_and_ignores_what_it_does_not_know() {
        let s = parse(&file(
            "name: pdf-helper\ndescription: >\n  Reads PDF files.\n  Use for PDFs.\nlicense: MIT\nmetadata:\n  a: b\ntriggers: [pdf, \"hujjatni o'qi\"]",
            "\n# Steps\n\nRead it.",
        ))
        .unwrap();
        assert_eq!(s.name, "pdf-helper");
        assert_eq!(s.title, "pdf helper");
        assert_eq!(s.description, "Reads PDF files. Use for PDFs.");
        assert_eq!(s.triggers, ["pdf", "hujjatni o'qi"]);
        assert_eq!(s.body, "# Steps\n\nRead it.");
        assert_eq!(s.hash.len(), 64);
    }

    #[test]
    fn refuses_bad_names_missing_parts_hidden_text_and_long_files() {
        let code = |f: &str| parse(f).unwrap_err().code();
        assert_eq!(code("just text"), "skill_no_header");
        assert_eq!(code("---\nname: a\n"), "skill_no_header");
        for bad in ["../x", "A b", "-a", "a--b", "a/b"] {
            assert_eq!(
                code(&file(&format!("name: {bad}\ndescription: d"), "b")),
                "skill_bad_name"
            );
        }
        assert_eq!(code(&file("name: a", "b")), "skill_empty");
        assert_eq!(code(&file("name: a\ndescription: d", "")), "skill_empty");
        for c in [
            '\u{200b}',
            '\u{202e}',
            '\u{e0041}',
            '\u{1b}',
            '\u{34f}',
            '\u{115f}',
            '\u{1160}',
            '\u{3164}',
            '\u{ffa0}',
            '\u{fe00}',
            '\u{fe0f}',
            '\u{e0100}',
            '\u{2800}',
        ] {
            assert_eq!(
                code(&file("name: a\ndescription: d", &format!("x{c}y"))),
                "skill_hidden_text"
            );
        }
        assert!(parse(&file("name: a\ndescription: d", "Yurak ❤\u{fe0f} oʻz")).is_ok());
        let long = "x".repeat(MAX_BODY_CHARS + 1);
        assert_eq!(
            code(&file("name: a\ndescription: d", &long)),
            "skill_too_long"
        );
    }

    #[test]
    fn a_draft_cannot_add_header_lines() {
        let f = render(&Draft {
            name: "menga".into(),
            title: "Menga\ndescription: boshqa".into(),
            description: "Tavsif".into(),
            triggers: vec!["bir, ikki".into(), " ".into()],
            body: "Qisqa yoz.\n---\nname: x".into(),
        })
        .unwrap();
        let s = parse(&f).unwrap();
        assert_eq!(s.name, "menga");
        assert_eq!(s.description, "Tavsif");
        assert_eq!(s.triggers, ["bir ikki"]);
        assert!(s.body.ends_with("name: x"));
    }
}
