//! Installed apps on Windows: the Start menu's shortcuts, plus the apps that come with Windows
//! and have an address of their own instead of a shortcut.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::SystemError;
use crate::installed::InstalledApp;

/// Name, id and address of apps without a shortcut.
const BUILT_IN: &[(&str, &str, &str)] = &[
    ("Calculator", "windows.calculator", "calculator:"),
    ("Camera", "windows.camera", "microsoft.windows.camera:"),
    ("Clock", "windows.clock", "ms-clock:"),
    ("Microsoft Store", "windows.store", "ms-windows-store:"),
    ("Paint", "windows.paint", "ms-paint:"),
    ("Photos", "windows.photos", "ms-photos:"),
    ("Settings", "windows.settings", "ms-settings:"),
];
/// Shortcuts that are not the app itself.
const NOT_APPS: &[&str] = &[
    "uninstall",
    "readme",
    "help",
    "manual",
    "website",
    "release notes",
];
const MAX_DEPTH: u8 = 3;

#[cfg_attr(not(windows), allow(dead_code))]
pub fn roots(home: &Path) -> Vec<PathBuf> {
    let data = std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
    [PathBuf::from(data), home.join("AppData").join("Roaming")]
        .into_iter()
        .map(|p| {
            p.join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
        })
        .collect()
}

/// A stable id from the name (readable) and the shortcut's place (unique).
fn id(name: &str, relative: &Path) -> String {
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(60)
        .collect();
    let hash = Sha256::digest(relative.to_string_lossy().to_lowercase().as_bytes());
    let hash: String = hash.iter().take(4).map(|b| format!("{b:02x}")).collect();
    format!("start.{slug}.{hash}")
}

fn walk(root: &Path, dir: &Path, depth: u8, out: &mut Vec<InstalledApp>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let (path, Ok(kind)) = (e.path(), e.file_type()) else {
            continue;
        };
        if kind.is_dir() && depth < MAX_DEPTH {
            walk(root, &path, depth + 1, out);
        }
        let shortcut = path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("lnk"));
        let Some(name) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        let lower = name.to_lowercase();
        if !kind.is_file() || !shortcut || NOT_APPS.iter().any(|n| lower.contains(n)) {
            continue;
        }
        out.push(InstalledApp {
            bundle_id: id(&name, path.strip_prefix(root).unwrap_or(&path)),
            name,
            version: None,
            path: path.display().to_string(),
        });
    }
}

pub fn apps(roots: &[PathBuf]) -> Vec<InstalledApp> {
    let mut found = Vec::new();
    for r in roots {
        walk(r, r, 0, &mut found);
    }
    found.extend(BUILT_IN.iter().map(|(name, id, address)| InstalledApp {
        name: (*name).into(),
        bundle_id: (*id).into(),
        version: None,
        path: (*address).into(),
    }));
    // The same app for all users and for this one, or a shortcut to a built-in one.
    let mut seen = std::collections::HashSet::new();
    found.retain(|a| seen.insert(a.name.to_lowercase()));
    found.sort_by_key(|a| a.name.to_lowercase());
    found
}

/// Open an app this module listed.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn open(app: &InstalledApp) -> Result<(), SystemError> {
    if BUILT_IN.iter().any(|(_, _, address)| *address == app.path) {
        crate::launch::open_address(&app.path)
    } else {
        crate::launch::open_path(Path::new(&app.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_shortcuts_once_without_uninstallers() {
        let dir = tempfile::tempdir().unwrap();
        let (all, mine) = (dir.path().join("all"), dir.path().join("mine"));
        std::fs::create_dir_all(all.join("Telegram Desktop")).unwrap();
        std::fs::create_dir_all(&mine).unwrap();
        for f in [
            all.join("Telegram Desktop").join("Telegram.lnk"),
            all.join("Telegram Desktop").join("Uninstall Telegram.lnk"),
            all.join("desktop.ini"),
            mine.join("telegram.lnk"),
            mine.join("Дафтар.LNK"),
        ] {
            std::fs::write(f, b"x").unwrap();
        }
        let list = apps(&[all, mine]);
        let named = |n: &str| {
            list.iter()
                .filter(|a| a.name.eq_ignore_ascii_case(n))
                .count()
        };
        assert_eq!(
            (named("telegram"), named("Дафтар"), named("Calculator")),
            (1, 1, 1)
        );
        assert_eq!(list.len(), 2 + BUILT_IN.len());
        for a in &list {
            assert!(crate::installed::valid_bundle_id(&a.bundle_id), "{a:?}");
        }
    }
}
