use std::fmt;

/// PHP's `ignored_error_codes`, e.g. `IgnoredErrorCodes::Codes(vec![21211])`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IgnoredErrorCodes {
    /// PHP's list of integer error codes.
    Codes(Vec<u32>),
    /// PHP's `['*']` wildcard.
    All,
}

impl IgnoredErrorCodes {
    /// Matches PHP's `TwilioConfig::isIgnoredErrorCode()`, e.g. `is_ignored(21211)`.
    #[must_use]
    pub fn is_ignored(&self, code: u32) -> bool {
        match self {
            Self::Codes(codes) => codes.contains(&code),
            Self::All => true,
        }
    }
}

impl Default for IgnoredErrorCodes {
    fn default() -> Self {
        Self::Codes(vec![21608, 21211, 21614, 21408])
    }
}

/// Settings from PHP's `config/twilio-notification-channel.php`, available via `CoreConfig::default()`.
#[derive(Clone)]
pub struct CoreConfig {
    /// PHP's `enabled` flag. The notification adapter applies it before sending.
    pub enabled: bool,
    /// PHP's fallback `from` sender, e.g. `+12025550100`.
    pub from: Option<String>,
    /// PHP's `alphanumeric_sender` override, e.g. `ExampleApp`.
    pub alphanumeric_sender: Option<String>,
    /// PHP's fallback `sms_service_sid`.
    pub sms_service_sid: Option<String>,
    /// PHP's `debug_to` destination, e.g. `+12025550199`.
    pub debug_to: Option<String>,
    /// PHP's `shorten_urls` option, disabled by default.
    pub shorten_urls: bool,
    /// PHP's `ignored_error_codes`. The notification adapter applies it to API failures.
    pub ignored_error_codes: IgnoredErrorCodes,
}

impl CoreConfig {
    /// Matches PHP's `new TwilioConfig([])`, before applying the published config file.
    #[must_use]
    pub fn empty_php_config() -> Self {
        Self {
            ignored_error_codes: IgnoredErrorCodes::Codes(Vec::new()),
            ..Self::default()
        }
    }
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            from: None,
            alphanumeric_sender: None,
            sms_service_sid: None,
            debug_to: None,
            shorten_urls: false,
            ignored_error_codes: IgnoredErrorCodes::default(),
        }
    }
}

impl fmt::Debug for CoreConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CoreConfig")
            .field("enabled", &self.enabled)
            .field("shorten_urls", &self.shorten_urls)
            .finish_non_exhaustive()
    }
}
