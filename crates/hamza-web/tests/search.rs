//! Brave search against a tiny local server that plays the Brave API (test-support only).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};

use hamza_web::{BraveSearch, WebError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Serves `answers` in order, one per connection, and records each request head.
async fn server(answers: Vec<(&'static str, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = seen.clone();
    tokio::spawn(async move {
        for (status, body) in answers {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap();
            log.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&buf[..n]).into_owned());
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
        }
    });
    (format!("http://{addr}/res/v1/web/search"), seen)
}

#[tokio::test]
async fn searches_with_the_key_in_a_header_and_maps_errors() {
    let ok = r#"{"type":"search","web":{"results":[
        {"title":"Toshkent — Vikipediya","url":"https://uz.wikipedia.org/wiki/Toshkent",
         "description":"Oʻzbekiston poytaxti.","age":"2 kun oldin"},
        {"title":"bad","url":"javascript:alert(1)","description":"x"}]}}"#;
    let (endpoint, seen) = server(vec![
        ("200 OK", ok),
        ("401 Unauthorized", r#"{"type":"ErrorResponse"}"#),
        ("429 Too Many Requests", "{}"),
        ("402 Payment Required", "{}"),
        ("200 OK", r#"{"type":"search"}"#),
    ])
    .await;
    let s = BraveSearch::with_endpoint_for_tests(&endpoint);
    let r = s
        .search("test-key-123", " Toshkent  poytaxt ", 50)
        .await
        .unwrap();
    assert_eq!(r.query, "Toshkent poytaxt");
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.hits[0].url, "https://uz.wikipedia.org/wiki/Toshkent");
    assert_eq!(r.hits[0].age.as_deref(), Some("2 kun oldin"));
    let head = seen.lock().unwrap()[0].to_ascii_lowercase();
    assert!(
        head.starts_with("get /res/v1/web/search?q=toshkent+poytaxt&count=10&"),
        "{head}"
    );
    assert!(
        head.contains("x-subscription-token: test-key-123"),
        "{head}"
    );
    assert!(head.contains("text_decorations=false"), "{head}");

    assert_eq!(
        s.search("k", "a", 5).await.unwrap_err(),
        WebError::SearchKey
    );
    assert_eq!(
        s.search("k", "a", 5).await.unwrap_err(),
        WebError::SearchRate
    );
    assert_eq!(
        s.search("k", "a", 5).await.unwrap_err(),
        WebError::SearchCredits
    );
    assert!(s.search("k", "a", 5).await.unwrap().hits.is_empty());
    // An empty query never reaches the network.
    assert_eq!(
        s.search("k", "  ", 5).await.unwrap_err().code(),
        "web_search_query"
    );
    // The key never shows up in an error.
    let e = s.search("bad\nkey", "a", 5).await.unwrap_err();
    assert_eq!(e, WebError::SearchKey);
    assert!(!e.to_string().contains("bad"));
}
