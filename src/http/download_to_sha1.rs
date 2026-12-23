use std::path::Path;
use std::time::Duration;

use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;

use super::HttpError;
use super::client::client;
use super::download_to::{TempFileGuard, create_temp, parse_retry_after, temp_path_for};

async fn download_once<D: Digest>(
    url: &str,
    path: &Path,
    expected: &str,
) -> Result<(), (HttpError, Option<Duration>)> {
    let mut response = client()
        .get(url)
        .send()
        .await
        .map_err(|e| (HttpError::Request(e), None))?;

    if !response.status().is_success() {
        let retry_after = parse_retry_after(response.headers());
        return Err((HttpError::Status(response.status().as_u16()), retry_after));
    }

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| (HttpError::Io(e), None))?;
    }

    let tmp_path = temp_path_for(path).map_err(|e| (e, None))?;
    let mut cleanup = TempFileGuard::new(tmp_path.clone());
    let mut file = create_temp(&tmp_path).map_err(|e| (HttpError::Io(e), None))?;
    let result = async {
        let mut hasher = D::new();
        while let Some(chunk) = response.chunk().await? {
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
        }
        file.flush().await?;
        let digest = hasher.finalize();
        let mut actual = String::with_capacity(digest.len() * 2);
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut actual, "{b:02x}");
        }
        if actual != expected {
            return Err(HttpError::HashMismatch {
                expected: expected.to_string(),
                actual,
            });
        }
        Ok::<(), HttpError>(())
    }
    .await;
    drop(file);

    if let Err(err) = result {
        return Err((err, None));
    }

    if let Err(err) = tokio::fs::rename(&tmp_path, path).await {
        return Err((HttpError::Io(err), None));
    }
    cleanup.disarm();

    Ok(())
}

async fn download_checked<D: Digest>(
    url: impl Into<String>,
    path: impl AsRef<Path>,
    expected_sha1: impl Into<String>,
    retries: u32,
) -> Result<(), HttpError> {
    let url = url.into();
    let path = path.as_ref().to_path_buf();
    let expected = expected_sha1.into().to_lowercase();

    let mut last: Option<HttpError> = None;
    for attempt in 0..=retries {
        match download_once::<D>(&url, &path, &expected).await {
            Ok(()) => return Ok(()),
            Err((e, retry_after)) => {
                if e.is_permanent() {
                    return Err(e);
                }
                last = Some(e);
                if attempt < retries {
                    let backoff = retry_after.unwrap_or_else(|| {
                        Duration::from_millis(200u64 * (1u64 << attempt.min(4)))
                            .min(Duration::from_secs(5))
                    });
                    tokio::time::sleep(backoff).await;
                }
            }
        }
    }
    Err(last.unwrap_or(HttpError::RetriesExceeded(retries)))
}
pub async fn download_to_sha1(
    url: impl Into<String>,
    path: impl AsRef<Path>,
    expected: impl Into<String>,
    retries: u32,
) -> Result<(), HttpError> {
    download_checked::<Sha1>(url, path, expected, retries).await
}
pub async fn download_to_sha256(
    url: impl Into<String>,
    path: impl AsRef<Path>,
    expected: impl Into<String>,
    retries: u32,
) -> Result<(), HttpError> {
    download_checked::<sha2::Sha256>(url, path, expected, retries).await
}
pub async fn download_to_sha512(
    url: impl Into<String>,
    path: impl AsRef<Path>,
    expected: impl Into<String>,
    retries: u32,
) -> Result<(), HttpError> {
    download_checked::<sha2::Sha512>(url, path, expected, retries).await
}
