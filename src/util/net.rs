//! Outgoing requests on a caller's behalf, and the check that keeps them from
//! reaching anything private.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::stream::BoxStream;
use futures_util::{StreamExt, TryStreamExt};
use reqwest::ClientBuilder;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::LOCATION;
use reqwest::redirect::Policy;
use url::{Host, Url};

const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
/// What a browser and Node allow.
const MAX_REDIRECTS: usize = 20;

/// Whether an address must never be fetched: loopback, private networks,
/// link-local (with the cloud metadata address) and the reserved blocks.
pub fn is_private_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_private_v4(v4),
        IpAddr::V6(v6) => embedded_v4(v6).map_or_else(|| is_private_v6(v6), is_private_v4),
    }
}

/// The IPv4 host an IPv6 address reaches: mapped, through NAT64 or through 6to4.
fn embedded_v4(address: Ipv6Addr) -> Option<Ipv4Addr> {
    let v4 = |high: u16, low: u16| Some(Ipv4Addr::from(u32::from(high) << 16 | u32::from(low)));
    match address.segments() {
        [0, 0, 0, 0, 0, 0xffff, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] | [0x2002, high, low, ..] => {
            v4(high, low)
        }
        _ => None,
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

/// Only `2000::/3` is handed out for the public internet.
fn is_private_v6(address: Ipv6Addr) -> bool {
    address.segments()[0] & 0xe000 != 0x2000
}

/// Why a URL will not be fetched; the message is safe to show the caller.
#[derive(Debug, PartialEq, Eq)]
pub struct UnsafeUrl(pub &'static str);

/// Why nothing came back from a fetch; both reasons are safe to show the caller.
#[derive(Debug, PartialEq, Eq)]
pub enum FetchError {
    Unsafe(UnsafeUrl),
    Unreachable(String),
}

/// What came back from a fetch.
pub struct Fetched {
    pub status: u16,
    /// Where a redirect points, as the source wrote it.
    pub location: Option<String>,
    /// The declared length, which the source may lie about.
    pub content_length: Option<u64>,
    pub body: BoxStream<'static, std::io::Result<Bytes>>,
}

/// How the server reaches the internet. A test passes a fake.
#[async_trait]
pub trait Internet: Send + Sync {
    async fn resolve(&self, host: &str) -> std::io::Result<Vec<IpAddr>>;

    /// Fetches a URL without following a redirect; the error is a reason to show the caller.
    async fn get(&self, url: &Url) -> Result<Fetched, String>;
}

/// The addresses of a name for a new connection. The name was checked before, but it may
/// answer something else by now, so the addresses that are connected to are checked too.
struct PublicDns;

impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            if addresses.iter().any(|address| is_private_address(address.ip())) {
                return Err("the host resolves to an address that is not publicly routable".into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

/// Lets a client connect to public addresses only, whatever a name answers by then.
pub fn public_only(client: ClientBuilder) -> ClientBuilder {
    // A proxy would look the name up itself.
    client.dns_resolver(PublicDns).no_proxy()
}

/// The real network.
pub struct SystemInternet(reqwest::Client);

impl SystemInternet {
    pub fn new() -> reqwest::Result<Self> {
        let client = reqwest::Client::builder()
            // GitHub refuses a request without one.
            .user_agent("server-axum")
            .timeout(FETCH_TIMEOUT)
            .redirect(Policy::none());
        Ok(Self(public_only(client).build()?))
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
            location: response.headers().get(LOCATION).and_then(|value| value.to_str().ok()).map(str::to_owned),
            content_length: response.content_length(),
            body: response.bytes_stream().map_err(std::io::Error::other).boxed(),
        })
    }
}

/// Fetches a URL a caller chose, and follows its redirects. Every address on the way is
/// checked like the first: a public host may answer with a redirect to a private one.
pub async fn fetch_public(raw_url: &str, internet: &dyn Internet) -> Result<Fetched, FetchError> {
    let timed_out = || FetchError::Unreachable("This operation was aborted".into());
    tokio::time::timeout(FETCH_TIMEOUT, follow(raw_url, internet)).await.unwrap_or_else(|_| Err(timed_out()))
}

async fn follow(raw_url: &str, internet: &dyn Internet) -> Result<Fetched, FetchError> {
    let mut next = raw_url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        let url = assert_fetchable(&next, internet).await.map_err(FetchError::Unsafe)?;
        let fetched = internet.get(&url).await.map_err(FetchError::Unreachable)?;
        match &fetched.location {
            Some(location) if matches!(fetched.status, 301 | 302 | 303 | 307 | 308) => {
                next = url.join(location).map_err(|error| FetchError::Unreachable(error.to_string()))?.into();
            }
            _ => return Ok(fetched),
        }
    }
    Err(FetchError::Unreachable("redirect count exceeded".into()))
}

/// Checks that a URL is safe for this server to fetch: HTTPS, no credentials, and a
/// host whose every address is public, because which one a later connection picks is
/// not something this check controls.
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

    /// Names that answer these addresses. Every URL redirects to the path after `/to/`.
    struct Dns(&'static [&'static str]);

    #[async_trait]
    impl Internet for Dns {
        async fn resolve(&self, _host: &str) -> std::io::Result<Vec<IpAddr>> {
            Ok(self.0.iter().map(|address| address.parse().unwrap()).collect())
        }

        async fn get(&self, url: &Url) -> Result<Fetched, String> {
            let location = url.path().strip_prefix("/to/").map(str::to_owned);
            let status = if location.is_some() { 302 } else { 200 };
            Ok(Fetched { status, location, content_length: None, body: futures_util::stream::empty().boxed() })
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
            "64:ff9b::a9fe:a9fe",
            "2002:a00:1::1",
            "64:ff9b:1::a00:1",
            "fec0::1",
            "::10.0.0.1",
            "ff02::1",
        ] {
            assert!(is_private_address(address.parse().unwrap()), "{address}");
        }
        for address in
            ["93.184.216.34", "8.8.8.8", "172.32.0.1", "64:ff9b::808:808", "2606:2800:220:1:248:1893:25c8:1946"]
        {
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
    #[tokio::test]
    async fn checks_every_redirect_like_the_first_address() {
        for url in ["https://a.example/to//b.jar", "https://a.example/to/https://b.example/to//c.jar"] {
            assert_eq!(fetch_public(url, &PUBLIC).await.expect(url).status, 200);
        }
        for url in [
            "https://a.example/to/https://169.254.169.254/latest/meta-data/",
            "https://a.example/to/http://b.example/b.jar",
            "https://a.example/to/https://b.example/to/https://localhost/",
        ] {
            assert!(matches!(fetch_public(url, &PUBLIC).await, Err(FetchError::Unsafe(_))), "{url}");
        }
        // Points at itself.
        let circle = fetch_public("https://a.example/to/", &PUBLIC).await.err();
        assert_eq!(circle, Some(FetchError::Unreachable("redirect count exceeded".into())));
    }

    #[tokio::test]
    async fn connects_to_no_private_address_whatever_was_checked_before() {
        assert!(PublicDns.resolve("localhost".parse().unwrap()).await.is_err());
    }
}
