//! Echo suppression for hands-free mode with speakers (research 07 P3). The listener already
//! discards audio while HAMZA speaks and for [`crate::ECHO_TAIL`] after; this is the second
//! line: a transcript that arrives soon after a reading and is mostly HAMZA's own words (room
//! reverb, a late speaker tail, a Bluetooth delay) is dropped instead of sent as a message.

use std::collections::HashMap;
use std::time::Duration;

/// How long after a reading ends a transcript is still checked (covers speech-to-text time).
pub const ECHO_WINDOW: Duration = Duration::from_secs(15);
/// Short answers ("ha", "yo'q", "stop", "to'xta") are never treated as echo.
const MIN_WORDS: usize = 3;
/// Share of the heard words that must also be in the spoken text.
const MIN_OVERLAP: f32 = 0.7;

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['\u{2bb}', '\u{2bc}', '\u{2018}', '\u{2019}', '`'], "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `heard` (a transcript) is most likely HAMZA hearing `spoken` (what it just read).
pub fn is_echo(heard: &str, spoken: &str) -> bool {
    let heard = words(heard);
    if heard.len() < MIN_WORDS {
        return false;
    }
    let mut pool: HashMap<String, usize> = HashMap::new();
    for w in words(spoken) {
        *pool.entry(w).or_default() += 1;
    }
    let mut matched = 0usize;
    for w in &heard {
        if let Some(n) = pool.get_mut(w)
            && *n > 0
        {
            *n -= 1;
            matched += 1;
        }
    }
    matched as f32 >= MIN_OVERLAP * heard.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPOKEN: &str = "Bugun 16-dekabr, seshanba. Ertaga soat oʻnda uchrashuvingiz bor.";

    #[test]
    fn own_words_heard_back_are_echo() {
        assert!(is_echo("bugun 16 dekabr seshanba", SPOKEN));
        // Imperfect recognition of the echo still counts.
        assert!(is_echo("ertaga soat o'nda uchrashuvingiz bo", SPOKEN));
        assert!(is_echo(
            "It's 14:05 and the meeting is at ten",
            "It's 14:05. The meeting is at ten tomorrow."
        ));
    }

    #[test]
    fn the_users_own_turn_is_not_echo() {
        // Short answers always pass, even if HAMZA said the same word.
        assert!(!is_echo("ha", "Bajarayinmi? Ha yoki yoʻq deng."));
        assert!(!is_echo("yoʻq toʻxta", "Bajarayinmi? Ha yoki yoʻq deng."));
        assert!(!is_echo("uchrashuvni soat oʻn birga koʻchir", SPOKEN));
        assert!(!is_echo("Safari'ni och", "Safari ochildi."));
        assert!(!is_echo("anything at all here", ""));
    }

    #[test]
    fn repeated_words_count_once_per_use() {
        // "ha ha ha" against a single "ha" is not mostly HAMZA's words.
        assert!(!is_echo("ha ha ha ha", "Ha, bajardim."));
    }
}
