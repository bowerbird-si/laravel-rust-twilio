//! PHP 4.2.0 and Twilio SDK 8.15.0 conformance through the core's public API.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{collections::BTreeMap, sync::Mutex};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use laravel_rust_twilio_core::*;
use serde::Deserialize;
use serde_json::{Value, json};

const SID: &str = "AC00000000000000000000000000000001";
const TOKEN: &str = "SYNTHETIC-TWILIO-AUTH-TOKEN-0001";
const KEY: &str = "SK00000000000000000000000000000001";
const PASSWORD: &str = "SYNTHETIC-TWILIO-API-SECRET-0001";
const SERVICE: &str = "MG00000000000000000000000000000001";
const MESSAGE_SID: &str = "SM00000000000000000000000000000001";
const CALL_SID: &str = "CA00000000000000000000000000000001";
const FROM: &str = "+12025550100";
const TO: &str = "+12025550101";

#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    input: Value,
    expected: Value,
}

fn cases(raw: &str) -> Vec<Case> {
    serde_json::from_str::<Fixtures>(raw).unwrap().cases
}

fn credentials(token: bool, key: bool) -> Result<AuthCredentials, Error> {
    AuthCredentials::from_config(
        Some(AccountSid::parse(SID).unwrap()),
        token.then(|| SecretString::new(TOKEN).unwrap()),
        key.then(|| SecretString::new(KEY).unwrap()),
        key.then(|| SecretString::new(PASSWORD).unwrap()),
    )
}

#[test]
fn config_matches_php() {
    for case in cases(include_str!("../../../conformance/fixtures/config.json")) {
        let id = case.id.as_str();
        match id {
            "config:defaults" => {
                let config = CoreConfig::empty_php_config();
                let IgnoredErrorCodes::Codes(codes) = config.ignored_error_codes else {
                    panic!("{id}: expected explicit codes");
                };
                assert_eq!(
                    json!({
                        "enabled": config.enabled,
                        "shorten_urls": config.shorten_urls,
                        "from": config.from,
                        "alphanumeric_sender": config.alphanumeric_sender,
                        "service_sid": config.sms_service_sid,
                        "debug_to": config.debug_to,
                        "ignored_error_codes": codes,
                        "using_username_password_auth": matches!(credentials(false, false), Ok(AuthCredentials::ApiKey { .. })),
                        "using_token_auth": matches!(credentials(false, false), Ok(AuthCredentials::AuthToken { .. })),
                    }),
                    case.expected,
                    "{id}"
                );
                assert_eq!(
                    CoreConfig::default().ignored_error_codes,
                    IgnoredErrorCodes::Codes(vec![21608, 21211, 21614, 21408])
                );
            }
            "config:auth:token" | "config:auth:username-password-precedence" => {
                let token = true;
                let key = case.input["mode"] == "username_password_and_token";
                assert_eq!(
                    json!({
                        "using_username_password_auth": matches!(credentials(false, key), Ok(AuthCredentials::ApiKey { .. })),
                        "using_token_auth": matches!(credentials(token, false), Ok(AuthCredentials::AuthToken { .. })),
                    }),
                    case.expected,
                    "{id}"
                );
                assert_eq!(
                    matches!(credentials(token, key), Ok(AuthCredentials::ApiKey { .. })),
                    key,
                    "{id}"
                );
            }
            "config:auth:missing-throws" => {
                assert_eq!(case.expected["ok"], false, "{id}");
                assert!(
                    matches!(credentials(false, false), Err(Error::MissingConfig)),
                    "{id}"
                );
            }
            "config:ignored-error-codes" => {
                let codes = IgnoredErrorCodes::Codes(vec![21211, 21608]);
                for (field, policy) in [("specific", codes), ("wildcard", IgnoredErrorCodes::All)] {
                    for (code, expected) in case.expected[field].as_object().unwrap() {
                        assert_eq!(
                            policy.is_ignored(code.parse().unwrap()),
                            expected.as_bool().unwrap(),
                            "{id}: {field} {code}"
                        );
                    }
                }
            }
            _ => panic!("missing conformance test for {id}"),
        }
    }
}

struct RecordingTransport {
    requests: Mutex<Vec<HttpRequest>>,
    response: HttpResponse,
}

impl Transport for &RecordingTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.requests.lock().unwrap().push(request);
        Ok(self.response.clone())
    }
}

