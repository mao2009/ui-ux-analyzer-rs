//! Bounded, symlink-aware file reading for untrusted repository trees.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use glob::Pattern;

/// Maximum bytes read from one file unless the caller lowers it.
pub const DEFAULT_MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Maximum files collected from one tree.
pub const DEFAULT_MAX_FILES: usize = 20_000;
/// Maximum directory depth during collection.
const MAX_DEPTH: usize = 64;
/// Maximum directory entries visited during collection.
const MAX_ENTRIES: usize = 200_000;

#[derive(Debug, thiserror::Error)]
pub enum FsError {
    #[error("cannot read {path}: {message}")]
    Io { path: String, message: String },
    #[error("path escapes the analysis root: {0}")]
    OutsideRoot(String),
    #[error("symlink is not followed: {0}")]
    Symlink(String),
    #[error("not a regular file: {0}")]
    NotRegularFile(String),
    #[error("file exceeds the size limit ({limit} bytes): {path}")]
    TooLarge { path: String, limit: u64 },
    #[error("file is not valid UTF-8: {0}")]
    InvalidUtf8(String),
    #[error("binary file (NUL byte) is not analyzed: {0}")]
    Binary(String),
    #[error("too many files under the analysis root (limit {0})")]
    TooManyFiles(usize),
    #[error("too many directory entries under the analysis root (limit {0})")]
    TooManyEntries(usize),
    #[error("directory tree is deeper than the supported limit: {0}")]
    TooDeep(String),
    #[error("file changed while it was being opened: {0}")]
    Changed(String),
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

/// Reads `relative` beneath `root`.
///
/// Guarantees: the path must be relative and stay under `root`; no component
/// may be a symlink; the target must be a regular file; size is bounded;
/// content must be UTF-8 and must not contain NUL bytes.
pub fn read_text(root: &Path, relative: &Path, max_bytes: u64) -> Result<String, FsError> {
    let root = root.canonicalize().map_err(|error| FsError::Io {
        path: display(root),
        message: error.to_string(),
    })?;
    if relative.is_absolute() {
        return Err(FsError::OutsideRoot(display(relative)));
    }
    for component in relative.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(FsError::OutsideRoot(display(relative)));
            }
        }
    }
    let mut current = root.clone();
    let components: Vec<_> = relative
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part),
            _ => None,
        })
        .collect();
    if components.is_empty() {
        return Err(FsError::NotRegularFile(display(relative)));
    }
    let mut final_lstat = None;
    for (index, part) in components.iter().enumerate() {
        current.push(part);
        let metadata = fs::symlink_metadata(&current).map_err(|error| FsError::Io {
            path: display(&current),
            message: error.to_string(),
        })?;
        if metadata.file_type().is_symlink() {
            return Err(FsError::Symlink(display(&current)));
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err(FsError::NotRegularFile(display(&current)));
        }
        if index + 1 == components.len() {
            if !metadata.is_file() {
                return Err(FsError::NotRegularFile(display(&current)));
            }
            final_lstat = Some(metadata);
        }
    }
    let mut file = fs::File::open(&current).map_err(|error| FsError::Io {
        path: display(&current),
        message: error.to_string(),
    })?;
    // fstat on the opened handle, so a swap after the checks above is caught.
    let metadata = file.metadata().map_err(|error| FsError::Io {
        path: display(&current),
        message: error.to_string(),
    })?;
    if !metadata.is_file() {
        return Err(FsError::NotRegularFile(display(&current)));
    }
    // The path was checked with lstat before opening. Compare the opened
    // handle with that check so a swap to a symlink/other file is detected.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Some(before) = &final_lstat {
            if before.dev() != metadata.dev() || before.ino() != metadata.ino() {
                return Err(FsError::Changed(display(&current)));
            }
        }
    }
    if metadata.len() > max_bytes {
        return Err(FsError::TooLarge {
            path: display(&current),
            limit: max_bytes,
        });
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| FsError::Io {
            path: display(&current),
            message: error.to_string(),
        })?;
    if bytes.len() as u64 > max_bytes {
        return Err(FsError::TooLarge {
            path: display(&current),
            limit: max_bytes,
        });
    }
    if bytes.contains(&0) {
        return Err(FsError::Binary(display(&current)));
    }
    String::from_utf8(bytes).map_err(|_| FsError::InvalidUtf8(display(&current)))
}

