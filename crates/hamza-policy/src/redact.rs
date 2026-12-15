//! Best-effort redaction of secret-looking strings before anything is logged or audited, and a
//! stricter pass ([`redact_for_cloud`]) for text that is about to leave the Mac.
//! This is a safety net, not a substitute for keeping secrets out of strings in the first place.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

const REDACTED: &str = "[REDACTED]";

static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"sk-ant-[A-Za-z0-9_\-]{16,}",
        r"sk-(?:proj-)?[A-Za-z0-9_\-]{20,}",
        r"gh[pousr]_[A-Za-z0-9]{30,}",
        r"github_pat_[A-Za-z0-9_]{40,}",
        r"AKIA[0-9A-Z]{16}",
        r"AIza[0-9A-Za-z_\-]{35}",
        r"xox[baprs]-[A-Za-z0-9\-]{10,}",
        r"(?i)bearer\s+[A-Za-z0-9._~+/\-]{16,}=*",
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----",
    ]
    .iter()
    // Patterns are compile-time constants covered by tests; a bad one is skipped, never panics.
    .filter_map(|p| Regex::new(p).ok())
    .collect()
});

/// Replace secret-looking substrings with `[REDACTED]`.
pub fn redact_secrets(input: &str) -> Cow<'_, str> {
    let mut out: Cow<'_, str> = Cow::Borrowed(input);
    for re in PATTERNS.iter() {
        if re.is_match(&out) {
            out = Cow::Owned(re.replace_all(&out, REDACTED).into_owned());
        }
    }
    out
}

/// Values that only make sense with context (a label, a checksum), so they are redacted only in
/// text sent to a cloud model, never in logs where false positives would hide useful numbers.
static CLOUD_PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    const LABELS: &str = r"password|passwd|pwd|passcode|parol(?:im|ingiz|i)?|пароль|secret|api[_\- ]?key|access[_\- ]?token|token";
    [
        // JSON fields: "password": "...".
        (
            r#"(?i)("(?:password|passwd|pwd|passcode|secret|token|access_token|refresh_token|api_?key|otp|pin)"\s*:\s*)"[^"]*""#
                .to_string(),
            r#"${1}"[REDACTED]""#,
        ),
        // Labelled secrets in prose: "password: x", "parolim — x", "my password is x".
        (
            format!(
                r#"(?i)\b({LABELS})(\s*[:=]\s*|\s+[-–—]\s+|\s+is\s+)("[^"\n]*"|'[^'\n]*'|[^\s"',;]+)"#
            ),
            "${1}${2}[REDACTED]",
        ),
        // One-time codes after a label: "verification code is 123456", "kod: 4821".
        (
            r"(?i)\b((?:otp|one[- ]time (?:code|password)|verification code|security code|login code|confirmation code|auth(?:entication)? code|sms[- ]?kod(?:i)?|tasdiqlash kodi|kod(?:i|ingiz)?|code|pin|код(?: подтверждения)?)\s*(?:is\b)?[\s:=#\-–—]*)\d{4,8}\b"
                .to_string(),
            "${1}[REDACTED]",
        ),
        // One-time codes before a label: "123456 is your code", "482913 — sizning kodingiz".
        (
            r"\b\d{4,8}(\s*[-–—:]?\s*(?i:is your|sizning|ваш)\b)".to_string(),
            "[REDACTED]${1}",
        ),
    ]
    .into_iter()
    .filter_map(|(p, r)| Regex::new(&p).ok().map(|re| (re, r)))
    .collect()
});

/// Card-number candidates: 13–19 digits, optional single spaces or dashes, first digit 2–6
/// (so millisecond timestamps, which start with 1, never match). Redacted only if Luhn-valid.
static CARD: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\b[2-6](?:[ \-]?\d){12,18}\b").ok());

fn luhn_valid(digits: &[u32]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| {
            if i % 2 == 1 {
                let x = d * 2;
                if x > 9 { x - 9 } else { x }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn replace_cards(input: &str) -> Option<String> {
    let re = CARD.as_ref()?;
    if !re.is_match(input) {
        return None;
    }
    let mut changed = false;
    let out = re.replace_all(input, |c: &regex::Captures<'_>| {
        let m = &c[0];
        let digits: Vec<u32> = m.chars().filter_map(|ch| ch.to_digit(10)).collect();
        if (13..=19).contains(&digits.len()) && luhn_valid(&digits) {
            changed = true;
            REDACTED.to_string()
        } else {
            m.to_string()
        }
    });
    changed.then(|| out.into_owned())
}

/// Stricter redaction for text sent to a cloud model: everything [`redact_secrets`] removes,
/// plus labelled passwords, one-time codes and Luhn-valid card numbers.
pub fn redact_for_cloud(input: &str) -> Cow<'_, str> {
    let mut out = redact_secrets(input);
    for (re, rep) in CLOUD_PATTERNS.iter() {
        if re.is_match(&out) {
            out = Cow::Owned(re.replace_all(&out, *rep).into_owned());
        }
    }
    if let Some(s) = replace_cards(&out) {
        out = Cow::Owned(s);
    }
    out
}

/// Replace literal occurrences of `values` (e.g. live secrets the app knows) with `[REDACTED]`.
/// Values shorter than 8 characters are ignored: too likely to match ordinary text.
pub fn redact_values<'a>(input: &'a str, values: &[String]) -> Cow<'a, str> {
    let mut out = Cow::Borrowed(input);
    for v in values.iter().filter(|v| v.chars().count() >= 8) {
        if out.contains(v.as_str()) {
            out = Cow::Owned(out.replace(v.as_str(), REDACTED));
        }
    }
    out
}

