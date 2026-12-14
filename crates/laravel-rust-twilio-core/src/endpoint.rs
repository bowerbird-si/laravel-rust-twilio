use std::{fmt, net::Ipv4Addr};

use url::{Host, Url};

use crate::{AccountSid, Error};

/// Default host of PHP's `TwilioService`.
pub const API_BASE_URI: &str = "https://api.twilio.com";

/// Validated REST base for PHP's `TwilioService`, e.g. `Endpoint::default()`.
#[derive(Clone, PartialEq, Eq)]
pub struct Endpoint(Url);

impl Endpoint {
    /// Parses a PHP SDK base override, e.g. `http://127.0.0.1:8080` for a local transport.
    pub fn parse(raw: impl AsRef<str>) -> Result<Self, Error> {
        let raw = raw.as_ref();
        let (scheme, destination) = raw
            .split_once("://")
            .ok_or(Error::InvalidEndpoint("missing scheme"))?;
        let (authority, path) = destination.split_once('/').unwrap_or((destination, ""));
        if authority.is_empty()
            || authority.contains('@')
            || raw.contains(['\\', '?', '#'])
            || raw
                .chars()
                .any(|character| character.is_whitespace() || character.is_control())
            || !safe_path(path)
        {
            return Err(Error::InvalidEndpoint("unsafe URL components"));
        }
        let url = Url::parse(raw).map_err(|_| Error::InvalidEndpoint("malformed URL"))?;
        if !scheme.eq_ignore_ascii_case("https")
            && !(scheme.eq_ignore_ascii_case("http") && literal_loopback(authority) && loopback(&url))
        {
            return Err(Error::InvalidEndpoint("HTTPS or numeric HTTP loopback required"));
        }
        Ok(Self(url))
    }

    /// Checks the origin and exact account resource used by PHP's `Twilio::sendMessage()`.
    #[must_use]
    pub fn matches_request_url(&self, raw: &str) -> bool {
        let Ok(url) = Self::parse(raw) else { return false };
        if self.0.origin() != url.0.origin() {
            return false;
        }
        let Some(resource) = url
            .0
            .path()
            .strip_prefix(self.base_path())
            .and_then(|path| path.strip_prefix("/2010-04-01/Accounts/"))
        else {
            return false;
        };
        let Some((sid, filename)) = resource.split_once('/') else {
            return false;
        };
        AccountSid::is_valid(sid) && matches!(filename, "Messages.json" | "Calls.json")
    }

    /// Whether PHP's SDK endpoint override resolves syntactically to a numeric loopback address.
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        loopback(&self.0)
    }

    fn base_path(&self) -> &str {
        self.0.path().trim_end_matches('/')
    }

    pub(crate) fn request_url(&self, account_sid: &AccountSid, resource: &str) -> String {
        format!(
            "{origin}{base}/2010-04-01/Accounts/{sid}/{resource}.json",
            origin = self.0.origin().ascii_serialization(),
            base = self.base_path(),
            sid = account_sid.as_str()
        )
    }
}

impl Default for Endpoint {
    fn default() -> Self {
        match Self::parse(API_BASE_URI) {
            Ok(endpoint) => endpoint,
            Err(_) => unreachable!("built-in API endpoint is valid"),
        }
    }
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Endpoint([redacted])")
    }
}

/// Tests a PHP SDK override for numeric loopback, e.g. `is_loopback_endpoint("http://[::1]")`.
#[must_use]
pub fn is_loopback_endpoint(raw: &str) -> bool {
    Endpoint::parse(raw).is_ok_and(|endpoint| endpoint.is_loopback())
}

fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    }
}

fn literal_loopback(authority: &str) -> bool {
    if let Some((host, _)) = authority
        .strip_prefix('[')
        .and_then(|value| value.split_once(']'))
    {
        return host
            .parse::<std::net::Ipv6Addr>()
            .is_ok_and(|ip| ip.is_loopback());
    }
    let host = authority.split(':').next().unwrap_or_default();
    host.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

fn safe_path(path: &str) -> bool {
    path.split('/').all(|segment| {
        let lower = segment.to_ascii_lowercase();
        let mut bytes = lower.bytes();
        while let Some(byte) = bytes.next() {
            if byte == b'%' {
                let Some(high) = bytes.next().and_then(|byte| char::from(byte).to_digit(16)) else {
                    return false;
                };
                let Some(low) = bytes.next().and_then(|byte| char::from(byte).to_digit(16)) else {
                    return false;
                };
                if matches!((high << 4) | low, 0..=32 | 35 | 37 | 47 | 63 | 92 | 127) {
                    return false;
                }
            }
        }
        !matches!(lower.replace("%2e", ".").as_str(), "." | "..")
    })
}
