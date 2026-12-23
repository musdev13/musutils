use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::sync::{Semaphore, watch};
use tokio::task::JoinSet;

use super::download_to::download_once;
use super::{HttpError, download_to_sha1};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgo {
    None,
    Sha1,
    Sha256,
    Sha512,
}

#[derive(Clone)]
pub struct DownloadCancellation {
    cancel: watch::Sender<bool>,
}

impl DownloadCancellation {
    pub fn cancel(&self) {
        self.cancel.send_replace(true);
    }
}

pub struct AsyncDownloader {
    semaphore: Arc<Semaphore>,
    join_set: JoinSet<Result<(), HttpError>>,
    algo: HashAlgo,
    retries: u32,
    total: Arc<AtomicUsize>,
    done: Arc<AtomicUsize>,
    errors: Arc<AtomicUsize>,
    cancel: watch::Sender<bool>,
}

impl AsyncDownloader {
    pub fn new(max_concurrent: usize, algo: HashAlgo) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(max_concurrent.max(1))),
            join_set: JoinSet::new(),
            algo,
            retries: 5,
            total: Arc::new(AtomicUsize::new(0)),
            done: Arc::new(AtomicUsize::new(0)),
            errors: Arc::new(AtomicUsize::new(0)),
            cancel: watch::Sender::new(false),
        }
    }

    pub fn with_retries(mut self, retries: u32) -> Self {
        self.retries = retries;
        self
    }

    pub fn push(
        &mut self,
        url: String,
        path: PathBuf,
        hash: Option<String>,
        _task_start_msg: Option<String>,
        _success_msg: Option<String>,
    ) {
        let sem = Arc::clone(&self.semaphore);
        let algo = self.algo;
        let retries = self.retries;
        let total = Arc::clone(&self.total);
        let done = Arc::clone(&self.done);
        let errors_counter = Arc::clone(&self.errors);
        let mut cancel = self.cancel.subscribe();

        total.fetch_add(1, Ordering::Relaxed);

        self.join_set.spawn(async move {
            let download = async {
                let _permit = sem
                    .acquire_owned()
                    .await
                    .map_err(|e| HttpError::Io(std::io::Error::other(e)))?;

                match (algo, hash) {
                    (HashAlgo::Sha256, Some(expected)) => {
                        super::download_to_sha256(url, &path, expected, retries).await?
                    }
                    (HashAlgo::Sha512, Some(expected)) => {
                        super::download_to_sha512(url, &path, expected, retries).await?
                    }
                    (HashAlgo::Sha1, Some(expected)) => {
                        download_to_sha1(url, path.clone(), expected, retries).await?;
                    }
                    _ => {
                        let mut last: Option<HttpError> = None;
                        for attempt in 0..=retries {
                            match download_once(&url, &path).await {
                                Ok(()) => {
                                    last = None;
                                    break;
                                }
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
                        if let Some(e) = last {
                            return Err(e);
                        }
                    }
                }

                Ok::<(), HttpError>(())
            };
            let result = tokio::select! {
                biased;
                _ = cancel.wait_for(|value| *value) => Err(HttpError::Cancelled),
                result = download => result,
            };

            if result.is_err() {
                errors_counter.fetch_add(1, Ordering::Relaxed);
            }
            done.fetch_add(1, Ordering::Relaxed);
            result
        });
    }

    /// Cancels queued and active transfers. Temporary partial files are cleaned up.
    pub fn cancel(&self) {
        self.cancel.send_replace(true);
    }

    /// Returns a handle that can cancel this downloader while `join` is running.
    pub fn cancellation_handle(&self) -> DownloadCancellation {
        DownloadCancellation {
            cancel: self.cancel.clone(),
        }
    }

    pub async fn join(&mut self) -> Result<(), Vec<HttpError>> {
        self.join_with_progress(|_, _, _| {}).await
    }

    /// Same as [`join`](Self::join), and also calls `on_progress(done, total, errors)`
    /// each time a download finishes, successfully or not.
    pub async fn join_with_progress<F>(&mut self, mut on_progress: F) -> Result<(), Vec<HttpError>>
    where
        F: FnMut(usize, usize, usize),
    {
        let mut errors = Vec::new();
        let total = self.total.load(Ordering::Relaxed);

        while let Some(result) = self.join_set.join_next().await {
            match result {
                Err(join_err) => {
                    errors.push(HttpError::Io(std::io::Error::other(join_err)));
                }
                Ok(Err(e)) => errors.push(e),
                Ok(Ok(())) => {}
            }
            on_progress(
                self.done.load(Ordering::Relaxed),
                total,
                self.errors.load(Ordering::Relaxed),
            );
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn progress(&self) -> (usize, usize, usize) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
            self.errors.load(Ordering::Relaxed),
        )
    }
}
