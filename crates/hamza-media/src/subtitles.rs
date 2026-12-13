//! Subtitle cues and SRT files.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// Longest subtitle line, in characters (a common reading-speed guideline).
pub const LINE_CHARS: usize = 42;

fn stamp(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// SRT text for `cues` (numbered from 1; empty cues dropped).
pub fn to_srt(cues: &[Cue]) -> String {
    let mut out = String::new();
    for (i, c) in cues
        .iter()
        .filter(|c| !c.text.trim().is_empty())
        .enumerate()
    {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            stamp(c.start_ms),
            stamp(c.end_ms.max(c.start_ms + 1)),
            c.text.trim()
        ));
    }
    out
}

fn parse_stamp(s: &str) -> Option<u64> {
    let (hms, ms) = s.trim().split_once([',', '.'])?;
    let mut parts = hms.split(':').map(|p| p.parse::<u64>().ok());
    let (h, m, sec) = (parts.next()??, parts.next()??, parts.next()??);
    Some(((h * 60 + m) * 60 + sec) * 1000 + ms.parse::<u64>().ok()?)
}

/// Cues from SRT text (tolerates `\r\n`, missing numbers and `.` millisecond separators).
pub fn parse_srt(srt: &str) -> Vec<Cue> {
    let text = srt.replace("\r\n", "\n");
    text.split("\n\n")
        .filter_map(|block| {
            let mut lines = block.lines().filter(|l| !l.trim().is_empty()).peekable();
            if lines
                .peek()
                .is_some_and(|l| l.trim().parse::<u64>().is_ok())
            {
                lines.next();
            }
            let (a, b) = lines.next()?.split_once("-->")?;
            let body: Vec<&str> = lines.collect();
            Some(Cue {
                start_ms: parse_stamp(a)?,
                end_ms: parse_stamp(b)?,
                text: body.join("\n"),
            })
        })
        .collect()
}

/// Wrap `text` into lines of at most [`LINE_CHARS`] characters, two lines per cue, and spread
/// the cues over `start_ms..end_ms` in proportion to their length. Used when speech-to-text
/// gives a whole segment's text without word times.
pub fn spread(text: &str, start_ms: u64, end_ms: u64) -> Vec<Cue> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= LINE_CHARS => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    let blocks: Vec<String> = lines.chunks(2).map(|c| c.join("\n")).collect();
    let total: usize = blocks.iter().map(|b| b.chars().count()).sum();
    if total == 0 || end_ms <= start_ms {
        return Vec::new();
    }
    let span = end_ms - start_ms;
    let mut at = start_ms;
    let mut used = 0usize;
    blocks
        .into_iter()
        .map(|b| {
            used += b.chars().count();
            let end = start_ms + span * used as u64 / total as u64;
            let cue = Cue {
                start_ms: at,
                end_ms: end,
                text: b,
            };
            at = end;
            cue
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_round_trips() {
        let cues = vec![
            Cue {
                start_ms: 0,
                end_ms: 1500,
                text: "Salom".into(),
            },
            Cue {
                start_ms: 3_723_004,
                end_ms: 3_725_000,
                text: "Ikkinchi\nqator".into(),
            },
            Cue {
                start_ms: 5,
                end_ms: 6,
                text: "  ".into(),
            },
        ];
        let srt = to_srt(&cues);
        assert!(srt.starts_with("1\n00:00:00,000 --> 00:00:01,500\nSalom\n\n2\n01:02:03,004"));
        assert_eq!(parse_srt(&srt), cues[..2].to_vec());
        let loose = "00:00:01.000 --> 00:00:02.000\r\nHi\r\n\r\n";
        assert_eq!(parse_srt(loose)[0].start_ms, 1000);
    }

    #[test]
    fn spread_wraps_lines_and_covers_the_segment() {
        let text = "Bugun biz HAMZA yordamchisi bilan videoga oʻzbekcha subtitr qoʻshishni oʻrganamiz va natijani tekshiramiz";
        let cues = spread(text, 10_000, 20_000);
        assert!(cues.len() >= 2);
        assert_eq!(cues[0].start_ms, 10_000);
        assert_eq!(cues.last().unwrap().end_ms, 20_000);
        for c in &cues {
            assert!(c.text.lines().count() <= 2);
            assert!(c.text.lines().all(|l| l.chars().count() <= LINE_CHARS));
            assert!(c.end_ms > c.start_ms);
        }
        assert!(spread("", 0, 10).is_empty());
    }
}
