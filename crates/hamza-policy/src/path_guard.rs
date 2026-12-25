//! Path canonicalization, protected roots and symlink handling (SECURITY_ARCHITECTURE §5).

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PathError {
    #[error("path must be absolute: {0}")]
    NotAbsolute(PathBuf),
    #[error("path contains a NUL byte or is empty")]
    Malformed,
    #[error("path has an unresolvable '..' or '.' component after its existing prefix: {0}")]
    UnresolvableComponent(PathBuf),
    #[error("path has no final component: {0}")]
    NoFileName(PathBuf),
    #[error("path is inside protected root {root}: {path}")]
    Protected { path: PathBuf, root: PathBuf },
    #[error("path changed between check and use: expected {expected}, now {actual}")]
    Changed { expected: PathBuf, actual: PathBuf },
    #[error("i/o error while resolving {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// How the final path component is treated when it is a symlink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    /// Resolve the final component too (reading a file through a link).
    FollowFinal,
    /// Act on the link itself, never its target (deleting/moving a link). Parent directories
    /// are still canonicalized.
    OnLink,
}

/// A path after canonicalization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPath {
    /// Canonical path (with `OnLink`: canonical parent + original final name).
    pub path: PathBuf,
    pub exists: bool,
    /// True when the final component itself is a symlink (only meaningful with `OnLink`).
    pub is_symlink: bool,
}

/// Canonicalizes paths and knows which roots are protected or sensitive.
#[derive(Debug, Clone)]
pub struct PathGuard {
    protected: Vec<PathBuf>,
    /// Sub-trees of protected roots that are not themselves protected (e.g. `/usr/local`).
    exceptions: Vec<PathBuf>,
    /// Reading anything here escalates to HIGH_IMPACT.
    sensitive: Vec<PathBuf>,
    /// Directory names that are protected wherever they appear (e.g. `.git`).
    protected_names: Vec<String>,
}

impl PathGuard {
    /// An empty guard; use the builder methods to add roots.
    pub fn new() -> Self {
        Self {
            protected: Vec::new(),
            exceptions: Vec::new(),
            sensitive: Vec::new(),
            protected_names: Vec::new(),
        }
    }

    /// The default rules of the system HAMZA runs on.
    pub fn system_defaults(home: &Path) -> Self {
        if cfg!(windows) {
            Self::windows_defaults(home)
        } else {
            Self::macos_defaults(home)
        }
    }

