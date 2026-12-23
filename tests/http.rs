#![cfg(feature = "http")]

mod common;

use std::fs;
use std::path::PathBuf;

use common::{HttpConfig, TempDir, spawn_http_server};
use musutils::http::HttpError;
use musutils::http::async_downloader::{AsyncDownloader, HashAlgo};
use musutils::http::{download_to, download_to_sha1, get_file, get_github_json_str, get_json_str};

const HELLO_SHA1: &str = "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d";

#[tokio::test]
async fn get_file_returns_bytes() {
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 1));
    let bytes = get_file(srv.url).await.unwrap();
    assert_eq!(bytes, b"hello");
}

#[tokio::test]
async fn get_file_404_status_err() {
    let srv = spawn_http_server(HttpConfig::with_status(404, 1));
    let err = get_file(srv.url).await.unwrap_err();
    match err {
        HttpError::Status(code) => assert_eq!(code, 404),
        other => panic!("unexpected: {:?}", other),
    }
}

#[tokio::test]
async fn get_file_500_status_err() {
    let srv = spawn_http_server(HttpConfig::with_status(500, 1));
    let err = get_file(srv.url).await.unwrap_err();
    assert!(matches!(err, HttpError::Status(500)));
}

#[tokio::test]
async fn get_file_connection_refused_err() {
    let err = get_file("http://127.0.0.1:1".to_string())
        .await
        .unwrap_err();
    assert!(matches!(err, HttpError::Request(_)));
}

#[tokio::test]
async fn get_json_str_preserves_input() {
    let srv = spawn_http_server(HttpConfig::ok_json(b"{\"a\":1}".to_vec(), 1));
    let s = get_json_str(srv.url).await.unwrap();
    assert!(s.contains("\"a\""));
    assert!(s.contains('1'));
    assert_eq!(s, r#"{"a":1}"#);
}

#[tokio::test]
async fn get_json_str_invalid_json_err() {
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"not json".to_vec(), 1));
    let err = get_json_str(srv.url).await.unwrap_err();
    assert!(matches!(err, HttpError::Io(_)));
}

#[tokio::test]
async fn get_json_str_non_utf8_err() {
    let srv = spawn_http_server(HttpConfig::ok_bytes(vec![0xffu8, 0xfe, 0xfd], 1));
    let err = get_json_str(srv.url).await.unwrap_err();
    assert!(matches!(err, HttpError::Io(_)));
}

#[tokio::test]
async fn get_json_str_404_err() {
    let srv = spawn_http_server(HttpConfig::with_status(404, 1));
    let err = get_json_str(srv.url).await.unwrap_err();
    assert!(matches!(err, HttpError::Status(404)));
}

#[tokio::test]
async fn get_github_json_str_success() {
    let srv = spawn_http_server(HttpConfig::ok_json(b"{\"k\":\"v\"}".to_vec(), 1));
    let s = get_github_json_str(srv.url).await.unwrap();
    assert!(s.contains("\"k\""));
    assert!(s.contains("\"v\""));
}

#[tokio::test]
async fn get_github_json_str_4xx_err() {
    let srv = spawn_http_server(HttpConfig::with_status(404, 1));
    let err = get_github_json_str(srv.url).await.unwrap_err();
    assert!(matches!(err, HttpError::Status(404)));
}

#[tokio::test]
async fn get_github_json_str_invalid_json_err() {
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"<html>".to_vec(), 1));
    let err = get_github_json_str(srv.url).await.unwrap_err();
    assert!(matches!(err, HttpError::Request(_)));
}

#[tokio::test]
async fn download_to_creates_parents_and_writes() {
    let dir = TempDir::new("httpv2_dl");
    let path: PathBuf = dir.join("a").join("b").join("f.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"payload".to_vec(), 1));
    download_to(srv.url, &path).await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"payload");
}

#[tokio::test]
async fn download_to_overwrites() {
    let dir = TempDir::new("httpv2_dl_ow");
    let path = dir.join("f.bin");
    fs::write(&path, b"old").unwrap();
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"new".to_vec(), 1));
    download_to(srv.url, &path).await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
}

#[tokio::test]
async fn download_to_404_err() {
    let dir = TempDir::new("httpv2_dl_404");
    let path = dir.join("f.bin");
    let srv = spawn_http_server(HttpConfig::with_status(404, 1));
    let err = download_to(srv.url, &path).await.unwrap_err();
    assert!(matches!(err, HttpError::Status(404)));
    assert!(!path.exists());
}

#[tokio::test]
async fn download_to_sha1_success() {
    let dir = TempDir::new("httpv2_sha1");
    let path = dir.join("f.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 1));
    download_to_sha1(srv.url, &path, HELLO_SHA1.to_string(), 0)
        .await
        .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"hello");
}

