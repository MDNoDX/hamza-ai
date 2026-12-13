//! File intelligence (Phase 7): the biggest files and exact duplicates under one folder the
//! owner picked. Read-only. Symlinks are never followed, the walk stays on one volume, hidden
//! folders and app/package bundles are skipped, and both a time and an entry budget apply.
//!
//! Duplicates are found in three steps so most files are never read: same size → same hash of
//! the first 64 KiB → same SHA-256 of the whole file.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileBudget {
    pub time: Duration,
    pub entries: u64,
    /// Total bytes the duplicate check may read.
    pub hash_bytes: u64,
}

impl Default for FileBudget {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(20),
            entries: 400_000,
            hash_bytes: 20 * 1024 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    pub path: PathBuf,
    pub bytes: u64,
    /// Last change, Unix seconds.
    pub modified: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DuplicateGroup {
    /// SHA-256 of the content, hex.
    pub hash: String,
    pub bytes: u64,
    /// Oldest first (the likely original).
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileReport {
    pub root: PathBuf,
    pub files: u64,
    pub bytes: u64,
    pub largest: Vec<FileEntry>,
    /// Biggest waste first (size × extra copies).
    pub duplicates: Vec<DuplicateGroup>,
    /// The time or entry budget ran out; numbers cover only what was seen.
    pub partial: bool,
}

/// Folders inside which nothing is looked at: bundles are one thing to the owner, and these
/// hold tool state, not their files.
fn skip_dir(name: &str) -> bool {
    name.starts_with('.')
        || name == "node_modules"
        || name == "target"
        || [
            ".app",
            ".photoslibrary",
            ".bundle",
            ".framework",
            ".xcodeproj",
            ".xcassets",
        ]
        .iter()
        .any(|ext| name.ends_with(ext))
}

const LARGEST: usize = 30;
const MAX_GROUPS: usize = 50;
/// Files smaller than this are not worth reporting as duplicates.
const MIN_DUP_BYTES: u64 = 64 * 1024;
const HEAD: usize = 64 * 1024;

pub fn scan(root: &Path, budget: FileBudget) -> std::io::Result<FileReport> {
    let started = Instant::now();
    let root_meta = std::fs::symlink_metadata(root)?;
    if !root_meta.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a folder",
        ));
    }
    let dev = root_meta.dev();
    let mut all: Vec<FileEntry> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0u64;
    let mut partial = false;
    'walk: while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            seen += 1;
            if seen > budget.entries || started.elapsed() > budget.time {
                partial = true;
                break 'walk;
            }
            let Ok(meta) = e.metadata() else { continue };
            if meta.dev() != dev {
                continue;
            }
            let ft = meta.file_type();
            if ft.is_symlink() {
                continue;
            }
            let name = e.file_name();
            if ft.is_dir() {
                if !skip_dir(&name.to_string_lossy()) {
                    stack.push(e.path());
                }
            } else if ft.is_file() {
                all.push(FileEntry {
                    path: e.path(),
                    bytes: meta.len(),
                    modified: meta.mtime(),
                });
            }
        }
    }
    let files = all.len() as u64;
    let bytes = all.iter().map(|f| f.bytes).sum();
    let mut largest = all.clone();
    largest.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    largest.truncate(LARGEST);

    let remaining = budget.time.saturating_sub(started.elapsed());
    let (duplicates, dup_partial) = find_duplicates(all, budget.hash_bytes, remaining);
    Ok(FileReport {
        root: root.to_path_buf(),
        files,
        bytes,
        largest,
        duplicates,
        partial: partial || dup_partial,
    })
}

fn hash_file(path: &Path, limit: Option<usize>) -> Option<(String, u64)> {
    let mut f = File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut read = 0u64;
    loop {
        let want = match limit {
            Some(l) => (l as u64).saturating_sub(read).min(buf.len() as u64) as usize,
            None => buf.len(),
        };
        if want == 0 {
            break;
        }
        let n = f.read(&mut buf[..want]).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        read += n as u64;
    }
    let hex = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Some((hex, read))
}

