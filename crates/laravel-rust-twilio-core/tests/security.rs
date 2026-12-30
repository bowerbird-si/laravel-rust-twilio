//! Security boundary tests for the PHP SDK equivalent.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use laravel_rust_twilio_core::*;
use serde_json::json;

const SID: &str = "AC00000000000000000000000000000001";
const TOKEN: &str = "synthetic-token";
const PHONE: &str = "+12025550199";
const PATH: &str = "/2010-04-01/Accounts/AC00000000000000000000000000000001/Messages.json";

#[test]
fn sid_is_one_strict_path_segment() {
    let mixed_hex = format!("AC{}", "abcdef0123456789".repeat(2));
    for value in [SID, "ACFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF", mixed_hex.as_str()] {
        assert_eq!(AccountSid::parse(value).unwrap().as_str(), value);
    }
    for value in [
        "",
        "AC",
        "ac00000000000000000000000000000001",
        "AC0000000000000000000000000000000G",
        "AC0000000000000000000000000000000/",
        "AC0000000000000000000000000000000é",
        "AC0000000000000000000000000000000\n",
        "AC0000000000000000000000000000%2f",
        "AC00000000000000000000000000000001/../",
    ] {
        assert!(
            matches!(AccountSid::parse(value), Err(Error::InvalidAccountSid)),
            "{value:?}"
        );
    }
}

#[test]
fn credentials_are_redacted_and_zeroizing() {
    fn requires_zeroize_on_drop<T: zeroize::ZeroizeOnDrop>() {}
    requires_zeroize_on_drop::<SecretString>();

    let token = SecretString::new(TOKEN).unwrap();
    // Exercise equality and inequality. Timing behavior comes from subtle::ConstantTimeEq.
    assert_eq!(token, token.clone());
    assert_ne!(token, SecretString::new("synthetic-value").unwrap());
    assert_ne!(token, SecretString::new("different length").unwrap());
    assert_eq!(format!("{token:?}"), "SecretString([redacted])");
    for invalid in ["", "fake\r\nheader", "has\0nul", "has\u{85}control", "\t"] {
        assert!(matches!(
            SecretString::new(invalid),
            Err(Error::InvalidCredentials(_))
        ));
    }

    let sid = AccountSid::parse(SID).unwrap();
    let user = SecretString::new("synthetic-key").unwrap();
    let password = SecretString::new("synthetic-password:with-colon").unwrap();
    assert!(matches!(
        AuthCredentials::api_key(
            sid.clone(),
            SecretString::new("bad:user").unwrap(),
            password.clone()
        ),
        Err(Error::InvalidCredentials(_))
    ));
    for auth in [
        AuthCredentials::auth_token(sid.clone(), token),
        AuthCredentials::api_key(sid, user, password).unwrap(),
    ] {
        let debug = format!("{auth:?}");
        assert_eq!(debug, "AuthCredentials([redacted])");
    }
}

