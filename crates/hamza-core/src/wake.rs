//! Wake phrase for hands-free listening: with it on, a spoken turn is sent only when it starts
//! with "Hamza" (or comes soon after one that did). Used only with speech-to-text that runs on
//! this Mac, so speech not meant for HAMZA never leaves it.

use std::time::{Duration, Instant};

/// After HAMZA is called, the next turns within this time need no wake word (a conversation).
pub const FOLLOW_UP: Duration = Duration::from_secs(12);

/// Spellings a speech-to-text model may give for "Hamza" (Uzbek Latin and Cyrillic, English,
/// Russian, Turkish), compared after lower-casing and dropping punctuation and apostrophes.
const WAKE_WORDS: &[&str] = &[
    "hamza",
    "xamza",
    "hamsa",
    "amza",
    "hamze",
    "hamzah",
    "hamzaa",
    "хамза",
    "ҳамза",
    "гамза",
    "hemze",
    "hemza",
];

/// Leading greetings allowed before the name ("hey Hamza", "salom Hamza").
const LEAD_INS: &[&str] = &[
    "hey",
    "hi",
    "ey",
    "salom",
    "assalomu",
    "alaykum",
    "эй",
    "привет",
];

fn normalize(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// If `text` addresses HAMZA, the rest of it (may be empty: "Hamza!" alone); otherwise `None`.
pub fn strip_wake(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    for (i, word) in words.iter().enumerate().take(3) {
        let w = normalize(word);
        if WAKE_WORDS.iter().any(|k| normalize(k) == w) {
            let rest = words[i + 1..].join(" ");
            let rest = rest.trim_start_matches([',', '.', '!', '?', ':', ';', '-', '—', ' ']);
            return Some(rest.to_owned());
        }
        if !LEAD_INS.contains(&w.as_str()) {
            return None;
        }
    }
    None
}

/// What to do with one transcribed turn in wake-phrase mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WakeOutcome {
    /// Send this text as a message.
    Send(String),
    /// HAMZA was called with nothing else; it waits for the next turn.
    Woke,
    /// Not meant for HAMZA: drop it.
    Ignore,
}

/// Remembers when HAMZA was last addressed.
#[derive(Debug, Default)]
pub struct WakeGate {
    awake_until: Option<Instant>,
}

impl WakeGate {
    /// Listening was just turned on by hand (button or call key): that is a call too, so the
    /// first turn needs no name.
    pub fn called(now: Instant) -> Self {
        Self {
            awake_until: Some(now + FOLLOW_UP),
        }
    }

    pub fn judge(&mut self, text: &str, now: Instant) -> WakeOutcome {
        let awake = self.awake_until.is_some_and(|t| now < t);
        let outcome = match strip_wake(text) {
            Some(rest) if rest.is_empty() => WakeOutcome::Woke,
            Some(rest) => WakeOutcome::Send(rest),
            None if awake && !text.trim().is_empty() => WakeOutcome::Send(text.trim().to_owned()),
            None => WakeOutcome::Ignore,
        };
        if outcome != WakeOutcome::Ignore {
            self.awake_until = Some(now + FOLLOW_UP);
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_at_the_start_wakes_hamza() {
        assert_eq!(
            strip_wake("Hamza, bugun ob-havo qanday?").as_deref(),
            Some("bugun ob-havo qanday?")
        );
        assert_eq!(
            strip_wake("hey Hamza what time is it").as_deref(),
            Some("what time is it")
        );
        assert_eq!(
            strip_wake("Salom, Xamza! Eslatma qo'y").as_deref(),
            Some("Eslatma qo'y")
        );
        assert_eq!(strip_wake("Хамза, привет").as_deref(), Some("привет"));
        assert_eq!(strip_wake("Hamza.").as_deref(), Some(""));
    }

    #[test]
    fn speech_not_addressed_to_hamza_is_ignored() {
        assert_eq!(strip_wake("bugun Hamza keladi"), None);
        assert_eq!(strip_wake("men hamzani ko'rdim"), None);
        assert_eq!(strip_wake(""), None);
        assert_eq!(strip_wake("hey you"), None);
    }

    #[test]
    fn a_follow_up_needs_no_name_for_a_while() {
        let t0 = Instant::now();
        assert_eq!(
            WakeGate::called(t0).judge("ob-havo qanday", t0),
            WakeOutcome::Send("ob-havo qanday".into())
        );
        let mut gate = WakeGate::default();
        assert_eq!(gate.judge("ob-havo qanday", t0), WakeOutcome::Ignore);
        assert_eq!(gate.judge("Hamza", t0), WakeOutcome::Woke);
        let t1 = t0 + Duration::from_secs(5);
        assert_eq!(
            gate.judge("ertaga-chi?", t1),
            WakeOutcome::Send("ertaga-chi?".into())
        );
        let t2 = t1 + FOLLOW_UP + Duration::from_secs(1);
        assert_eq!(gate.judge("rahmat", t2), WakeOutcome::Ignore);
        assert_eq!(
            gate.judge("Hamza rahmat", t2),
            WakeOutcome::Send("rahmat".into())
        );
    }
}
