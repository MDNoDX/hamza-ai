//! Instant local commands (research 07, P1).
//!
//! A few short, fully anchored phrases (Uzbek and English) are recognised without a model:
//! the current time, today's date and opening an installed app. This module only parses text;
//! hamza-core executes the matching tool through the [`crate::PolicyGate`] like any other call
//! (policy, approval and audit included) and formats the answer locally.
//!
//! Matching is deliberately strict: after removing a polite filler or the assistant's name at
//! either end, the whole message must be one of the known phrases. Anything else (a longer
//! sentence, a question about time in general) goes to the model as before.

/// A recognised instant command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstantCommand {
    /// "Soat necha?" / "What time is it?"
    Time,
    /// "Bugun nechanchi sana?" / "What's the date?"
    Date,
    /// "Safari'ni och" / "Open Safari": `name` is lower-case and must still be matched to an
    /// installed app (no match means the message goes to the model).
    OpenApp { name: String },
}

/// Longest message considered (characters); instant commands are short.
const MAX_CHARS: usize = 80;
/// Longest app name accepted, in words.
const MAX_NAME_WORDS: usize = 4;

const LEADING_FILLERS: &[&str] = &[
    "hamza", "hey", "ey", "iltimos", "please", "ok", "okay", "salom",
];
const TRAILING_FILLERS: &[&[&str]] = &[
    &["aytib", "bering"],
    &["aytib", "ber"],
    &["aytingchi"],
    &["ayting"],
    &["aytchi"],
    &["ayt"],
    &["iltimos"],
    &["please"],
    &["hamza"],
    &["now"],
];

const TIME_PHRASES: &[&str] = &[
    "soat necha",
    "soat nechchi",
    "soat nechi",
    "soat necha bo'ldi",
    "soat nechchi bo'ldi",
    "soat nechi bo'ldi",
    "hozir soat necha",
    "hozir soat nechchi",
    "hozir soat nechi",
    "vaqt necha",
    "vaqt qancha",
    "hozir vaqt necha",
    "hozirgi vaqt",
    "what time is it",
    "what's the time",
    "whats the time",
    "what is the time",
    "tell me the time",
    "the time",
    "time",
    "current time",
];

const DATE_PHRASES: &[&str] = &[
    "bugun nechanchi",
    "bugun nechanchi sana",
    "bugun sana nechanchi",
    "bugun qaysi sana",
    "bugun qaysi kun",
    "bugun nima kun",
    "bugun haftaning qaysi kuni",
    "bugungi sana",
    "sana",
    "what's the date",
    "whats the date",
    "what is the date",
    "what's the date today",
    "what's today's date",
    "what is today's date",
    "todays date",
    "today's date",
    "what day is it",
    "what day is it today",
    "what day is today",
    "date",
];

/// Uzbek "open" verbs that follow the app name (in the accusative: "Safari'ni och").
const UZ_OPEN_VERBS: &[&[&str]] = &[
    &["ochib", "bering"],
    &["ochib", "ber"],
    &["ishga", "tushiring"],
    &["ishga", "tushir"],
    &["ochgin"],
    &["oching"],
    &["och"],
];

/// English "open" verbs that precede the app name.
const EN_OPEN_VERBS: &[&str] = &["open", "launch"];