#[test]
fn endpoints_require_safe_syntax_and_exact_routing() {
    for url in [
        "http://localhost",
        "http://localhost.",
        "http://example.test",
        "http://127.1",
        "http://2130706433",
        "http://0177.0.0.1",
        "http://127.000.000.001",
        "http://127.0.0.1.",
        "http://%31%32%37.0.0.1",
        "http://[::ffff:127.0.0.1]",
        "http://128.0.0.1",
        "https://fake@example.test",
        "https://@example.test",
        "https://:fake@example.test",
        "https://example.test/path?query",
        "https://example.test/path?",
        "https://example.test/#",
        "https://example.test/path#fragment",
        "https://example.test\\path",
        "https://example.test/has space",
        "https://example.test/has\nnewline",
        "https://example.test/has\u{a0}space",
        "https:///example.test",
        "https://example.test/./rest",
        "https://example.test/../rest",
        "https://example.test/%2e/rest",
        "https://example.test/%2E%2e/rest",
        "https://example.test/.%2e/rest",
        "https://example.test/%252e/rest",
        "https://example.test/%2f/rest",
        "https://example.test/%5C/rest",
        "https://example.test/%xx/rest",
    ] {
        assert!(
            matches!(Endpoint::parse(url), Err(Error::InvalidEndpoint(_))),
            "{url:?}"
        );
        assert!(!is_loopback_endpoint(url), "{url:?}");
    }
    for url in [
        "http://127.0.0.1:8080",
        "http://127.255.0.1",
        "http://[::1]:8080",
        "https://[0:0:0:0:0:0:0:1]",
    ] {
        assert!(is_loopback_endpoint(url), "{url:?}");
    }

    let endpoint = Endpoint::parse("https://example.test/private-base").unwrap();
    assert!(!endpoint.is_loopback());
    assert_eq!(format!("{endpoint:?}"), "Endpoint([redacted])");
    assert!(endpoint.matches_request_url(&format!("https://example.test:443/private-base{PATH}")));
    assert!(!endpoint.matches_request_url(&format!("https://example.test{PATH}")));
    assert!(!endpoint.matches_request_url(&format!(
        "https://example.test/private-base/../private-base{PATH}"
    )));
    assert!(!endpoint.matches_request_url(&format!("https://example.test/private-base{PATH}?")));
    assert!(!endpoint.matches_request_url(&format!("https://example.test:8443/private-base{PATH}")));
    assert!(!endpoint.matches_request_url(&format!("https://sub.example.test/private-base{PATH}")));
    assert!(!endpoint.matches_request_url(&format!("https://example.test/private-base{PATH}/extra")));
    assert!(!endpoint.matches_request_url(&format!(
        "https://example.test/private-base{}",
        PATH.replace(SID, "ACFake")
    )));
    assert!(
        Endpoint::default()
            .matches_request_url(&format!("{API_BASE_URI}{}", PATH.replace("Messages", "Calls")))
    );
}

fn reply(status: u16, body: Vec<u8>) -> HttpResponse {
    HttpResponse {
        status,
        body,
        headers: vec![],
    }
}

struct InspectTransport(Result<HttpResponse, &'static str>);

impl Transport for InspectTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let debug = format!("{request:?}");
        for sensitive in [
            request.url(),
            request.authorization(),
            "private-base",
            SID,
            PHONE,
            "private+message",
        ] {
            assert!(!debug.contains(sensitive));
        }
        self.0
            .clone()
            .map_err(|detail| TransportError::Communication(detail.to_owned()))
    }
}

fn client(result: Result<HttpResponse, &'static str>, token: &str) -> Client<InspectTransport> {
    let credentials =
        AuthCredentials::auth_token(AccountSid::parse(SID).unwrap(), SecretString::new(token).unwrap());
    let config = CoreConfig {
        from: Some(PHONE.to_owned()),
        ..CoreConfig::default()
    };
    assert!(!format!("{config:?}").contains(PHONE));
    Client::new(
        InspectTransport(result),
        credentials,
        Endpoint::parse("https://example.test/private-base").unwrap(),
        config,
    )
}

#[tokio::test]
async fn client_rejects_redirects_and_oversize_responses() {
    let mut response = reply(307, format!("{PHONE}{TOKEN}").into_bytes());
    response.headers.push((
        "Location".to_owned(),
        "https://example.test/private-redirect".to_owned(),
    ));
    let debug = format!("{response:?}");
    assert!(!debug.contains("private-redirect"));
    assert!(!debug.contains(PHONE));
    assert!(!debug.contains(TOKEN));
    let client = client(Ok(response), TOKEN);
    let debug = format!("{client:?}");
    assert!(!debug.contains("private-base"));
    assert!(!debug.contains(TOKEN));
    assert!(
        matches!(client.send("private message", PHONE, false).await, Err(Error::Communication(detail)) if detail == "redirect rejected")
    );

    for status in [200, 400, 500] {
        assert!(matches!(
            decode_response(reply(status, vec![b' '; MAX_RESPONSE_BYTES + 1]), &[]),
            Err(Error::ResponseTooLarge)
        ));
    }
    let mut body = br#"{"sid":"SM00000000000000000000000000000001"}"#.to_vec();
    body.resize(MAX_RESPONSE_BYTES, b' ');
    assert!(decode_response(reply(201, body), &[]).is_ok());
}

