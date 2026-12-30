# Cookbook

End-to-end recipes for wiring `TwilioChannel` notifications, enabling alphanumeric senders, listening to `NotificationFailed`, and using `laravel-rust-twilio-core` standalone.

## Recipe 1: Send an SMS notification through `TwilioChannel`

**Goal:** Implement `Receives<TwilioChannel>`, `Notification`, and `ToChannel` for a domain model and an on-demand `TwilioTarget`.

**Setup:** Register `TwilioServiceProvider` and configure `TWILIO_FROM` (or set `.from(...)` on the message).

```rust
use laravel::notification::{self, Notification, Receives, ToChannel};
use laravel_rust_twilio::{
    TwilioChannel, TwilioMessage, TwilioRoute, TwilioSmsMessage, TwilioTarget,
};

#[derive(Debug)]
struct OrderShipped {
    order_id: u64,
}

struct Customer {
    phone: String,
    supports_alpha: bool,
}

impl Receives<TwilioChannel> for Customer {
    fn route(&self) -> Option<TwilioRoute> {
        Some(
            TwilioRoute::to(&self.phone)
                .with_alphanumeric_sender(self.supports_alpha),
        )
    }
}

impl Notification<Customer> for OrderShipped {
    type Channels = TwilioChannel;
}

impl ToChannel<TwilioChannel, Customer> for OrderShipped {
    fn message(&self, _notifiable: &Customer) -> laravel::Result<impl Into<TwilioMessage>> {
        Ok(TwilioSmsMessage::create(format!(
            "Order #{} has shipped.",
            self.order_id
        )))
    }
}

impl Notification<TwilioTarget> for OrderShipped {
    type Channels = TwilioChannel;
}

impl ToChannel<TwilioChannel, TwilioTarget> for OrderShipped {
    fn message(&self, _notifiable: &TwilioTarget) -> laravel::Result<impl Into<TwilioMessage>> {
        // Plain strings also convert directly into TwilioSmsMessage:
        Ok(format!("Order #{} has shipped.", self.order_id))
    }
}

async fn notify_customer() -> laravel::Result<()> {
    let customer = Customer {
        phone: "+12025550101".into(),
        supports_alpha: true,
    };
    notification::to(&customer)
        .send(OrderShipped { order_id: 42 })
        .await?;

    let target = TwilioTarget::new("+12025550101");
    notification::to(&target)
        .send(OrderShipped { order_id: 42 })
        .await?;
    Ok(())
}
```

**How it works and pitfalls:** Returning `None` from `Receives::route()` lets Laravel skip the channel without constructing the message. Returning `Some(TwilioRoute::missing())` lets `TwilioChannel` dispatch `NotificationFailed` with `Error::InvalidReceiver` and apply `ignored_error_codes`.

## Recipe 2: Handle `NotificationFailed` and ignored Twilio error codes

**Goal:** Observe delivery failures via `NotificationFailed` while suppressing expected recipient errors like `21211` (invalid phone number).

```rust
use laravel::{Application, event::Event};
use laravel_rust_twilio::{NotificationFailed, TwilioServiceProvider};

async fn record_failure(failed: Event<NotificationFailed>) {
    if let Some(code) = failed.twilio_code() {
        // Inspect Twilio error code without logging credentials or raw peer bodies.
        let _ = code;
    }
}

fn configure_failure_listener() -> laravel::Result<Application> {
    Ok(Application::configure()
        .with_providers(|providers| {
            providers.add(TwilioServiceProvider::new());
        })
        .with_events(|events, _| {
            events.listen(record_failure);
        })
        .try_create()?)
}
```

**How it works and pitfalls:** `TwilioChannel` always dispatches `NotificationFailed` before checking `ignored_error_codes`. When `ignored_error_codes` matches `failed.twilio_code()` (or is `IgnoredErrorCodes::All`), `TwilioChannel::send()` returns `Ok(())` so queues do not retry permanently invalid phone numbers.

## Recipe 3: Send a voice call or WhatsApp Content Template directly

**Goal:** Call `Twilio::send_message()` directly when you need the returned Twilio resource `sid` and `status`.

```rust
use std::collections::BTreeMap;

use laravel_rust_twilio::{Twilio, TwilioCallMessage, TwilioContentTemplateMessage};

async fn send_voice_and_whatsapp() -> laravel::Result<()> {
    let twilio = laravel::resolve::<Twilio>().await?;

    let call = TwilioCallMessage::create("https://example.test/twiml/alert")
        .from("+12025550100")
        .method("POST");
    let call_response = twilio.send_message(call, "+12025550101", false).await?;
    let _call_sid = call_response.sid;

    let whatsapp = TwilioContentTemplateMessage::create("")
        .from("whatsapp:+12025550100")
        .content_sid("HX00000000000000000000000000000001")
        .content_variables(BTreeMap::from([("1".into(), "Ready".into())]));
    let msg_response = twilio
        .send_message(whatsapp, "whatsapp:+12025550102", false)
        .await?;
    let _msg_sid = msg_response.sid;
    Ok(())
}
```

**How it works and pitfalls:** `Twilio::send_message()` returns `SendResponse` (`sid`, `status`, `account_sid`, `raw_status_code`). If `TWILIO_ENABLED=false`, it returns `SendResponse::skipped()` without calling Twilio.

## Recipe 4: Use `laravel-rust-twilio-core` without Laravel

**Goal:** Send SMS or voice calls from a standalone Rust binary using a custom async `Transport`.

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

**How it works and pitfalls:** `Client::send()` verifies the endpoint URL, enforces `MAX_RESPONSE_BYTES` (1 MiB), rejects 3xx responses with `Error::Communication`, and filters 4xx/5xx peer error text through a fixed allowlist. Custom `Transport` implementations remain responsible for disabling HTTP redirect following and bounding streamed responses on the wire.