#[tokio::test]
async fn download_to_sha1_uppercase_expected_normalized() {
    let dir = TempDir::new("httpv2_sha1_up");
    let path = dir.join("f.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 1));
    let upper = HELLO_SHA1.to_uppercase();
    download_to_sha1(srv.url, &path, upper, 0).await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"hello");
}

#[tokio::test]
async fn download_to_sha1_hash_mismatch_err() {
    let dir = TempDir::new("httpv2_sha1_bad");
    let path = dir.join("f.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 1));
    let err = download_to_sha1(srv.url, &path, "0".repeat(40), 0)
        .await
        .unwrap_err();
    assert!(matches!(err, HttpError::HashMismatch { .. }));
    if let HttpError::HashMismatch { expected, actual } = &err {
        assert_eq!(expected.len(), 40);
        assert_eq!(actual.len(), 40);
    }
}

#[tokio::test]
async fn download_to_sha1_permanent_status_err() {
    let dir = TempDir::new("httpv2_sha1_perm");
    let path = dir.join("f.bin");
    let srv = spawn_http_server(HttpConfig::with_status(404, 1));
    let err = download_to_sha1(srv.url, &path, HELLO_SHA1.to_string(), 0)
        .await
        .unwrap_err();
    assert!(matches!(err, HttpError::Status(404)));
}

#[test]
fn http_error_display_all_variants() {
    let s = HttpError::Status(404).to_string();
    assert!(s.contains("404"));

    let s = HttpError::HashMismatch {
        expected: "aaa".into(),
        actual: "bbb".into(),
    }
    .to_string();
    assert!(s.contains("hash mismatch"));
    assert!(s.contains("aaa"));
    assert!(s.contains("bbb"));

    let s = HttpError::RetriesExceeded(7).to_string();
    assert!(s.contains("retries exceeded"));
    assert!(s.contains('7'));

    let s = HttpError::Io(std::io::Error::other("boom")).to_string();
    assert!(s.contains("io error"));
    assert!(s.contains("boom"));
}

#[test]
fn http_error_is_permanent() {
    assert!(HttpError::Status(400).is_permanent());
    assert!(HttpError::Status(404).is_permanent());
    assert!(HttpError::Status(499).is_permanent());
    assert!(!HttpError::Status(500).is_permanent());
    assert!(!HttpError::Status(404 - 5).is_permanent());
    assert!(!HttpError::Status(408).is_permanent());
    assert!(!HttpError::Status(429).is_permanent());
    assert!(!HttpError::RetriesExceeded(0).is_permanent());
    assert!(
        !HttpError::HashMismatch {
            expected: String::new(),
            actual: String::new()
        }
        .is_permanent()
    );
}

#[test]
fn http_error_source() {
    use std::error::Error;
    let e = HttpError::Io(std::io::Error::other("x"));
    assert!(e.source().is_some());

    let e = HttpError::Status(404);
    assert!(e.source().is_none());
}

#[test]
fn http_error_from_io() {
    let io_err = std::io::Error::other("x");
    let e: HttpError = io_err.into();
    assert!(matches!(e, HttpError::Io(_)));
}

#[tokio::test]
async fn async_downloader_single_task_ok() {
    let dir = TempDir::new("httpv2_ad_single");
    let path = dir.join("out.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"data".to_vec(), 1));

    let mut dl = AsyncDownloader::new(2, HashAlgo::None).with_retries(0);
    dl.push(srv.url, path.clone(), None, None, None);
    let (d0, t0, e0) = dl.progress();
    assert_eq!((d0, t0, e0), (0, 1, 0));
    dl.join().await.unwrap();
    let (d1, t1, e1) = dl.progress();
    assert_eq!(d1, 1);
    assert_eq!(t1, 1);
    assert_eq!(e1, 0);
    assert_eq!(fs::read(&path).unwrap(), b"data");
}

#[tokio::test]
async fn async_downloader_two_tasks_ok() {
    let dir = TempDir::new("httpv2_ad_two");
    let p1 = dir.join("a.bin");
    let p2 = dir.join("b.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"x".to_vec(), 2));

    let mut dl = AsyncDownloader::new(2, HashAlgo::None).with_retries(0);
    dl.push(srv.url.clone(), p1.clone(), None, None, None);
    dl.push(srv.url, p2.clone(), None, None, None);
    dl.join().await.unwrap();
    assert_eq!(fs::read(&p1).unwrap(), b"x");
    assert_eq!(fs::read(&p2).unwrap(), b"x");
}

#[tokio::test]
async fn async_downloader_empty_ok() {
    let mut dl = AsyncDownloader::new(2, HashAlgo::None).with_retries(0);
    dl.join().await.unwrap();
    assert_eq!(dl.progress(), (0, 0, 0));
}

#[tokio::test]
async fn async_downloader_404_collects_error() {
    let dir = TempDir::new("httpv2_ad_404");
    let path = dir.join("missing.bin");
    let srv = spawn_http_server(HttpConfig::with_status(404, 1));

    let mut dl = AsyncDownloader::new(1, HashAlgo::None).with_retries(0);
    dl.push(srv.url, path, None, None, None);
    let errs = dl.join().await.unwrap_err();
    assert_eq!(errs.len(), 1);
    assert!(matches!(errs[0], HttpError::Status(404)));
    let (done, total, errors) = dl.progress();
    assert_eq!(done, 1);
    assert_eq!(total, 1);
    assert_eq!(errors, 1);
}

#[tokio::test]
async fn async_downloader_sha1_success() {
    let dir = TempDir::new("httpv2_ad_sha1");
    let path = dir.join("f.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 1));

    let mut dl = AsyncDownloader::new(1, HashAlgo::Sha1).with_retries(0);
    dl.push(
        srv.url,
        path.clone(),
        Some(HELLO_SHA1.to_string()),
        None,
        None,
    );
    dl.join().await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"hello");
}

#[tokio::test]
async fn async_downloader_concurrency_limit_zero_becomes_one() {
    let dir = TempDir::new("httpv2_ad_zero");
    let path = dir.join("out.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"z".to_vec(), 1));

    let mut dl = AsyncDownloader::new(0, HashAlgo::None).with_retries(0);
    dl.push(srv.url, path.clone(), None, None, None);
    dl.join().await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"z");
}

#[tokio::test]
async fn async_downloader_join_with_progress_reports_each_task() {
    let dir = TempDir::new("httpv2_ad_progress");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"x".to_vec(), 2));

    let mut dl = AsyncDownloader::new(2, HashAlgo::None).with_retries(0);
    dl.push(srv.url.clone(), dir.join("a.bin"), None, None, None);
    dl.push(srv.url, dir.join("b.bin"), None, None, None);

    let mut calls = Vec::new();
    dl.join_with_progress(|done, total, errors| calls.push((done, total, errors)))
        .await
        .unwrap();

    assert_eq!(calls.len(), 2);
    assert!(
        calls
            .iter()
            .all(|&(_, total, errors)| total == 2 && errors == 0)
    );
    assert_eq!(calls.last(), Some(&(2, 2, 0)));
}

#[tokio::test]
async fn async_downloader_join_with_progress_counts_errors() {
    let dir = TempDir::new("httpv2_ad_progress_err");
    let srv = spawn_http_server(HttpConfig::with_status(404, 1));

    let mut dl = AsyncDownloader::new(1, HashAlgo::None).with_retries(0);
    dl.push(srv.url, dir.join("missing.bin"), None, None, None);

    let mut calls = Vec::new();
    let errs = dl
        .join_with_progress(|done, total, errors| calls.push((done, total, errors)))
        .await
        .unwrap_err();

    assert_eq!(errs.len(), 1);
    assert_eq!(calls, vec![(1, 1, 1)]);
}

#[tokio::test]
async fn async_downloader_join_with_progress_empty_never_called() {
    let mut dl = AsyncDownloader::new(2, HashAlgo::None).with_retries(0);
    let mut called = false;
    dl.join_with_progress(|_, _, _| called = true)
        .await
        .unwrap();
    assert!(!called);
}

#[tokio::test]
async fn async_downloader_cancel_marks_pending_work_and_returns_cancelled() {
    let dir = TempDir::new("httpv2_ad_cancel");
    let mut dl = AsyncDownloader::new(1, HashAlgo::None).with_retries(0);
    dl.cancel();
    dl.push(
        "http://127.0.0.1:1".to_string(),
        dir.join("never.bin"),
        None,
        None,
        None,
    );
    let errors = dl.join().await.unwrap_err();
    assert!(matches!(errors.as_slice(), [HttpError::Cancelled]));
    assert!(!dir.join("never.bin").exists());
}

#[tokio::test]
async fn async_downloader_can_cancel_an_active_transfer_and_cleans_partial_file() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 2048];
        let _ = stream.read(&mut request);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000\r\nConnection: close\r\n\r\nx")
            .unwrap();
        let mut closed = [0; 1];
        let _ = stream.read(&mut closed);
    });

    let dir = TempDir::new("httpv2_ad_cancel_active");
    let path = dir.join("partial.bin");
    let mut dl = AsyncDownloader::new(1, HashAlgo::None).with_retries(0);
    dl.push(format!("http://{address}"), path.clone(), None, None, None);
    let cancellation = dl.cancellation_handle();
    let join = tokio::spawn(async move { dl.join().await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    cancellation.cancel();
    let errors = tokio::time::timeout(Duration::from_secs(2), join)
        .await
        .expect("cancelled downloader did not finish")
        .unwrap()
        .unwrap_err();
    assert!(matches!(errors.as_slice(), [HttpError::Cancelled]));
    assert!(!path.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    server.join().unwrap();
}

#[tokio::test]
async fn sha2_downloads() {
    let dir = TempDir::new("sha2");
    let file = dir.join("data");
    let serve = || spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 1)).url;
    musutils::http::download_to_sha256(
        serve(),
        &file,
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        0,
    )
    .await
    .unwrap();
    musutils::http::download_to_sha512(
        serve(),
        &file,
        "9b71d224bd62f3785d96d46ad3ea3d73319bfbc2890caadae2dff72519673ca72323c3d99ba5c11d7c7acc6e14b8c5da0c4663475c2e5c3adef46f73bcdec043",
        0,
    )
    .await
    .unwrap();
    assert_eq!(fs::read(file).unwrap(), b"hello");
}

