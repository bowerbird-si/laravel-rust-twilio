# laravel-rust-twilio-core

Rust port of [`laravel-notification-channels/twilio`](https://github.com/laravel-notification-channels/twilio): framework-free Twilio SMS, MMS, Content Template, and voice call builders and REST client.

Use this crate directly when you want Twilio message builders, validated `AccountSid` / `AuthCredentials`, and a pluggable async `Transport` without depending on `laravel-rust`. For the full Laravel for Rust 0.3 notification channel, service provider, and `testing::fake()`, see [`laravel-rust-twilio`](https://github.com/bowerbird-si/laravel-rust-twilio).

## Quick start

```toml
[dependencies]
laravel-rust-twilio-core = { git = "https://github.com/bowerbird-si/laravel-rust-twilio" }
```

```rust
use laravel_rust_twilio_core::{
    AccountSid, AuthCredentials, Client, CoreConfig, Endpoint, HttpRequest, HttpResponse,
    SecretString, Transport, TransportError, TwilioSmsMessage,
};

struct StubTransport;

impl Transport for StubTransport {
    async fn send(&self, _request: HttpRequest) -> Result<HttpResponse, TransportError> {
        Ok(HttpResponse {
            status: 201,
            headers: Vec::new(),
            body: br#"{"sid":"SM00000000000000000000000000000001","status":"queued"}"#.to_vec(),
        })
    }
}

async fn send_standalone() -> Result<(), laravel_rust_twilio_core::Error> {
    let sid = AccountSid::parse("AC00000000000000000000000000000001")?;
    let token = SecretString::new("SYNTHETIC-TWILIO-AUTH-TOKEN-0001")?;
    let credentials = AuthCredentials::auth_token(sid, token);
    let mut config = CoreConfig::default();
    config.from = Some("+12025550100".into());

    let client = Client::new(StubTransport, credentials, Endpoint::default(), config);
    let response = client
        .send(TwilioSmsMessage::create("Standalone SMS"), "+12025550101", false)
        .await?;
    assert_eq!(response.sid, "SM00000000000000000000000000000001");
    Ok(())
}
```

## Documentation and contributing

- [Package documentation](https://github.com/bowerbird-si/laravel-rust-twilio/blob/main/docs/index.md)
- [Security guide](https://github.com/bowerbird-si/laravel-rust-twilio/blob/main/docs/security.md)
- [Contributing](https://github.com/bowerbird-si/laravel-rust-twilio/blob/main/CONTRIBUTING.md)
- [Upstream licence notice](https://github.com/bowerbird-si/laravel-rust-twilio/blob/main/NOTICE)

## Status and licence

Maintenance status: active. MIT licensed, see [LICENSE](https://github.com/bowerbird-si/laravel-rust-twilio/blob/main/LICENSE).

Community package, not affiliated with Laravel.
