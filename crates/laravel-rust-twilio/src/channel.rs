use std::fmt;

use laravel::event::Event;
use laravel::notification::{self, Receives};
use serde::{Deserialize, Serialize};

use crate::{Error, Twilio, TwilioMessage};

/// Resolves PHP's `routeNotificationFor('twilio')` recipient and sender capability.
///
/// In `Receives::route`, return `Some(TwilioRoute::missing())` to report a failure for an
/// unresolved recipient. Returning `None` lets the framework skip the channel.
///
/// ```
/// use laravel_rust_twilio::TwilioRoute;
/// let route = TwilioRoute::to("+12025550101").with_alphanumeric_sender(true);
/// assert!(route.alphanumeric_sender);
/// ```
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TwilioRoute {
    /// The resolved phone number or `whatsapp:` address.
    pub to: Option<String>,
    /// PHP's `canReceiveAlphanumericSender()` flag.
    #[serde(default)]
    pub alphanumeric_sender: bool,
}

impl fmt::Debug for TwilioRoute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwilioRoute")
            .field("has_recipient", &self.to.is_some())
            .field("alphanumeric_sender", &self.alphanumeric_sender)
            .finish()
    }
}

impl TwilioRoute {
    /// Sets the result of PHP's recipient lookup, e.g. `TwilioRoute::to("+12025550101")`.
    #[must_use]
    pub fn to(to: impl Into<String>) -> Self {
        Self {
            to: Some(to.into()),
            alphanumeric_sender: false,
        }
    }

    /// Allows the channel to report PHP's invalid-receiver failure.
    #[must_use]
    pub const fn missing() -> Self {
        Self {
            to: None,
            alphanumeric_sender: false,
        }
    }

    /// Sets PHP's `canReceiveAlphanumericSender()` flag for this route.
    #[must_use]
    pub const fn with_alphanumeric_sender(mut self, enabled: bool) -> Self {
        self.alphanumeric_sender = enabled;
        self
    }
}

impl From<String> for TwilioRoute {
    fn from(to: String) -> Self {
        Self::to(to)
    }
}

impl From<&str> for TwilioRoute {
    fn from(to: &str) -> Self {
        Self::to(to)
    }
}

/// Anonymous notifiable corresponding to PHP's `Notification::route('twilio', $number)`.
///
/// ```
/// use laravel_rust_twilio::TwilioTarget;
/// let target = TwilioTarget::new("+12025550101").with_alphanumeric_sender(true);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwilioTarget(TwilioRoute);

impl TwilioTarget {
    /// Routes an on-demand notification to the given phone number or WhatsApp address.
    #[must_use]
    pub fn new(to: impl Into<String>) -> Self {
        Self(TwilioRoute::to(to))
    }

    /// Routes an on-demand notification with an unresolved recipient.
    #[must_use]
    pub const fn missing() -> Self {
        Self(TwilioRoute::missing())
    }

    /// Sets PHP's `canReceiveAlphanumericSender()` flag for this target.
    #[must_use]
    pub fn with_alphanumeric_sender(self, enabled: bool) -> Self {
        Self(self.0.with_alphanumeric_sender(enabled))
    }
}

impl Receives<TwilioChannel> for TwilioTarget {
    fn route(&self) -> Option<TwilioRoute> {
        Some(self.0.clone())
    }
}

/// PHP's `Illuminate\\Notifications\\Events\\NotificationFailed` for the Twilio channel.
///
/// The channel dispatches this event before applying the ignored-error policy.
#[derive(Clone, Event)]
pub struct NotificationFailed {
    /// The resolved recipient before any debug recipient override.
    pub to: Option<String>,
    /// The sanitized failure, without credentials or raw response text.
    pub error: Error,
}

impl NotificationFailed {
    /// Reads PHP SDK's numeric `RestException::getCode()`, e.g. `Some(21211)`.
    #[must_use]
    pub const fn twilio_code(&self) -> Option<u32> {
        self.error.twilio_code()
    }
}

impl fmt::Debug for NotificationFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NotificationFailed")
            .field("twilio_code", &self.twilio_code())
            .finish_non_exhaustive()
    }
}

/// Sends typed notifications, corresponding to PHP's `TwilioChannel`.
///
/// A plain string returned from `ToChannel::message` converts into an SMS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwilioChannel;

#[notification::channel(name = "twilio")]
impl TwilioChannel {
    /// Sends the configured message, like PHP's `TwilioChannel::send()`.
    async fn send(route: TwilioRoute, message: TwilioMessage) -> laravel::Result<()> {
        let twilio = laravel::resolve::<Twilio>().await?;
        if !twilio.is_enabled() {
            return Ok(());
        }

        let result = match route.to.as_deref() {
            Some(to) => {
                twilio
                    .send_message_typed(message, to, route.alphanumeric_sender)
                    .await
            }
            None => Err(Error::InvalidReceiver),
        };
        if let Err(error) = result {
            NotificationFailed {
                to: route.to,
                error: error.clone(),
            }
            .dispatch()
            .await?;
            if !twilio.is_ignored_error(&error) {
                return Err(error.into());
            }
        }
        Ok(())
    }
}
