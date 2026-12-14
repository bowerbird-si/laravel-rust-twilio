//! Rust port of laravel-notification-channels/twilio: twilio SMS, MMS, Content Template, and voice call notification channel.
//!
//! Upstream: <https://github.com/laravel-notification-channels/twilio>
//!
//! ```
//! assert_eq!(laravel_rust_twilio::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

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