/// Lower-case, unify apostrophes, drop sentence punctuation, split into words.
fn words(text: &str) -> Vec<String> {
    let mut s = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{2018}' | '\u{2019}' | '\u{02BB}' | '\u{02BC}' | '`' | '\u{00B4}' => s.push('\''),
            '?' | '!' | '.' | ',' | ';' | ':' | '"' | '\u{00AB}' | '\u{00BB}' | '\u{201C}'
            | '\u{201D}' => s.push(' '),
            c => s.extend(c.to_lowercase()),
        }
    }
    s.split_whitespace()
        .map(|w| w.trim_matches('\'').to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

fn ends_with_words(w: &[String], tail: &[&str]) -> bool {
    w.len() >= tail.len()
        && w[w.len() - tail.len()..]
            .iter()
            .zip(tail)
            .all(|(a, b)| a == b)
}

fn strip_fillers(mut w: Vec<String>) -> Vec<String> {
    while w
        .first()
        .is_some_and(|f| LEADING_FILLERS.contains(&f.as_str()))
    {
        w.remove(0);
    }
    loop {
        let before = w.len();
        for tail in TRAILING_FILLERS {
            if w.len() > tail.len() && ends_with_words(&w, tail) {
                w.truncate(w.len() - tail.len());
                break;
            }
        }
        if w.len() == before {
            return w;
        }
    }
}

/// "safari'ni" → "safari", "telegramni" → "telegram". The accusative suffix is required.
fn strip_accusative(word: &str) -> Option<&str> {
    let stem = word
        .strip_suffix("'ni")
        .or_else(|| word.strip_suffix("ni"))?;
    (!stem.is_empty()).then_some(stem)
}

fn open_app(w: &[String]) -> Option<InstantCommand> {
    // English: "open safari", "launch the notes app".
    if let Some((verb, rest)) = w.split_first()
        && EN_OPEN_VERBS.contains(&verb.as_str())
    {
        let mut rest: Vec<&str> = rest.iter().map(String::as_str).collect();
        if rest.first() == Some(&"the") {
            rest.remove(0);
        }
        if rest.len() > 1 && rest.last() == Some(&"app") {
            rest.pop();
        }
        return named(&rest);
    }
    // Uzbek: "safari'ni och", "google chrome'ni ochib ber".
    for verb in UZ_OPEN_VERBS {
        if w.len() > verb.len() && ends_with_words(w, verb) {
            let name = &w[..w.len() - verb.len()];
            let (last, head) = name.split_last()?;
            let stem = strip_accusative(last)?;
            let mut parts: Vec<&str> = head.iter().map(String::as_str).collect();
            parts.push(stem);
            return named(&parts);
        }
    }
    None
}

fn named(parts: &[&str]) -> Option<InstantCommand> {
    if parts.is_empty() || parts.len() > MAX_NAME_WORDS {
        return None;
    }
    let name = parts.join(" ");
    let ok = name.chars().count() <= 60
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\'' | '+' | '&'));
    ok.then_some(InstantCommand::OpenApp { name })
}

/// Recognise an instant command, or `None` for anything that should go to the model.
pub fn parse(text: &str) -> Option<InstantCommand> {
    if text.chars().count() > MAX_CHARS {
        return None;
    }
    let w = strip_fillers(words(text));
    if w.is_empty() {
        return None;
    }
    let phrase = w.join(" ");
    if TIME_PHRASES.contains(&phrase.as_str()) {
        return Some(InstantCommand::Time);
    }
    if DATE_PHRASES.contains(&phrase.as_str()) {
        return Some(InstantCommand::Date);
    }
    open_app(&w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> Option<InstantCommand> {
        Some(InstantCommand::OpenApp { name: name.into() })
    }

    #[test]
    fn time_in_uzbek_and_english() {
        for t in [
            "Soat necha?",
            "soat nechchi",
            "Hamza, soat necha bo\u{02BB}ldi?",
            "Hozir soat necha, aytchi",
            "Soat necha aytib bering",
            "What time is it?",
            "Hey Hamza, what's the time?",
            "what time is it now",
            "Time?",
        ] {
            assert_eq!(parse(t), Some(InstantCommand::Time), "{t}");
        }
    }

    #[test]
    fn date_in_uzbek_and_english() {
        for t in [
            "Bugun nechanchi sana?",
            "bugun qaysi kun",
            "Bugun haftaning qaysi kuni?",
            "What's the date?",
            "What day is it today?",
            "What\u{2019}s today\u{2019}s date",
        ] {
            assert_eq!(parse(t), Some(InstantCommand::Date), "{t}");
        }
    }

    #[test]
    fn open_app_in_uzbek_and_english() {
        assert_eq!(parse("Safari'ni och"), app("safari"));
        assert_eq!(parse("Safari\u{02BC}ni ochib ber"), app("safari"));
        assert_eq!(parse("Telegramni och"), app("telegram"));
        assert_eq!(parse("Google Chrome'ni ishga tushir"), app("google chrome"));
        assert_eq!(parse("Hamza, Notes'ni oching iltimos"), app("notes"));
        assert_eq!(parse("Open Safari"), app("safari"));
        assert_eq!(parse("launch the Notes app"), app("notes"));
        assert_eq!(parse("open Visual Studio Code."), app("visual studio code"));
    }

    #[test]
    fn everything_else_goes_to_the_model() {
        for t in [
            "",
            "Salom",
            "Soat necha bo'lganda uchrashuv bor?",
            "Vaqt haqida she'r yoz",
            "What time is it in Tokyo?",
            "Safari och",                      // no accusative suffix: not a command
            "ni och",                          // no name
            "open",                            // no name
            "open the door to the big garden", // too many words for an app name
            "Open ~/secret; rm -rf /",
            "Bugun nima qilay?",
            "time to go home",
        ] {
            assert_eq!(parse(t), None, "{t}");
        }
        let long = format!("soat necha {}", "x".repeat(100));
        assert_eq!(parse(&long), None);
    }
}
