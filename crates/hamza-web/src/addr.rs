//! Which URLs and addresses HAMZA may fetch: public http(s) only. Loopback, private, link-local,
//! carrier-grade NAT, multicast, documentation and other special ranges are refused, so a page
//! (or a prompt-injected instruction) cannot make HAMZA reach the router, local services or
//! cloud metadata endpoints.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use reqwest::Url;

use crate::WebError;

/// Longest URL accepted (longer ones are usually tracking blobs or smuggled data).
pub const MAX_URL_CHARS: usize = 2048;

fn v4_is_public(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || a == 10
        || a == 127
        || (a == 100 && (64..128).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..32).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 192 && b == 88 && c == 99)
        || (a == 192 && b == 168)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
        || a >= 224)
}

fn v6_is_public(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return v4_is_public(v4);
    }
    let s = ip.segments();
    // Only global unicast (2000::/3) is reachable on the public internet.
    if s[0] & 0xe000 != 0x2000 {
        return false;
    }
    !(
        // Documentation, Teredo / ORCHID-style 2001::/23 special block, 6to4.
        (s[0] == 0x2001 && s[1] == 0x0db8) || (s[0] == 0x2001 && s[1] < 0x0200) || s[0] == 0x2002
    )
}

/// True for addresses on the public internet.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4_is_public(v4),
        IpAddr::V6(v6) => v6_is_public(v6),
    }
}

/// Parse and check a URL before any network use: http(s), a host, no user name or password,
/// not too long, no local-only names, and an IP literal must be public. The fragment is dropped.
pub fn check_url(raw: &str) -> Result<Url, WebError> {
    let raw = raw.trim();
    if raw.chars().count() > MAX_URL_CHARS {
        return Err(WebError::BadUrl("the address is too long".into()));
    }
    let mut url = Url::parse(raw).map_err(|_| WebError::BadUrl("not a web address".into()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(WebError::BadUrl(
            "only http and https pages can be read".into(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(WebError::BadUrl(
            "addresses with a user name or password are not read".into(),
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| WebError::BadUrl("the address has no host".into()))?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let local_names = [".localhost", ".local", ".internal", ".home.arpa", ".lan"];
    if host == "localhost" || local_names.iter().any(|s| host.ends_with(s)) {
        return Err(WebError::Private);
    }
    let literal = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = literal.parse::<IpAddr>()
        && !is_public(ip)
    {
        return Err(WebError::Private);
    }
    url.set_fragment(None);
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_ranges_are_refused() {
        for ip in [
            "0.0.0.0",
            "10.1.2.3",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "192.0.2.1",
            "198.18.0.1",
            "203.0.113.9",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "2001:db8::1",
            "2002::1",
            "64:ff9b::7f00:1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip} must be refused");
        }
        for ip in [
            "1.1.1.1",
            "93.184.215.14",
            "172.32.0.1",
            "2606:4700::1111",
            "::ffff:8.8.8.8",
        ] {
            assert!(is_public(ip.parse().unwrap()), "{ip} is public");
        }
    }

    #[test]
    fn urls_are_checked_before_any_request() {
        let ok = check_url(" https://Example.com/a?b=1#part ").unwrap();
        assert_eq!(ok.as_str(), "https://example.com/a?b=1");
        for bad in [
            "file:///etc/passwd",
            "ftp://example.com/",
            "javascript:alert(1)",
            "https://user:pw@example.com/",
            "example.com",
        ] {
            assert!(matches!(check_url(bad), Err(WebError::BadUrl(_))), "{bad}");
        }
        for private in [
            "http://localhost:8080/",
            "http://printer.local/",
            "http://127.0.0.1/",
            "http://[::1]:3000/",
            "http://169.254.169.254/latest/meta-data/",
            "http://0x7f000001/",
            "http://2130706433/",
            "http://router.home.arpa/",
        ] {
            assert_eq!(
                check_url(private).unwrap_err(),
                WebError::Private,
                "{private}"
            );
        }
        let long = format!("https://example.com/?q={}", "a".repeat(MAX_URL_CHARS));
        assert!(check_url(&long).is_err());
    }
}