/// Values of this process's environment variables whose names look secret
/// (`*KEY*`, `*TOKEN*`, `*SECRET*`, `*PASSWORD*`), read once.
pub fn sensitive_env_values() -> &'static [String] {
    static VALUES: LazyLock<Vec<String>> = LazyLock::new(|| {
        std::env::vars()
            .filter(|(k, v)| {
                let k = k.to_ascii_uppercase();
                ["KEY", "TOKEN", "SECRET", "PASSWORD"]
                    .iter()
                    .any(|w| k.contains(w))
                    && v.chars().count() >= 8
            })
            .map(|(_, v)| v)
            .collect()
    });
    &VALUES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_patterns_compile() {
        assert_eq!(PATTERNS.len(), 9);
    }

    #[test]
    fn redacts_common_token_shapes() {
        // Fake values that only match the shapes (not real credentials).
        let cases = [
            "key=sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUV",
            "token ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
            "aws AKIAABCDEFGHIJKLMNOP done", // gitleaks:allow (fake test value)
            "Authorization: Bearer abcdefghijklmnop.qrstuvwx",
            "-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n-----END OPENSSH PRIVATE KEY-----",
        ];
        for case in cases {
            let out = redact_secrets(case);
            assert!(out.contains(REDACTED), "not redacted: {case}");
            assert!(!out.contains("ABCDEFGHIJKLMNOP"), "leaked: {out}");
        }
    }

    #[test]
    fn leaves_ordinary_text_untouched_without_allocating() {
        let text = "moved ~/Downloads/report.pdf to Trash (risk LOW)";
        assert!(matches!(redact_secrets(text), Cow::Borrowed(_)));
    }

    #[test]
    fn cloud_patterns_compile() {
        assert_eq!(CLOUD_PATTERNS.len(), 4);
        assert!(CARD.is_some());
    }

    #[test]
    fn cloud_redaction_removes_codes_cards_and_labelled_passwords() {
        // Fake values: a well-known Luhn-valid test card and made-up codes.
        let cases = [
            ("Your verification code is 482913.", "482913"),
            ("Tasdiqlash kodi: 5821", "5821"),
            ("SMS kod 731904, hech kimga bermang", "731904"),
            ("907315 is your Google verification code", "907315"),
            ("card 4111 1111 1111 1111 exp 12/29", "4111 1111 1111 1111"),
            ("card 4111-1111-1111-1111", "4111-1111-1111-1111"),
            ("wifi password: Qwerty!2026", "Qwerty!2026"),
            ("parolim — olma123", "olma123"),
            ("my password is hunter22", "hunter22"),
            (r#"{"user":"ali","password":"s3cr3t-x"}"#, "s3cr3t-x"),
        ];
        for (case, secret) in cases {
            let out = redact_for_cloud(case);
            assert!(out.contains(REDACTED), "not redacted: {case}");
            assert!(!out.contains(secret), "leaked: {out}");
        }
        // JSON stays valid.
        let json = redact_for_cloud(r#"{"user":"ali","password":"s3cr3t-x"}"#);
        assert!(
            serde_json::from_str::<serde_json::Value>(&json).is_ok(),
            "{json}"
        );
    }

    #[test]
    fn cloud_redaction_keeps_ordinary_numbers() {
        for text in [
            "It's 14:05, 2026-12-16.",
            "4111 1111 1111 1112 fails the checksum",
            r#"{"epochMs":1765900000000,"year":2026}"#,
            "+998 90 123 45 67 raqamiga qo'ng'iroq qiling",
            "HTTP error code 404",
            "Model used 1532 tokens",
            "moved report.pdf to Trash",
        ] {
            assert_eq!(redact_for_cloud(text), text, "changed: {text}");
        }
        assert!(matches!(
            redact_for_cloud("ordinary text"),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn luhn_checks_known_values() {
        let d = |s: &str| s.chars().filter_map(|c| c.to_digit(10)).collect::<Vec<_>>();
        assert!(luhn_valid(&d("4111111111111111")));
        assert!(luhn_valid(&d("5500005555555559")));
        assert!(!luhn_valid(&d("4111111111111112")));
    }

    #[test]
    fn redacts_literal_values_of_eight_chars_or_more() {
        let vals = vec!["short".to_string(), "live-value-123".to_string()];
        let out = redact_values("a live-value-123 and short", &vals);
        assert_eq!(out, "a [REDACTED] and short");
        assert!(matches!(redact_values("nothing", &vals), Cow::Borrowed(_)));
    }
}
