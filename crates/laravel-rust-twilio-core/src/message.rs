use std::{collections::BTreeMap, fmt::Write as _};

use serde::{Deserialize, Serialize};
use url::form_urlencoded::{Serializer, parse};

use crate::{CoreConfig, Error};

macro_rules! setters {
    ($field:ident; $( $name:ident ($ty:ty) => $doc:literal ),* $(,)?) => {
        $(
            #[doc = $doc]
            #[must_use]
            pub fn $name(mut self, value: $ty) -> Self {
                self.$field().$name = value.into();
                self
            }
        )*
    };
}

macro_rules! sms_builders {
    () => {
        /// Creates PHP's SMS-style message with content, e.g. `Self::create("Order ready")`.
        #[must_use]
        pub fn create(content: impl Into<String>) -> Self {
            Self::new(content)
        }

        /// Matches PHP's SMS-style constructor, e.g. `Self::new("Order ready")`.
        #[must_use]
        pub fn new(content: impl Into<String>) -> Self {
            Self::default().content(content)
        }

        setters!(sms_mut;
            content(impl Into<String>) => "Sets PHP's message content, e.g. `content(\"Order ready\")`.",
            from(impl Into<String>) => "Sets PHP's `from()`, e.g. `from(\"+12025550100\")`.",
            sender(impl Into<String>) => "Sets PHP's `sender()`, e.g. `sender(\"ExampleApp\")`.",
            messaging_service_sid(impl Into<String>) => "Sets PHP's `messagingServiceSid()`, e.g. `MG00000000000000000000000000000001`.",
            status_callback(impl Into<String>) => "Sets PHP's `statusCallback()`, e.g. `https://example.test/status`.",
            status_callback_method(impl Into<String>) => "Stores PHP's `statusCallbackMethod()`, e.g. `POST`. SDK message creation omits it.",
            application_sid(impl Into<String>) => "Sets PHP's `applicationSid()`, e.g. `AP00000000000000000000000000000001`.",
            force_delivery(bool) => "Sets PHP's `forceDelivery()`, e.g. `force_delivery(true)`.",
            max_price(f64) => "Sets PHP's `maxPrice()`, e.g. `max_price(0.05)`.",
            provide_feedback(bool) => "Sets PHP's `provideFeedback()`, e.g. `provide_feedback(true)`.",
            validity_period(u64) => "Sets PHP's `validityPeriod()`, e.g. `validity_period(120)`.",
            attempt(u32) => "Sets PHP's `attempt()`, e.g. `attempt(2)`.",
            content_retention(impl Into<String>) => "Sets PHP's `contentRetention()`, e.g. `discard`.",
            address_retention(impl Into<String>) => "Sets PHP's `addressRetention()`, e.g. `obfuscate`.",
            smart_encoded(bool) => "Sets PHP's `smartEncoded()`, e.g. `smart_encoded(true)`.",
            schedule_type(impl Into<String>) => "Sets PHP's `scheduleType()`, e.g. `fixed`.",
            send_at(impl Into<String>) => "Sets PHP's `sendAt()`, e.g. `2026-12-15T12:00:00Z`.",
            send_as_mms(bool) => "Sets PHP's `sendAsMms()`, e.g. `send_as_mms(true)`.",
            risk_check(impl Into<String>) => "Sets PHP's `riskCheck()`, e.g. `enable`."
        );

        /// Sets PHP's `persistentAction()`, e.g. `persistent_action(["geo:0,0|Office"])`.
        #[must_use]
        pub fn persistent_action(mut self, values: impl IntoIterator<Item = impl Into<String>>) -> Self {
            self.sms_mut().persistent_action = values.into_iter().map(Into::into).collect();
            self
        }

        /// Resolves PHP's `getFrom()`, e.g. a configured message sender of `ExampleApp`.
        #[must_use]
        pub fn effective_from(&self) -> Option<&str> {
            let sms = self.sms_ref();
            nonempty(&sms.from).or_else(|| nonempty(&sms.sender))
        }
    };
}

