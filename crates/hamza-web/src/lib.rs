//! HAMZA web reading (Phase 11): fetch one public http(s) page and turn it into readable text.
//!
//! Safety, in order:
//! - The URL is checked first ([`check_url`]): http(s), no credentials, no local names.
//! - The host is resolved once; every address must be public ([`is_public`]); the request is
//!   pinned to that address, so a DNS answer cannot change between the check and the connect.
//! - Redirects are followed by hand (at most [`MAX_REDIRECTS`]) and each hop is checked again.
//! - No cookies, no proxy, no stored state; a fixed User-Agent; [`MAX_BYTES`] and [`TIMEOUT`].
//! - Only HTML and text-like answers are read. Page text is untrusted data for the caller.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, LOCATION};
use serde::Serialize;
use thiserror::Error;

mod addr;
mod extract;
mod search;

pub use addr::{MAX_URL_CHARS, check_url, is_public};
pub use extract::{Link, MAX_LINKS, html_page, tidy};
pub use reqwest::Url;
pub use search::{
    BRAVE_ENDPOINT, BRAVE_HOST, BraveSearch, MAX_QUERY_CHARS, MAX_RESULTS, SearchHit,
    SearchResults, check_query,
};

/// Most bytes read from one answer; the rest is cut off (and the page marked truncated).
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// Most redirects followed.
pub const MAX_REDIRECTS: usize = 5;
/// Whole request time limit, per hop.
pub const TIMEOUT: Duration = Duration::from_secs(20);
const USER_AGENT: &str = concat!(
    "HAMZA/",
    env!("CARGO_PKG_VERSION"),
    " (local assistant; reads one page on request)"
);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WebError {
    #[error("{0}")]
    BadUrl(String),
    #[error("the address points to this Mac or a private network, which HAMZA does not read")]
    Private,
    #[error("the site could not be found")]
    NotFound,
    #[error("the site answered with HTTP {0}")]
    Status(u16),
    #[error("this kind of content cannot be read yet: {0}")]
    Unsupported(String),
    #[error("too many redirects")]
    TooManyRedirects,
    #[error("the site redirected to another site: {0} (read that address on its own)")]
    OtherSite(String),
    #[error("the page did not answer within {0} s")]
    Timeout(u64),
    #[error("reading the page failed: {0}")]
    Failed(String),
    #[error("no Brave Search key is saved")]
    SearchNoKey,
    #[error("Brave did not accept the search key")]
    SearchKey,
    #[error("the Brave Search account has no credit left")]
    SearchCredits,
    #[error("too many searches at once; try again shortly")]
    SearchRate,
    #[error("this month's {0} searches are used up")]
    SearchBudget(u32),
    #[error("{0}")]
    SearchQuery(String),
}

impl WebError {
    /// Stable error code for the UI.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadUrl(_) => "web_bad_url",
            Self::Private => "web_private",
            Self::NotFound => "web_not_found",
            Self::Status(_) => "web_status",
            Self::Unsupported(_) => "web_unsupported",
            Self::TooManyRedirects => "web_redirects",
            Self::OtherSite(_) => "web_other_site",
            Self::Timeout(_) => "web_timeout",
            Self::Failed(_) => "web_failed",
            Self::SearchNoKey => "web_search_no_key",
            Self::SearchKey => "web_search_key",
            Self::SearchCredits => "web_search_credits",
            Self::SearchRate => "web_search_rate",
            Self::SearchBudget(_) => "web_search_budget",
            Self::SearchQuery(_) => "web_search_query",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// The address that was asked for.
    pub url: String,
    /// The address the text came from, after redirects.
    pub final_url: String,
    pub title: String,
    /// "html" or "text".
    pub kind: String,
    pub text: String,
    pub links: Vec<Link>,
    /// True when the answer was longer than [`MAX_BYTES`] and was cut.
    pub truncated: bool,
}

/// Reads pages. Cheap to create; holds no state between requests.
#[derive(Debug, Clone, Default)]
pub struct Fetcher {
    #[cfg(feature = "test-support")]
    allow_private: bool,
    /// Refuse redirects to another site (the agent's approval and grants are per host).
    same_site: bool,
}

