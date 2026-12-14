# Twilio threat model

The application trusts its endpoint configuration and HTTP transport. Recipients, message data, peer
headers, response bodies, and transport diagnostics may contain sensitive or attacker-controlled data.

## Credentials and destination

The account SID must be `AC` followed by 32 ASCII hex digits. It identifies the account in the REST
path. Account SID and Auth Token are one authentication mode. API Key SID and Secret take precedence
when supplied together with the account SID. `AuthCredentials` keeps its internal representation
opaque so callers cannot mutate a validated API key username after construction, and the API key
username excludes colons (the Basic Auth separator). Secret strings and the buffers owned by this
package for raw and slice-encoded Basic Auth credentials are zeroized on drop. This does not erase
caller, allocator, HTTP stack, or operating system copies.

Basic Auth grants access to the configured endpoint. Deployments should source it from trusted
configuration. HTTPS is required except for literal numeric loopback addresses used by local
transports. Endpoint validation checks the URL before normalization can hide dot segments or change
the spelling of a plaintext loopback host. Each request is restricted to the configured origin and
the account messages or calls resource under its base path.

## Transport boundary

A custom transport must send to the validated URL, verify HTTPS certificates, and disable redirects,
including redirects back to the same origin. The core rejects 3xx replies. A transport that follows
redirects has already crossed the boundary by the time the core sees the final reply. A transport
also owns proxy policy, connect and total deadlines, and streaming limits. Apply the 1 MiB cap to the
decoded response while reading it, including when decompression is enabled. The core checks the
limit again before decoding JSON. Do not retry sends automatically because a timed-out request may
already have created a message or call.

## Diagnostics and data

Request paths, authorization, phone numbers, message contents, callback URLs, and raw response
bodies are omitted from Debug. Peer and transport text can appear in errors only as fixed
allowlisted phrases without credential overlap. API errors expose HTTP status, optional numeric
Twilio error code, and an unambiguous bounded delta-seconds Retry-After value. Treat response fields
as peer data even on success. A transport must avoid logging body bytes, sensitive URLs, header
values, and any copies of the Authorization header it makes.

The caller authorizes the recipient, sender, and URLs sent as fields. Callback, media, and TwiML
URLs may be fetched by Twilio and should come from trusted application data. An application controls
where debug recipients point and which Twilio error codes it ignores.

## Laravel adapter

`TwilioConfig` reads credentials and endpoint overrides as strings before validating them. Credential
and URL validation returns fixed error messages. The configuration and environment still hold
ordinary strings, which are outside the zeroizing core wrappers. Configuration Debug reports
whether credentials and a base URI override are present without showing their values. The provider
rejects invalid supplied settings at boot and requires credentials when production delivery is enabled.

The dedicated reqwest transport checks the URL against its bound endpoint before attaching Basic
Auth. It marks Authorization as sensitive and relies on TLS certificate verification for HTTPS.
The HTTP stack may hold its own copy of this header. Numeric HTTP loopback requests use a separate
client with proxies disabled. HTTPS can use the process's trusted proxy configuration. Both clients
disable redirects and automatic retries. The transport skips 3xx bodies, caps the streamed response
at 1 MiB, and uses fixed diagnostics in place of reqwest errors. Invalid Retry-After occurrences
remain visible to the core so a valid occurrence alongside an invalid one cannot produce a retry hint.

`NotificationFailed` carries the resolved recipient and the sanitized typed error. It contains no
request form, authorization, credentials, or raw response body. Debug omits the recipient and the
error text. Listeners that read the recipient directly handle personal data. Queued notifications
serialize routes and message fields, so the application's queue must protect their contents.

`testing::fake(&app)` requires a testing environment. `fake_for(&service)` acts on the explicitly
supplied service and is intended for isolated tests. Both intercept service sends while the guard is
active and use the same recipient and form validation as live delivery. The fake records the outgoing
form, including message contents and the effective recipient, so tests should use synthetic data.
Recorded data omits endpoint addresses and authentication headers, and Debug omits recipients and
message contents. Scripted failures preserve the error variant and code while withholding supplied
diagnostic text. The low-level client returned by `Twilio::client()` uses the real transport.