/// SMS builder corresponding to PHP's `TwilioSmsMessage::create("Order ready")`.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TwilioSmsMessage {
    content: String,
    from: String,
    sender: String,
    messaging_service_sid: String,
    status_callback: String,
    status_callback_method: String,
    application_sid: String,
    force_delivery: bool,
    #[serde(skip_serializing_if = "nonfinite_price")]
    max_price: f64,
    provide_feedback: bool,
    validity_period: u64,
    attempt: u32,
    content_retention: String,
    address_retention: String,
    smart_encoded: bool,
    persistent_action: Vec<String>,
    schedule_type: String,
    send_at: String,
    send_as_mms: bool,
    risk_check: String,
}

impl TwilioSmsMessage {
    sms_builders!();

    fn sms_ref(&self) -> &Self {
        self
    }

    fn sms_mut(&mut self) -> &mut Self {
        self
    }

    fn write_form(
        &self,
        form: &mut Form,
        config: &CoreConfig,
        to: &str,
        use_alpha: bool,
    ) -> Result<(), Error> {
        let alpha = config
            .alphanumeric_sender
            .as_deref()
            .filter(|value| use_alpha && !value.is_empty());
        let from = alpha
            .or_else(|| self.effective_from())
            .or_else(|| config.from.as_deref().and_then(nonempty));
        let service = nonempty(&self.messaging_service_sid)
            .or_else(|| config.sms_service_sid.as_deref().and_then(nonempty));
        if from.is_none() && service.is_none() {
            return Err(Error::MissingFrom);
        }

        let to = config
            .debug_to
            .as_deref()
            .filter(|value| truthy(value))
            .unwrap_or(to);
        form.append_pair("To", to)
            .append_pair("Body", php_trim(&self.content));
        if let Some(from) = from {
            form.append_pair("From", from);
        }
        if let Some(service) = service {
            form.append_pair("MessagingServiceSid", service);
        }
        for (key, value) in [
            ("StatusCallback", &self.status_callback),
            ("ApplicationSid", &self.application_sid),
            ("ContentRetention", &self.content_retention),
            ("AddressRetention", &self.address_retention),
            ("ScheduleType", &self.schedule_type),
            ("SendAt", &self.send_at),
            ("RiskCheck", &self.risk_check),
        ] {
            optional(form, key, value);
        }
        for (key, enabled) in [
            ("ShortenUrls", config.shorten_urls),
            ("ForceDelivery", self.force_delivery),
            ("ProvideFeedback", self.provide_feedback),
            ("SmartEncoded", self.smart_encoded),
            ("SendAsMms", self.send_as_mms),
        ] {
            if enabled {
                form.append_pair(key, "true");
            }
        }
        if self.max_price.is_finite() && self.max_price != 0.0 {
            form.append_pair("MaxPrice", &self.max_price.to_string());
        }
        if self.validity_period != 0 {
            form.append_pair("ValidityPeriod", &self.validity_period.to_string());
        }
        if self.attempt != 0 {
            form.append_pair("Attempt", &self.attempt.to_string());
        }
        for action in &self.persistent_action {
            form.append_pair("PersistentAction", action);
        }
        Ok(())
    }
}

/// MMS builder corresponding to PHP's `TwilioMmsMessage::create("Receipt attached")`.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TwilioMmsMessage {
    sms: TwilioSmsMessage,
    media_url: String,
}

impl TwilioMmsMessage {
    sms_builders!();

    fn sms_ref(&self) -> &TwilioSmsMessage {
        &self.sms
    }

    fn sms_mut(&mut self) -> &mut TwilioSmsMessage {
        &mut self.sms
    }

    /// Sets PHP's `mediaUrl()`, e.g. `https://example.test/receipt.png`.
    #[must_use]
    pub fn media_url(mut self, url: impl Into<String>) -> Self {
        self.media_url = url.into();
        self
    }
}

/// Content API builder corresponding to PHP's `new TwilioContentTemplateMessage`.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TwilioContentTemplateMessage {
    sms: TwilioSmsMessage,
    content_sid: String,
    content_variables: Option<BTreeMap<String, String>>,
}