impl Fetcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Test servers listen on 127.0.0.1; only tests may read them.
    #[cfg(feature = "test-support")]
    pub fn allowing_private_hosts_for_tests() -> Self {
        Self {
            allow_private: true,
            same_site: false,
        }
    }

    /// Follow redirects only within the asked site (`www.` aside). A redirect elsewhere stops
    /// with [`WebError::OtherSite`], which names the new address so it can be approved on its
    /// own.
    pub fn same_site_only(mut self) -> Self {
        self.same_site = true;
        self
    }

    /// True only for the test-support fetcher.
    pub fn allows_private_hosts(&self) -> bool {
        self.private_ok()
    }

    fn private_ok(&self) -> bool {
        #[cfg(feature = "test-support")]
        {
            self.allow_private
        }
        #[cfg(not(feature = "test-support"))]
        {
            false
        }
    }

    /// Check a URL like [`check_url`] (tests with the test-support feature may use 127.0.0.1).
    fn checked(&self, raw: &str) -> Result<Url, WebError> {
        match check_url(raw) {
            Err(WebError::Private) if self.private_ok() => {
                let mut u = Url::parse(raw.trim())
                    .map_err(|_| WebError::BadUrl("not a web address".into()))?;
                u.set_fragment(None);
                Ok(u)
            }
            other => other,
        }
    }

    /// Resolve the URL's host and return one public address to pin the request to.
    async fn pin(&self, url: &Url) -> Result<SocketAddr, WebError> {
        let host = url
            .host_str()
            .ok_or_else(|| WebError::BadUrl("the address has no host".into()))?;
        let port = url
            .port_or_known_default()
            .ok_or_else(|| WebError::BadUrl("the address has no port".into()))?;
        let literal = host.trim_start_matches('[').trim_end_matches(']');
        let addrs: Vec<SocketAddr> = match literal.parse::<IpAddr>() {
            Ok(ip) => vec![SocketAddr::new(ip, port)],
            Err(_) => tokio::time::timeout(TIMEOUT, tokio::net::lookup_host((host, port)))
                .await
                .map_err(|_| WebError::Timeout(TIMEOUT.as_secs()))?
                .map_err(|_| WebError::NotFound)?
                .collect(),
        };
        if addrs.is_empty() {
            return Err(WebError::NotFound);
        }
        // Every answer must be public: a name that also points inside the network is refused.
        if !self.private_ok() && addrs.iter().any(|a| !is_public(a.ip())) {
            return Err(WebError::Private);
        }
        Ok(addrs[0])
    }

    /// Fetch one page and return its readable text.
    pub async fn fetch(&self, raw_url: &str) -> Result<Page, WebError> {
        let asked = self.checked(raw_url)?;
        let mut url = asked.clone();
        for _ in 0..=MAX_REDIRECTS {
            let addr = self.pin(&url).await?;
            let mut builder = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .user_agent(USER_AGENT)
                .connect_timeout(Duration::from_secs(10))
                .timeout(TIMEOUT);
            if let Some(host) = url.host_str()
                && host.parse::<IpAddr>().is_err()
            {
                builder = builder.resolve(host, addr);
            }
            let client = builder
                .build()
                .map_err(|e| WebError::Failed(e.to_string()))?;
            let mut resp = client
                .get(url.clone())
                .header(
                    reqwest::header::ACCEPT,
                    "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5",
                )
                .send()
                .await
                .map_err(|e| request_error(&e))?;
            let status = resp.status();
            if status.is_redirection() {
                let next = resp
                    .headers()
                    .get(LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|loc| url.join(loc).ok())
                    .ok_or(WebError::Status(status.as_u16()))?;
                let next = self.checked(next.as_str())?;
                if self.same_site && site(&next) != site(&asked) {
                    return Err(WebError::OtherSite(next.to_string()));
                }
                url = next;
                continue;
            }
            if status != StatusCode::OK && !status.is_success() {
                return Err(WebError::Status(status.as_u16()));
            }
            let mime = resp
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let (bytes, truncated) = read_capped(&mut resp).await?;
            let kind = kind_of(&mime, &bytes)?;
            let text = decode(&bytes, &mime, kind == Kind::Html);
            let (title, text, links) = match kind {
                Kind::Html => html_page(&text, &url),
                Kind::Text => (String::new(), tidy(&text), Vec::new()),
            };
            return Ok(Page {
                url: asked.to_string(),
                final_url: url.to_string(),
                title,
                kind: if kind == Kind::Html { "html" } else { "text" }.into(),
                text,
                links,
                truncated,
            });
        }
        Err(WebError::TooManyRedirects)
    }
}

