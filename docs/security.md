# Security

Understand how `laravel-rust-twilio` protects Twilio Basic Auth credentials, constrains REST endpoints, limits peer responses, and what your application remains responsible for.

## Trust boundaries

- **Twilio credentials grant account access:** Both Account SID + Auth Token and API Key SID + Secret authenticate HTTP Basic Auth requests to Twilio's REST API.
- **REST responses are untrusted:** HTTP status codes, headers (`Retry-After`), and JSON or non-JSON bodies come from network peers and are treated as untrusted bytes.
- **Recipients, messages, and callback URLs:** Phone numbers, SMS/MMS bodies, media URLs, status callbacks, and TwiML call URLs originate from your application and may contain personal data or user-influenced values.

## Controls enforced by the package

- **Strict Account SID and secret wrappers:** `AccountSid::parse` requires `AC` followed by exactly 32 ASCII hex digits so path injection into `/2010-04-01/Accounts/{AccountSid}/...` is impossible. `SecretString` wraps auth tokens, API key usernames, and API key secrets in `zeroize::Zeroizing<String>` (including rejected inputs), compares equal-length secrets in constant time via `subtle::ConstantTimeEq`, omits `Display` and `serde::Serialize`, and formats `Debug` as `SecretString([redacted])`. Buffers used to build and Base64-encode Basic Auth headers are zeroized on drop. Note that `TwilioConfig` and process environment variables still hold ordinary `String` copies prior to parsing into `AuthCredentials`, and the underlying HTTP stack may retain copies of the `Authorization` header (marked sensitive in `TwilioTransport`).
- **Redacted `Debug` and failure events:** `TwilioConfig`, `Twilio`, `TwilioTransport`, `AuthCredentials`, `Endpoint`, `HttpRequest`, `HttpResponse`, `NotificationFailed`, and `RecordedSend` omit secrets, `Authorization` headers, custom base URIs, and raw response bodies from `Debug`. `NotificationFailed` carries the resolved recipient `to: Option<String>` and sanitized `error: Error` (omitting `to` and error text from `Debug`).
- **Validated endpoints and bound routing:** `Endpoint::parse` requires `https://` (or `http://` strictly on numeric loopback IPs `127.0.0.0/8` or `::1`, rejecting `http://localhost`), and rejects userinfo, query strings, fragments, backslashes, whitespace, control characters, and raw or percent-encoded dot path segments. `TwilioTransport` verifies every outbound request URL against its bound `Endpoint::matches_request_url` before sending.
- **No redirects and no loopback proxy interception:** `TwilioTransport` disables HTTP redirect following (`Policy::none()`) and client retries (`retry::never()`), skips reading 3xx bodies, and routes numeric loopback `http://` requests through a dedicated `no_proxy()` client. `Client` turns 3xx responses into `Error::Communication` (direct `Transport::send` callers receive the 3xx `HttpResponse`).
- **Bounded responses and fail-closed diagnostics:** `TwilioTransport` caps streamed responses at `MAX_RESPONSE_BYTES` (1 MiB) and `Client` checks the limit again before JSON decoding. Peer error text and transport diagnostics pass through explicit allowlists (`sanitize_peer_message`, `sanitize_transport_message`) and fall back to `WITHHELD_DESCRIPTION` whenever unrecognized text, control characters, `%`, URLs, or credential overlap appear. `TwilioTransport` preserves non-UTF-8 `Retry-After` header occurrences so `Client` suppresses ambiguous or duplicate retry hints, and `parse_retry_after` accepts only non-negative delta seconds up to 24 hours.

## Application responsibilities

- **Protect queued notifications and `NotificationFailed` listeners:** Queued notifications serialize `TwilioRoute` (recipient phone number) and `TwilioMessage` (message body and URLs), and `NotificationFailed::to` exposes the recipient phone number to listeners. Encrypt or restrict access to queue storage and avoid logging personal data in event listeners.
- **Validate callback, media, and TwiML URLs:** `status_callback`, `media_url`, `fallback_url`, and `TwilioCallMessage` TwiML URLs are sent to Twilio, which fetches them over the network. Supply them from trusted application configuration or validate them against an explicit allowlist.
- **Use synthetic numbers in tests and non-production staging:** Use NANP `555-01xx` fiction numbers (such as `+12025550100`) and `testing::fake()` in tests, or set `TWILIO_DEBUG_TO` in staging environments.

For vulnerability reports and supported versions, see [SECURITY.md](../SECURITY.md). The internal threat model lives in [design/threat-model.md](../design/threat-model.md).
