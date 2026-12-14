# Messages

Build SMS, MMS, WhatsApp Content Template, and programmable voice call payloads matching the decoded form fields across the 30 `laravel-notification-channels/twilio` 4.2.0 and `twilio/sdk` 8.15.0 conformance fixtures (see [Migrating from PHP](migrating-from-php.md) for the Content Template map and `"0"` sender differences).

## Message types

All four builders convert into `TwilioMessage` (`From` is also implemented for `String` and `&str`, wrapping plain text into `TwilioSmsMessage`):

| Type | Twilio endpoint | Required sender |
| --- | --- | --- |
| `TwilioSmsMessage` | `POST /2010-04-01/Accounts/{sid}/Messages.json` | `from`, `sender`, or `messaging_service_sid` (on message or config) |
| `TwilioMmsMessage` | `POST /2010-04-01/Accounts/{sid}/Messages.json` | Same as SMS |
| `TwilioContentTemplateMessage` | `POST /2010-04-01/Accounts/{sid}/Messages.json` | Same as SMS |
| `TwilioCallMessage` | `POST /2010-04-01/Accounts/{sid}/Calls.json` | `from` (on message or config) |

## SMS (`TwilioSmsMessage`)

`TwilioSmsMessage::create(text)` trims leading and trailing whitespace when encoding `Body`. Optional fields follow PHP's `fillOptionalParams` truthiness rules: `false`, `0`, empty strings, and empty lists are omitted, while `true` emits `"true"`.

```rust
use laravel_rust_twilio::TwilioSmsMessage;

let sms = TwilioSmsMessage::create("Deployment ready")
    .from("+12025550100")
    .messaging_service_sid("MG00000000000000000000000000000001")
    .status_callback("https://example.test/callbacks/sms")
    .application_sid("AP00000000000000000000000000000001")
    .force_delivery(true)
    .max_price(0.05)
    .provide_feedback(true)
    .validity_period(120)
    .attempt(2)
    .content_retention("discard")
    .address_retention("obfuscate")
    .smart_encoded(true)
    .persistent_action(["geo:37.787890,-122.391664|Office"])
    .schedule_type("fixed")
    .send_at("2026-12-15T12:00:00Z")
    .send_as_mms(true)
    .risk_check("disable");
```

- `sender("ExampleApp")` sets an alphanumeric sender used when `from` is not set on the message.
- When the route sets `alphanumeric_sender = true` and `TWILIO_ALPHA_SENDER` is configured, the config alphanumeric sender overrides `from` on SMS-family messages, matching PHP.
- `status_callback_method` is accepted on the builder for API parity with PHP, and omitted on `POST /Messages.json` just as `twilio/sdk` 8.15.0 omits it.

## MMS (`TwilioMmsMessage`)

`TwilioMmsMessage` supports every SMS option plus `media_url(url)`:

```rust
use laravel_rust_twilio::TwilioMmsMessage;

let mms = TwilioMmsMessage::create("Receipt attached")
    .from("+12025550100")
    .media_url("https://example.test/media/receipt.png")
    .status_callback("https://example.test/callbacks/mms");
```

## Content Templates (`TwilioContentTemplateMessage`)

Use `TwilioContentTemplateMessage` for WhatsApp and Twilio Content API templates. Variables serialize as compact JSON in `ContentVariables`, and `Body` is emitted as `""` when content is empty, matching PHP:

```rust
use std::collections::BTreeMap;

use laravel_rust_twilio::TwilioContentTemplateMessage;

let template = TwilioContentTemplateMessage::create("")
    .from("whatsapp:+12025550100")
    .content_sid("HX00000000000000000000000000000001")
    .content_variables(BTreeMap::from([
        ("1".into(), "Jane Van Placeholder".into()),
        ("2".into(), "Order #42".into()),
    ]));
```

## Voice calls (`TwilioCallMessage`)

`TwilioCallMessage` posts to `/Calls.json` with `Url` set to the trimmed TwiML URL:

```rust
use laravel_rust_twilio::TwilioCallMessage;

let call = TwilioCallMessage::create("https://example.test/twiml/welcome")
    .from("+12025550100")
    .method("GET")
    .fallback_url("https://example.test/twiml/fallback")
    .fallback_method("POST")
    .status_callback("https://example.test/callbacks/call")
    .status_callback_method("PUT");
```

`url(url)` is an alias for setting the TwiML URL content. `status(...)` (`TwilioCallMessage::STATUS_CANCELED`, `TwilioCallMessage::STATUS_COMPLETED`) is kept on the builder for PHP parity and omitted on `POST /Calls.json` Create Call, matching `twilio/sdk` 8.15.0.
