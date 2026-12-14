use std::fmt;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::Error;

/// Validated PHP `TwilioConfig::getAccountSid()` value, e.g. `AC00000000000000000000000000000001`.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountSid(String);

impl AccountSid {
    /// Validates PHP's `account_sid` setting as `AC` followed by 32 ASCII hex digits.
    pub fn parse(value: impl Into<String>) -> Result<Self, Error> {
        let value = value.into();
        if !Self::is_valid(&value) {
            return Err(Error::InvalidAccountSid);
        }
        Ok(Self(value))
    }

    /// Returns the validated PHP `account_sid` string for REST path construction.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn is_valid(value: &str) -> bool {
        value
            .strip_prefix("AC")
            .is_some_and(|suffix| suffix.len() == 32 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit()))
    }
}

impl fmt::Debug for AccountSid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccountSid([redacted])")
    }
}

/// Zeroizing Twilio credential, such as PHP's `auth_token` or `password`.
#[derive(Clone)]
pub struct SecretString(Zeroizing<String>);

impl SecretString {
    /// Takes ownership of a PHP credential, e.g. `SecretString::new("fake-token")`.
    pub fn new(value: impl Into<String>) -> Result<Self, Error> {
        let value = Zeroizing::new(value.into());
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err(Error::InvalidCredentials("empty or contains control characters"));
        }
        Ok(Self(value))
    }

    /// Borrows a PHP credential for intentional use by an authentication adapter.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl PartialEq for SecretString {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.0.as_bytes().ct_eq(other.0.as_bytes()))
    }
}

impl Eq for SecretString {}

impl zeroize::ZeroizeOnDrop for SecretString {}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString([redacted])")
    }
}

/// Validated credentials for PHP's `TwilioService`, selected via [`Self::from_config`].
#[derive(Clone, PartialEq, Eq)]
pub struct AuthCredentials(AuthCredentialsKind);

#[derive(Clone, PartialEq, Eq)]
enum AuthCredentialsKind {
    AuthToken {
        account_sid: AccountSid,
        auth_token: SecretString,
    },
    ApiKey {
        account_sid: AccountSid,
        username: SecretString,
        password: SecretString,
    },
}

impl AuthCredentials {
    /// Uses PHP's token mode, e.g. `AuthCredentials::auth_token(sid, token)`.
    #[must_use]
    pub const fn auth_token(account_sid: AccountSid, auth_token: SecretString) -> Self {
        Self(AuthCredentialsKind::AuthToken {
            account_sid,
            auth_token,
        })
    }

    /// Uses PHP's API key mode and rejects the RFC 7617 username separator.
    pub fn api_key(
        account_sid: AccountSid,
        username: SecretString,
        password: SecretString,
    ) -> Result<Self, Error> {
        if username.expose_secret().contains(':') {
            return Err(Error::InvalidCredentials("Basic Auth username contains a colon"));
        }
        Ok(Self(AuthCredentialsKind::ApiKey {
            account_sid,
            username,
            password,
        }))
    }

    /// Selects PHP's API key mode when both key fields are set, falling back to token auth.
    pub fn from_config(
        account_sid: Option<AccountSid>,
        auth_token: Option<SecretString>,
        username: Option<SecretString>,
        password: Option<SecretString>,
    ) -> Result<Self, Error> {
        let account_sid = account_sid.ok_or(Error::MissingConfig)?;
        if let (Some(username), Some(password)) = (username, password) {
            return Self::api_key(account_sid, username, password);
        }
        auth_token
            .map(|token| Self::auth_token(account_sid, token))
            .ok_or(Error::MissingConfig)
    }

    /// Returns PHP's `TwilioConfig::getAccountSid()` for the validated request path.
    #[must_use]
    pub const fn account_sid(&self) -> &AccountSid {
        match &self.0 {
            AuthCredentialsKind::AuthToken { account_sid, .. }
            | AuthCredentialsKind::ApiKey { account_sid, .. } => account_sid,
        }
    }

    /// Reports whether PHP's API key (`username`/`password`) authentication mode is active.
    #[must_use]
    pub const fn is_api_key(&self) -> bool {
        matches!(self.0, AuthCredentialsKind::ApiKey { .. })
    }

    /// Reports whether PHP's Account SID and Auth Token authentication mode is active.
    #[must_use]
    pub const fn is_auth_token(&self) -> bool {
        matches!(self.0, AuthCredentialsKind::AuthToken { .. })
    }

    pub(crate) fn basic_parts(&self) -> (&str, &str) {
        match &self.0 {
            AuthCredentialsKind::AuthToken {
                account_sid,
                auth_token,
            } => (account_sid.as_str(), auth_token.expose_secret()),
            AuthCredentialsKind::ApiKey {
                username, password, ..
            } => (username.expose_secret(), password.expose_secret()),
        }
    }

    pub(crate) fn authorization(&self) -> Zeroizing<String> {
        let (user, password) = self.basic_parts();
        let size = user.len() + 1 + password.len();
        let mut credentials = Zeroizing::new(String::with_capacity(size));
        credentials.push_str(user);
        credentials.push(':');
        credentials.push_str(password);

        let encoded_len = size.div_ceil(3) * 4;
        let mut encoded = Zeroizing::new(vec![0u8; 6 + encoded_len]);
        encoded[..6].copy_from_slice(b"Basic ");
        let written = STANDARD
            .encode_slice(credentials.as_bytes(), &mut encoded[6..])
            .unwrap_or(0);
        encoded.truncate(6 + written);
        let text = String::from_utf8(std::mem::take(&mut *encoded)).unwrap_or_default();
        Zeroizing::new(text)
    }
}

impl fmt::Debug for AuthCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthCredentials([redacted])")
    }
}
