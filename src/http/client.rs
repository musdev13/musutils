use std::sync::OnceLock;
use std::time::Duration;

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub fn client() -> &'static reqwest::Client {
    CLIENT.get_or_init(|| {
        build_client(Duration::from_secs(30)).unwrap_or_else(|_| reqwest::Client::new())
    })
}

fn build_client(read_timeout: Duration) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("musutils/", env!("CARGO_PKG_VERSION")))
        .read_timeout(read_timeout)
        .connect_timeout(Duration::from_secs(10))
        .pool_max_idle_per_host(64)
        .pool_idle_timeout(Duration::from_secs(90))
        .build()
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::sleep;

    use super::*;

    const READ_TIMEOUT: Duration = Duration::from_millis(500);

    fn serve_slowly(body: &'static [u8], pause: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]).unwrap();
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
            stream.write_all(head.as_bytes()).unwrap();
            for byte in body {
                sleep(pause);
                if stream.write_all(&[*byte]).is_err() {
                    return;
                }
            }
        });
        url
    }

    #[tokio::test]
    async fn a_slow_download_outlives_the_read_timeout() {
        let url = serve_slowly(b"0123456789", Duration::from_millis(100));
        let client = build_client(READ_TIMEOUT).unwrap();

        let started = std::time::Instant::now();
        let body = client.get(url).send().await.unwrap().bytes().await.unwrap();

        assert_eq!(&body[..], b"0123456789");
        assert!(started.elapsed() > READ_TIMEOUT);
    }

    #[tokio::test]
    async fn a_stalled_download_times_out() {
        let url = serve_slowly(b"0", Duration::from_secs(5));
        let client = build_client(READ_TIMEOUT).unwrap();

        let response = client.get(url).send().await.unwrap();

        assert!(response.bytes().await.unwrap_err().is_timeout());
    }
}
