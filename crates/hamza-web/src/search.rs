//! Web search through the Brave Search API with the owner's own key (Phase 11e).
//!
//! The key is passed in per call (it lives in the macOS Keychain, read by the caller), sent only
//! in the `X-Subscription-Token` header marked sensitive, and never logged or put in errors.
//! The endpoint is fixed to `api.search.brave.com` over https; only the query and a few fixed
//! parameters are sent. Results are untrusted data for the caller (titles and snippets are
//! written by the sites).

use reqwest::StatusCode;
use reqwest::header::{ACCEPT, HeaderValue};
use serde::{Deserialize, Serialize};

use crate::{TIMEOUT, Url, WebError, request_error, tidy};

/// The only search endpoint HAMZA calls.
pub const BRAVE_ENDPOINT: &str = "https://api.search.brave.com/res/v1/web/search";
/// The host an approval names.
pub const BRAVE_HOST: &str = "api.search.brave.com";
/// Longest query sent (Brave's own limit is 400 characters).
pub const MAX_QUERY_CHARS: usize = 400;
/// Most results asked for in one search.
pub const MAX_RESULTS: usize = 10;
/// Most bytes read from one search answer.
const MAX_ANSWER_BYTES: usize = 2 * 1024 * 1024;
const SNIPPET_CHARS: usize = 600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
    /// The page's age as Brave reports it ("2 days ago", a date), when given.
    pub age: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub query: String,
    pub hits: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct Answer {
    web: Option<WebPart>,
}

#[derive(Deserialize)]
struct WebPart {
    #[serde(default)]
    results: Vec<RawHit>,
}

#[derive(Deserialize)]
struct RawHit {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    description: String,
    age: Option<String>,
}

/// A query HAMZA will send: trimmed, one line, 1..=[`MAX_QUERY_CHARS`] characters.
pub fn check_query(raw: &str) -> Result<String, WebError> {
    let q = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = q.chars().count();
    if n == 0 {
        return Err(WebError::SearchQuery("the search is empty".into()));
    }
    if n > MAX_QUERY_CHARS {
        return Err(WebError::SearchQuery(format!(
            "the search is longer than {MAX_QUERY_CHARS} characters"
        )));
    }
    Ok(q)
}

#[derive(Debug, Clone)]
pub struct BraveSearch {
    endpoint: String,
}

impl Default for BraveSearch {
    fn default() -> Self {
        Self::new()
    }
}

impl BraveSearch {
    pub fn new() -> Self {
        Self {
            endpoint: BRAVE_ENDPOINT.to_owned(),
        }
    }

    /// Tests point the client at a local server.
    #[cfg(feature = "test-support")]
    pub fn with_endpoint_for_tests(endpoint: &str) -> Self {
        Self {
            endpoint: endpoint.to_owned(),
        }
    }

    /// One search. `count` is clamped to 1..=[`MAX_RESULTS`].
    pub async fn search(
        &self,
        key: &str,
        query: &str,
        count: usize,
    ) -> Result<SearchResults, WebError> {
        let query = check_query(query)?;
        let mut token = HeaderValue::from_str(key.trim()).map_err(|_| WebError::SearchKey)?;
        token.set_sensitive(true);
        let mut url = Url::parse(&self.endpoint)
            .map_err(|_| WebError::Failed("bad search endpoint".into()))?;
        url.query_pairs_mut()
            .append_pair("q", &query)
            .append_pair("count", &count.clamp(1, MAX_RESULTS).to_string())
            .append_pair("text_decorations", "false")
            .append_pair("extra_snippets", "false")
            .append_pair("safesearch", "moderate");
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .timeout(TIMEOUT)
            .user_agent(concat!("HAMZA/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| WebError::Failed("could not start the request".into()))?;
        let mut resp = client
            .get(url)
            .header(ACCEPT, "application/json")
            .header("X-Subscription-Token", token)
            .send()
            .await
            .map_err(|e| request_error(&e))?;
        match resp.status() {
            StatusCode::OK => {}
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => return Err(WebError::SearchKey),
            StatusCode::PAYMENT_REQUIRED => return Err(WebError::SearchCredits),
            StatusCode::TOO_MANY_REQUESTS => return Err(WebError::SearchRate),
            StatusCode::UNPROCESSABLE_ENTITY => {
                return Err(WebError::SearchQuery(
                    "Brave did not accept the search".into(),
                ));
            }
            s => return Err(WebError::Status(s.as_u16())),
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|e| request_error(&e))? {
            if body.len() + chunk.len() > MAX_ANSWER_BYTES {
                return Err(WebError::Failed("the search answer is too large".into()));
            }
            body.extend_from_slice(&chunk);
        }
        let answer: Answer = serde_json::from_slice(&body)
            .map_err(|_| WebError::Failed("the search answer could not be read".into()))?;
        Ok(SearchResults {
            hits: answer
                .web
                .map(|w| w.results)
                .unwrap_or_default()
                .into_iter()
                .filter_map(hit)
                .take(MAX_RESULTS)
                .collect(),
            query,
        })
    }
}

/// Keep http(s) results; plain one-line title and snippet without tags.
fn hit(raw: RawHit) -> Option<SearchHit> {
    let url = Url::parse(&raw.url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let snippet: String = plain(&raw.description)
        .chars()
        .take(SNIPPET_CHARS)
        .collect();
    Some(SearchHit {
        title: plain(&raw.title),
        url: url.to_string(),
        snippet,
        age: raw.age.map(|a| plain(&a)).filter(|a| !a.is_empty()),
    })
}

/// Drop tags and decode the few entities Brave uses; one line.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    tidy(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_and_hits_are_cleaned() {
        assert_eq!(
            check_query("  Toshkent \n ob-havo ").unwrap(),
            "Toshkent ob-havo"
        );
        assert!(check_query("   ").is_err());
        assert!(check_query(&"a".repeat(401)).is_err());
        let h = hit(RawHit {
            title: "<strong>Toshkent</strong> &amp; viloyat".into(),
            url: "https://kun.uz/a".into(),
            description: "Bugun\n <b>quyosh</b>li".into(),
            age: Some(String::new()),
        })
        .unwrap();
        assert_eq!(h.title, "Toshkent & viloyat");
        assert_eq!(h.snippet, "Bugun quyoshli");
        assert_eq!(h.age, None);
        for bad in ["javascript:alert(1)", "file:///etc/passwd", "not a url"] {
            assert!(
                hit(RawHit {
                    title: "x".into(),
                    url: bad.into(),
                    description: String::new(),
                    age: None
                })
                .is_none()
            );
        }
    }

    #[test]
    fn the_endpoint_is_brave_over_https() {
        let url = Url::parse(&BraveSearch::new().endpoint).unwrap();
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some(BRAVE_HOST));
    }
}