#[tokio::test]
async fn download_accepts_a_long_file_name() {
    let dir = TempDir::new("httpv2_long_name");
    let path = dir.join(&"a".repeat(250));
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 2));
    download_to(srv.url.clone(), &path).await.unwrap();
    download_to_sha1(srv.url, &path, HELLO_SHA1, 0)
        .await
        .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"hello");
}

/// A cancelled download must not leave a temporary file behind, even when the
/// file is still waiting for tokio's blocking pool.
fn assert_dropped_download_leaves_nothing(sha1: Option<&'static str>) {
    use std::future::Future;
    use std::sync::mpsc;
    use std::time::Duration;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    let dir = TempDir::new("httpv2_drop");
    let path = dir.join("f.bin");
    let srv = spawn_http_server(HttpConfig::ok_bytes(b"hello".to_vec(), 1));

    runtime.block_on(async {
        // Occupies the only blocking thread until the returned sender is used.
        let block = || {
            let (tx, rx) = mpsc::channel::<()>();
            let task = tokio::task::spawn_blocking(move || rx.recv());
            (tx, task)
        };
        let drive = async |future: std::pin::Pin<&mut dyn Future<Output = ()>>| {
            let _ = tokio::time::timeout(Duration::from_millis(300), future).await;
        };
        let download = async {
            let _ = match sha1 {
                Some(hash) => download_to_sha1(srv.url.clone(), &path, hash, 0).await,
                None => download_to(srv.url.clone(), &path).await,
            };
        };
        let mut download = Box::pin(download);

        let (release_first, first) = block();
        drive(download.as_mut()).await; // waits on create_dir_all
        let (release_second, second) = block();
        release_first.send(()).unwrap();
        first.await.unwrap().unwrap();
        drive(download.as_mut()).await; // past create_dir_all
        drop(download);
        release_second.send(()).unwrap();
        second.await.unwrap().unwrap();
        tokio::task::spawn_blocking(|| ()).await.unwrap(); // drain the queue
    });

    let left: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(left.is_empty(), "left behind: {left:?}");
}