/// SHA-256 of the whole file, hex (`None` if it cannot be read).
pub fn content_hash(path: &Path) -> Option<String> {
    hash_file(path, None).map(|(h, _)| h)
}

fn find_duplicates(
    all: Vec<FileEntry>,
    byte_budget: u64,
    time: Duration,
) -> (Vec<DuplicateGroup>, bool) {
    let started = Instant::now();
    let mut by_size: HashMap<u64, Vec<FileEntry>> = HashMap::new();
    for f in all.into_iter().filter(|f| f.bytes >= MIN_DUP_BYTES) {
        by_size.entry(f.bytes).or_default().push(f);
    }
    // Biggest sizes first: they free the most space if the budget runs out.
    let mut sizes: Vec<(u64, Vec<FileEntry>)> =
        by_size.into_iter().filter(|(_, v)| v.len() > 1).collect();
    sizes.sort_by_key(|s| std::cmp::Reverse(s.0));
    let mut spent = 0u64;
    let mut partial = false;
    let mut groups = Vec::new();
    'sizes: for (size, same_size) in sizes {
        let mut by_head: HashMap<String, Vec<FileEntry>> = HashMap::new();
        for f in same_size {
            if started.elapsed() > time || spent > byte_budget {
                partial = true;
                break 'sizes;
            }
            if let Some((h, n)) = hash_file(&f.path, Some(HEAD)) {
                spent += n;
                by_head.entry(h).or_default().push(f);
            }
        }
        for (_, same_head) in by_head.into_iter().filter(|(_, v)| v.len() > 1) {
            let mut by_full: HashMap<String, Vec<FileEntry>> = HashMap::new();
            for f in same_head {
                if started.elapsed() > time || spent > byte_budget {
                    partial = true;
                    break 'sizes;
                }
                if let Some((h, n)) = hash_file(&f.path, None) {
                    spent += n;
                    by_full.entry(h).or_default().push(f);
                }
            }
            for (hash, mut files) in by_full.into_iter().filter(|(_, v)| v.len() > 1) {
                files.sort_by(|a, b| {
                    a.modified
                        .cmp(&b.modified)
                        .then_with(|| a.path.cmp(&b.path))
                });
                groups.push(DuplicateGroup {
                    hash,
                    bytes: size,
                    files,
                });
            }
        }
    }
    groups.sort_by(|a, b| {
        let waste = |g: &DuplicateGroup| g.bytes * (g.files.len() as u64 - 1);
        waste(b).cmp(&waste(a)).then_with(|| a.hash.cmp(&b.hash))
    });
    groups.truncate(MAX_GROUPS);
    (groups, partial)
}

/// Why a duplicate copy was not moved to the Trash.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DedupeError {
    #[error("the copy to keep and the copy to remove must be two different files")]
    SameFile,
    #[error("not a regular file (links and folders are never removed here)")]
    NotAFile,
    #[error("the files are no longer identical")]
    Changed,
    #[error("{0}")]
    Trash(String),
}

