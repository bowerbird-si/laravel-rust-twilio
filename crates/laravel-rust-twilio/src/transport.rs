use std::fmt;

use laravel::http::client::reqwest::{self, header};
use laravel_rust_twilio_core::{HttpRequest, HttpResponse, MAX_RESPONSE_BYTES, Transport, TransportError};

use crate::{ConfigError, Endpoint, TwilioConfig, is_loopback_endpoint};

/// Dedicated HTTP transport for PHP SDK message and call creation.
///
/// Uses TLS verification, bounded request and connection timeouts, and a streamed response cap.
/// Redirects and retries are disabled. Numeric loopback HTTP bypasses ambient proxies.
#[derive(Clone)]
pub struct TwilioTransport {
    endpoint: Endpoint,
    http: reqwest::Client,
    direct: reqwest::Client,
}

impl TwilioTransport {
    /// Builds the dedicated clients for PHP SDK message and call creation.
    pub fn new(config: &TwilioConfig) -> Result<Self, ConfigError> {
        Self::with_endpoint(config, config.endpoint()?)
    }

    pub(crate) fn with_endpoint(config: &TwilioConfig, endpoint: Endpoint) -> Result<Self, ConfigError> {
        config.validate_timeouts()?;
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            #[allow(deprecated, reason = "matches the TLS provider installed by laravel-rust")]
            let provider = rustls::crypto::ring::default_provider();
            let _ = provider.install_default();
        }

        let builder = || {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .connect_timeout(*config.connect_timeout)
                .timeout(*config.timeout)
        };
        Ok(Self {
            endpoint,
            http: builder().build().map_err(|_| ConfigError::Transport)?,
            direct: builder().no_proxy().build().map_err(|_| ConfigError::Transport)?,
        })
    }
}

impl fmt::Debug for TwilioTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwilioTransport").finish_non_exhaustive()
    }
}

impl Transport for TwilioTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let url = request.url();
        if !self.endpoint.matches_request_url(url) {
            return Err(TransportError::Communication("Request URL rejected".to_owned()));
        }
        let http = if url.starts_with("http://") && is_loopback_endpoint(url) {
            &self.direct
        } else {
            &self.http
        };
        let mut authorization = header::HeaderValue::from_str(request.authorization())
            .map_err(|_| TransportError::Communication("Unexpected transport failure".to_owned()))?;
        authorization.set_sensitive(true);
        let mut response = http
            .post(url)
            .header(header::AUTHORIZATION, authorization)
            .header(header::CONTENT_TYPE, request.content_type())
            .body(request.body().to_vec())
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                let header_name = name.as_str();
                match value.to_str() {
                    Ok(text) => Some((header_name.to_owned(), text.to_owned())),
                    Err(_) if header_name.eq_ignore_ascii_case("retry-after") => {
                        // Keep invalid occurrences so the core can reject ambiguous retry hints.
                        Some((header_name.to_owned(), String::new()))
                    }
                    Err(_) => None,
                }
            })
            .collect();

        let mut body = Vec::new();
        if !response.status().is_redirection() {
            while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
                if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                    return Err(TransportError::ResponseTooLarge);
                }
                body.extend_from_slice(&chunk);
            }
        }

        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

fn transport_error(error: reqwest::Error) -> TransportError {
    if error.is_timeout() {
        TransportError::Communication("Request timed out".to_owned())
    } else if error.is_connect() {
        TransportError::Communication("Connection to Twilio failed".to_owned())
    } else if error.is_body() || error.is_decode() {
        TransportError::Communication("Failed reading Twilio response body".to_owned())
    } else {
        TransportError::Communication("Unexpected transport failure".to_owned())
    }
}
