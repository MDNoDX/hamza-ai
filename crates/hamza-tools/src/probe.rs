use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::Dependency;

/// Checks whether a dependency is present on this machine.
pub trait DependencyProbe {
    fn is_satisfied(&self, dep: &Dependency) -> bool;
}

/// Real probe. Only binaries are checked so far; Keychain keys, workers, TCC permissions and
/// models have no checker yet and therefore always report "missing" (never a false "present").
#[derive(Debug, Clone)]
pub struct SystemProbe {
    search_dirs: Vec<PathBuf>,
}

/// GUI apps launched from Finder get a minimal PATH, so Homebrew dirs are added explicitly.
const WELL_KNOWN_DIRS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"];

impl SystemProbe {
    /// PATH from the environment plus well-known install dirs.
    pub fn from_env() -> Self {
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        for d in WELL_KNOWN_DIRS {
            let d = PathBuf::from(d);
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        Self::with_dirs(dirs)
    }

    pub fn with_dirs(search_dirs: Vec<PathBuf>) -> Self {
        Self { search_dirs }
    }

    /// Absolute path of an executable named `name`, if found.
    pub fn find_binary(&self, name: &str) -> Option<PathBuf> {
        // Bare names only: never resolve a path the caller passed in.
        if name.is_empty()
            || name.contains('/')
            || Path::new(name).file_name() != Some(OsStr::new(name))
        {
            return None;
        }
        self.search_dirs
            .iter()
            .filter(|d| d.is_absolute())
            .map(|d| d.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
            .find(|p| is_executable_file(p))
    }
}

impl DependencyProbe for SystemProbe {
    fn is_satisfied(&self, dep: &Dependency) -> bool {
        match dep {
            Dependency::Binary { name } => self.find_binary(name).is_some(),
            Dependency::ApiKey { .. }
            | Dependency::Worker { .. }
            | Dependency::Permission { .. }
            | Dependency::Model { .. } => false,
        }
    }
}

#[cfg(unix)]
fn is_executable_file(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable_file(p: &Path) -> bool {
    p.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn finds_only_executable_regular_files() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("tool");
        fs::write(&exe, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let plain = dir.path().join("notes");
        fs::write(&plain, b"x").unwrap();
        fs::create_dir(dir.path().join("subdir")).unwrap();

        let probe = SystemProbe::with_dirs(vec![dir.path().to_path_buf()]);
        assert_eq!(probe.find_binary("tool"), Some(exe));
        assert_eq!(probe.find_binary("notes"), None);
        assert_eq!(probe.find_binary("subdir"), None);
        assert_eq!(probe.find_binary("absent"), None);
    }

    #[test]
    fn rejects_names_with_paths_and_relative_search_dirs() {
        let probe = SystemProbe::with_dirs(vec![PathBuf::from("relative")]);
        assert_eq!(probe.find_binary("../sh"), None);
        assert_eq!(probe.find_binary("/bin/sh"), None);
        assert_eq!(probe.find_binary(""), None);
        assert_eq!(probe.find_binary("sh"), None);
    }

    #[test]
    fn system_probe_finds_sh_and_never_claims_unchecked_deps() {
        let probe = SystemProbe::from_env();
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        assert!(probe.is_satisfied(&Dependency::Binary { name: shell.into() }));
        assert!(!probe.is_satisfied(&Dependency::ApiKey {
            provider: "anthropic".into()
        }));
        assert!(!probe.is_satisfied(&Dependency::Permission {
            name: "Accessibility".into()
        }));
    }
}
