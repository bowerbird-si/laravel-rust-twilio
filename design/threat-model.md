# Twilio core threat model

The application trusts its endpoint configuration and HTTP transport. Recipients, message data, peer
headers, response bodies, and transport diagnostics may contain sensitive or attacker-controlled data.

## Credentials and destination

The account SID must be `AC` followed by 32 ASCII hex digits. It identifies the account in the REST
path. Account SID and Auth Token are one authentication mode. API Key SID and Secret take precedence
when supplied together with the account SID. The API key username excludes colons, the Basic Auth
separator. Secret strings and the buffers used for raw and encoded Basic Auth credentials are
zeroized on drop. This does not erase caller, allocator, HTTP stack, or operating system copies.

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