/// Host without a leading `www.`, lowercased.
fn site(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    host.strip_prefix("www.").map(str::to_owned).unwrap_or(host)
}

fn request_error(e: &reqwest::Error) -> WebError {
    if e.is_timeout() {
        WebError::Timeout(TIMEOUT.as_secs())
    } else if e.is_connect() {
        WebError::Failed("could not connect to the site".into())
    } else {
        WebError::Failed("the request failed".into())
    }
}

async fn read_capped(resp: &mut reqwest::Response) -> Result<(Vec<u8>, bool), WebError> {
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| request_error(&e))? {
        let room = MAX_BYTES - body.len();
        if chunk.len() > room {
            body.extend_from_slice(&chunk[..room]);
            return Ok((body, true));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, false))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Html,
    Text,
}

fn kind_of(mime: &str, body: &[u8]) -> Result<Kind, WebError> {
    let essence = mime.split(';').next().unwrap_or_default().trim();
    match essence {
        "text/html" | "application/xhtml+xml" => Ok(Kind::Html),
        "text/plain"
        | "text/markdown"
        | "text/csv"
        | "text/xml"
        | "application/xml"
        | "application/json"
        | "application/rss+xml"
        | "application/atom+xml" => Ok(Kind::Text),
        "" => {
            let head = String::from_utf8_lossy(&body[..body.len().min(1024)]).to_ascii_lowercase();
            if head.contains("<html") || head.contains("<!doctype html") {
                Ok(Kind::Html)
            } else if std::str::from_utf8(body).is_ok() {
                Ok(Kind::Text)
            } else {
                Err(WebError::Unsupported("unknown binary content".into()))
            }
        }
        other => Err(WebError::Unsupported(other.to_string())),
    }
}

/// The charset named in a Content-Type value or an HTML `<meta>` near the top.
fn charset_label(mime: &str, body: &[u8], html: bool) -> Option<String> {
    let find = |s: &str| -> Option<String> {
        let at = s.find("charset=")? + "charset=".len();
        let rest = s[at..].trim_start_matches(['"', '\'']);
        let label: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
            .collect();
        (!label.is_empty()).then_some(label)
    };
    find(mime).or_else(|| {
        html.then(|| String::from_utf8_lossy(&body[..body.len().min(2048)]).to_ascii_lowercase())
            .and_then(|head| find(&head))
    })
}

/// Bytes → text in the page's charset (BOM first, then Content-Type, then `<meta>`, then UTF-8).
fn decode(body: &[u8], mime: &str, html: bool) -> String {
    let enc = charset_label(mime, body, html)
        .and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes()))
        .unwrap_or(encoding_rs::UTF_8);
    let (text, _, _) = enc.decode(body);
    text.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_kinds_and_charsets() {
        assert_eq!(kind_of("text/html; charset=utf-8", b""), Ok(Kind::Html));
        assert_eq!(kind_of("application/json", b"{}"), Ok(Kind::Text));
        assert_eq!(kind_of("", b"<!DOCTYPE html><html>"), Ok(Kind::Html));
        assert_eq!(kind_of("", b"plain words"), Ok(Kind::Text));
        assert_eq!(
            kind_of("application/pdf", b"%PDF").unwrap_err().code(),
            "web_unsupported"
        );
        assert!(kind_of("", &[0xff, 0xfe, 0x00, 0xd8]).is_err());
        // windows-1251 "Привет" named in a meta tag.
        let body = [
            b"<meta charset=\"windows-1251\"><p>".as_slice(),
            &[0xcf, 0xf0, 0xe8, 0xe2, 0xe5, 0xf2],
        ]
        .concat();
        assert!(decode(&body, "text/html", true).contains("Привет"));
        assert_eq!(
            charset_label("text/html; charset=\"ISO-8859-1\"", b"", true).as_deref(),
            Some("ISO-8859-1")
        );
        assert_eq!(decode("oʻzbek".as_bytes(), "text/plain", false), "oʻzbek");
    }

    #[tokio::test]
    async fn private_addresses_are_refused_without_a_request() {
        let f = Fetcher::new();
        for url in [
            "http://127.0.0.1:9/",
            "http://localhost/",
            "http://[::1]/",
            "http://10.0.0.1/",
        ] {
            assert_eq!(f.fetch(url).await.unwrap_err(), WebError::Private, "{url}");
        }
        assert_eq!(
            f.fetch("ftp://x.example/").await.unwrap_err().code(),
            "web_bad_url"
        );
    }
}