fn message_case(case: &Case) -> (TwilioMessage, CoreConfig, &str, bool) {
    let input = &case.input;
    let mut config = CoreConfig {
        from: Some(FROM.to_owned()),
        ..CoreConfig::default()
    };
    let mut to = input["to"].as_str().unwrap_or(TO);
    let alpha = input["use_alphanumeric_sender"].as_bool().unwrap_or(false);
    config.debug_to = input["debug_to"].as_str().map(str::to_owned);

    let message: TwilioMessage = match case.id.as_str() {
        "sms:basic-trimmed" => TwilioSmsMessage::create(input["content"].as_str().unwrap()).into(),
        "sms:all-options" => {
            config.shorten_urls = true;
            TwilioSmsMessage::new("Deployment ready")
                .from("+12025550110")
                .messaging_service_sid(SERVICE)
                .status_callback("https://example.test/callbacks/sms")
                .status_callback_method("POST")
                .application_sid("AP00000000000000000000000000000001")
                .force_delivery(true)
                .max_price(0.05)
                .provide_feedback(true)
                .validity_period(120)
                .attempt(2)
                .content_retention("discard")
                .address_retention("obfuscate")
                .smart_encoded(true)
                .persistent_action(["geo:37.787890,-122.391664|Office"])
                .schedule_type("fixed")
                .send_at("2026-12-15T12:00:00Z")
                .send_as_mms(true)
                .risk_check("disable")
                .into()
        }
        "sms:falsy-options-omitted" => TwilioSmsMessage::new("Falsy options")
            .force_delivery(false)
            .provide_feedback(false)
            .smart_encoded(false)
            .send_as_mms(false)
            .validity_period(0)
            .attempt(0)
            .persistent_action([] as [&str; 0])
            .into(),
        "sms:messaging-service-sid-without-from" => {
            config.from = None;
            config.sms_service_sid = input["sms_service_sid"].as_str().map(str::to_owned);
            "Service SID only".into()
        }
        "sms:message-alphanumeric-sender" => {
            config.from = None;
            TwilioSmsMessage::create("Alpha sender")
                .sender(input["sender"].as_str().unwrap())
                .into()
        }
        "sms:config-alphanumeric-sender-override" => {
            config.alphanumeric_sender = input["config_alpha"].as_str().map(str::to_owned);
            TwilioSmsMessage::create("Config alpha")
                .from("+12025550111")
                .into()
        }
        "sms:error:missing-from" => {
            config.from = None;
            "No sender".into()
        }
        "sms:debug-to-override" => "Debug redirect".into(),
        "sms:auth-api-key" => "API key auth".into(),
        "mms:basic" => TwilioMmsMessage::new(input["content"].as_str().unwrap())
            .media_url(input["mediaUrl"].as_str().unwrap())
            .status_callback("https://example.test/callbacks/mms")
            .into(),
        "content-template:basic" => {
            config.from = Some(format!("whatsapp:{FROM}"));
            to = "whatsapp:+12025550102";
            TwilioContentTemplateMessage::default()
                .content_sid(input["contentSid"].as_str().unwrap())
                .content_variables(serde_json::from_value(input["contentVariables"].clone()).unwrap())
                .into()
        }
        "call:all-options" => TwilioCallMessage::create(input["url"].as_str().unwrap())
            .from("+12025550112")
            .method("GET")
            .status(TwilioCallMessage::STATUS_COMPLETED)
            .fallback_url("https://example.test/twiml/fallback")
            .fallback_method("POST")
            .status_callback("https://example.test/callbacks/call")
            .status_callback_method("PUT")
            .into(),
        "call:url-setter-and-debug-to" => TwilioCallMessage::default()
            .url(input["url"].as_str().unwrap())
            .into(),
        "call:error:missing-from" => {
            config.from = None;
            TwilioCallMessage::create("https://example.test/twiml/alert").into()
        }
        "client:error:http-400-code-21211" => "Invalid target".into(),
        "client:error:http-401-code-20003" => "Bad creds".into(),
        "client:error:http-429-code-20429" => "Rate limited".into(),
        id => panic!("missing conformance test for {id}"),
    };
    (message, config, to, alpha)
}

fn mock_response(case: &Case, message: &TwilioMessage) -> HttpResponse {
    let (status, body) = if let Some(status) = case.input["status"].as_u64() {
        let message = match status {
            400 => "The 'To' number +12025550101 is not a valid phone number.",
            401 => "Authenticate",
            429 => "Too Many Requests",
            _ => panic!("{}: unexpected status", case.id),
        };
        (
            u16::try_from(status).unwrap(),
            json!({"code": case.input["code"], "message": message, "status": status}),
        )
    } else {
        let sid = if matches!(message, TwilioMessage::Call(_)) {
            CALL_SID
        } else {
            MESSAGE_SID
        };
        (
            201,
            json!({"sid": sid, "account_sid": SID, "status": "queued", "to": TO, "from": FROM}),
        )
    };
    HttpResponse {
        status,
        headers: vec![],
        body: serde_json::to_vec(&body).unwrap(),
    }
}

