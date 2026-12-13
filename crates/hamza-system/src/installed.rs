//! Installed apps (Phase 7): read from the standard Applications folders' bundles, and open one
//! by bundle id with `/usr/bin/open -b` (macOS's own launcher). Only apps found here can be
//! opened.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::SystemError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstalledApp {
    pub name: String,
    pub bundle_id: String,
    pub version: Option<String>,
    pub path: String,
}

/// Folders searched (one level, plus `Utilities`).
pub fn app_roots(home: &Path) -> Vec<PathBuf> {
    vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/Applications/Utilities"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
        home.join("Applications"),
    ]
}

fn read_bundle(app: &Path) -> Option<InstalledApp> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    let dict = info.as_dictionary()?;
    let text = |k: &str| {
        dict.get(k)
            .and_then(plist::Value::as_string)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let bundle_id = text("CFBundleIdentifier")?;
    let stem = app.file_stem()?.to_string_lossy().into_owned();
    Some(InstalledApp {
        name: text("CFBundleDisplayName")
            .or_else(|| text("CFBundleName"))
            .unwrap_or(stem),
        bundle_id,
        version: text("CFBundleShortVersionString"),
        path: app.display().to_string(),
    })
}

/// Apps in `roots`, sorted by name, one entry per bundle id (the first root wins).
pub fn installed_apps(roots: &[PathBuf]) -> Vec<InstalledApp> {
    let mut seen = std::collections::HashSet::new();
    let mut apps: Vec<InstalledApp> = roots
        .iter()
        .filter_map(|r| std::fs::read_dir(r).ok())
        .flat_map(|rd| rd.flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "app"))
        .filter_map(|p| read_bundle(&p))
        .filter(|a| seen.insert(a.bundle_id.to_ascii_lowercase()))
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// A bundle id as macOS writes them (letters, digits, `.`, `-`, `_`).
pub fn valid_bundle_id(id: &str) -> bool {
    (3..=255).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && !id.starts_with(['.', '-'])
}

/// Open (or bring forward) the installed app `bundle_id`. Refused unless it is in `apps`.
pub fn open_app(bundle_id: &str, apps: &[InstalledApp]) -> Result<(), SystemError> {
    if !valid_bundle_id(bundle_id) || !apps.iter().any(|a| a.bundle_id == bundle_id) {
        return Err(SystemError::Unavailable("not an installed app".into()));
    }
    let status = std::process::Command::new("/usr/bin/open")
        .arg("-b")
        .arg(bundle_id)
        .status()
        .map_err(|e| SystemError::Unavailable(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(SystemError::Unavailable(
            "macOS could not open the app".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_app(root: &Path, file: &str, id: &str, name: Option<&str>) {
        let contents = root.join(file).join("Contents");
        std::fs::create_dir_all(&contents).unwrap();
        let mut d = plist::Dictionary::new();
        d.insert("CFBundleIdentifier".into(), id.into());
        if let Some(n) = name {
            d.insert("CFBundleName".into(), n.into());
        }
        d.insert("CFBundleShortVersionString".into(), "1.2".into());
        plist::Value::Dictionary(d)
            .to_file_xml(contents.join("Info.plist"))
            .unwrap();
    }

    #[test]
    fn lists_bundles_sorted_once_each_and_only_opens_listed_ones() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fake_app(a.path(), "Zed.app", "dev.zed.Zed", Some("Zed"));
        fake_app(a.path(), "Notes Plus.app", "com.example.notes", None);
        fake_app(b.path(), "Zed copy.app", "dev.zed.Zed", Some("Zed copy"));
        std::fs::create_dir_all(a.path().join("Broken.app")).unwrap();
        std::fs::create_dir_all(a.path().join("folder")).unwrap();
        let apps = installed_apps(&[a.path().into(), b.path().into(), "/nope".into()]);
        let names: Vec<_> = apps.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(
            names,
            ["Notes Plus", "Zed"],
            "file stem when no name; duplicates dropped"
        );
        assert_eq!(apps[1].version.as_deref(), Some("1.2"));
        assert!(
            open_app("com.example.other", &apps).is_err(),
            "not installed"
        );
        assert!(open_app("-a Calculator", &apps).is_err());
        assert!(!valid_bundle_id("com.x;rm"));
        assert!(valid_bundle_id("com.apple.Safari"));
    }

    #[test]
    fn this_mac_has_system_apps() {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap();
        let apps = installed_apps(&app_roots(&home));
        assert!(apps.iter().any(
            |a| a.bundle_id == "com.apple.calculator" || a.bundle_id == "com.apple.Calculator"
        ));
    }
}
