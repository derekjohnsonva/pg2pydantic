use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use tempfile::NamedTempFile;

/// Write `content` to `path` atomically and idempotently.
///
/// Returns `Ok(true)` if the file was written, `Ok(false)` if skipped
/// because the existing file already contains identical content.
///
/// - Creates parent directories if they don't exist (FILE-03).
/// - Skips write when existing content matches (FILE-02).
/// - Uses tempfile + atomic rename so the file is never partially written (FILE-01).
pub fn write_output(path: &Path, content: &str) -> Result<bool> {
    // FILE-03: ensure parent directory exists
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).with_context(|| "Failed to create output directory")?;
        }
    }

    // FILE-02: idempotency — skip if file already has identical content
    if let Ok(existing) = std::fs::read_to_string(path) {
        if existing == content {
            return Ok(false);
        }
    }

    // FILE-01: atomic write via tempfile + persist
    let parent_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp =
        NamedTempFile::new_in(parent_dir).with_context(|| "Failed to create temporary file")?;
    tmp.write_all(content.as_bytes())
        .with_context(|| "Failed to write to temporary file")?;
    tmp.persist(path)
        .with_context(|| "Failed to persist temporary file to output path")?;

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_write_creates_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("output.py");
        let written = write_output(&path, "hello").unwrap();
        assert!(written);
        assert_eq!(fs::read_to_string(&path).unwrap(), "hello");
    }

    #[test]
    fn test_write_skips_identical() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("output.py");
        fs::write(&path, "hello").unwrap();
        let written = write_output(&path, "hello").unwrap();
        assert!(!written);
    }

    #[test]
    fn test_write_creates_directories() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/dir/output.py");
        let written = write_output(&path, "hello").unwrap();
        assert!(written);
        assert_eq!(fs::read_to_string(&path).unwrap(), "hello");
    }
}