impl TwilioContentTemplateMessage {
    sms_builders!();

    fn sms_ref(&self) -> &TwilioSmsMessage {
        &self.sms
    }

    fn sms_mut(&mut self) -> &mut TwilioSmsMessage {
        &mut self.sms
    }

    /// Sets PHP's `contentSid()`, e.g. `HX00000000000000000000000000000001`.
    #[must_use]
    pub fn content_sid(mut self, sid: impl Into<String>) -> Self {
        self.content_sid = sid.into();
        self
    }

    /// Sets PHP's `contentVariables()`, e.g. a map from `"1"` to `"Order #42"`.
    #[must_use]
    pub fn content_variables(mut self, variables: BTreeMap<String, String>) -> Self {
        self.content_variables = Some(variables);
        self
    }
}

/// Voice builder corresponding to PHP's `TwilioCallMessage::create()`.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TwilioCallMessage {
    content: String,
    from: String,
    method: String,
    status: String,
    fallback_url: String,
    fallback_method: String,
    status_callback: String,
    status_callback_method: String,
}

impl TwilioCallMessage {
    /// PHP's `TwilioCallMessage::STATUS_CANCELED` value, `"canceled"`.
    pub const STATUS_CANCELED: &str = "canceled";
    /// PHP's `TwilioCallMessage::STATUS_COMPLETED` value, `"completed"`.
    pub const STATUS_COMPLETED: &str = "completed";

    /// Creates PHP's call message, e.g. `Self::create("https://example.test/twiml")`.
    #[must_use]
    pub fn create(content: impl Into<String>) -> Self {
        Self::default().content(content)
    }

    /// Sets the TwiML URL via PHP's `url()`, e.g. `https://example.test/twiml`.
    #[must_use]
    pub fn url(self, url: impl Into<String>) -> Self {
        self.content(url)
    }

    setters!(call_mut;
        content(impl Into<String>) => "Sets PHP's call URL content, e.g. `https://example.test/twiml`.",
        from(impl Into<String>) => "Sets PHP's `from()`, e.g. `+12025550100`.",
        method(impl Into<String>) => "Sets PHP's `method()`, e.g. `POST`.",
        status(impl Into<String>) => "Stores PHP's `status()`, e.g. `completed`. SDK call creation omits it.",
        fallback_url(impl Into<String>) => "Sets PHP's `fallbackUrl()`, e.g. `https://example.test/fallback`.",
        fallback_method(impl Into<String>) => "Sets PHP's `fallbackMethod()`, e.g. `GET`.",
        status_callback(impl Into<String>) => "Sets PHP's `statusCallback()`, e.g. `https://example.test/status`.",
        status_callback_method(impl Into<String>) => "Sets PHP's `statusCallbackMethod()`, e.g. `POST`."
    );

    fn call_mut(&mut self) -> &mut Self {
        self
    }

    fn write_form(&self, form: &mut Form, config: &CoreConfig, to: &str) -> Result<(), Error> {
        let from = nonempty(&self.from)
            .or_else(|| config.from.as_deref().and_then(nonempty))
            .ok_or(Error::MissingFrom)?;
        form.append_pair("To", config.debug_to.as_deref().unwrap_or(to))
            .append_pair("From", from)
            .append_pair("Url", php_trim(&self.content));
        for (key, value) in [
            ("Method", &self.method),
            ("FallbackUrl", &self.fallback_url),
            ("FallbackMethod", &self.fallback_method),
            ("StatusCallback", &self.status_callback),
            ("StatusCallbackMethod", &self.status_callback_method),
        ] {
            optional(form, key, value);
        }
        Ok(())
    }
}

/// Any message accepted by PHP's `Twilio::sendMessage()`, e.g. `TwilioMessage::from("Order ready")`.
#[derive(Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub enum TwilioMessage {
    /// PHP's `TwilioSmsMessage`.
    Sms(TwilioSmsMessage),
    /// PHP's `TwilioMmsMessage`.
    Mms(TwilioMmsMessage),
    /// PHP's `TwilioContentTemplateMessage`.
    ContentTemplate(TwilioContentTemplateMessage),
    /// PHP's `TwilioCallMessage`.
    Call(TwilioCallMessage),
}

