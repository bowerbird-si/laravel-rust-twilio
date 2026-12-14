use std::fmt;

use serde::Deserialize;

use crate::{
    AuthCredentials, CoreConfig, Endpoint, Error, HttpRequest, HttpResponse, MAX_RESPONSE_BYTES, Transport,
    TransportError, TwilioMessage, WITHHELD_DESCRIPTION, diagnostic::sanitize_transport, parse_retry_after,
    sanitize_peer_message,
};

/// Successful PHP SDK `MessageInstance` or `CallInstance` fields.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SendResponse {
    /// SID of the message or call, e.g. `SM00000000000000000000000000000001`.
    pub sid: String,
    /// PHP SDK's resource status, e.g. `queued`.
    pub status: Option<String>,
    /// PHP SDK's account SID, if the peer supplies it.
    pub account_sid: Option<String>,
    /// HTTP status from PHP SDK's response, e.g. `201`.
    pub raw_status_code: u16,
}

impl SendResponse {
    /// A locally skipped delivery, like PHP's disabled channel returning early.
    ///
    /// An empty SID and HTTP status of zero mean no Twilio request was made.
    #[must_use]
    pub const fn skipped() -> Self {
        Self {
            sid: String::new(),
            status: None,
            account_sid: None,
            raw_status_code: 0,
        }
    }
}

impl fmt::Debug for SendResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendResponse")
            .field("raw_status_code", &self.raw_status_code)
            .finish_non_exhaustive()
    }
}

/// Framework-free counterpart to PHP's `Twilio`, using an injected HTTP `Transport`.
pub struct Client<T> {
    transport: T,
    credentials: AuthCredentials,
    endpoint: Endpoint,
    config: CoreConfig,
}

impl<T: Transport> Client<T> {
    /// Creates PHP's `Twilio` equivalent with the supplied transport and configuration.
    #[must_use]
    pub const fn new(
        transport: T,
        credentials: AuthCredentials,
        endpoint: Endpoint,
        config: CoreConfig,
    ) -> Self {
        Self {
            transport,
            credentials,
            endpoint,
            config,
        }
    }

    /// Reads PHP's `TwilioConfig`, for example to apply the channel's `enabled` flag.
    #[must_use]
    pub const fn config(&self) -> &CoreConfig {
        &self.config
    }

    /// Sends one PHP `Twilio::sendMessage()` equivalent, e.g. `send("Order ready", "+12025550101", false)`.
    ///
    /// The caller applies channel-level enablement and ignored error codes.
    pub async fn send(
        &self,
        message: impl Into<TwilioMessage>,
        to: &str,
        use_alphanumeric_sender: bool,
    ) -> Result<SendResponse, Error> {
        if to.is_empty() {
            return Err(Error::InvalidReceiver);
        }
        let (resource, body) = message.into().encode(&self.config, to, use_alphanumeric_sender)?;
        let url = self
            .endpoint
            .request_url(self.credentials.account_sid(), resource);
        if !self.endpoint.matches_request_url(&url) {
            return Err(Error::InvalidEndpoint("unexpected request URL"));
        }

        let authorization = self.credentials.authorization();
        let (user, password) = self.credentials.basic_parts();
        let secrets = &[
            self.credentials.account_sid().as_str(),
            user,
            password,
            authorization.as_str(),
        ];
        let response = self
            .transport
            .send(HttpRequest {
                url,
                authorization: authorization.clone(),
                body,
            })
            .await;
        match response {
            Ok(response) => decode_response(response, secrets),
            Err(TransportError::ResponseTooLarge) => Err(Error::ResponseTooLarge),
            Err(TransportError::Communication(raw)) => {
                Err(Error::Communication(sanitize_transport(&raw, secrets)))
            }
        }
    }
}

impl<T> fmt::Debug for Client<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct Resource {
    sid: String,
    status: Option<String>,
    account_sid: Option<String>,
}

/// Decodes a PHP SDK response equivalent, e.g. a `201` with a message SID in its JSON body.
///
/// Supply the request credentials as `secrets` so diagnostic phrases that overlap them are withheld.
pub fn decode_response(response: HttpResponse, secrets: &[&str]) -> Result<SendResponse, Error> {
    if response.body.len() > MAX_RESPONSE_BYTES {
        return Err(Error::ResponseTooLarge);
    }

    match response.status {
        200..=299 => decode_success(&response),
        300..=399 => Err(Error::Communication("redirect rejected".to_owned())),
        400..=599 => Err(decode_api_error(&response, secrets)),
        _ => Err(Error::Communication("unexpected HTTP status".to_owned())),
    }
}

fn decode_success(response: &HttpResponse) -> Result<SendResponse, Error> {
    let resource: Resource = serde_json::from_slice(&response.body)
        .map_err(|_| Error::InvalidResponse("invalid resource JSON"))?;
    if resource.sid.is_empty() {
        return Err(Error::InvalidResponse("missing resource SID"));
    }
    Ok(SendResponse {
        sid: resource.sid,
        status: resource.status,
        account_sid: resource.account_sid,
        raw_status_code: response.status,
    })
}

#[derive(Default, Deserialize)]
struct ApiFailure {
    code: Option<serde_json::Value>,
    message: Option<serde_json::Value>,
}

fn decode_api_error(response: &HttpResponse, secrets: &[&str]) -> Error {
    let payload: ApiFailure = serde_json::from_slice(&response.body).unwrap_or_default();
    let code = payload
        .code
        .as_ref()
        .and_then(serde_json::Value::as_u64)
        .and_then(|code| u32::try_from(code).ok());
    let description = payload
        .message
        .as_ref()
        .and_then(serde_json::Value::as_str)
        .map_or_else(
            || WITHHELD_DESCRIPTION.to_owned(),
            |message| sanitize_peer_message(message, secrets),
        );

    let mut retry_headers = response
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("Retry-After"));
    let retry_after = retry_headers.next().and_then(|(_, value)| {
        if retry_headers.next().is_some() {
            None
        } else {
            parse_retry_after(value)
        }
    });
    Error::Api {
        status: response.status,
        code,
        description,
        retry_after,
    }
}