#[test]
fn dropped_download_to_leaves_no_temp_file() {
    assert_dropped_download_leaves_nothing(None);
}

#[test]
fn dropped_checked_download_leaves_no_temp_file() {
    assert_dropped_download_leaves_nothing(Some(HELLO_SHA1));
}

/// Answers each connection with the next response, then reports when it arrived.
fn serve_sequence(
    responses: Vec<&'static str>,
) -> (String, std::sync::mpsc::Receiver<std::time::Instant>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for response in responses {
            let (mut stream, _) = listener.accept().unwrap();
            tx.send(std::time::Instant::now()).unwrap();
            let _ = stream.read(&mut [0; 8192]);
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (url, rx)
}

#[tokio::test]
async fn async_downloader_without_hash_honors_retry_after() {
    let dir = TempDir::new("httpv2_retry_after");
    let path = dir.join("f.bin");
    let (url, arrivals) = serve_sequence(vec![
        "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
    ]);
    let mut dl = AsyncDownloader::new(1, HashAlgo::None).with_retries(1);
    dl.push(url, path.clone(), None, None, None);
    dl.join().await.unwrap();

    let first = arrivals.recv().unwrap();
    let second = arrivals.recv().unwrap();
    assert!(second - first >= std::time::Duration::from_secs(1));
    assert_eq!(fs::read(&path).unwrap(), b"ok");
}
