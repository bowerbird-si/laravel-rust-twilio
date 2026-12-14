//! Framework-free counterpart to PHP's `Twilio::sendMessage()` and message builders.
//!
//! Build a message with `TwilioSmsMessage::create("Order ready")` and send it through a
//! [`Client`] backed by an application-provided [`Transport`].
//!
//! ```
//! use laravel_rust_twilio_core::{AccountSid, Endpoint, TwilioSmsMessage};
//!
//! # fn main() -> Result<(), laravel_rust_twilio_core::Error> {
//! let sid = AccountSid::parse("AC00000000000000000000000000000001")?;
//! let message = TwilioSmsMessage::create("Order ready").from("+12025550100");
//! let url = format!("https://api.twilio.com/2010-04-01/Accounts/{}/Messages.json", sid.as_str());
//! assert!(Endpoint::default().matches_request_url(&url));
//! assert_eq!(message.effective_from(), Some("+12025550100"));
//! # Ok(())
//! # }
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod client;
mod config;
mod credentials;
mod diagnostic;
mod endpoint;
mod error;
mod message;
mod transport;

pub use client::{Client, SendResponse, decode_response};
pub use config::{CoreConfig, IgnoredErrorCodes};
pub use credentials::{AccountSid, AuthCredentials, SecretString};
pub use diagnostic::{
    REDACTED, WITHHELD_DESCRIPTION, parse_retry_after, redact_secret, sanitize_peer_message,
    sanitize_transport_message,
};
pub use endpoint::{API_BASE_URI, Endpoint, is_loopback_endpoint};
pub use error::Error;
pub use message::{
    TwilioCallMessage, TwilioContentTemplateMessage, TwilioMessage, TwilioMmsMessage, TwilioSmsMessage,
};
pub use transport::{
    DEFAULT_CONNECT_TIMEOUT, DEFAULT_TIMEOUT, HttpRequest, HttpResponse, MAX_RESPONSE_BYTES, Transport,
    TransportError,
};
