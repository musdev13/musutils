use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::io::AsyncWriteExt;

use super::HttpError;
use super::client::client;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) struct TempFileGuard(Option<PathBuf>);

impl TempFileGuard {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self(Some(path))
    }
    pub(crate) fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub(crate) fn temp_path_for(path: &Path) -> Result<PathBuf, HttpError> {
    let file_name = path.file_name().ok_or_else(|| {
        HttpError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "path has no file name",
        ))
    })?;
    // Keep the temporary name within the usual 255-byte limit.
    let name = file_name.to_string_lossy();
    let mut end = name.len().min(200);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(".{}.part-{}-{}", &name[..end], std::process::id(), seq);
    Ok(path.with_file_name(tmp_name))
}

/// Creates the file on the calling thread. `tokio::fs` would do it on the
/// blocking pool, where it can still happen after a cancelled download has
/// already run its cleanup.
pub(crate) fn create_temp(path: &Path) -> std::io::Result<tokio::fs::File> {
    std::fs::File::create_new(path).map(tokio::fs::File::from_std)
}

pub(crate) fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let val = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?;
    let secs: u64 = val.trim().parse().ok()?;
    Some(Duration::from_secs(secs.min(30)))
}

pub async fn download_to(url: impl Into<String>, path: impl AsRef<Path>) -> Result<(), HttpError> {
    download_once(&url.into(), path.as_ref())
        .await
        .map_err(|(err, _)| err)
}

/// One attempt. A failure carries the delay the server asked for, if any.
pub(crate) async fn download_once(
    url: &str,
    path: &Path,
) -> Result<(), (HttpError, Option<Duration>)> {
    let response = client()
        .get(url)
        .send()
        .await
        .map_err(|e| (HttpError::Request(e), None))?;
    if !response.status().is_success() {
        let retry_after = parse_retry_after(response.headers());
        return Err((HttpError::Status(response.status().as_u16()), retry_after));
    }
    save_body(response, path).await.map_err(|e| (e, None))
}

async fn save_body(mut response: reqwest::Response, path: &Path) -> Result<(), HttpError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent).await?;
    }

    let tmp_path = temp_path_for(path)?;
    let mut cleanup = TempFileGuard::new(tmp_path.clone());
    let mut file = create_temp(&tmp_path)?;
    let write_res = async {
        while let Some(chunk) = response.chunk().await? {
            file.write_all(&chunk).await?;
        }
        file.flush().await?;
        Ok::<(), HttpError>(())
    }
    .await;
    drop(file);

    write_res?;

    if let Err(err) = tokio::fs::rename(&tmp_path, path).await {
        return Err(HttpError::Io(err));
    }
    cleanup.disarm();

    Ok(())
}
