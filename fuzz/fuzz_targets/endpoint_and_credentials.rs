#![no_main]

use laravel_rust_twilio_core::{AccountSid, AuthCredentials, Endpoint, SecretString, is_loopback_endpoint};
use libfuzzer_sys::fuzz_target;

const SID: &str = "AC00000000000000000000000000000001";

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    let mut fields = input.splitn(4, '\0');
    let url = fields.next().unwrap_or_default();
    let account = fields.next().unwrap_or_default();
    let user = fields.next().unwrap_or_default();
    let password = fields.next().unwrap_or_default();

    if let Ok(endpoint) = Endpoint::parse(url) {
        assert_eq!(format!("{endpoint:?}"), "Endpoint([redacted])");
        assert!(!url.contains(['\\', '?', '#']));
        assert!(
            !url.chars()
                .any(|character| character.is_whitespace() || character.is_control())
        );
        let (scheme, destination) = url.split_once("://").unwrap();
        let authority = destination.split('/').next().unwrap();
        assert!(!authority.contains('@'));
        if scheme.eq_ignore_ascii_case("http") {
            assert!(is_loopback_endpoint(url));
            if let Some(ipv6) = authority.strip_prefix('[') {
                let (host, _) = ipv6.split_once(']').unwrap();
                assert!(host.parse::<std::net::Ipv6Addr>().unwrap().is_loopback());
            } else {
                let host = authority.split(':').next().unwrap();
                assert!(host.parse::<std::net::Ipv4Addr>().unwrap().is_loopback());
            }
        } else {
            assert!(scheme.eq_ignore_ascii_case("https"));
        }
        let base = url.trim_end_matches('/');
        let request = format!("{base}/2010-04-01/Accounts/{SID}/Messages.json");
        assert!(endpoint.matches_request_url(&request));
        for suffix in ["/extra", "?x", "#", "/../Calls.json", "\\Calls.json"] {
            assert!(!endpoint.matches_request_url(&format!("{request}{suffix}")));
        }
        assert!(!endpoint.matches_request_url(&request.replace(SID, "AC0000%2f")));
        assert!(
            !endpoint.matches_request_url(&format!("{base}/%2e/2010-04-01/Accounts/{SID}/Messages.json"))
        );
    }

    let valid_sid = account.len() == 34
        && account.starts_with("AC")
        && account.as_bytes()[2..].iter().all(u8::is_ascii_hexdigit);
    assert_eq!(AccountSid::parse(account).is_ok(), valid_sid);
    let username = SecretString::new(user);
    let secret = SecretString::new(password);
    assert_eq!(
        username.is_ok(),
        !user.is_empty() && !user.chars().any(char::is_control)
    );
    assert_eq!(
        secret.is_ok(),
        !password.is_empty() && !password.chars().any(char::is_control)
    );
    if let (Ok(username), Ok(secret)) = (username, secret) {
        assert_eq!(username == secret, user == password);
        assert_eq!(format!("{username:?}"), "SecretString([redacted])");
        let credentials = AuthCredentials::api_key(AccountSid::parse(SID).unwrap(), username, secret);
        assert_eq!(credentials.is_ok(), !user.contains(':'));
        if let Ok(credentials) = credentials {
            assert_eq!(format!("{credentials:?}"), "AuthCredentials([redacted])");
        }
    }
});