/// Checks the components of a write target beneath `root`.
///
/// Existing components must be directories (or a regular file for the last
/// component) and must never be symlinks. Missing trailing components are
/// allowed; the caller may create them. This is a best-effort check, not a
/// full TOCTOU defence.
pub fn ensure_write_target(root: &Path, relative: &Path) -> Result<(), FsError> {
    let root = root.canonicalize().map_err(|error| FsError::Io {
        path: display(root),
        message: error.to_string(),
    })?;
    if relative.is_absolute() {
        return Err(FsError::OutsideRoot(display(relative)));
    }
    let mut components: Vec<&std::ffi::OsStr> = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(part) => components.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(FsError::OutsideRoot(display(relative)));
            }
        }
    }
    let mut current = root;
    for (index, part) in components.iter().enumerate() {
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(FsError::Symlink(display(&current)));
                }
                if index + 1 < components.len() && !metadata.is_dir() {
                    return Err(FsError::NotRegularFile(display(&current)));
                }
                if index + 1 == components.len() && !metadata.is_file() {
                    return Err(FsError::NotRegularFile(display(&current)));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => {
                return Err(FsError::Io {
                    path: display(&current),
                    message: error.to_string(),
                })
            }
        }
    }
    Ok(())
}

/// Collects regular files under `root` matching `include` and not `exclude`.
/// Symlinks are never followed. Results are sorted for determinism.
pub fn collect_files(
    root: &Path,
    include: &[String],
    exclude: &[String],
) -> Result<Vec<PathBuf>, FsError> {
    let root = root.canonicalize().map_err(|error| FsError::Io {
        path: display(root),
        message: error.to_string(),
    })?;
    let include: Vec<Pattern> = include
        .iter()
        .filter_map(|pattern| Pattern::new(pattern).ok())
        .collect();
    let exclude: Vec<Pattern> = exclude
        .iter()
        .filter_map(|pattern| Pattern::new(pattern).ok())
        .collect();
    let mut files = Vec::new();
    let mut visited = 0usize;
    let mut stack = vec![(root.clone(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err(FsError::TooDeep(display(&dir)));
        }
        let entries = fs::read_dir(&dir).map_err(|error| FsError::Io {
            path: display(&dir),
            message: error.to_string(),
        })?;
        for entry in entries {
            visited += 1;
            if visited > MAX_ENTRIES {
                return Err(FsError::TooManyEntries(MAX_ENTRIES));
            }
            let entry = entry.map_err(|error| FsError::Io {
                path: display(&dir),
                message: error.to_string(),
            })?;
            let path = entry.path();
            let relative = path.strip_prefix(&root).unwrap_or(&path);
            let relative_str = relative.to_string_lossy().replace('\\', "/");
            if exclude.iter().any(|pattern| pattern.matches(&relative_str)) {
                continue;
            }
            let file_type = entry.file_type().map_err(|error| FsError::Io {
                path: display(&path),
                message: error.to_string(),
            })?;
            let included = include.iter().any(|pattern| pattern.matches(&relative_str));
            if file_type.is_symlink() {
                // Never follow symlinks: a swapped link must not remove a file
                // from analysis silently.
                return Err(FsError::Symlink(display(&path)));
            }
            if file_type.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if !file_type.is_file() {
                if included {
                    return Err(FsError::NotRegularFile(display(&path)));
                }
                continue;
            }
            if included {
                files.push(relative.to_path_buf());
                if files.len() > DEFAULT_MAX_FILES {
                    return Err(FsError::TooManyFiles(DEFAULT_MAX_FILES));
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tempdir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uiux-fs-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    #[cfg(unix)]
    fn collection_rejects_a_symlink_instead_of_skipping_it() {
        let dir = tempdir("collect-symlink");
        fs::write(dir.join("real.ui.json"), "{}").unwrap();
        std::os::unix::fs::symlink(dir.join("real.ui.json"), dir.join("link.ui.json")).unwrap();
        assert!(matches!(
            collect_files(&dir, &["**/*.ui.json".into()], &[]),
            Err(FsError::Symlink(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_regular_file() {
        let dir = tempdir("read");
        fs::write(dir.join("a.json"), "{\"a\":1}").unwrap();
        assert_eq!(
            read_text(&dir, Path::new("a.json"), 1024).unwrap(),
            "{\"a\":1}"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_parent_traversal() {
        let dir = tempdir("traversal");
        fs::write(dir.join("a.json"), "x").unwrap();
        assert!(matches!(
            read_text(&dir, Path::new("../a.json"), 1024),
            Err(FsError::OutsideRoot(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn rejects_symlink_file() {
        let dir = tempdir("symlink");
        fs::write(dir.join("real.json"), "x").unwrap();
        std::os::unix::fs::symlink(dir.join("real.json"), dir.join("link.json")).unwrap();
        assert!(matches!(
            read_text(&dir, Path::new("link.json"), 1024),
            Err(FsError::Symlink(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn rejects_symlinked_parent_directory() {
        let dir = tempdir("parent-symlink");
        fs::create_dir_all(dir.join("real")).unwrap();
        fs::write(dir.join("real/a.json"), "x").unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("alias")).unwrap();
        assert!(matches!(
            read_text(&dir, Path::new("alias/a.json"), 1024),
            Err(FsError::Symlink(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn rejects_fifo() {
        let dir = tempdir("fifo");
        let status = std::process::Command::new("mkfifo")
            .arg(dir.join("pipe"))
            .status()
            .unwrap();
        assert!(status.success());
        assert!(matches!(
            read_text(&dir, Path::new("pipe"), 1024),
            Err(FsError::NotRegularFile(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_too_large_and_binary() {
        let dir = tempdir("size");
        let mut file = fs::File::create(dir.join("big")).unwrap();
        file.write_all(&[b'a'; 64]).unwrap();
        assert!(matches!(
            read_text(&dir, Path::new("big"), 10),
            Err(FsError::TooLarge { .. })
        ));
        fs::write(dir.join("bin"), b"abc\0def").unwrap();
        assert!(matches!(
            read_text(&dir, Path::new("bin"), 1024),
            Err(FsError::Binary(_))
        ));
        fs::write(dir.join("bad"), [0xff, 0xfe]).unwrap();
        assert!(matches!(
            read_text(&dir, Path::new("bad"), 1024),
            Err(FsError::InvalidUtf8(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn write_target_rejects_symlinked_parent() {
        let dir = tempdir("write-symlink");
        fs::create_dir_all(dir.join("outside")).unwrap();
        std::os::unix::fs::symlink(dir.join("outside"), dir.join("link")).unwrap();
        assert!(matches!(
            ensure_write_target(&dir, Path::new("link/ui-ux.contract.json")),
            Err(FsError::Symlink(_))
        ));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn write_target_allows_missing_relative_path() {
        let dir = tempdir("write-missing");
        assert!(ensure_write_target(&dir, Path::new("a/b/c.json")).is_ok());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn collection_is_sorted() {
        let dir = tempdir("collect");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("b.ui.json"), "{}").unwrap();
        fs::write(dir.join("sub/a.ui.json"), "{}").unwrap();
        fs::write(dir.join("ignored.txt"), "{}").unwrap();
        let files = collect_files(&dir, &["**/*.ui.json".into()], &[]).unwrap();
        assert_eq!(
            files,
            vec![PathBuf::from("b.ui.json"), PathBuf::from("sub/a.ui.json")]
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
