# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.3
Update your dependencies in `Cargo.toml`.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-twilio = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-twilio = "0.4"
```

If you use only `laravel-rust-twilio-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-24

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install lines and requirement lines in `README.md` and the guides name the current versions.

### Migration from 0.2

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-twilio = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-twilio = "0.3"
```

If you use only `laravel-rust-twilio-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.1

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-twilio = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-twilio = "0.2"
```

If you use only `laravel-rust-twilio-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

## [0.1.0] - 2026-12-14

Requires `laravel-rust` 0.3 (`laravel-rust-twilio-core` has no framework dependency).

### Added

- Framework-free `laravel-rust-twilio-core` crate: `TwilioSmsMessage`, `TwilioMmsMessage`, `TwilioContentTemplateMessage`, and `TwilioCallMessage` builders; validated `AccountSid`, opaque `AuthCredentials` (Auth Token and API Key Basic Auth with zeroizing encoding), `Endpoint` validation, `CoreConfig`, pluggable `Transport`, and `Client` with fail-closed diagnostics and 3xx/1 MiB guards.
- Laravel for Rust 0.3 `laravel-rust-twilio` crate: `TwilioServiceProvider`, `TwilioConfig`, `Twilio` service singleton, `TwilioChannel` (`#[notification::channel]`), `TwilioRoute` and `TwilioTarget` with redacted `Debug`, `NotificationFailed` events with `ignored_error_codes` suppression, hardened `TwilioTransport` (no redirects, no retries, loopback proxy bypass, streaming 1 MiB cap), and stackable `testing::fake()` / `testing::fake_for()` guards.
- PHP 8.5 + `twilio/sdk` 8.15.0 conformance oracle (30 fixtures across config, messages, and channel behavior), threat model, two seeded libFuzzer targets, and 11-page documentation site.
