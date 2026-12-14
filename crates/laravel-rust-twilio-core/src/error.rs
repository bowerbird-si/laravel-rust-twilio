/// Failure from PHP's `Twilio::sendMessage()` equivalent, such as [`Error::MissingFrom`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// PHP's missing `InvalidConfigException` credentials.
    #[error("Missing Twilio credentials")]
    MissingConfig,
    /// Rejected value for PHP's `account_sid` setting.
    #[error("Invalid Twilio account SID")]
    InvalidAccountSid,
    /// Rejected Basic Auth setting for PHP's `TwilioService`.
    #[error("Invalid Twilio credentials: {0}")]
    InvalidCredentials(&'static str),
    /// Rejected endpoint override for PHP's `TwilioService`.
    #[error("Invalid Twilio endpoint: {0}")]
    InvalidEndpoint(&'static str),
    /// PHP's `CouldNotSendNotification::missingFrom()`.
    #[error("Notification was not sent. Missing `from` number.")]
    MissingFrom,
    /// PHP's `CouldNotSendNotification::invalidReceiver()`.
    #[error("Notification was not sent. Missing recipient.")]
    InvalidReceiver,
    /// PHP SDK's `RestException`.
    #[error("Twilio API error (HTTP {status}, code {code:?}): {description}")]
    Api {
        /// HTTP status from PHP SDK's `RestException::getStatusCode()`.
        status: u16,
        /// Twilio's numeric `RestException::getCode()`, when present.
        code: Option<u32>,
        /// Allowlisted equivalent of the PHP SDK's error message.
        description: String,
        /// Bounded delta-seconds from the PHP SDK response headers.
        retry_after: Option<std::time::Duration>,
    },
    /// A transport or protocol failure in PHP's `TwilioService` equivalent.
    #[error("Could not communicate with Twilio: {0}")]
    Communication(String),
    /// A response from PHP's `TwilioService` equivalent exceeded the byte limit.
    #[error("Twilio response exceeded the size limit")]
    ResponseTooLarge,
    /// Invalid success payload for PHP's `MessageInstance` or `CallInstance`.
    #[error("Invalid Twilio response: {0}")]
    InvalidResponse(&'static str),
    /// Encoding failure for PHP's `TwilioService` request parameters.
    #[error("Could not serialize Twilio request: {0}")]
    Serialization(String),
}

impl Error {
    /// Returns PHP's `RestException::getCode()`, for example `Some(21211)`.
    #[must_use]
    pub const fn twilio_code(&self) -> Option<u32> {
        match self {
            Self::Api { code, .. } => *code,
            _ => None,
        }
    }
}
