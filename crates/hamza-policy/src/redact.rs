//! Best-effort redaction of secret-looking strings before anything is logged or audited.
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
}
