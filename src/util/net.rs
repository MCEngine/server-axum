//! Outgoing requests on a caller's behalf, and the check that keeps them from
//! reaching anything private.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::stream::BoxStream;
use futures_util::{StreamExt, TryStreamExt};
use url::{Host, Url};

const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

/// Whether an address must never be fetched: loopback, private networks,
/// link-local (with the cloud metadata address) and the reserved blocks.
pub fn is_private_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_private_v4(v4),
        // An IPv4-mapped address reaches the IPv4 host.
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or_else(|| is_private_v6(v6), is_private_v4),
    }
}

fn is_private_v4(address: Ipv4Addr) -> bool {
    let [a, b, ..] = address.octets();
    match a {
        0 | 10 | 127 => true,
        100 => (64..=127).contains(&b), // carrier-grade NAT
        169 => b == 254,                // link-local
        172 => (16..=31).contains(&b),  // private
        192 => b == 168 || b == 0,      // private, protocol assignments
        198 => b == 18 || b == 19,      // benchmarking
        _ => a >= 224,                  // multicast, reserved, broadcast
    }
}

fn is_private_v6(address: Ipv6Addr) -> bool {
    address.is_unspecified()
        || address.is_loopback()
        || address.is_unicast_link_local()
        || address.is_unique_local()
        || address.is_multicast()
}

/// Why a URL will not be fetched; the message is safe to show the caller.
#[derive(Debug, PartialEq, Eq)]
pub struct UnsafeUrl(pub &'static str);

/// What came back from a fetch.
pub struct Fetched {
    pub status: u16,
    /// The declared length, which the source may lie about.
    pub content_length: Option<u64>,
    pub body: BoxStream<'static, std::io::Result<Bytes>>,
}

/// How the server reaches the internet. A test passes a fake.
#[async_trait]
pub trait Internet: Send + Sync {
    async fn resolve(&self, host: &str) -> std::io::Result<Vec<IpAddr>>;

    /// Fetches a URL; the error is a reason to show the caller.
    async fn get(&self, url: &Url) -> Result<Fetched, String>;
}

/// The real network.
pub struct SystemInternet(reqwest::Client);

impl SystemInternet {
    pub fn new() -> reqwest::Result<Self> {
        Ok(Self(reqwest::Client::builder().timeout(FETCH_TIMEOUT).build()?))
    }
}

#[async_trait]
impl Internet for SystemInternet {
    async fn resolve(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        Ok(tokio::net::lookup_host((host, 443)).await?.map(|address| address.ip()).collect())
    }

    async fn get(&self, url: &Url) -> Result<Fetched, String> {
        let response = self.0.get(url.clone()).send().await.map_err(|error| error.to_string())?;
        Ok(Fetched {
            status: response.status().as_u16(),
            content_length: response.content_length(),
            body: response.bytes_stream().map_err(std::io::Error::other).boxed(),
        })
    }
}

/// Checks that a URL is safe for this server to fetch: HTTPS, no credentials, and a
/// host whose every address is public, because which one a later connection picks is
/// not something this check controls.
///
/// This narrows DNS rebinding rather than closing it: the connection resolves the
/// name again. `wiki/security/external-fetch.md` lists that as open.
pub async fn assert_fetchable(raw_url: &str, internet: &dyn Internet) -> Result<Url, UnsafeUrl> {
    let url = Url::parse(raw_url).map_err(|_| UnsafeUrl("That is not a valid URL."))?;
    if url.scheme() != "https" {
        return Err(UnsafeUrl("Only https URLs can be fetched."));
    }
    if !url.username().is_empty() || url.password().is_some_and(|password| !password.is_empty()) {
        return Err(UnsafeUrl("A URL carrying credentials will not be fetched."));
    }
    let literal = match url.host() {
        Some(Host::Ipv4(address)) => Some(IpAddr::V4(address)),
        Some(Host::Ipv6(address)) => Some(IpAddr::V6(address)),
        _ => None,
    };
    match (literal, url.host_str()) {
        (Some(address), _) if is_private_address(address) => Err(UnsafeUrl("That address is not publicly routable.")),
        (Some(_), _) => Ok(url),
        (None, Some(host)) => assert_public_name(host, internet).await.map(|()| url),
        (None, None) => Err(UnsafeUrl("That is not a valid URL.")),
    }
}

async fn assert_public_name(host: &str, internet: &dyn Internet) -> Result<(), UnsafeUrl> {
    // A trailing dot names the same host.
    let name = host.trim_end_matches('.');
    if name == "localhost" || name.ends_with(".localhost") || name.ends_with(".internal") {
        return Err(UnsafeUrl("That host is not publicly routable."));
    }
    let addresses = internet.resolve(host).await.map_err(|_| UnsafeUrl("That host could not be resolved."))?;
    if addresses.is_empty() {
        return Err(UnsafeUrl("That host resolves to no addresses."));
    }
    if addresses.into_iter().any(is_private_address) {
        return Err(UnsafeUrl("That host resolves to an address that is not publicly routable."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dns(&'static [&'static str]);

    #[async_trait]
    impl Internet for Dns {
        async fn resolve(&self, _host: &str) -> std::io::Result<Vec<IpAddr>> {
            Ok(self.0.iter().map(|address| address.parse().unwrap()).collect())
        }

        async fn get(&self, _url: &Url) -> Result<Fetched, String> {
            Err("no network in a unit test".into())
        }
    }

    const PUBLIC: Dns = Dns(&["93.184.216.34"]);

    #[test]
    fn tells_private_addresses_from_public_ones() {
        for address in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "224.0.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "::ffff:7f00:1",
        ] {
            assert!(is_private_address(address.parse().unwrap()), "{address}");
        }
        for address in ["93.184.216.34", "8.8.8.8", "172.32.0.1", "2606:2800:220:1:248:1893:25c8:1946"] {
            assert!(!is_private_address(address.parse().unwrap()), "{address}");
        }
    }

    #[tokio::test]
    async fn accepts_only_https_urls_of_public_hosts() {
        assert!(assert_fetchable("https://example.com/a.jar", &PUBLIC).await.is_ok());
        assert!(assert_fetchable("https://8.8.8.8/a.jar", &PUBLIC).await.is_ok());
        for url in [
            "not a url",
            "http://example.com/a.jar",
            "file:///etc/passwd",
            "gopher://example.com/",
            "https://user:pw@example.com/a.jar",
            "https://127.0.0.1/a.jar",
            "https://169.254.169.254/a.jar",
            "https://[::1]/a.jar",
            "https://[::ffff:127.0.0.1]/a.jar",
            "https://10.1.2.3/a.jar",
            "https://localhost/a.jar",
            "https://localhost./a.jar",
            "https://db.internal/a.jar",
            "https://api.localhost/a.jar",
        ] {
            assert!(assert_fetchable(url, &PUBLIC).await.is_err(), "{url}");
        }
    }

    #[tokio::test]
    async fn refuses_a_name_unless_every_address_is_public() {
        for dns in [Dns(&["169.254.169.254"]), Dns(&["93.184.216.34", "10.0.0.1"]), Dns(&[])] {
            assert!(assert_fetchable("https://evil.example.com/a.jar", &dns).await.is_err());
        }
    }
}