    /// Default Windows rules: system and program folders cannot be modified; stored
    /// credentials and browser profiles are secret.
    pub fn windows_defaults(home: &Path) -> Self {
        let dir = |var: &str, usual: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| PathBuf::from(usual))
        };
        let mut guard = Self::new()
            .protect(dir("SystemRoot", r"C:\Windows"))
            .protect(dir("ProgramFiles", r"C:\Program Files"))
            .protect(dir("ProgramFiles(x86)", r"C:\Program Files (x86)"))
            .protect(dir("ProgramData", r"C:\ProgramData"))
            .protect_name(".git")
            .protect_name("$Recycle.Bin")
            .protect_name("System Volume Information")
            .protect(home.join("NTUSER.DAT"));
        for app_data in ["Local", "Roaming"] {
            let microsoft = home.join("AppData").join(app_data).join("Microsoft");
            for sub in ["Credentials", "Crypto", "Protect", "Vault"] {
                let secret = microsoft.join(sub);
                guard = guard.protect(&secret).sensitive(&secret);
            }
        }
        for sub in [
            &["AppData", "Local", "Google", "Chrome", "User Data"][..],
            &["AppData", "Local", "Microsoft", "Edge", "User Data"],
            &["AppData", "Local", "BraveSoftware"],
            &["AppData", "Roaming", "Mozilla", "Firefox"],
            &[".ssh"],
            &[".gnupg"],
        ] {
            guard = guard.sensitive(sub.iter().fold(home.to_path_buf(), |p, s| p.join(s)));
        }
        guard
    }

    /// Default macOS rules from SECURITY_ARCHITECTURE §5 for the given home directory.
    pub fn macos_defaults(home: &Path) -> Self {
        let mut guard = Self::new()
            .protect("/System")
            .protect("/usr")
            .except("/usr/local")
            .protect("/bin")
            .protect("/sbin")
            .protect("/Library/Apple")
            .protect_name(".git");
        for sub in [
            "Library/Keychains",
            "Library/Mail",
            "Library/Messages",
            "Pictures/Photos Library.photoslibrary",
        ] {
            guard = guard.protect(home.join(sub)).sensitive(home.join(sub));
        }
        for sub in [".ssh", ".gnupg"] {
            guard = guard.sensitive(home.join(sub));
        }
        guard
    }

    pub fn protect(mut self, root: impl AsRef<Path>) -> Self {
        self.protected.push(canonical_or_raw(root.as_ref()));
        self
    }

    pub fn except(mut self, root: impl AsRef<Path>) -> Self {
        self.exceptions.push(canonical_or_raw(root.as_ref()));
        self
    }

    pub fn sensitive(mut self, root: impl AsRef<Path>) -> Self {
        self.sensitive.push(canonical_or_raw(root.as_ref()));
        self
    }

    pub fn protect_name(mut self, name: &str) -> Self {
        self.protected_names.push(name.to_owned());
        self
    }

    /// Canonicalize `input`. Works for paths that do not exist yet: the nearest existing
    /// ancestor is canonicalized and the remaining components are appended, which must all be
    /// plain names (a `..` after a missing directory cannot be resolved safely).
    pub fn resolve(&self, input: &Path, mode: LinkMode) -> Result<ResolvedPath, PathError> {
        validate_input(input)?;
        match mode {
            LinkMode::FollowFinal => {
                let path = canonicalize_lenient(input)?;
                let exists = path.exists();
                Ok(ResolvedPath {
                    path,
                    exists,
                    is_symlink: false,
                })
            }
            LinkMode::OnLink => {
                let name = match input.components().next_back() {
                    Some(Component::Normal(name)) => name.to_owned(),
                    _ => return Err(PathError::NoFileName(input.to_path_buf())),
                };
                let parent = input
                    .parent()
                    .ok_or_else(|| PathError::NoFileName(input.to_path_buf()))?;
                let parent = canonicalize_lenient(parent)?;
                let path = parent.join(&name);
                let (exists, is_symlink) = match fs::symlink_metadata(&path) {
                    Ok(meta) => (true, meta.file_type().is_symlink()),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => (false, false),
                    Err(source) => return Err(PathError::Io { path, source }),
                };
                let name = name.to_string_lossy();
                if cfg!(windows)
                    && exists
                    && looks_like_short_name(&name)
                    && !is_listed(&parent, &name).map_err(|source| PathError::Io {
                        path: parent.clone(),
                        source,
                    })?
                {
                    return Err(PathError::Malformed);
                }
                Ok(ResolvedPath {
                    path,
                    exists,
                    is_symlink,
                })
            }
        }
    }

    /// Returns the protected root that contains `canonical`, if any.
    pub fn protected_root(&self, canonical: &Path) -> Option<PathBuf> {
        if let Some(share) = off_disk(canonical) {
            return Some(share);
        }
        // Exceptions widen what is allowed, so they match exactly (case-sensitive): folding
        // may only ever widen deny lists. On a case-insensitive volume canonicalize already
        // returns the on-disk case for existing paths.
        if self.exceptions.iter().any(|e| canonical.starts_with(e)) {
            // Exceptions only lift the root they are nested in; names like `.git` still apply.
            return self.protected_name_in(canonical);
        }
        if let Some(root) = self
            .protected
            .iter()
            .find(|r| starts_with_fold(canonical, r))
        {
            return Some(root.clone());
        }
        self.protected_name_in(canonical)
    }

    pub fn is_sensitive(&self, canonical: &Path) -> bool {
        off_disk(canonical).is_some()
            || self
                .sensitive
                .iter()
                .any(|r| starts_with_fold(canonical, r))
    }

    /// Resolve a target that is about to be modified and reject protected locations.
    pub fn check_modify(&self, input: &Path, mode: LinkMode) -> Result<ResolvedPath, PathError> {
        let resolved = self.resolve(input, mode)?;
        if let Some(root) = self.protected_root(&resolved.path) {
            return Err(PathError::Protected {
                path: resolved.path,
                root,
            });
        }
        Ok(resolved)
    }

    /// Re-resolve right before execution (TOCTOU guard): the path must still resolve to the
    /// same canonical location it had when the decision was made.
    pub fn recheck(
        &self,
        input: &Path,
        mode: LinkMode,
        expected: &ResolvedPath,
    ) -> Result<ResolvedPath, PathError> {
        let now = self.resolve(input, mode)?;
        if now.path != expected.path || now.is_symlink != expected.is_symlink {
            return Err(PathError::Changed {
                expected: expected.path.clone(),
                actual: now.path,
            });
        }
        Ok(now)
    }

    fn protected_name_in(&self, canonical: &Path) -> Option<PathBuf> {
        let mut prefix = PathBuf::new();
        for component in canonical.components() {
            prefix.push(component);
            if let Component::Normal(name) = component
                && self
                    .protected_names
                    .iter()
                    .any(|n| name.as_encoded_bytes().eq_ignore_ascii_case(n.as_bytes()))
            {
                return Some(prefix);
            }
        }
        None
    }
}

