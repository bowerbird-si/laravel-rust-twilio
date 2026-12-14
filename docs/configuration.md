# Configuration

Configure Twilio authentication modes, default senders, `debug_to` overrides, URL shortening, ignored Twilio error codes, custom base URIs, and HTTP timeouts with `TwilioConfig`.

## Environment variables

| Variable | Config field | Default | Purpose |
| --- | --- | --- | --- |
| `TWILIO_ENABLED` | `enabled` | `true` | Enables or disables delivery through `TwilioChannel` and `Twilio::send_message` (direct `Twilio::client()?.send(...)` bypasses this flag and fakes). |
| `TWILIO_ACCOUNT_SID` | `account_sid` | `None` | Twilio Account SID (`AC` followed by 32 ASCII hex digits). |
| `TWILIO_AUTH_TOKEN` | `auth_token` | `None` | Account Auth Token for Basic Auth (used unless a complete API Key pair is set; still works if only one well-formed API Key field is set). |
| `TWILIO_USERNAME` | `username` | `None` | API Key SID (`SK...`) for API Key Basic Auth (takes precedence over `auth_token` when paired with `TWILIO_PASSWORD`). |
| `TWILIO_PASSWORD` | `password` | `None` | API Key Secret paired with `TWILIO_USERNAME` to enable API Key Basic Auth. |
| `TWILIO_FROM` | `from` | `None` | Default sender phone number or `whatsapp:` address. |
| `TWILIO_ALPHA_SENDER` | `alphanumeric_sender` | `None` | Default alphanumeric sender override when route opts in. |
| `TWILIO_SMS_SERVICE_SID` | `sms_service_sid` | `None` | Default Messaging Service SID (`MG...`) for SMS-family messages. |
| `TWILIO_DEBUG_TO` | `debug_to` | `None` | Redirects recipients to one verified synthetic/staging destination (empty string or `"0"` falls back to the original recipient on SMS-family sends, matching PHP). |
| `TWILIO_SHORTEN_URLS` | `shorten_urls` | `false` | Emits `ShortenUrls=true` on `/Messages.json` requests. |
| `TWILIO_IGNORED_ERROR_CODES` | `ignored_error_codes` | `21608,21211,21614,21408` | Comma-separated Twilio error codes or `*` suppressed after dispatching `NotificationFailed`. |
| `TWILIO_BASE_URI` | `base_uri` | `https://api.twilio.com` | Base API URI (`https://` or numeric loopback `http://`). |
| `TWILIO_TIMEOUT` | `timeout` | `30` seconds | Total per-request HTTP timeout. Must be greater than zero. |
| `TWILIO_CONNECT_TIMEOUT` | `connect_timeout` | `10` seconds | TCP and TLS connect timeout. Must be greater than zero. |

## Authentication precedence

`TwilioConfig::credentials()` mirrors PHP's `TwilioProvider`:

1. When `account_sid`, `username`, and `password` are all set, API Key Basic Auth (`username:password`) is selected even if `auth_token` is also present.
2. Otherwise, when `account_sid` and `auth_token` are set, Auth Token Basic Auth (`account_sid:auth_token`) is selected (even if only one of `username` or `password` is also present, provided that partial value is itself well-formed).
3. If none of the four fields are set, `credentials()` returns `Ok(None)`. Incomplete combinations with no usable auth mode return `ConfigError::IncompleteCredentials`; malformed values return `ConfigError::AccountSid` or `ConfigError::Credentials`.

## Programmatic configuration

Override any field in `Application::configure().with_config(...)`:

```rust
use std::time::Duration;

use laravel::Application;
use laravel_rust_twilio::{IgnoredErrorCodes, TwilioConfig, TwilioServiceProvider};

let _builder = Application::configure()
    .with_providers(|providers| {
        providers.add(TwilioServiceProvider::new());
    })
    .with_config(|config, _env| {
        let twilio = config.section_mut::<TwilioConfig>();
        twilio.from = Some("+12025550100".into());
        twilio.alphanumeric_sender = Some("ExampleApp".into());
        twilio.shorten_urls = true;
        twilio.ignored_error_codes = IgnoredErrorCodes::Codes(vec![21211, 21608]);
        twilio.timeout = Duration::from_secs(15).into();
        twilio.connect_timeout = Duration::from_secs(5).into();
    });
```

## Boot validation

`TwilioServiceProvider::boot()` resolves `Twilio` and runs `Twilio::check(production)`:

- Invalid `TWILIO_BASE_URI`, zero timeouts, malformed `TWILIO_ACCOUNT_SID`, malformed authentication values, or partial credentials fail boot in every environment.
- In production (`APP_ENV=production`) with `enabled = true`, missing credentials fail boot with `ConfigError::MissingCredentials`.
- Outside production, or when `enabled = false`, the application boots without credentials and reports `Error::MissingConfig` only if live sending is attempted.
