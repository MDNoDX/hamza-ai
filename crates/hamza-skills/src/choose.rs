//! Which skill a message calls for, decided without a model.

use crate::Skill;

/// Lower-case words; every apostrophe form is one, so "oʻ", "o'" and "o‘" are the same.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['\u{2bb}', '\u{2bc}', '\u{2018}', '\u{2019}', '`'], "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The skill called by its command: the message starts with `/name`.
pub fn named<'a>(message: &str, skills: &'a [Skill]) -> Option<&'a Skill> {
    let rest = message.trim_start().strip_prefix('/')?;
    let name = rest.split_whitespace().next()?;
    skills.iter().find(|s| s.name == name)
}

/// `/name`, else the skill with the longest trigger phrase found in the message. Each trigger
/// word matches the start of a word, because Uzbek adds endings ("tarjima" in "tarjimasini").
pub fn choose<'a>(message: &str, skills: &'a [Skill]) -> Option<&'a Skill> {
    if let Some(s) = named(message, skills) {
        return Some(s);
    }
    let said = words(message);
    let mut best: Option<(usize, &Skill)> = None;
    for skill in skills {
        for trigger in &skill.triggers {
            let phrase = words(trigger);
            let size: usize = phrase.iter().map(String::len).sum();
            if phrase.is_empty() || best.is_some_and(|(b, _)| b >= size) {
                continue;
            }
            let found = said.windows(phrase.len()).any(|w| {
                w.iter()
                    .zip(&phrase)
                    .all(|(word, start)| word.starts_with(start.as_str()))
            });
            if found {
                best = Some((size, skill));
            }
        }
    }
    best.map(|(_, s)| s)
}

#[cfg(test)]
mod tests {
    use crate::builtin;

    #[test]
    fn everyday_requests_find_their_skill_and_small_talk_finds_none() {
        let pick = |m: &str| super::choose(m, builtin()).map(|s| s.name.as_str());
        for (message, skill) in [
            ("Shu gapni inglizchaga tarjima qilib ber", "tarjimon"),
            (
                "Hamkorimga xat yozib ber, uchrashuvni ko‘chiraylik",
                "xat-yozuvchi",
            ),
            ("Bugungi kunimni rejalashtirib ber", "kun-rejasi"),
            ("Shu shartnomani tahlil qil", "hujjat-tahlili"),
            ("Ingliz tilini mashq qilaylik", "ingliz-tili"),
            ("Kodimda xato bor, topib ber", "dasturchi"),
            ("Sun'iy intellekt haqida taqdimot tayyorla", "taqdimot"),
            ("Shu mavzuni internetdan o'rganib chiq", "tadqiqotchi"),
            ("Instagram uchun post yoz", "post-yozuvchi"),
            ("Shu matnni qisqacha aytib ber", "xulosa"),
            ("Ish suhbatiga tayyorlaylik", "suhbat-mashqi"),
            ("Kompyuterimda joy qolmadi", "mac-tartibi"),
            ("Kvant fizikasini sodda tushuntir", "ustoz"),
            ("/ustoz integral", "ustoz"),
        ] {
            assert_eq!(pick(message), Some(skill), "{message}");
        }
        for message in [
            "Salom",
            "Soat nechchi?",
            "Bugun havo qanday?",
            "Safari'ni och",
            "/yoq narsa",
        ] {
            assert_eq!(pick(message), None, "{message}");
        }
    }
}
