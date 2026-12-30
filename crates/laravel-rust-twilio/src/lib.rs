//! Rust port of laravel-notification-channels/twilio for SMS, MMS, Content Templates, and voice calls.
//!
//! Register [`TwilioServiceProvider`] to send via the [`Twilio`] service or [`TwilioChannel`].
//! Use [`testing::fake`] in a Laravel test to inspect outgoing form parameters.
//!
//! Community package, not affiliated with Laravel.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod channel;
mod config;
mod provider;
mod service;
pub mod testing;
mod transport;

pub use channel::{NotificationFailed, TwilioChannel, TwilioRoute, TwilioTarget};
pub use config::{ConfigError, TwilioConfig};
pub use laravel_rust_twilio_core::*;
pub use provider::TwilioServiceProvider;
pub use service::{Twilio, TwilioClient};
pub use transport::TwilioTransport;

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_twilio::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}

// Compile each guide separately so failures point to the source file.
#[cfg(doctest)]
mod guide_examples {
    #[doc = include_str!("../../../docs/configuration.md")]
    mod configuration {}
    #[doc = include_str!("../../../docs/cookbook.md")]
    mod cookbook {}
    #[doc = include_str!("../../../docs/getting-started.md")]
    mod getting_started {}
    #[doc = include_str!("../../../docs/messages.md")]
    mod messages {}
    #[doc = include_str!("../../../docs/migrating-from-php.md")]
    mod migrating_from_php {}
    #[doc = include_str!("../../../docs/testing.md")]
    mod testing {}
}
