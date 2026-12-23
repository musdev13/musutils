use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, content: C) -> io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)
}

/// Shortens `name` so that a temporary file name built around it stays within
/// the usual 255-byte limit.
fn temp_stem(name: &str) -> &str {
    let mut end = name.len().min(200);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

fn write_atomic_inner<P: AsRef<Path>, C: AsRef<[u8]>>(
    path: P,
    content: C,
    private: bool,
) -> io::Result<()> {
    use std::io::Write;

    let path = path.as_ref();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        ".{}.tmp-{}-{}",
        temp_stem(&file_name.to_string_lossy()),
        std::process::id(),
        seq
    );
    let tmp_path = path.with_file_name(tmp_name);

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;

    // The rename replaces the destination, so its mode has to be carried over.
    #[cfg(unix)]
    let kept = if private {
        None
    } else {
        std::fs::metadata(path)
            .ok()
            .filter(|meta| meta.is_file())
            .map(|meta| meta.permissions())
    };
    #[cfg(unix)]
    if let Some(permissions) = &kept {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(permissions.mode() & 0o777);
    }

    let mut file = options.open(&tmp_path)?;
    let write_res = (|| -> io::Result<()> {
        // Best effort, as some filesystems refuse chmod. The umask can only
        // have made the temporary file more restrictive than the original.
        #[cfg(unix)]
        if let Some(permissions) = kept {
            let _ = file.set_permissions(permissions);
        }
        file.write_all(content.as_ref())?;
        file.sync_all()?;
        Ok(())
    })();

    drop(file);
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }

    match std::fs::rename(&tmp_path, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = std::fs::remove_file(&tmp_path);
            Err(err)
        }
    }
}

pub fn write_atomic<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, content: C) -> io::Result<()> {
    write_atomic_inner(path, content, false)
}

/// Like [`write_atomic`], but restricts file permissions to owner-only (`0o600`) on Unix.
pub fn write_atomic_private<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, content: C) -> io::Result<()> {
    write_atomic_inner(path, content, true)
}

pub fn write_bytes<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    write(path, contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_creates_parents() {
        let dir = std::env::temp_dir().join(format!("musutils_fs_{}", std::process::id()));
        let file = dir.join("sub").join("a.txt");
        write(&file, b"hi").unwrap();
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_atomic_creates_file() {
        let dir = std::env::temp_dir().join(format!("musutils_fs_atomic_{}", std::process::id()));
        let file = dir.join("a.txt");
        write_atomic(&file, b"data").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"data");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_atomic_concurrent_threads() {
        let dir =
            std::env::temp_dir().join(format!("musutils_fs_atomic_conc_{}", std::process::id()));
        let file = dir.join("shared.txt");
        std::thread::scope(|s| {
            for i in 0..8 {
                let p = file.clone();
                s.spawn(move || {
                    write_atomic(&p, format!("payload-{i}").as_bytes()).unwrap();
                });
            }
        });
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("payload-"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn write_atomic_private_sets_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("musutils_fs_atomic_priv_{}", std::process::id()));
        let file = dir.join("secret.json");
        write_atomic_private(&file, b"{}").unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
