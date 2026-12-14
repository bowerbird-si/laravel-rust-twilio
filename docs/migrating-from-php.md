# Migrating from PHP

This page lists each laravel-notification-channels/twilio call and its Rust equivalent, for code moving from PHP.

| PHP | Rust |
| --- | --- |

## REST client

The Rust core requires an injected HTTP transport. The transport must disable redirects and bound
the decoded response stream to 1 MiB. The client exposes the HTTP status and numeric Twilio error
code, with diagnostic text limited to fixed phrases. A Retry-After value is available for a single
delta-seconds header of up to 24 hours. See the [threat model](../design/threat-model.md).