/// Move `remove` to the Trash only if it is a regular file whose whole content still equals
/// `keep`'s and `hash` (re-hashed now, not trusted from the scan), so one copy always stays.
pub fn trash_duplicate(remove: &Path, keep: &Path, hash: &str) -> Result<(), DedupeError> {
    let regular = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file());
    if !regular(remove) || !regular(keep) {
        return Err(DedupeError::NotAFile);
    }
    let (a, b) = (
        std::fs::canonicalize(remove).map_err(|_| DedupeError::NotAFile)?,
        std::fs::canonicalize(keep).map_err(|_| DedupeError::NotAFile)?,
    );
    let same_inode = |x: &Path, y: &Path| {
        let (Ok(m), Ok(n)) = (std::fs::metadata(x), std::fs::metadata(y)) else {
            return false;
        };
        m.dev() == n.dev() && m.ino() == n.ino()
    };
    // A hard link is the same data: removing "one" would remove nothing.
    if a == b || same_inode(&a, &b) {
        return Err(DedupeError::SameFile);
    }
    if content_hash(&b).as_deref() != Some(hash) || content_hash(&a).as_deref() != Some(hash) {
        return Err(DedupeError::Changed);
    }
    crate::storage::trash(&a).map_err(|e| DedupeError::Trash(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    #[test]
    fn finds_the_biggest_files_and_only_true_duplicates() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        write(&root.join("a/movie.mp4"), &big);
        write(&root.join("b/movie copy.mp4"), &big);
        write(&root.join("c/movie (2).mp4"), &big);
        // Same size and same first 64 KiB, different tail: not a duplicate.
        let mut near = big.clone();
        *near.last_mut().unwrap() ^= 1;
        write(&root.join("near.mp4"), &near);
        write(&root.join("small1.txt"), b"same");
        write(&root.join("small2.txt"), b"same");
        write(&root.join("huge.bin"), &vec![7u8; 600_000]);
        write(&root.join(".git/objects/x"), &big);
        write(&root.join("Tool.app/Contents/big"), &big);
        write(&root.join("node_modules/pkg/big"), &big);
        std::os::unix::fs::symlink(root.join("a/movie.mp4"), root.join("link.mp4")).unwrap();

        let r = scan(&root, FileBudget::default()).unwrap();
        assert!(!r.partial);
        assert_eq!(
            r.files, 7,
            "hidden, bundles, node_modules and links skipped"
        );
        assert_eq!(r.largest[0].path, root.join("huge.bin"));
        assert_eq!(
            r.duplicates.len(),
            1,
            "small files and near copies are not duplicates"
        );
        let g = &r.duplicates[0];
        assert_eq!(g.bytes, 300_000);
        assert_eq!(g.files.len(), 3);
        assert_eq!(
            content_hash(&root.join("a/movie.mp4")).as_deref(),
            Some(g.hash.as_str())
        );
        assert!(scan(&root.join("huge.bin"), FileBudget::default()).is_err());
    }

    #[test]
    fn a_duplicate_is_removed_only_while_an_identical_copy_stays() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        let (a, b, c) = (root.join("a.bin"), root.join("b.bin"), root.join("c.bin"));
        write(&a, &[1u8; 70_000]);
        write(&b, &[1u8; 70_000]);
        write(&c, &[2u8; 70_000]);
        let h = content_hash(&a).unwrap();
        assert_eq!(trash_duplicate(&a, &a, &h), Err(DedupeError::SameFile));
        std::fs::hard_link(&a, root.join("hard.bin")).unwrap();
        assert_eq!(
            trash_duplicate(&root.join("hard.bin"), &a, &h),
            Err(DedupeError::SameFile)
        );
        assert_eq!(trash_duplicate(&c, &a, &h), Err(DedupeError::Changed));
        std::os::unix::fs::symlink(&a, root.join("l.bin")).unwrap();
        assert_eq!(
            trash_duplicate(&root.join("l.bin"), &b, &h),
            Err(DedupeError::NotAFile)
        );
        // The keep copy changed since the scan: nothing is removed.
        write(&b, &[3u8; 70_000]);
        assert_eq!(trash_duplicate(&a, &b, &h), Err(DedupeError::Changed));
        assert!(a.exists() && b.exists());
    }

    #[test]
    fn a_tiny_budget_marks_the_report_partial() {
        let d = tempfile::tempdir().unwrap();
        for n in 0..20 {
            write(&d.path().join(format!("f{n}")), b"x");
        }
        let r = scan(
            d.path(),
            FileBudget {
                entries: 5,
                ..FileBudget::default()
            },
        )
        .unwrap();
        assert!(r.partial);
        assert!(r.files <= 5);
    }
}
