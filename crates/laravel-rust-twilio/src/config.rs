use std::{fmt, str::FromStr};

use laravel::config::{Env, Section};
use laravel::time::ExactDuration;

use crate::{
    API_BASE_URI, AccountSid, AuthCredentials, CoreConfig, Endpoint, IgnoredErrorCodes, SecretString,
};

/// Settings for PHP's `config/twilio-notification-channel.php` and the REST transport.
///
/// ```
/// use laravel_rust_twilio::TwilioConfig;
/// let mut config = TwilioConfig::default();
/// config.from = Some("+12025550100".into());
/// assert!(config.validate().is_ok());
/// ```
#[derive(Clone, Section)]
#[non_exhaustive]
pub struct TwilioConfig {
    /// PHP's `enabled` switch, from `TWILIO_ENABLED` (defaults to true).
    #[env("TWILIO_ENABLED", default = true)]
    pub enabled: bool,
    /// PHP's `account_sid`, from `TWILIO_ACCOUNT_SID`.
    #[env("TWILIO_ACCOUNT_SID")]
    pub account_sid: Option<String>,
    /// PHP's `auth_token`, from `TWILIO_AUTH_TOKEN`.
    #[env("TWILIO_AUTH_TOKEN")]
    pub auth_token: Option<String>,
    /// PHP's API key `username`, from `TWILIO_USERNAME`.
    #[env("TWILIO_USERNAME")]
    pub username: Option<String>,
    /// PHP's API key `password`, from `TWILIO_PASSWORD`.
    #[env("TWILIO_PASSWORD")]
    pub password: Option<String>,
    /// PHP's fallback sender, from `TWILIO_FROM`, e.g. `+12025550100`.
    #[env("TWILIO_FROM")]
    pub from: Option<String>,
    /// PHP's alphanumeric override, from `TWILIO_ALPHA_SENDER`, e.g. `ExampleApp`.
    #[env("TWILIO_ALPHA_SENDER")]
    pub alphanumeric_sender: Option<String>,
    /// PHP's fallback Messaging Service SID, from `TWILIO_SMS_SERVICE_SID`.
    #[env("TWILIO_SMS_SERVICE_SID")]
    pub sms_service_sid: Option<String>,
    /// PHP's debug recipient override, from `TWILIO_DEBUG_TO`, e.g. `+12025550199`.
    #[env("TWILIO_DEBUG_TO")]
    pub debug_to: Option<String>,
    /// PHP's ShortenUrls flag, from `TWILIO_SHORTEN_URLS` (defaults to false).
    #[env("TWILIO_SHORTEN_URLS")]
    pub shorten_urls: bool,
    /// PHP's ignored error codes, from `TWILIO_IGNORED_ERROR_CODES`, e.g. `21211,21614` or `*`.
    #[env(with = read_ignored_error_codes)]
    pub ignored_error_codes: IgnoredErrorCodes,
    /// Base URI for the PHP SDK equivalent, from `TWILIO_BASE_URI`.
    #[env("TWILIO_BASE_URI", default = API_BASE_URI.to_owned())]
    pub base_uri: String,
    /// Total REST timeout in seconds, from `TWILIO_TIMEOUT` (defaults to 30).
    #[env("TWILIO_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
    /// REST connection timeout in seconds, from `TWILIO_CONNECT_TIMEOUT` (defaults to 10).
    #[env("TWILIO_CONNECT_TIMEOUT", seconds, default = 10)]
    pub connect_timeout: ExactDuration,
}

fn read_ignored_error_codes(env: &Env) -> Option<IgnoredErrorCodes> {
    env.get::<EnvIgnoredCodes>("TWILIO_IGNORED_ERROR_CODES")
        .map(|codes| codes.0)
}

struct EnvIgnoredCodes(IgnoredErrorCodes);

impl FromStr for EnvIgnoredCodes {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.trim() == "*" {
            return Ok(Self(IgnoredErrorCodes::All));
        }
        let codes = value
            .split(',')
            .map(|code| code.trim().parse::<u32>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "expected comma-separated codes or '*'")?;
        Ok(Self(IgnoredErrorCodes::Codes(codes)))
    }
}

