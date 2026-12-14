# Testing

Intercept Twilio SMS, MMS, Content Template, and voice call sends in tests with `testing::fake()`, inspect outgoing form parameters, and script API or transport errors with synthetic data.

## Intercept sends in a Laravel test

`testing::fake(&app)` installs a scoped test double on the `Twilio` container singleton and restores the previous fake guard (or the live transport when no outer guard remains) when the `TwilioFake` guard drops.

```rust
use laravel::{Application, config::Env};
use laravel_rust_twilio::{Twilio, TwilioServiceProvider, TwilioSmsMessage, testing};

async fn assert_sms_sent() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            ("TWILIO_FROM", "+12025550100"),
        ]))
        .with_providers(|providers| {
            providers.add(TwilioServiceProvider::new());
        })
        .try_create()?;

    let fake = testing::fake(&app).await.map_err(|error| error.to_string())?;
    app.resolve::<Twilio>()
        .await
        .send_message(TwilioSmsMessage::create("Code: 000000"), "+12025550101", false)
        .await
        .map_err(|error| error.to_string())?;

    fake.assert_sent_count(1);
    fake.assert_sent(|send| {
        send.to == "+12025550101"
            && send.endpoint_path == "Messages.json"
            && send.form.iter().any(|(k, v)| k == "Body" && v == "Code: 000000")
    });
    Ok(())
}
```

`testing::fake(&app)` requires `APP_ENV=testing` and returns an error in other environments. Use `testing::fake_for(&service)` when unit-testing an isolated `Twilio` service instance.

## Assertions and failure scripting

`TwilioFake` validates recipients and sender configuration (`Error::InvalidReceiver`, `Error::MissingFrom`) and applies `TWILIO_DEBUG_TO` just like live sends:

- `assert_sent_count(n)` — verifies the exact number of validated sends recorded.
- `assert_nothing_sent()` — verifies zero sends were recorded.
- `assert_sent(predicate)` — verifies at least one `RecordedSend` matches.
- `recorded()` — returns `Vec<RecordedSend>` in order (`to`, `endpoint_path`, `form`, `message`).
- `fail_next_with(error)` — scripts an `Error` for the next validated send in FIFO order (replacing supplied diagnostic text with `WITHHELD_DESCRIPTION` while preserving error variant, status, and Twilio code).

## Synthetic test data and loopback mock servers

Always test with synthetic NANP `555-01xx` fiction phone numbers (such as `+12025550100`, `+12025550101`, `+12025550199`), fake SIDs (`AC00000000000000000000000000000001`), fake tokens, and `example.test` URLs. To exercise live HTTP transport behaviour (Basic Auth headers, 3xx redirect rejection, `Retry-After` parsing, or 1 MiB response limits), point `TWILIO_BASE_URI` at a local `http://127.0.0.1:<port>` loopback listener. Loopback `http://` traffic bypasses ambient proxies automatically.