impl Default for PathGuard {
    fn default() -> Self {
        Self::new()
    }
}

/// Component-wise prefix test that ignores ASCII case. macOS volumes are case-insensitive by
/// default and `canonicalize` only fixes the case of components that already exist, so a
/// not-yet-existing `.GIT/hooks` or `library/keychains` must still match. Over-matching on a
/// case-sensitive volume only makes the guard stricter.
fn starts_with_fold(path: &Path, root: &Path) -> bool {
    let mut path = path.components();
    root.components().all(|r| {
        path.next().is_some_and(|p| match (drive(p), drive(r)) {
            (Some(a), Some(b)) => a == b,
            _ => p
                .as_os_str()
                .as_encoded_bytes()
                .eq_ignore_ascii_case(r.as_os_str().as_encoded_bytes()),
        })
    })
}

/// The drive letter of a Windows prefix: `C:` and `\\?\C:` are the same place.
fn drive(c: Component<'_>) -> Option<u8> {
    match c {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some(d.to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    }
}

/// Windows network shares and device paths (`\\server\share`, `\\.\pipe`): another name for a
/// place the rules may cover (`\\localhost\C$`), so HAMZA treats them as protected and secret.
fn off_disk(path: &Path) -> Option<PathBuf> {
    match path.components().next() {
        Some(c @ Component::Prefix(p)) if drive(c).is_none() => Some(PathBuf::from(p.as_os_str())),
        _ => None,
    }
}

/// A file name Windows would read as something else: a stream (`.git::$INDEX_ALLOCATION`), a
/// device (`NUL`), or a name whose trailing dots or spaces it drops (`.git.` opens `.git`).
fn misread_by_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let numbered = |p: &str| {
        stem.get(..3).is_some_and(|s| s.eq_ignore_ascii_case(p)) && stem.chars().count() == 4
    };
    name.ends_with(['.', ' '])
        || name.contains(|c: char| c < ' ' || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*'))
        || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
            .iter()
            .any(|d| stem.eq_ignore_ascii_case(d))
        || numbered("COM")
        || numbered("LPT")
}

/// Windows' short alias of a longer name (`GIT~1` is `.git`). Following a path expands it; a
/// final name that is kept as written must not be one.
fn looks_like_short_name(name: &str) -> bool {
    name.split('~')
        .skip(1)
        .any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// True when the folder lists `name` itself, so it is a real name and no alias.
fn is_listed(parent: &Path, name: &str) -> io::Result<bool> {
    for entry in fs::read_dir(parent)? {
        if entry?.file_name().to_string_lossy().to_lowercase() == name.to_lowercase() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn validate_input(input: &Path) -> Result<(), PathError> {
    let raw = input.as_os_str();
    if raw.is_empty() || raw.as_encoded_bytes().contains(&0) {
        return Err(PathError::Malformed);
    }
    if !input.is_absolute() {
        return Err(PathError::NotAbsolute(input.to_path_buf()));
    }
    // Before anything touches the path: only looking at a share already signs in to its server
    // with the owner's Windows account.
    if cfg!(windows)
        && (off_disk(input).is_some()
            || input.components().any(
                |c| matches!(c, Component::Normal(n) if n.to_str().is_none_or(misread_by_windows)),
            ))
    {
        return Err(PathError::Malformed);
    }
    Ok(())
}

/// Canonicalize the longest existing prefix, then append the rest as plain names.
fn canonicalize_lenient(input: &Path) -> Result<PathBuf, PathError> {
    let mut existing = input.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    loop {
        match dunce::canonicalize(&existing) {
            Ok(mut canonical) => {
                for name in rest.iter().rev() {
                    canonical.push(name);
                }
                return Ok(canonical);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                match existing.components().next_back() {
                    Some(Component::Normal(name)) => rest.push(name.to_owned()),
                    _ => return Err(PathError::UnresolvableComponent(input.to_path_buf())),
                }
                if !existing.pop() {
                    return Err(PathError::UnresolvableComponent(input.to_path_buf()));
                }
            }
            Err(source) => {
                return Err(PathError::Io {
                    path: existing,
                    source,
                });
            }
        }
    }
}

/// Canonical form of a rule root. A root that does not exist yet (e.g. `~/.ssh` created after
/// start) still gets its existing ancestors canonicalized, so it matches canonical targets
/// later even when an ancestor is a symlink (macOS `/var` -> `/private/var`).
fn canonical_or_raw(path: &Path) -> PathBuf {
    if let Ok(c) = dunce::canonicalize(path) {
        return c;
    }
    let mut rest = Vec::new();
    let mut cur = path;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            rest.push(name.to_owned());
        } else {
            break;
        }
        if let Ok(c) = dunce::canonicalize(parent) {
            return rest.iter().rev().fold(c, |acc, n| acc.join(n));
        }
        cur = parent;
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    /// Needs the right to make links (an administrator, or Windows developer mode).
    #[cfg(windows)]
    fn symlink(target: impl AsRef<Path>, link: impl AsRef<Path>) -> io::Result<()> {
        if target.as_ref().is_dir() {
            std::os::windows::fs::symlink_dir(target, link)
        } else {
            std::os::windows::fs::symlink_file(target, link)
        }
    }
    use tempfile::TempDir;

    #[test]
    fn a_rule_root_that_does_not_exist_yet_still_matches_canonical_targets() {
        let dir = tempfile::tempdir().unwrap();
        // The raw temp path goes through the /var symlink on macOS.
        let guard = PathGuard::new().sensitive(dir.path().join(".ssh"));
        let root = dunce::canonicalize(dir.path()).unwrap();
        assert!(guard.is_sensitive(&root.join(".ssh/id_ed25519")));
        assert!(!guard.is_sensitive(&root.join("ssh")));
    }

    fn tmp() -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        // macOS: /var/folders/... is a symlink into /private/var.
        let root = dunce::canonicalize(dir.path()).unwrap();
        (dir, root)
    }

    #[test]
    fn rejects_relative_and_malformed_paths() {
        let guard = PathGuard::new();
        assert!(matches!(
            guard.resolve(Path::new("relative/file"), LinkMode::FollowFinal),
            Err(PathError::NotAbsolute(_))
        ));
        assert!(matches!(
            guard.resolve(Path::new(""), LinkMode::FollowFinal),
            Err(PathError::Malformed)
        ));
    }

    #[test]
    fn dotdot_escape_is_resolved_before_root_check() {
        let (_d, root) = tmp();
        let protected = root.join("protected");
        let work = root.join("work");
        fs::create_dir_all(&protected).unwrap();
        fs::create_dir_all(&work).unwrap();
        let guard = PathGuard::new().protect(&protected);

        let sneaky = work.join("../protected/secret.txt");
        let err = guard
            .check_modify(&sneaky, LinkMode::FollowFinal)
            .unwrap_err();
        assert!(matches!(err, PathError::Protected { .. }), "{err}");

        let ok = guard
            .check_modify(&work.join("./notes.txt"), LinkMode::FollowFinal)
            .unwrap();
        assert_eq!(ok.path, work.join("notes.txt"));
        assert!(!ok.exists);
    }

    #[test]
    fn nonexistent_target_is_canonicalized_through_existing_ancestor() {
        let (_d, root) = tmp();
        let guard = PathGuard::new();
        let resolved = guard
            .resolve(&root.join("a/b/c.txt"), LinkMode::FollowFinal)
            .unwrap();
        assert_eq!(resolved.path, root.join("a/b/c.txt"));
        assert!(!resolved.exists);

        let dotted = guard.resolve(&root.join("missing/../x"), LinkMode::FollowFinal);
        if cfg!(windows) {
            // Windows itself removes `..` from the text before it looks at the disk.
            assert_eq!(dotted.unwrap().path, root.join("x"));
        } else {
            // `..` below a missing directory cannot be resolved safely.
            let err = dotted.unwrap_err();
            assert!(matches!(err, PathError::UnresolvableComponent(_)), "{err}");
        }
    }

    #[test]
    fn symlink_into_protected_root_is_caught_when_following() {
        let (_d, root) = tmp();
        let protected = root.join("keychains");
        fs::create_dir_all(&protected).unwrap();
        fs::write(protected.join("login.keychain-db"), b"x").unwrap();
        let link = root.join("innocent-link");
        symlink(&protected, &link).unwrap();
        let guard = PathGuard::new().protect(&protected);

        let err = guard
            .check_modify(&link.join("login.keychain-db"), LinkMode::FollowFinal)
            .unwrap_err();
        assert!(matches!(err, PathError::Protected { .. }));
    }

    #[test]
    fn on_link_mode_acts_on_the_link_not_its_target() {
        let (_d, root) = tmp();
        let protected = root.join("protected");
        fs::create_dir_all(&protected).unwrap();
        let target = protected.join("data.txt");
        fs::write(&target, b"x").unwrap();
        let link = root.join("link-to-data");
        symlink(&target, &link).unwrap();
        let guard = PathGuard::new().protect(&protected);

        // Deleting the link is allowed: it lives outside the protected root.
        let resolved = guard.check_modify(&link, LinkMode::OnLink).unwrap();
        assert_eq!(resolved.path, link);
        assert!(resolved.exists);
        assert!(resolved.is_symlink);

        // Following it would touch the protected target.
        assert!(guard.check_modify(&link, LinkMode::FollowFinal).is_err());
    }

    #[test]
    fn dangling_symlink_is_reported_as_existing_link() {
        let (_d, root) = tmp();
        let link = root.join("dangling");
        symlink(root.join("nowhere"), &link).unwrap();
        let resolved = PathGuard::new().resolve(&link, LinkMode::OnLink).unwrap();
        assert!(resolved.exists);
        assert!(resolved.is_symlink);
    }

    #[test]
    fn protected_names_apply_anywhere_and_prefixes_are_component_wise() {
        let (_d, root) = tmp();
        let repo = root.join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        let guard = PathGuard::new()
            .protect_name(".git")
            .protect(root.join("Mail"));

        assert!(
            guard
                .check_modify(&repo.join(".git/config"), LinkMode::FollowFinal)
                .is_err()
        );
        assert!(
            guard
                .check_modify(&repo.join("src/main.rs"), LinkMode::FollowFinal)
                .is_ok()
        );
        // "/Mailbox" must not match protected root "/Mail".
        assert!(
            guard
                .check_modify(&root.join("Mailbox/x"), LinkMode::FollowFinal)
                .is_ok()
        );
    }

    #[test]
    fn protection_ignores_case_for_not_yet_existing_paths() {
        let (_d, root) = tmp();
        let repo = root.join("repo");
        fs::create_dir_all(&repo).unwrap();
        // Neither `.git` nor `Keychains` exists yet, so canonicalize cannot fix the case.
        let guard = PathGuard::new()
            .protect_name(".git")
            .protect(root.join("Library/Keychains"))
            .sensitive(root.join(".ssh"));
        assert!(
            guard
                .check_modify(&repo.join(".GIT/hooks/pre-commit"), LinkMode::FollowFinal)
                .is_err()
        );
        assert!(
            guard
                .check_modify(&root.join("library/KEYCHAINS/x"), LinkMode::FollowFinal)
                .is_err()
        );
        assert!(guard.is_sensitive(&root.join(".SSH/id_ed25519")));
        // Prefix matching stays component-wise.
        assert!(
            guard
                .check_modify(
                    &root.join("Library/KeychainsBackup/x"),
                    LinkMode::FollowFinal
                )
                .is_ok()
        );
    }

    #[test]
    fn names_windows_would_read_as_something_else() {
        for bad in [
            ".git.",
            ".git ",
            ".git::$INDEX_ALLOCATION",
            "a:b",
            "NUL",
            "nul.txt",
            "com1",
            "LPT9.log",
            "a\u{1}",
            "CONOUT$",
        ] {
            assert!(misread_by_windows(bad), "{bad:?}");
        }
        for good in [
            "hisobot.docx",
            ".gitignore",
            "comic",
            "console.log",
            "Oʻzbek matn",
            "lpt",
        ] {
            assert!(!misread_by_windows(good), "{good:?}");
        }
    }

    #[test]
    fn short_aliases_are_told_from_real_names() {
        for alias in ["GIT~1", "PROGRA~2", "a~b~3.TXT"] {
            assert!(looks_like_short_name(alias), "{alias}");
        }
        for name in ["~$hisobot.docx", "backup~", "notes"] {
            assert!(!looks_like_short_name(name), "{name}");
        }
        let (_d, root) = tmp();
        fs::write(root.join("Report~1.txt"), "").unwrap();
        assert!(is_listed(&root, "REPORT~1.TXT").unwrap());
        assert!(!is_listed(&root, "OTHER~1.TXT").unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn shares_and_short_aliases_are_refused() {
        for share in [
            r"\\server\share\a",
            r"\\?\UNC\server\share\a",
            r"\\.\pipe\x",
        ] {
            for mode in [LinkMode::FollowFinal, LinkMode::OnLink] {
                let got = PathGuard::new().resolve(Path::new(share), mode);
                assert!(matches!(got, Err(PathError::Malformed)), "{share}: {got:?}");
            }
        }
        // A share to the kernel, but no absolute path to us.
        let kernel = Path::new(r"\??\UNC\server\share\a");
        let got = PathGuard::new().resolve(kernel, LinkMode::OnLink);
        assert!(matches!(got, Err(PathError::NotAbsolute(_))), "{got:?}");
        // `C:\Program Files` has the alias `PROGRA~1` on every PC that makes aliases.
        let alias = Path::new(r"C:\PROGRA~1");
        if alias.exists() {
            let guard = PathGuard::new().protect(r"C:\Program Files");
            assert!(guard.check_modify(alias, LinkMode::OnLink).is_err());
            assert!(guard.check_modify(alias, LinkMode::FollowFinal).is_err());
        }
        // A real file with such a name still works.
        let (_d, root) = tmp();
        let real = root.join("Report~1.txt");
        fs::write(&real, "").unwrap();
        assert!(
            PathGuard::new()
                .resolve(&real, LinkMode::OnLink)
                .unwrap()
                .exists
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_defaults_cover_every_spelling_of_a_place() {
        let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let guard = PathGuard::system_defaults(&home);
        for p in [
            r"C:\Windows\System32\drivers\etc\hosts",
            r"c:\windows\new.txt",
            r"\\?\C:\Windows\new.txt",
            r"\\localhost\C$\Users\x",
            r"C:\Program Files\x.txt",
        ] {
            assert!(guard.protected_root(Path::new(p)).is_some(), "{p}");
        }
        assert!(guard.is_sensitive(&home.join(r".ssh\id_ed25519")));
        assert!(guard.is_sensitive(Path::new(r"\\server\share\a")));
        assert!(
            guard
                .protected_root(&home.join(r"Documents\a.txt"))
                .is_none()
        );
        assert!(!guard.is_sensitive(&home.join(r"Documents\a.txt")));
        for p in [r"C:\x\.git.\hooks", r"C:\x\.git::$INDEX_ALLOCATION\a"] {
            assert!(
                guard
                    .check_modify(Path::new(p), LinkMode::FollowFinal)
                    .is_err(),
                "{p}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn exceptions_lift_only_their_subtree() {
        let guard = PathGuard::new().protect("/usr").except("/usr/local");
        assert!(guard.protected_root(Path::new("/usr/bin/true")).is_some());
        assert!(
            guard
                .protected_root(Path::new("/usr/local/bin/x"))
                .is_none()
        );
        // Case folding never widens an exception (a distinct dir on case-sensitive volumes).
        assert!(
            guard
                .protected_root(Path::new("/usr/LOCAL/bin/x"))
                .is_some()
        );
        assert!(guard.protected_root(Path::new("/USR/bin/true")).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn macos_defaults_protect_system_and_keychains() {
        let home = Path::new("/Users/someone");
        let guard = PathGuard::macos_defaults(home);
        assert!(guard.protected_root(Path::new("/System/Library")).is_some());
        assert!(guard.protected_root(Path::new("/bin/ls")).is_some());
        assert!(
            guard
                .protected_root(&home.join("Library/Keychains/login.keychain-db"))
                .is_some()
        );
        assert!(guard.is_sensitive(&home.join(".ssh/id_ed25519")));
        assert!(
            guard
                .protected_root(&home.join("Documents/a.txt"))
                .is_none()
        );
    }

    #[test]
    fn recheck_detects_directory_swapped_for_symlink() {
        let (_d, root) = tmp();
        let work = root.join("work");
        let elsewhere = root.join("elsewhere");
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        let guard = PathGuard::new();
        let input = work.join("file.txt");
        let decided = guard.resolve(&input, LinkMode::FollowFinal).unwrap();

        // Attacker swaps the directory for a symlink between decision and execution.
        fs::remove_dir(&work).unwrap();
        symlink(&elsewhere, &work).unwrap();

        let err = guard
            .recheck(&input, LinkMode::FollowFinal, &decided)
            .unwrap_err();
        assert!(matches!(err, PathError::Changed { .. }), "{err}");
    }
}