macro_rules! message_from {
    ($($variant:ident => $builder:ty),* $(,)?) => {
        $(
            impl From<$builder> for TwilioMessage {
                fn from(message: $builder) -> Self { Self::$variant(message) }
            }
        )*
    };
}

message_from! {
    Sms => TwilioSmsMessage,
    Mms => TwilioMmsMessage,
    ContentTemplate => TwilioContentTemplateMessage,
    Call => TwilioCallMessage,
}

impl From<String> for TwilioMessage {
    fn from(content: String) -> Self {
        Self::Sms(TwilioSmsMessage::create(content))
    }
}

impl From<&str> for TwilioMessage {
    fn from(content: &str) -> Self {
        Self::Sms(TwilioSmsMessage::create(content))
    }
}

impl TwilioMessage {
    /// Prepares PHP SDK create parameters without sending. For example, an SMS returns
    /// `("Messages.json", [("To", ...), ("Body", ...), ("From", ...)])`.
    pub fn request_form(
        &self,
        config: &CoreConfig,
        to: &str,
        use_alphanumeric_sender: bool,
    ) -> Result<(&'static str, FormFields), Error> {
        let (resource, body) = self.encode(config, to, use_alphanumeric_sender)?;
        Ok((resource, parse(&body).into_owned().collect()))
    }

    pub(crate) fn encode(
        &self,
        config: &CoreConfig,
        to: &str,
        use_alpha: bool,
    ) -> Result<(&'static str, Vec<u8>), Error> {
        let mut form = Serializer::new(String::new());
        let resource = match self {
            Self::Sms(sms) => {
                sms.write_form(&mut form, config, to, use_alpha)?;
                "Messages.json"
            }
            Self::Mms(mms) => {
                mms.sms.write_form(&mut form, config, to, use_alpha)?;
                optional(&mut form, "MediaUrl", &mms.media_url);
                "Messages.json"
            }
            Self::ContentTemplate(template) => {
                template.sms.write_form(&mut form, config, to, use_alpha)?;
                optional(&mut form, "ContentSid", &template.content_sid);
                if let Some(variables) = &template.content_variables {
                    form.append_pair("ContentVariables", &encode_variables(variables)?);
                }
                "Messages.json"
            }
            Self::Call(call) => {
                call.write_form(&mut form, config, to)?;
                "Calls.json"
            }
        };
        Ok((resource, form.finish().into_bytes()))
    }
}

type Form = Serializer<'static, String>;
type FormFields = Vec<(String, String)>;

fn nonfinite_price(price: &f64) -> bool {
    !price.is_finite()
}

fn nonempty(value: &str) -> Option<&str> {
    (!value.is_empty()).then_some(value)
}

fn truthy(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

fn optional(form: &mut Form, key: &str, value: &str) {
    if truthy(value) {
        form.append_pair(key, value);
    }
}

fn php_trim(content: &str) -> &str {
    content.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
}

fn encode_variables(variables: &BTreeMap<String, String>) -> Result<String, Error> {
    // PHP's json_encode emits a list for arrays with contiguous integer keys starting at zero.
    let list: Option<Vec<_>> = (0..variables.len())
        .map(|index| variables.get(&index.to_string()))
        .collect();
    let json = match list {
        Some(list) => serde_json::to_string(&list),
        None => serde_json::to_string(variables),
    }
    .map_err(|_| Error::Serialization("unable to encode content variables".to_owned()))?;

    // PHP json_encode escapes slashes and uses UTF-16 escapes for non-ASCII characters.
    let mut encoded = String::with_capacity(json.len());
    for character in json.chars() {
        match character {
            '/' => encoded.push_str("\\/"),
            ascii if ascii.is_ascii() => encoded.push(ascii),
            unicode => {
                for unit in unicode.encode_utf16(&mut [0; 2]) {
                    let _ = write!(encoded, "\\u{unit:04x}");
                }
            }
        }
    }
    Ok(encoded)
}
