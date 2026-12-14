use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use crate::{
    Client, ConfigError, CoreConfig, Error, IgnoredErrorCodes, SendResponse, TwilioConfig, TwilioMessage,
    TwilioTransport, testing::FakeState,
};

/// Concrete PHP SDK client equivalent used by the Laravel singleton.
pub type TwilioClient = Client<TwilioTransport>;

/// Laravel singleton corresponding to PHP's `Twilio` service.
///
/// ```no_run
/// use laravel_rust_twilio::Twilio;
/// # async fn example() -> laravel::Result<()> {
/// let twilio = laravel::resolve::<Twilio>().await?;
/// twilio.send_message("Order ready", "+12025550101", false).await?;
/// # Ok(()) }
/// ```
#[derive(Clone)]
pub struct Twilio {
    config: Arc<CoreConfig>,
    client: Arc<Result<Option<TwilioClient>, ConfigError>>,
    pub(crate) fakes: Arc<Mutex<Vec<Arc<FakeState>>>>,
}

impl Twilio {
    /// Constructs the PHP `Twilio` equivalent from application settings.
    #[must_use]
    pub fn from_config(config: &TwilioConfig) -> Self {
        let core = config.core_config();
        let client = (|| {
            let endpoint = config.endpoint()?;
            config.validate_timeouts()?;
            let Some(credentials) = config.credentials()? else {
                return Ok(None);
            };
            let transport = TwilioTransport::with_endpoint(config, endpoint.clone())?;
            Ok(Some(Client::new(transport, credentials, endpoint, core.clone())))
        })();
        Self {
            config: Arc::new(core),
            client: Arc::new(client),
            fakes: Arc::default(),
        }
    }

    /// Returns the PHP SDK equivalent. Direct calls use the live client independently of fakes.
    pub fn client(&self) -> Result<&TwilioClient, ConfigError> {
        self.client
            .as_ref()
            .as_ref()
            .map_err(Clone::clone)?
            .as_ref()
            .ok_or(ConfigError::MissingCredentials)
    }

    /// Returns a failure initializing the PHP-style settings, if present.
    #[must_use]
    pub fn config_error(&self) -> Option<&ConfigError> {
        self.client.as_ref().as_ref().err()
    }

    /// Returns the PHP-style notification and sender settings.
    #[must_use]
    pub fn core_config(&self) -> &CoreConfig {
        &self.config
    }

    /// Reads PHP's `TwilioConfig::enabled()` flag.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.config.enabled
    }

    /// Applies PHP's ignored-code policy to a delivery failure.
    #[must_use]
    pub fn is_ignored_error(&self, error: &Error) -> bool {
        let policy = &self.config.ignored_error_codes;
        matches!(policy, IgnoredErrorCodes::All)
            || error.twilio_code().is_some_and(|code| policy.is_ignored(code))
    }

    /// Checks the PHP-style settings and requires credentials for enabled production delivery.
    pub fn check(&self, production: bool) -> Result<(), ConfigError> {
        if let Some(error) = self.config_error() {
            return Err(error.clone());
        }
        if production && self.is_enabled() {
            self.client()?;
        }
        Ok(())
    }

    /// Sends an SMS or call, like PHP's `Twilio::sendMessage()`.
    ///
    /// Disabled delivery returns a skipped response with no SID or HTTP status. A
    /// [`crate::testing::TwilioFake`] exercises the same sender and recipient settings without HTTP.
    pub async fn send_message(
        &self,
        message: impl Into<TwilioMessage>,
        to: impl AsRef<str>,
        use_alphanumeric_sender: bool,
    ) -> laravel::Result<SendResponse> {
        Ok(self
            .send_message_typed(message.into(), to.as_ref(), use_alphanumeric_sender)
            .await?)
    }

    pub(crate) async fn send_message_typed(
        &self,
        message: TwilioMessage,
        to: &str,
        use_alphanumeric_sender: bool,
    ) -> Result<SendResponse, Error> {
        if !self.is_enabled() {
            return Ok(SendResponse::skipped());
        }
        if to.trim().is_empty() {
            return Err(Error::InvalidReceiver);
        }
        if let Some(error) = self.config_error() {
            return Err(delivery_error(error));
        }
        let fake = self
            .fakes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .cloned();
        if let Some(fake) = fake {
            return fake.send(message, &self.config, to, use_alphanumeric_sender);
        }
        self.client()
            .map_err(|error| delivery_error(&error))?
            .send(message, to, use_alphanumeric_sender)
            .await
    }
}

impl fmt::Debug for Twilio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Twilio")
            .field("enabled", &self.is_enabled())
            .field("config_error", &self.config_error())
            .finish_non_exhaustive()
    }
}

fn delivery_error(error: &ConfigError) -> Error {
    match error {
        ConfigError::MissingCredentials | ConfigError::IncompleteCredentials => Error::MissingConfig,
        ConfigError::AccountSid => Error::InvalidAccountSid,
        ConfigError::Credentials => Error::InvalidCredentials("invalid authentication settings"),
        ConfigError::Endpoint => Error::InvalidEndpoint("invalid base URI"),
        ConfigError::Timeout | ConfigError::Transport => Error::Communication(error.to_string()),
    }
}
