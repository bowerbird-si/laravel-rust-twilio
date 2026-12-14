use std::time::Duration;

use crate::SecretString;

/// Marker for redacted PHP SDK credentials.
pub const REDACTED: &str = "[redacted]";

/// Description used when a PHP SDK diagnostic falls outside the allowlist.
pub const WITHHELD_DESCRIPTION: &str = "details withheld";

const PEER_MESSAGES: &[&str] = &[
    "Authenticate",
    "Too Many Requests",
    "Bad Request",
    "Unauthorized",
    "Forbidden",
    "Not Found",
    "Internal Server Error",
    "Bad Gateway",
    "Service Unavailable",
    "Gateway Timeout",
    "Invalid 'To' phone number",
    "Permission to send an SMS has not been enabled for the region indicated by the 'To' number",
    "The 'To' phone number provided is not yet verified for this account.",
];

const TRANSPORT_MESSAGES: &[&str] = &[
    "Request URL rejected",
    "Connection refused",
    "Connection timed out",
    "Request timed out",
    "Unexpected transport failure",
    "Connection to Twilio failed",
    "Failed reading Twilio response body",
];

/// Filters PHP SDK peer diagnostics, e.g. `sanitize_peer_message("Authenticate", &[])`.
#[must_use]
pub fn sanitize_peer_message(raw: &str, secrets: &[&str]) -> String {
    allowed(raw, PEER_MESSAGES, secrets)
        .unwrap_or(WITHHELD_DESCRIPTION)
        .to_owned()
}

/// Filters PHP SDK transport diagnostics, e.g. `sanitize_transport_message("Connection refused")`.
#[must_use]
pub fn sanitize_transport_message(raw: &str) -> String {
    sanitize_transport(raw, &[])
}

pub(crate) fn sanitize_transport(raw: &str, secrets: &[&str]) -> String {
    allowed(raw, TRANSPORT_MESSAGES, secrets)
        .unwrap_or(WITHHELD_DESCRIPTION)
        .to_owned()
}

/// Keeps a known PHP SDK diagnostic only if it cannot expose the supplied secret.
#[must_use]
pub fn redact_secret(raw: &str, secret: &SecretString) -> String {
    let secrets = &[secret.expose_secret()];
    allowed(raw, PEER_MESSAGES, secrets)
        .or_else(|| allowed(raw, TRANSPORT_MESSAGES, secrets))
        .unwrap_or(REDACTED)
        .to_owned()
}

fn allowed(raw: &str, known: &[&'static str], secrets: &[&str]) -> Option<&'static str> {
    if raw.len() > 256
        || raw.chars().any(char::is_control)
        || raw.contains(['%', '\\'])
        || raw.contains("://")
    {
        return None;
    }
    let phrase = known
        .iter()
        .copied()
        .find(|phrase| raw.eq_ignore_ascii_case(phrase))?;
    if secrets
        .iter()
        .any(|secret| overlaps(phrase.as_bytes(), secret.as_bytes()))
    {
        return None;
    }
    Some(phrase)
}

fn overlaps(phrase: &[u8], secret: &[u8]) -> bool {
    if secret.is_empty() {
        return false;
    }
    let (longer, shorter) = if phrase.len() >= secret.len() {
        (phrase, secret)
    } else {
        (secret, phrase)
    };
    longer
        .windows(shorter.len())
        .any(|window| window.eq_ignore_ascii_case(shorter))
}

/// Reads PHP SDK's Retry-After header as delta seconds, e.g. `"60"` for one minute.
#[must_use]
pub fn parse_retry_after(raw: &str) -> Option<Duration> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let seconds = raw.parse::<u64>().ok()?;
    (seconds <= 86_400).then(|| Duration::from_secs(seconds))
}