#[tokio::test]
async fn messages_match_php() {
    for case in cases(include_str!("../../../conformance/fixtures/messages.json")) {
        let id = case.id.as_str();
        let (message, config, to, alpha) = message_case(&case);
        let transport = RecordingTransport {
            requests: Mutex::default(),
            response: mock_response(&case, &message),
        };
        let creds = credentials(true, case.input["auth"] == "api_key").unwrap();
        let client = Client::new(&transport, creds, Endpoint::default(), config);
        let result = client.send(message, to, alpha).await;
        let outcome = &case.expected["outcome"];
        match result {
            Ok(response) => {
                assert_eq!(outcome["ok"], true, "{id}");
                assert_eq!(outcome["skipped"], false, "{id}");
                assert_eq!(response.sid, outcome["sid"], "{id}");
                assert_eq!(response.account_sid.as_deref(), Some(SID), "{id}");
                assert_eq!(response.status.as_deref(), Some("queued"), "{id}");
                assert_eq!(response.raw_status_code, 201, "{id}");
            }
            Err(Error::MissingFrom) => {
                assert_eq!(outcome["ok"], false, "{id}");
                assert_eq!(
                    outcome["exception"],
                    "NotificationChannels\\Twilio\\Exceptions\\CouldNotSendNotification",
                    "{id}"
                );
                assert_eq!(Error::MissingFrom.to_string(), outcome["message"], "{id}");
            }
            Err(Error::Api {
                status,
                code,
                description,
                ..
            }) => {
                assert_eq!(outcome["ok"], false, "{id}");
                assert_eq!(u64::from(status), outcome["status"], "{id}");
                assert_eq!(code.map(u64::from), outcome["code"].as_u64(), "{id}");
                let expected_description = match status {
                    400 => WITHHELD_DESCRIPTION,
                    401 => "Authenticate",
                    429 => "Too Many Requests",
                    _ => panic!("{id}: unexpected status"),
                };
                assert_eq!(description, expected_description, "{id}");
            }
            Err(error) => panic!("{id}: {error}"),
        }
        let requests = transport.requests.lock().unwrap();
        let expected = case.expected["requests"].as_array().unwrap();
        assert_eq!(requests.len(), expected.len(), "{id}");
        for (request, expected) in requests.iter().zip(expected) {
            assert_eq!(request.method(), expected["method"], "{id}");
            assert_eq!(request.url(), expected["url"], "{id}");
            assert_eq!(
                request.content_type(),
                "application/x-www-form-urlencoded",
                "{id}"
            );
            let decoded = STANDARD
                .decode(request.authorization().strip_prefix("Basic ").unwrap())
                .unwrap();
            let decoded = std::str::from_utf8(&decoded).unwrap();
            let (user, password) = decoded.split_once(':').unwrap();
            assert_eq!(user, expected["auth_user"], "{id}");
            assert_eq!(password, expected["auth_password"], "{id}");

            let actual = decoded_form(request);
            let mut expected_form = BTreeMap::new();
            for (key, value) in expected["data"].as_object().unwrap() {
                let values = match value {
                    Value::Array(values) => values.iter().map(form_value).collect(),
                    scalar => vec![form_value(scalar)],
                };
                expected_form.insert(key.clone(), values);
            }
            assert_eq!(actual, expected_form, "{id}");
        }
    }
}

fn decoded_form(request: &HttpRequest) -> BTreeMap<String, Vec<String>> {
    let mut actual = BTreeMap::<_, Vec<_>>::new();
    for (key, value) in url::form_urlencoded::parse(request.body()) {
        actual
            .entry(key.into_owned())
            .or_default()
            .push(value.into_owned());
    }
    actual
}

fn form_value(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

#[tokio::test]
async fn repeated_values_and_empty_debug_destination() {
    let config = CoreConfig {
        from: Some(FROM.to_owned()),
        debug_to: Some(String::new()),
        sms_service_sid: Some(SERVICE.to_owned()),
        ..CoreConfig::default()
    };
    let transport = RecordingTransport {
        requests: Mutex::default(),
        response: HttpResponse {
            status: 201,
            headers: vec![],
            body: br#"{"sid":"SM00000000000000000000000000000001"}"#.to_vec(),
        },
    };
    let client = Client::new(
        &transport,
        credentials(true, false).unwrap(),
        Endpoint::default(),
        config,
    );
    let mms = TwilioMmsMessage::default()
        .content(" \0confirm\t")
        .media_url("https://example.test/receipt.png")
        .persistent_action(["geo:0,0|Office", "geo:1,1|Depot"])
        .messaging_service_sid("MG00000000000000000000000000000002")
        .content_retention("0")
        .max_price(f64::NAN);
    client.send(mms, TO, false).await.unwrap();
    client
        .send(TwilioCallMessage::create("https://example.test/twiml"), TO, false)
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    let mms = decoded_form(&requests[0]);
    assert_eq!(mms["To"], [TO]);
    assert_eq!(mms["Body"], ["confirm"]);
    assert_eq!(mms["PersistentAction"], ["geo:0,0|Office", "geo:1,1|Depot"]);
    assert_eq!(mms["MessagingServiceSid"], ["MG00000000000000000000000000000002"]);
    assert!(!mms.contains_key("ContentRetention"));
    assert!(!mms.contains_key("MaxPrice"));
    assert_eq!(decoded_form(&requests[1])["To"], [""]);
}