#[test]
fn retry_after_accepts_only_one_bounded_delta() {
    for (input, expected) in [("0", 0), ("012", 12), ("86400", 86_400)] {
        assert_eq!(parse_retry_after(input), Some(Duration::from_secs(expected)));
    }
    for input in [
        "",
        " 12",
        "12 ",
        "+12",
        "-1",
        "1.5",
        "1, 2",
        "86401",
        "18446744073709551616",
        "١",
        "10\r\n",
        "Fri, 18 Dec 2026 12:00:00 GMT",
    ] {
        assert_eq!(parse_retry_after(input), None, "{input:?}");
    }
    for (values, expected) in [
        (vec![("Retry-After", "12")], Some(Duration::from_secs(12))),
        (vec![("Retry-After", "12"), ("retry-after", "12")], None),
        (vec![("Retry-After", "12"), ("RETRY-AFTER", "broken")], None),
        (vec![("Retry-After", "1, 2")], None),
    ] {
        let mut response = reply(429, br#"{"code":20429,"message":"Too Many Requests"}"#.to_vec());
        response.headers = values
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        let error = decode_response(response, &[]).unwrap_err();
        assert_eq!(error.twilio_code(), Some(20429));
        assert!(matches!(error, Error::Api { retry_after, .. } if retry_after == expected));
    }
}

#[tokio::test]
async fn diagnostics_fail_closed() {
    assert_eq!(sanitize_peer_message("AUTHENTICATE", &[]), "Authenticate");
    assert_eq!(
        sanitize_peer_message("Authenticate", &["AUTH"]),
        WITHHELD_DESCRIPTION
    );
    assert_eq!(
        sanitize_peer_message("Authenticate", &["fake-authenticate-token"]),
        WITHHELD_DESCRIPTION
    );
    assert_eq!(
        sanitize_transport_message("connection refused"),
        "Connection refused"
    );
    assert_eq!(
        redact_secret("Connection refused", &SecretString::new("REFUSED").unwrap()),
        REDACTED
    );
    assert_eq!(
        redact_secret("Authenticate", &SecretString::new(TOKEN).unwrap()),
        "Authenticate"
    );
    for unsafe_detail in [
        PHONE,
        TOKEN,
        "authenticate\n",
        " Bad Request",
        "Not Found%0a",
        "https://example.test",
        "Bad Gateway: extra text",
        "Too Many Requests\u{7f}",
        &"a".repeat(257),
    ] {
        assert_eq!(sanitize_peer_message(unsafe_detail, &[]), WITHHELD_DESCRIPTION);
        assert_eq!(sanitize_transport_message(unsafe_detail), WITHHELD_DESCRIPTION);
    }

    let response = reply(
        401,
        serde_json::to_vec(&json!({"code": 20003, "message": "Authenticate"})).unwrap(),
    );
    let error = client(Ok(response), "auth")
        .send("private message", PHONE, false)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Api { description, .. } if description == WITHHELD_DESCRIPTION));
    let error = client(Err("Connection refused"), "refused")
        .send("private message", PHONE, false)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Communication(description) if description == WITHHELD_DESCRIPTION));

    for code in [json!(-1), json!(4_294_967_296u64), json!("20003"), json!(null)] {
        let response = reply(
            400,
            serde_json::to_vec(&json!({"code": code, "message": PHONE})).unwrap(),
        );
        assert!(
            matches!(decode_response(response, &[]), Err(Error::Api { code: None, description, .. }) if description == WITHHELD_DESCRIPTION)
        );
    }
    for nested in [json!({"value": 20003}), json!(["Authenticate"])] {
        let response = reply(
            400,
            serde_json::to_vec(&json!({"code": nested, "message": nested})).unwrap(),
        );
        assert!(matches!(
            decode_response(response, &[]),
            Err(Error::Api { code: None, description, .. }) if description == WITHHELD_DESCRIPTION
        ));
    }
    let ambiguous = reply(
        401,
        br#"{"code":20003,"code":21211,"message":"Authenticate"}"#.to_vec(),
    );
    assert!(matches!(
        decode_response(ambiguous, &[]),
        Err(Error::Api { code: None, description, .. }) if description == WITHHELD_DESCRIPTION
    ));
}
