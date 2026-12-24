//! Skills that come with HAMZA, written for this project.

use std::sync::LazyLock;

use crate::{Skill, parse};

const FILES: [&str; 13] = [
    include_str!("../builtin/tarjimon.md"),
    include_str!("../builtin/xat-yozuvchi.md"),
    include_str!("../builtin/xulosa.md"),
    include_str!("../builtin/hujjat-tahlili.md"),
    include_str!("../builtin/tadqiqotchi.md"),
    include_str!("../builtin/kun-rejasi.md"),
    include_str!("../builtin/ustoz.md"),
    include_str!("../builtin/ingliz-tili.md"),
    include_str!("../builtin/suhbat-mashqi.md"),
    include_str!("../builtin/post-yozuvchi.md"),
    include_str!("../builtin/taqdimot.md"),
    include_str!("../builtin/dasturchi.md"),
    include_str!("../builtin/mac-tartibi.md"),
];

static SKILLS: LazyLock<Vec<Skill>> =
    LazyLock::new(|| FILES.iter().filter_map(|f| parse(f).ok()).collect());

pub fn builtin() -> &'static [Skill] {
    &SKILLS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_skill_is_valid_translated_and_short() {
        for f in FILES {
            let s = parse(f).unwrap();
            assert!(
                s.title_en.is_some() && s.description_en.is_some(),
                "{}",
                s.name
            );
            assert!(!s.triggers.is_empty(), "{}", s.name);
            assert!(s.body.chars().count() < 3_000, "{}", s.name);
        }
        let mut names: Vec<_> = builtin().iter().map(|s| &s.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), FILES.len());
    }
}
