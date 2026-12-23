use std::io;
use std::path::{Path, PathBuf};

pub fn copy_dir_all<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    let from = from.as_ref();
    let to = to.as_ref();

    // Copying a file onto itself truncates it, and copying a directory into
    // itself never ends.
    if from.is_dir() && resolve(to)?.starts_with(std::fs::canonicalize(from)?) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "destination is the source directory or inside it",
        ));
    }

    std::fs::create_dir_all(to)?;

    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target_path = to.join(entry.file_name());

        if file_type.is_symlink() {
            #[cfg(unix)]
            {
                let link_target = std::fs::read_link(entry.path())?;
                // Files are overwritten, so an earlier link or file is too.
                if std::fs::symlink_metadata(&target_path).is_ok_and(|meta| !meta.is_dir()) {
                    std::fs::remove_file(&target_path)?;
                }
                std::os::unix::fs::symlink(link_target, target_path)?;
            }
            #[cfg(not(unix))]
            {
                std::fs::copy(entry.path(), target_path)?;
            }
        } else if file_type.is_dir() {
            copy_dir_all(entry.path(), target_path)?;
        } else {
            std::fs::copy(entry.path(), target_path)?;
        }
    }

    Ok(())
}

/// Canonicalizes `path`, whose last components may not exist yet.
fn resolve(path: &Path) -> io::Result<PathBuf> {
    // Joined to "." because `absolute` rejects the empty path.
    let path = std::path::absolute(Path::new(".").join(path))?;
    for existing in path.ancestors() {
        if let Ok(mut resolved) = std::fs::canonicalize(existing) {
            resolved.extend(path.strip_prefix(existing).unwrap_or(Path::new("")));
            return Ok(super::normalize::normalize(&resolved));
        }
    }
    Ok(path)
}
