# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case through
`laravel-notification-channels/twilio` 4.2.0 and writes deterministic JSON fixtures to `fixtures/`.
The Rust tests compare the package's output against these fixtures and name the case `id` on any mismatch.

```text
conformance/
├── php/           Composer project pinning laravel-notification-channels/twilio 4.2.0
│   └── generate.php  generates all fixtures with an in-memory Twilio\Http\Client double
├── fixtures/      PHP's generated output, committed with manifest.json provenance
└── generate.sh    regeneration command named in parity.toml
```

## Nothing reaches Twilio

- Every case uses synthetic NANP `555-01xx` fiction phone numbers (`+12025550100`, `+12025550101`, `+12025550199`), fake SIDs (`AC0000...0001`, `SK0000...0001`, `MG0000...0001`, `HX0000...0001`), fake tokens, and `example.test` URLs.
- Every HTTP request is intercepted by an in-memory `Twilio\Http\Client`; no network socket is opened.

## Counting rule

A case is one object with an `"id"` inside `cases[]` in any fixture file except `manifest.json`.
`parity.toml` records the total under `[fixtures] count` and `manifest.json` repeats it as `cases`.
The Go port (`laravel-go-twilio`) syncs these fixtures via `scripts/kit parity sync`.

## Regenerate

```sh
scripts/kit parity regenerate
scripts/kit parity check
```

Never edit fixture files by hand.
