//! Where a request comes from: the address of the connection, or the one a proxy in front of the
//! server says it came from. Used for rate limits and the rough place shown beside a session, and
//! never stored.

use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::Once;

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use serde::Deserialize;

use crate::AppState;

/// Says once that a proxy's header isn't being read.
static UNREAD: Once = Once::new();

/// Where the server learns a request's address, from `[server] client_address`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientAddressSource {
    /// The connection itself. Right when nothing stands in front of the server, and safe whatever
    /// does, though behind a proxy every request then seems to come from the proxy.
    #[default]
    Connection,
    /// The last address in `X-Forwarded-For`, which the proxy in front of the server adds. Choose
    /// it only when the server can be reached through that proxy alone, since anyone who reaches
    /// the server directly can write the header. Without the header, the connection's address.
    XForwardedFor,
}

/// The address a request comes from, if the server knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientAddress(pub Option<IpAddr>);

impl ClientAddress {
    /// Finds the address of a request that arrived over `connection`, with these headers.
    #[must_use]
    pub fn find(
        source: ClientAddressSource,
        connection: Option<SocketAddr>,
        headers: &HeaderMap,
    ) -> Self {
        let connection = connection.map(|address| address.ip());
        let forwarded = match source {
            ClientAddressSource::Connection => None,
            ClientAddressSource::XForwardedFor => last_forwarded(headers),
        };
        Self(forwarded.or(connection).map(|ip| ip.to_canonical()))
    }

    /// The name rate limits count this address under: the whole address for IPv4, and its `/64`
    /// for IPv6, since one home or phone is usually given a whole `/64`.
    #[must_use]
    pub fn bucket(&self) -> Option<String> {
        self.0.map(|ip| match ip {
            IpAddr::V4(v4) => v4.to_string(),
            IpAddr::V6(v6) => {
                let s = v6.segments();
                format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
            }
        })
    }
}

/// The last address in the request's `X-Forwarded-For` headers: the one the nearest proxy added.
fn last_forwarded(headers: &HeaderMap) -> Option<IpAddr> {
    headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|list| list.split(','))
        .next_back()
        .and_then(|entry| entry.trim().parse().ok())
}

impl FromRequestParts<AppState> for ClientAddress {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        std::future::ready(Ok(Self::of(parts, state)))
    }
}

impl ClientAddress {
    /// The address of the request with these parts.
    #[must_use]
    pub fn of(parts: &Parts, state: &AppState) -> Self {
        if state.client == ClientAddressSource::Connection
            && parts.headers.contains_key("x-forwarded-for")
        {
            UNREAD.call_once(|| {
                tracing::warn!(
                    "requests may be coming through a proxy, and then everyone shares one \
                     connection's rate limits: see client_address in deploy/README.md"
                );
            });
        }
        let connection = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(address)| *address);
        Self::find(state.client, connection, &parts.headers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn forwarded(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append("x-forwarded-for", HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    const PROXY: &str = "10.0.0.2:41000";

    fn find(source: ClientAddressSource, headers: &HeaderMap) -> Option<String> {
        ClientAddress::find(source, Some(PROXY.parse().unwrap()), headers)
            .0
            .map(|ip| ip.to_string())
    }

    #[test]
    fn by_default_the_header_is_ignored_because_anyone_can_write_it() {
        let headers = forwarded(&["198.51.100.7"]);
        assert_eq!(
            find(ClientAddressSource::Connection, &headers).as_deref(),
            Some("10.0.0.2")
        );
    }

    #[test]
    fn behind_a_proxy_the_address_it_added_counts_and_not_what_the_browser_wrote() {
        let source = ClientAddressSource::XForwardedFor;
        // The browser wrote the first; the proxy added the last.
        let headers = forwarded(&["1.2.3.4, 198.51.100.7"]);
        assert_eq!(find(source, &headers).as_deref(), Some("198.51.100.7"));
        let headers = forwarded(&["1.2.3.4", "198.51.100.7"]);
        assert_eq!(find(source, &headers).as_deref(), Some("198.51.100.7"));
        // A last entry that isn't an address isn't trusted, and nothing earlier is either.
        let headers = forwarded(&["198.51.100.7, nonsense"]);
        assert_eq!(find(source, &headers).as_deref(), Some("10.0.0.2"));
        assert_eq!(find(source, &HeaderMap::new()).as_deref(), Some("10.0.0.2"));
    }

    #[test]
    fn ipv4_counts_by_address_and_ipv6_by_its_64() {
        let bucket = |ip: &str| ClientAddress(Some(ip.parse().unwrap())).bucket().unwrap();
        assert_eq!(bucket("198.51.100.7"), "198.51.100.7");
        assert_eq!(bucket("2001:db8:1:2:aaaa::1"), "2001:db8:1:2::/64");
        assert_eq!(bucket("2001:db8:1:2:bbbb::9"), "2001:db8:1:2::/64");
        // An IPv4 address written as IPv6 is the same address.
        let mapped = ClientAddress::find(
            ClientAddressSource::Connection,
            Some("[::ffff:198.51.100.7]:5000".parse().unwrap()),
            &HeaderMap::new(),
        );
        assert_eq!(mapped.bucket().as_deref(), Some("198.51.100.7"));
        assert_eq!(ClientAddress(None).bucket(), None);
    }
}
