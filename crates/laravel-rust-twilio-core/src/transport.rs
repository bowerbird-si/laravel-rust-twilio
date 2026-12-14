use std::{fmt, time::Duration};

use zeroize::Zeroizing;

/// Maximum decoded bytes from PHP's `TwilioService` response equivalent (1 MiB).
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
/// Default total timeout for PHP's `TwilioService` HTTP equivalent (30 seconds).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Default connection timeout for PHP's `TwilioService` HTTP equivalent (10 seconds).
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// One PHP SDK POST with a validated URL and zeroizing Authorization value.
pub struct HttpRequest {
    pub(crate) url: String,
    pub(crate) authorization: Zeroizing<String>,
    pub(crate) body: Vec<u8>,
}

impl HttpRequest {
    /// HTTP method used by PHP SDK's message and call create operations.
    #[must_use]
    pub const fn method(&self) -> &'static str {
        "POST"
    }

    /// Validated REST URL for PHP SDK's message or call create operation.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Basic Auth value supplied by PHP SDK's authentication equivalent.
    #[must_use]
    pub fn authorization(&self) -> &str {
        &self.authorization
    }

    /// MIME type of PHP SDK's form-encoded request.
    #[must_use]
    pub const fn content_type(&self) -> &'static str {
        "application/x-www-form-urlencoded"
    }

    /// Form body corresponding to PHP SDK's message or call create parameters.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.body
    }
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpRequest")
            .field("method", &self.method())
            .field("body_bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// HTTP response corresponding to PHP SDK's `Twilio\Http\Response`.
#[derive(Clone)]
pub struct HttpResponse {
    /// HTTP status from PHP SDK's `getStatusCode()`, e.g. `201`.
    pub status: u16,
    /// Headers from PHP SDK's `getHeaders()` equivalent, retaining repeated values.
    pub headers: Vec<(String, String)>,
    /// Bytes from PHP SDK's `getContent()` equivalent.
    pub body: Vec<u8>,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .field("header_count", &self.headers.len())
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

/// Failure from PHP SDK's HTTP transport equivalent, e.g. `TransportError::ResponseTooLarge`.
#[non_exhaustive]
#[derive(thiserror::Error)]
pub enum TransportError {
    /// Transport failure with an untrusted diagnostic from PHP's HTTP equivalent.
    #[error("Twilio transport failure")]
    Communication(String),
    /// The decoded stream from PHP's HTTP equivalent exceeded the response byte cap.
    #[error("Twilio transport response exceeded the size limit")]
    ResponseTooLarge,
}

impl fmt::Debug for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// HTTP layer equivalent to PHP SDK's `Twilio\Http\Client`.
///
/// Verify TLS, disable redirects, enforce connect and total deadlines, and apply
/// [`MAX_RESPONSE_BYTES`] while streaming the decoded body. Preserve repeated header
/// values and keep sensitive URLs, header values, and bodies out of logs.
pub trait Transport: Send + Sync {
    /// Sends one PHP SDK POST equivalent, returning its status, headers, and body.
    fn send(&self, request: HttpRequest)
    -> impl Future<Output = Result<HttpResponse, TransportError>> + Send;
}
