//! End-to-end reads against a tiny local HTTP server (127.0.0.1, test-support only).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use hamza_web::{Fetcher, MAX_BYTES, WebError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn answer(path: &str) -> Vec<u8> {
    let page = "<html><head><title>Sinov sahifasi</title></head><body><main><h1>Salom</h1>\
                <p>Bu sinov sahifasi. <a href=\"/keyingi\">Keyingi</a></p></main></body></html>";
    let (status, extra, ctype, body): (&str, &str, &str, Vec<u8>) = match path {
        "/start" => ("302 Found", "Location: /page\r\n", "text/plain", vec![]),
        "/page" => (
            "200 OK",
            "",
            "text/html; charset=utf-8",
            page.as_bytes().to_vec(),
        ),
        "/away" => (
            "302 Found",
            "Location: http://example.com/x\r\n",
            "text/plain",
            vec![],
        ),
        "/loop" => ("302 Found", "Location: /loop\r\n", "text/plain", vec![]),
        "/file" => (
            "301 Moved",
            "Location: file:///etc/passwd\r\n",
            "text/plain",
            vec![],
        ),
        "/big" => ("200 OK", "", "text/plain", vec![b'a'; MAX_BYTES + 10]),
        "/pdf" => ("200 OK", "", "application/pdf", b"%PDF-1.4".to_vec()),
        _ => ("404 Not Found", "", "text/plain", b"yo'q".to_vec()),
    };
    let mut out = format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(&body);
    out
}

async fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let _ = sock.write_all(&answer(&path)).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn follows_redirects_reads_html_and_reports_the_final_address() {
    let base = server().await;
    let page = Fetcher::allowing_private_hosts_for_tests()
        .fetch(&format!("{base}/start#x"))
        .await
        .unwrap();
    assert_eq!(page.url, format!("{base}/start"));
    assert_eq!(page.final_url, format!("{base}/page"));
    assert_eq!(page.title, "Sinov sahifasi");
    assert_eq!(page.kind, "html");
    assert!(page.text.starts_with("Salom"), "{}", page.text);
    assert_eq!(page.links[0].url, format!("{base}/keyingi"));
    assert!(!page.truncated);
}

#[tokio::test]
async fn limits_and_refusals() {
    let base = server().await;
    let f = Fetcher::allowing_private_hosts_for_tests();
    assert_eq!(
        f.fetch(&format!("{base}/loop")).await.unwrap_err(),
        WebError::TooManyRedirects
    );
    assert_eq!(
        f.fetch(&format!("{base}/file")).await.unwrap_err().code(),
        "web_bad_url"
    );
    assert_eq!(
        f.fetch(&format!("{base}/missing")).await.unwrap_err(),
        WebError::Status(404)
    );
    assert_eq!(
        f.fetch(&format!("{base}/pdf")).await.unwrap_err().code(),
        "web_unsupported"
    );
    let big = f.fetch(&format!("{base}/big")).await.unwrap();
    assert!(big.truncated);
    assert_eq!(big.text.len(), MAX_BYTES);
    // Same-site mode follows redirects on the site but stops at another site.
    let same = Fetcher::allowing_private_hosts_for_tests().same_site_only();
    assert_eq!(
        same.fetch(&format!("{base}/start")).await.unwrap().title,
        "Sinov sahifasi"
    );
    assert_eq!(
        same.fetch(&format!("{base}/away")).await.unwrap_err(),
        WebError::OtherSite("http://example.com/x".into())
    );
    // The normal fetcher refuses the same server.
    assert_eq!(
        Fetcher::new()
            .fetch(&format!("{base}/page"))
            .await
            .unwrap_err(),
        WebError::Private
    );
}

/// Manual check against the real internet: `HAMZA_WEB_SAMPLE=https://example.com cargo test
/// -p hamza-web -- --ignored real_page --nocapture`.
#[tokio::test]
#[ignore = "needs HAMZA_WEB_SAMPLE and the internet"]
async fn real_page() {
    let Ok(url) = std::env::var("HAMZA_WEB_SAMPLE") else {
        return;
    };
    let p = Fetcher::new().fetch(&url).await.unwrap();
    println!(
        "{} → {}\n# {}\n{}\nlinks: {:?}",
        p.url,
        p.final_url,
        p.title,
        p.text.chars().take(1500).collect::<String>(),
        p.links.iter().take(5).collect::<Vec<_>>()
    );
    assert!(!p.text.is_empty());
}
