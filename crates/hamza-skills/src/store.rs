//! The owner's skills: one folder per skill with a `SKILL.md` in HAMZA's data folder (which no
//! tool may write to). Other files in a skill folder are never read or run.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::{MAX_FILE_BYTES, Skill, SkillError, parse, valid_name};

const FILE: &str = "SKILL.md";
const MAX_SKILLS: usize = 200;

pub struct SkillStore {
    dir: PathBuf,
}

pub struct StoredSkill {
    /// Folder name.
    pub name: String,
    pub skill: Result<Skill, SkillError>,
}

fn io(e: std::io::Error) -> SkillError {
    SkillError::Io(e.kind().to_string())
}

/// A regular file of a sane size, as text.
pub(crate) fn read_file(path: &Path) -> Result<String, SkillError> {
    let meta = fs::symlink_metadata(path).map_err(io)?;
    if !meta.is_file() {
        return Err(SkillError::Io("not a regular file".into()));
    }
    let mut text = String::new();
    fs::File::open(path)
        .map_err(io)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(io)?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(SkillError::TooLong);
    }
    Ok(text)
}

impl SkillStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Every skill folder, by name.
    pub fn list(&self) -> Vec<StoredSkill> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new(); // none yet
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| valid_name(n))
            .collect();
        names.sort();
        names.truncate(MAX_SKILLS);
        names
            .into_iter()
            .map(|name| StoredSkill {
                skill: self.get(&name),
                name,
            })
            .collect()
    }

    pub fn get(&self, name: &str) -> Result<Skill, SkillError> {
        let skill = parse(&read_file(&self.folder(name)?.join(FILE))?)?;
        if skill.name == name {
            Ok(skill)
        } else {
            Err(SkillError::BadName)
        }
    }

    /// The skill's folder (for the Trash).
    pub fn folder(&self, name: &str) -> Result<PathBuf, SkillError> {
        if !valid_name(name) {
            return Err(SkillError::BadName);
        }
        let path = self.dir.join(name);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => Ok(path),
            _ => Err(SkillError::NotFound),
        }
    }

    /// Store a checked `SKILL.md` text. An existing skill is replaced only with `replace`.
    pub fn save(&self, text: &str, replace: bool) -> Result<Skill, SkillError> {
        let skill = parse(text)?;
        let folder = self.dir.join(&skill.name);
        if fs::symlink_metadata(&folder).is_ok() {
            if !replace {
                return Err(SkillError::NameTaken);
            }
            self.folder(&skill.name)?;
        }
        fs::create_dir_all(&folder).map_err(io)?;
        // Written beside and renamed: a crash never leaves half a skill.
        let tmp = folder.join(".SKILL.md.new");
        let mut f = fs::File::create(&tmp).map_err(io)?;
        f.write_all(text.as_bytes())
            .and_then(|()| f.sync_all())
            .map_err(io)?;
        fs::rename(&tmp, folder.join(FILE)).map_err(io)?;
        Ok(skill)
    }

    /// The text of a `SKILL.md` the owner chose.
    pub fn read_chosen(path: &Path) -> Result<String, SkillError> {
        let text = read_file(path)?;
        parse(&text)?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "---\nname: salom\ndescription: Salomlashish\n---\nIliq salomlash.\n";

    #[test]
    fn saves_lists_replaces_and_never_follows_links() {
        let dir = tempfile::tempdir().unwrap();
        let store = SkillStore::new(dir.path().join("skills"));
        assert!(store.list().is_empty());
        let saved = store.save(TEXT, false).unwrap();
        assert_eq!(store.save(TEXT, false), Err(SkillError::NameTaken));
        let changed = store.save(&TEXT.replace("Iliq", "Qisqa"), true).unwrap();
        assert_ne!(saved.hash, changed.hash);
        assert_eq!(store.get("salom").unwrap(), changed);

        // A broken file is listed with its problem; a link is not followed.
        let folder = store.folder("salom").unwrap();
        fs::write(folder.join(FILE), "buzilgan").unwrap();
        assert_eq!(store.list()[0].skill, Err(SkillError::NoHeader));
        fs::remove_file(folder.join(FILE)).unwrap();
        let secret = dir.path().join("secret");
        fs::write(&secret, TEXT).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&secret, folder.join(FILE)).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&secret, folder.join(FILE)).unwrap();
        assert!(matches!(store.get("salom"), Err(SkillError::Io(_))));
        assert_eq!(store.folder("../x"), Err(SkillError::BadName));
        assert_eq!(store.folder("boshqa"), Err(SkillError::NotFound));
    }
}
