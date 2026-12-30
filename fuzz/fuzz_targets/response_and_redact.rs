#![no_main]

use laravel_rust_twilio_core::{
    Error, HttpResponse, MAX_RESPONSE_BYTES, REDACTED, SecretString, WITHHELD_DESCRIPTION, decode_response,
    redact_secret, sanitize_peer_message, sanitize_transport_message,
};
use libfuzzer_sys::fuzz_target;

const PEER: &[&str] = &[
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

const TRANSPORT: &[&str] = &[
    "Connection refused",
    "Connection timed out",
    "Request timed out",
    "Unexpected transport failure",
    "Connection to Twilio failed",
    "Failed reading Twilio response body",
    "Request URL rejected",
];

fn overlaps(phrase: &str, secret: &str) -> bool {
    let secret = secret.to_ascii_lowercase();
    let phrase = phrase.to_ascii_lowercase();
    !secret.is_empty() && (phrase.contains(&secret) || secret.contains(&phrase))
}

fn retry_hint(value: &str) -> Option<std::time::Duration> {
    if value.is_empty() {
        return None;
    }
    let mut seconds = 0u64;
    for byte in value.bytes() {
        let digit = byte.checked_sub(b'0')?;
        if digit > 9 {
            return None;
        }
        seconds = seconds * 10 + u64::from(digit);
        if seconds > 86_400 {
            return None;
        }
    }
    Some(std::time::Duration::from_secs(seconds))
}

fuzz_target!(|data: &[u8]| {
    let Some((status, data)) = data.split_first_chunk::<2>() else {
        return;
    };
    let status = u16::from_be_bytes(*status);
    let mut fields = data.splitn(3, |byte| *byte == 0);
    let secret = String::from_utf8_lossy(fields.next().unwrap_or_default());
    let headers = String::from_utf8_lossy(fields.next().unwrap_or_default());
    let body = fields.next().unwrap_or_default();
    let headers: Vec<(String, String)> = headers
        .split('\n')
        .map(|line| {
            let (name, value) = line.split_once(':').unwrap_or((line, ""));
            (name.to_owned(), value.to_owned())
        })
        .collect();
    let retry_headers: Vec<_> = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("retry-after"))
        .collect();
    let expected_retry = match retry_headers.as_slice() {
        [(_, value)] => retry_hint(value),
        _ => None,
    };
    let raw = String::from_utf8_lossy(body);
    let peer = sanitize_peer_message(&raw, &[&secret]);
    assert!(
        peer == WITHHELD_DESCRIPTION
            || PEER.contains(&peer.as_str()) && peer.eq_ignore_ascii_case(&raw) && !overlaps(&peer, &secret)
    );
    let transport = sanitize_transport_message(&raw);
    assert!(
        transport == WITHHELD_DESCRIPTION
            || TRANSPORT.contains(&transport.as_str()) && transport.eq_ignore_ascii_case(&raw)
    );
    if let Ok(secret) = SecretString::new(secret.as_ref()) {
        let redacted = redact_secret(&raw, &secret);
        assert!(
            redacted == REDACTED
                || (PEER.contains(&redacted.as_str()) || TRANSPORT.contains(&redacted.as_str()))
                    && redacted.eq_ignore_ascii_case(&raw)
                    && !overlaps(&redacted, secret.expose_secret())
        );
    }

    // Every input reaches success decoding, even when the status bytes
    // select an error. Exercise arbitrary JSON and a known valid envelope.
    for payload in [body, br#"{"sid":"SM123","status":"queued"}"#.as_slice()] {
        let result = decode_response(
            HttpResponse {
                status: 201,
                headers: Vec::new(),
                body: payload.to_vec(),
            },
            &[&secret],
        );
        if payload == br#"{"sid":"SM123","status":"queued"}"# {
            let resource = result.expect("valid resource");
            assert_eq!(resource.sid, "SM123");
            assert_eq!(resource.status.as_deref(), Some("queued"));
        } else if let Ok(resource) = result {
            assert_eq!(resource.raw_status_code, 201);
            assert!(!resource.sid.is_empty());
        }
    }

    let response = HttpResponse {
        status,
        headers,
        body: body.to_vec(),
    };
    let decoded = decode_response(response, &[&secret]);
    if body.len() > MAX_RESPONSE_BYTES {
        assert!(matches!(decoded, Err(Error::ResponseTooLarge)));
        return;
    }
    match status {
        200..=299 => match decoded {
            Ok(reply) => {
                assert_eq!(reply.raw_status_code, status);
                assert!(!reply.sid.is_empty());
            }
            Err(error) => assert!(matches!(error, Error::InvalidResponse(_))),
        },
        400..=599 => {
            let Err(Error::Api {
                status: actual,
                description,
                retry_after,
                ..
            }) = decoded
            else {
                panic!("expected API error");
            };
            assert_eq!(actual, status);
            assert_eq!(retry_after, expected_retry);
            assert!(
                description == WITHHELD_DESCRIPTION
                    || PEER.contains(&description.as_str()) && !overlaps(&description, &secret)
            );
        }
        _ => assert!(matches!(decoded, Err(Error::Communication(_)))),
    }
});
