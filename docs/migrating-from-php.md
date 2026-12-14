# Migrating from PHP

Map classes, methods, configuration keys, events, and channel behaviour from `laravel-notification-channels/twilio` 4.2.0 in PHP to `laravel-rust-twilio`.

## API mapping

| PHP (`NotificationChannels\Twilio`) | Rust (`laravel_rust_twilio`) |
| --- | --- |
| `TwilioSmsMessage::create($text)` | `TwilioSmsMessage::create(text)` |
| `TwilioMmsMessage::create($text)->mediaUrl($u)` | `TwilioMmsMessage::create(text).media_url(u)` |
| `TwilioContentTemplateMessage::create()->contentSid($s)->contentVariables($v)` | `TwilioContentTemplateMessage::create("").content_sid(s).content_variables(map)` |
| `TwilioCallMessage::create($url)->method($m)` | `TwilioCallMessage::create(url).method(m)` |
| `$sms->sender($alpha)` | `sms.sender(alpha)` |
| `$sms->messagingServiceSid($sid)` | `sms.messaging_service_sid(sid)` |
| `$sms->persistentAction([...])` | `sms.persistent_action([...])` |
| `Twilio::sendMessage($msg, $to, $useAlpha)` | `twilio.send_message(msg, to, use_alpha).await?` |
| `TwilioChannel::class` / `'twilio'` | `TwilioChannel` (`name = "twilio"`) |
| `TwilioProvider` | `TwilioServiceProvider::new()` |
| `Notification::route('twilio', $to)` | `TwilioTarget::new(to)` |
| `canReceiveAlphanumericSender()` | `TwilioRoute::to(to).with_alphanumeric_sender(true)` |
| `NotificationFailed` event | `NotificationFailed` (`to`, `error`, `twilio_code()`) |
| `config/twilio-notification-channel.php` | `TwilioConfig` (`TWILIO_*` environment variables) |
| `CouldNotSendNotification` / `RestException` | `Error` (`MissingFrom`, `InvalidReceiver`, `Api`, `Communication`, ...) |

## Before and after

In PHP:

```php
return (new TwilioSmsMessage)
    ->content('Your order has shipped.')
    ->from('+12025550100')
    ->statusCallback('https://example.test/callbacks/sms')
    ->validityPeriod(120);
```

In Rust:

```rust
use laravel_rust_twilio::TwilioSmsMessage;

let message = TwilioSmsMessage::create("Your order has shipped.")
    .from("+12025550100")
    .status_callback("https://example.test/callbacks/sms")
    .validity_period(120);
```

## Wire parity and deliberate differences

- **Decoded form-field parity:** Both `/Messages.json` and `/Calls.json` emit the same PascalCase form fields, whitespace trimming (`Body` and `Url`), PHP truthiness omission (`false`/`0`/`[]` omitted, `true` -> `"true"`), `ShortenUrls=true`, `Body=""` on Content Templates, repeated `PersistentAction` form entries, and API Key precedence over Auth Token as PHP 4.2.0 + `twilio/sdk` 8.15.0.
- **Form encoding, Content Templates, and `"0"` sender (`message.encoding_and_templates`):** Conformance tests compare decoded form fields (Rust uses standard `application/x-www-form-urlencoded` percent-encoding rather than PHP SDK's `rawurlencode` tilde/asterisk variant). `TwilioContentTemplateMessage::content_variables` accepts a sorted `BTreeMap<String, String>` and omits unset variables (whereas PHP JSON-encodes arbitrary typed/nested arrays in insertion order and throws on an uninitialized property when `contentVariables` is unset). Rust treats a configured sender of `"0"` as non-empty rather than PHP-falsy.
- **Typed routing and provider adaptation (`channel.framework_adaptation`):** PHP resolves `routeNotificationFor(TwilioChannel::class)`, `routeNotificationFor('twilio')`, or `$notifiable->phone_number` dynamically, checks `enabled` before building the message, rejects invalid message classes at runtime, publishes PHP config via a deferrable provider, and returns `CallInstance|MessageInstance|null`. Laravel for Rust declares `twilio` via `#[notification::channel]`, discovers `TwilioConfig` and binds `Twilio` as a container singleton, owns recipient precedence in `Receives::route` returning a typed `TwilioRoute`, enforces message types at compile time via `TwilioMessage` (plain strings convert via `From<String>`), runs the framework message builder before `TwilioChannel::send` checks `enabled`, and returns `laravel::Result<()>`. Call `Twilio::send_message()` directly when you need the resource `sid` and `status`.
- **Transport hardening and filtered diagnostics (`client.communication_and_security`):** Rust replaces the PHP Twilio SDK HTTP client with `TwilioTransport` (no redirects, no retries, 1 MiB response cap) and `Client` (rejects 3xx responses with `Error::Communication`, redacts Basic Auth credentials from `Debug` and errors, filters peer and transport error text through a fixed allowlist falling back to `WITHHELD_DESCRIPTION`, and sets `Error::twilio_code()` to `None` when a 4xx/5xx body has no Twilio numeric `code` rather than falling back to the HTTP status code).
- **Production boot checks:** `TwilioServiceProvider::boot()` requires valid credentials in production (`APP_ENV=production`) whenever `enabled = true`, failing fast at startup instead of on the first notification.
