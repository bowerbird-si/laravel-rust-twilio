# Troubleshooting

Diagnose common errors from `TwilioConfig`, `TwilioServiceProvider`, `TwilioChannel`, and `Client`, and match each typed error variant to fix configuration or delivery failures.

## Common symptoms

### `Error::MissingFrom`

- **Cause:** Neither the message (`.from(...)`, `.sender(...)`, or `.messaging_service_sid(...)`) nor `TwilioConfig` (`TWILIO_FROM`, `TWILIO_ALPHA_SENDER` with alphanumeric route, or `TWILIO_SMS_SERVICE_SID`) supplied a sender. For voice calls (`TwilioCallMessage`), `from` is always required (`messaging_service_sid` does not apply to calls).
- **Fix:** Set `TWILIO_FROM` or `TWILIO_SMS_SERVICE_SID`, or call `.from(...)` / `.messaging_service_sid(...)` on the message.

### `Error::InvalidReceiver`

- **Cause:** `TwilioRoute::missing()` was returned or the recipient phone number was empty or whitespace-only.
- **Fix:** Return a valid E.164 phone number or `whatsapp:+...` address from `Receives<TwilioChannel>::route()`, or return `None` from `route()` when you want Laravel to skip the channel instead of failing.

### `Error::Api { status, code, description, retry_after }`

- **Cause:** Twilio returned a 4xx or 5xx response. Unrecognized peer error messages are replaced with `WITHHELD_DESCRIPTION` (`"details withheld"`) to avoid reflecting credentials or phone numbers.
- **Fix:** Inspect `status` and `code` (for example `20003` for authentication failure, `21211` for invalid `To` number, `21608` for unverified trial number, `20429` for rate limit—respect `retry_after` if `Some(duration)`). Add expected non-retryable recipient codes to `TWILIO_IGNORED_ERROR_CODES`.

### `Error::Communication` on 3xx or network failures

- **Cause:** `TwilioTransport` disabled redirect following and returned a 3xx response that `Client` rejected with `Error::Communication`, or the request timed out or failed TCP/TLS connection.
- **Fix:** Point `TWILIO_BASE_URI` directly at `https://api.twilio.com` (or your direct local loopback test listener) without redirectors, and adjust `TWILIO_TIMEOUT` / `TWILIO_CONNECT_TIMEOUT` if needed.

### `Error::ResponseTooLarge`

- **Cause:** The endpoint returned more than `MAX_RESPONSE_BYTES` (1 MiB).
- **Fix:** Verify `TWILIO_BASE_URI` points to Twilio's JSON REST API rather than a proxy or HTML error page.

### Boot fails with `ConfigError`

- **Cause:** `TwilioServiceProvider::boot()` detected invalid configuration:
  - `ConfigError::MissingCredentials` — `APP_ENV=production` and `TWILIO_ENABLED=true` with no credentials set.
  - `ConfigError::IncompleteCredentials` — partial credentials with no usable authentication mode (for example `TWILIO_ACCOUNT_SID` without `TWILIO_AUTH_TOKEN` or `TWILIO_USERNAME`+`TWILIO_PASSWORD`).
  - `ConfigError::AccountSid` — `TWILIO_ACCOUNT_SID` is not `AC` followed by 32 ASCII hex digits.
  - `ConfigError::Credentials` — empty or control-character authentication value, or a Basic Auth `TWILIO_USERNAME` containing `:` (passwords and auth tokens may contain `:`).
  - `ConfigError::Endpoint` — `TWILIO_BASE_URI` is not `https://` or numeric loopback `http://`, or contains userinfo, query, fragment, or dot path segments.
  - `ConfigError::Timeout` — `TWILIO_TIMEOUT` or `TWILIO_CONNECT_TIMEOUT` is zero.
- **Fix:** Correct the named environment variable. Error messages intentionally omit secret and URL values.

### `testing::fake(&app)` returns an error

- **Cause:** `APP_ENV` is not `"testing"`.
- **Fix:** Set `APP_ENV=testing` in tests, or use `testing::fake_for(&service)` on a standalone `Twilio` service.

## FAQ

**Why does `TwilioChannel::send()` return `Ok(())` when Twilio returns error `21211`?**
By default `TWILIO_IGNORED_ERROR_CODES` matches PHP's `[21608, 21211, 21614, 21408]`. `TwilioChannel` dispatches `NotificationFailed` first and then suppresses rethrowing ignored codes so queues do not retry permanently invalid numbers. Set `ignored_error_codes = IgnoredErrorCodes::Codes(vec![])` if you want all errors to propagate.

**Why did `TWILIO_USERNAME` and `TWILIO_PASSWORD` override `TWILIO_AUTH_TOKEN`?**
Matching PHP's `TwilioProvider`, API Key credentials (`account_sid` + `username` + `password`) always take precedence over `account_sid` + `auth_token` when all three are present.
