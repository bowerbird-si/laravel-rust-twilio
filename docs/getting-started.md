# Getting started

Install `laravel-rust-twilio`, register `TwilioServiceProvider`, configure credentials, and send SMS, MMS, Content Template, or voice call notifications through Twilio's REST API.

## Prerequisites

- Rust 1.99 or newer (edition 2024).
- A Laravel for Rust 0.3 application (or use `laravel-rust-twilio-core` standalone without the framework).
- A Twilio Account SID with either an Auth Token or an API Key SID and Secret for live delivery.

## Installation

Add the crate to `Cargo.toml`:

```toml
[dependencies]
laravel-rust-twilio = { git = "https://github.com/bowerbird-si/laravel-rust-twilio" }
```

For framework-free message builders and REST client:

```toml
[dependencies]
laravel-rust-twilio-core = { git = "https://github.com/bowerbird-si/laravel-rust-twilio" }
```

## Register the service provider

Add `TwilioServiceProvider` to your application builder:

```rust
use laravel::Application;
use laravel_rust_twilio::TwilioServiceProvider;

let _builder = Application::configure().with_providers(|providers| {
    providers.add(TwilioServiceProvider::new());
});
```

Configure Twilio credentials and a default sender in the environment:

```shellscript
TWILIO_ACCOUNT_SID=AC00000000000000000000000000000001
TWILIO_AUTH_TOKEN=SYNTHETIC-TWILIO-AUTH-TOKEN-0001
TWILIO_FROM=+12025550100
```

Alternatively, set `TWILIO_USERNAME` (API Key SID) and `TWILIO_PASSWORD` (API Key Secret) alongside `TWILIO_ACCOUNT_SID`; API Key credentials take precedence over `TWILIO_AUTH_TOKEN`.

## Send your first SMS

This runnable example boots a testing application, attaches `testing::fake()`, and verifies an SMS without contacting Twilio:

```rust
use laravel::{Application, config::Env};
use laravel_rust_twilio::{Twilio, TwilioServiceProvider, TwilioSmsMessage, testing};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "testing")]))
        .with_providers(|providers| {
            providers.add(TwilioServiceProvider::new());
        })
        .try_create()?;
    let fake = testing::fake(&app).await.map_err(|error| error.to_string())?;
    let message = TwilioSmsMessage::create("Order ready").from("+12025550100");
    app.resolve::<Twilio>()
        .await
        .send_message(message, "+12025550101", false)
        .await
        .map_err(|error| error.to_string())?;

    fake.assert_sent_count(1);
    fake.assert_sent(|send| send.to == "+12025550101" && send.endpoint_path == "Messages.json");
    Ok(())
}
```

Run it directly from the repository with `cargo run --example quickstart`.

## Next

- Explore SMS, MMS, Content Template, and voice call builders in [Messages](messages.md).
- Configure `TWILIO_DEBUG_TO`, `TWILIO_SHORTEN_URLS`, and `TWILIO_IGNORED_ERROR_CODES` in [Configuration](configuration.md).
- Wire `TwilioChannel` and `NotificationFailed` listeners in the [Cookbook](cookbook.md).