impl TwilioConfig {
    /// Resolves credentials as PHP's `TwilioProvider` does, preferring API keys to Auth Tokens.
    ///
    /// Empty configuration returns `Ok(None)`. Provided credential fields are validated
    /// without including their values in errors.
    pub fn credentials(&self) -> Result<Option<AuthCredentials>, ConfigError> {
        let sid = self
            .account_sid
            .clone()
            .map(AccountSid::parse)
            .transpose()
            .map_err(|_| ConfigError::AccountSid)?;
        let parse = |value: &Option<String>| {
            value
                .clone()
                .map(SecretString::new)
                .transpose()
                .map_err(|_| ConfigError::Credentials)
        };
        let token = parse(&self.auth_token)?;
        let username = parse(&self.username)?;
        let password = parse(&self.password)?;
        if username
            .as_ref()
            .is_some_and(|user| user.expose_secret().contains(':'))
        {
            return Err(ConfigError::Credentials);
        }

        if sid.is_none() && token.is_none() && username.is_none() && password.is_none() {
            return Ok(None);
        }
        AuthCredentials::from_config(sid, token, username, password)
            .map(Some)
            .map_err(|_| ConfigError::IncompleteCredentials)
    }

    /// Copies the delivery policy used by PHP's `Twilio::sendMessage()` and `TwilioChannel`.
    #[must_use]
    pub fn core_config(&self) -> CoreConfig {
        CoreConfig {
            enabled: self.enabled,
            from: self.from.clone(),
            alphanumeric_sender: self.alphanumeric_sender.clone(),
            sms_service_sid: self.sms_service_sid.clone(),
            debug_to: self.debug_to.clone(),
            shorten_urls: self.shorten_urls,
            ignored_error_codes: self.ignored_error_codes.clone(),
        }
    }

    /// Validates the PHP SDK base URI override, e.g. a numeric HTTP loopback address in tests.
    pub fn endpoint(&self) -> Result<Endpoint, ConfigError> {
        Endpoint::parse(&self.base_uri).map_err(|_| ConfigError::Endpoint)
    }

    /// Validates PHP-style credentials and REST endpoint settings before sending.
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.endpoint()?;
        self.validate_timeouts()?;
        self.credentials()?;
        Ok(())
    }

    pub(crate) fn validate_timeouts(&self) -> Result<(), ConfigError> {
        if self.timeout.is_zero() || self.connect_timeout.is_zero() {
            return Err(ConfigError::Timeout);
        }
        Ok(())
    }
}

impl fmt::Debug for TwilioConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwilioConfig")
            .field("enabled", &self.enabled)
            .field(
                "credentials_configured",
                &(self.account_sid.is_some()
                    || self.auth_token.is_some()
                    || self.username.is_some()
                    || self.password.is_some()),
            )
            .field("base_uri_override", &(self.base_uri != API_BASE_URI))
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .finish_non_exhaustive()
    }
}

/// A failure equivalent to PHP's `InvalidConfigException`. Errors contain no config values.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// Enabled production delivery needs credentials.
    #[error("Twilio credentials are required.")]
    MissingCredentials,
    /// Some credential fields are set but no usable combination is present.
    #[error(
        "Set TWILIO_ACCOUNT_SID with TWILIO_AUTH_TOKEN or with both TWILIO_USERNAME and TWILIO_PASSWORD."
    )]
    IncompleteCredentials,
    /// The account SID is malformed.
    #[error("TWILIO_ACCOUNT_SID is invalid.")]
    AccountSid,
    /// An authentication field is malformed.
    #[error("A configured Twilio authentication value is invalid.")]
    Credentials,
    /// The configured base URI is invalid.
    #[error("TWILIO_BASE_URI is invalid.")]
    Endpoint,
    /// A timeout is zero.
    #[error("TWILIO_TIMEOUT and TWILIO_CONNECT_TIMEOUT must be greater than zero.")]
    Timeout,
    /// The HTTP client could not be initialized.
    #[error("Could not build the Twilio HTTP client.")]
    Transport,
}
