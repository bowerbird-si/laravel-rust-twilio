//! PHP conformance and HTTP boundary tests for the Laravel Twilio adapter.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{collections::BTreeMap, process::Command, time::Duration};

use laravel::{
    Application,
    config::Env,
    event,
    foundation::ApplicationBuilder,
    http::client::reqwest,
    notification::{self, Channel, Notification, ToChannel},
};
use laravel_rust_twilio::{
    API_BASE_URI, Client, ConfigError, CoreConfig, Endpoint, Error, IgnoredErrorCodes, MAX_RESPONSE_BYTES,
    NotificationFailed, Twilio, TwilioCallMessage, TwilioChannel, TwilioConfig, TwilioMessage, TwilioRoute,
    TwilioServiceProvider, TwilioSmsMessage, TwilioTarget, TwilioTransport, WITHHELD_DESCRIPTION, testing,
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    task::JoinHandle,
    time::timeout,
};

const SID: &str = "AC00000000000000000000000000000001";
const TOKEN: &str = "SYNTHETIC-TWILIO-AUTH-TOKEN-0001";
const USERNAME: &str = "SK00000000000000000000000000000001";
const PASSWORD: &str = "synthetic-api-key-secret";
const FROM: &str = "+12025550100";
const TO: &str = "+12025550101";
const DEBUG_TO: &str = "+12025550199";
const SMS_SID: &str = "SM00000000000000000000000000000001";
const CALL_SID: &str = "CA00000000000000000000000000000001";

fn app(environment: &str, settings: &[(&str, &str)]) -> ApplicationBuilder {
    Application::configure()
        .replace_env(Env::from_iter(
            [("APP_ENV", environment)]
                .into_iter()
                .chain(settings.iter().copied()),
        ))
        .with_providers(|providers| {
            providers.add(TwilioServiceProvider::new());
        })
}

fn config(base_uri: &str) -> TwilioConfig {
    let mut config = TwilioConfig::default();
    config.base_uri = base_uri.to_owned();
    config.account_sid = Some(SID.to_owned());
    config.auth_token = Some(TOKEN.to_owned());
    config.from = Some(FROM.to_owned());
    config.timeout = Duration::from_secs(3).into();
    config
}

#[derive(Debug)]
struct Sms(String);

impl Notification<TwilioTarget> for Sms {
    type Channels = TwilioChannel;
}

impl ToChannel<TwilioChannel, TwilioTarget> for Sms {
    fn message(&self, _: &TwilioTarget) -> laravel::Result<impl Into<TwilioMessage>> {
        Ok(self.0.clone())
    }
}

struct Request {
    line: String,
    headers: BTreeMap<String, String>,
    body: String,
}

impl Request {
    fn form(&self) -> Value {
        let url = reqwest::Url::parse(&format!("https://example.test/?{}", self.body)).unwrap();
        serde_json::to_value(url.query_pairs().into_owned().collect::<BTreeMap<_, _>>()).unwrap()
    }
}

fn serve(listener: TcpListener, response: Vec<u8>) -> JoinHandle<Request> {
    tokio::spawn(async move {
        let (stream, _) = timeout(Duration::from_secs(5), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let mut connection = BufReader::new(stream);
        let mut line = String::new();
        connection.read_line(&mut line).await.unwrap();
        let mut headers = BTreeMap::new();
        loop {
            let mut header = String::new();
            assert_ne!(
                connection.read_line(&mut header).await.unwrap(),
                0,
                "incomplete headers"
            );
            if header == "\r\n" {
                break;
            }
            let (name, value) = header.split_once(':').unwrap();
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
        let length = headers["content-length"].parse().unwrap();
        let mut body = vec![0; length];
        connection.read_exact(&mut body).await.unwrap();
        connection.get_mut().write_all(&response).await.unwrap();
        Request {
            line,
            headers,
            body: String::from_utf8(body).unwrap(),
        }
    })
}

async fn listener() -> (String, TcpListener) {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    (
        format!("http://{}/twilio-test", socket.local_addr().unwrap()),
        socket,
    )
}

async fn assert_no_connection(socket: &TcpListener) {
    assert!(timeout(Duration::from_millis(50), socket.accept()).await.is_err());
}

fn response(status: u16, headers: &[u8], body: &Value) -> Vec<u8> {
    let body = body.to_string();
    let mut response = format!(
        "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(headers);
    response.extend_from_slice(b"\r\n");
    response.extend_from_slice(body.as_bytes());
    response
}

fn assert_auth(request: &Request, user: &str, password: &str) {
    let expected = reqwest::Client::new()
        .post("https://example.test")
        .basic_auth(user, Some(password))
        .build()
        .unwrap();
    assert!(request.headers["authorization"] == expected.headers()["authorization"]);
}

#[tokio::test]
async fn channel_matches_php_fixtures() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../conformance/fixtures/channel.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);

    for case in cases {
        let id = case["id"].as_str().unwrap();
        let input = &case["input"];
        let expected = &case["expected"];
        let api_code = input["api_code"].as_u64();
        let (base_uri, socket) = listener().await;
        let mut config = config(&base_uri);
        config.enabled = input["enabled"].as_bool().unwrap_or(true);
        config.alphanumeric_sender = Some("ExampleApp".to_owned());
        config.ignored_error_codes = match input["ignored_error_codes"].as_array() {
            Some(codes) if codes.iter().any(|code| code == "*") => IgnoredErrorCodes::All,
            Some(codes) => IgnoredErrorCodes::Codes(
                codes
                    .iter()
                    .map(|code| code.as_u64().unwrap().try_into().unwrap())
                    .collect(),
            ),
            None => IgnoredErrorCodes::Codes(Vec::new()),
        };
        let status = match api_code {
            Some(21211) => 400,
            Some(20003) => 401,
            Some(_) => panic!("unexpected fixture API code: {id}"),
            None => 201,
        };

        // PHP's class, channel-name, and property lookups become an application-owned typed route.
        let recipient = ["class_route", "twilio_route", "phone_number"]
            .iter()
            .find_map(|key| input[key].as_str())
            .or_else(|| (!matches!(id, "channel:error:missing-receiver")).then_some(TO));
        let target = recipient
            .map_or_else(TwilioTarget::missing, TwilioTarget::new)
            .with_alphanumeric_sender(input["can_receive_alpha"].as_bool().unwrap_or_default());
        let body = match id {
            "channel:disabled-skips" => "Disabled",
            "channel:route:class-precedence" => "Class route",
            "channel:send:string-auto-wrapped" => input["message"].as_str().unwrap(),
            "channel:route:phone-number-and-alpha" => "Phone attr + alpha",
            "channel:error:missing-receiver" => "No receiver",
            "channel:error:ignored-code-suppressed" => "Ignored error",
            "channel:error:wildcard-ignored-suppressed" => "Wildcard ignored",
            "channel:error:non-ignored-rethrown" => "Rethrown error",
            _ => panic!("missing test setup for {id}"),
        };
        let requests = expected["requests"].as_array().unwrap();
        assert!(requests.len() <= 1, "{id}");
        let (server, unused_socket) = if requests.is_empty() {
            (None, Some(socket))
        } else {
            let payload = match api_code {
                Some(code) => json!({ "code": code, "message": format!("Unauthorized: {TOKEN}") }),
                None => json!({ "sid": SMS_SID }),
            };
            (Some(serve(socket, response(status, b"", &payload))), None)
        };

        let app = app("testing", &[])
            .with_config(move |settings, _| *settings.section_mut::<TwilioConfig>() = config.clone())
            .try_create()
            .unwrap();
        app.boot().await.unwrap();
        app.scope(async || {
            let events = event::fake();
            let result = notification::to(&target).send(Sms(body.to_owned())).await;
            let actual_events = events.dispatched::<NotificationFailed>();
            let expected_events = expected["events"].as_array().unwrap();
            assert_eq!(actual_events.len(), expected_events.len(), "{id}");
            for (event, expected_event) in actual_events.iter().zip(expected_events) {
                assert_eq!(event.to.as_deref(), recipient, "{id}");
                assert_eq!(event.twilio_code().unwrap_or(0), expected_event["code"]);
                assert_eq!(TwilioChannel::NAME, expected_event["channel"]);
                assert!(!format!("{event:?} {:?}", event.error).contains(TOKEN));
                match api_code {
                    Some(_) => assert!(matches!(&event.error, Error::Api {
                        status: actual_status, description, ..
                    } if *actual_status == status && description == WITHHELD_DESCRIPTION)),
                    None => assert_eq!(event.error, Error::InvalidReceiver),
                }
            }
            assert_eq!(
                result.is_ok(),
                expected["outcome"]["ok"].as_bool().unwrap(),
                "{id}"
            );
            if let Err(error) = result {
                assert_eq!(error.downcast_ref::<Error>(), Some(&actual_events[0].error));
            }
        })
        .await;

        if let Some(server) = server {
            let request = server.await.unwrap();
            let expected = &requests[0];
            let path = expected["url"]
                .as_str()
                .unwrap()
                .strip_prefix(API_BASE_URI)
                .unwrap();
            assert_eq!(
                request.line,
                format!(
                    "{} /twilio-test{path} HTTP/1.1\r\n",
                    expected["method"].as_str().unwrap()
                ),
                "{id}"
            );
            assert_eq!(request.form(), expected["data"], "{id}");
            assert_auth(
                &request,
                expected["auth_user"].as_str().unwrap(),
                expected["auth_password"].as_str().unwrap(),
            );
        }
        if let Some(socket) = unused_socket {
            assert_no_connection(&socket).await;
        }
    }
}

#[tokio::test]
async fn provider_registers_service_and_checks_production_credentials() {
    let production = app("production", &[]).try_create().unwrap();
    let error = production.boot().await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains(&ConfigError::MissingCredentials.to_string())
    );

    let disabled = app("production", &[("TWILIO_ENABLED", "false")])
        .try_create()
        .unwrap();
    disabled.boot().await.unwrap();
    let service = disabled.resolve::<Twilio>().await;
    assert!(!service.is_enabled());
    assert!(testing::fake(&disabled).await.is_err());

    let production = app(
        "production",
        &[("TWILIO_ACCOUNT_SID", SID), ("TWILIO_AUTH_TOKEN", TOKEN)],
    )
    .try_create()
    .unwrap();
    production.boot().await.unwrap();
    let first = production.resolve::<Twilio>().await;
    let second = production.resolve::<Twilio>().await;
    assert!(std::ptr::eq(&*first, &*second));
    assert!(first.client().is_ok());

    let local = app("local", &[]).try_create().unwrap();
    local.boot().await.unwrap();
    let service = local.resolve::<Twilio>().await;
    assert!(service.config_error().is_none());
    assert_eq!(service.client().unwrap_err(), ConfigError::MissingCredentials);
    assert_eq!(
        service
            .send_message("Order ready", TO, false)
            .await
            .unwrap_err()
            .downcast_ref::<Error>(),
        Some(&Error::MissingConfig)
    );
}

#[tokio::test]
async fn configuration_defaults_overrides_and_redacted_failures() {
    let defaults = TwilioConfig::default();
    assert!(defaults.enabled);
    assert!(!defaults.shorten_urls);
    assert_eq!(defaults.base_uri, API_BASE_URI);
    assert_eq!(*defaults.timeout, Duration::from_secs(30));
    assert_eq!(*defaults.connect_timeout, Duration::from_secs(10));
    assert_eq!(
        defaults.ignored_error_codes,
        IgnoredErrorCodes::Codes(vec![21608, 21211, 21614, 21408])
    );
    for (raw, expected) in [
        ("21211, 20003", IgnoredErrorCodes::Codes(vec![21211, 20003])),
        ("*", IgnoredErrorCodes::All),
    ] {
        let env = Env::from_iter([
            ("TWILIO_IGNORED_ERROR_CODES", raw),
            ("TWILIO_ENABLED", "false"),
            ("TWILIO_FROM", FROM),
            ("TWILIO_DEBUG_TO", DEBUG_TO),
            ("TWILIO_ALPHA_SENDER", "ExampleApp"),
            ("TWILIO_SMS_SERVICE_SID", "MG00000000000000000000000000000001"),
            ("TWILIO_SHORTEN_URLS", "true"),
            ("TWILIO_TIMEOUT", "15"),
            ("TWILIO_CONNECT_TIMEOUT", "5"),
        ]);
        let parsed = TwilioConfig::from_env(&env);
        assert!(env.validate().is_ok());
        assert_eq!(parsed.ignored_error_codes, expected);
        assert!(!parsed.enabled);
        assert_eq!(parsed.from.as_deref(), Some(FROM));
        assert_eq!(parsed.debug_to.as_deref(), Some(DEBUG_TO));
        assert_eq!(parsed.alphanumeric_sender.as_deref(), Some("ExampleApp"));
        assert_eq!(
            parsed.sms_service_sid.as_deref(),
            Some("MG00000000000000000000000000000001")
        );
        assert!(parsed.shorten_urls);
        assert_eq!(*parsed.timeout, Duration::from_secs(15));
        assert_eq!(*parsed.connect_timeout, Duration::from_secs(5));
    }
    assert!(
        app("testing", &[("TWILIO_IGNORED_ERROR_CODES", "21211,,*")])
            .try_create()
            .is_err()
    );

    for (env, expected) in [
        (
            vec![("TWILIO_ACCOUNT_SID", "invalid-synthetic-account-sid")],
            ConfigError::AccountSid,
        ),
        (
            vec![("TWILIO_AUTH_TOKEN", TOKEN)],
            ConfigError::IncompleteCredentials,
        ),
        (
            vec![
                ("TWILIO_ACCOUNT_SID", SID),
                ("TWILIO_AUTH_TOKEN", "synthetic\nsecret"),
            ],
            ConfigError::Credentials,
        ),
        (
            vec![
                ("TWILIO_ACCOUNT_SID", SID),
                ("TWILIO_USERNAME", "synthetic:invalid-user"),
                ("TWILIO_PASSWORD", PASSWORD),
            ],
            ConfigError::Credentials,
        ),
        (
            vec![("TWILIO_BASE_URI", "http://example.test/synthetic-credential")],
            ConfigError::Endpoint,
        ),
        (vec![("TWILIO_TIMEOUT", "0")], ConfigError::Timeout),
        (vec![("TWILIO_CONNECT_TIMEOUT", "0")], ConfigError::Timeout),
    ] {
        let app = app("testing", &env).try_create().unwrap();
        let error = app.boot().await.unwrap_err();
        let output = format!("{error} {error:?}");
        assert!(output.contains(&expected.to_string()));
        assert!(!output.contains("synthetic"));
        assert!(!output.contains("SYNTHETIC"));
    }
}

#[tokio::test]
async fn transport_posts_sms_and_call_with_both_auth_modes() {
    for api_key in [false, true] {
        let cases = [
            (
                TwilioMessage::from("Order ready"),
                "Messages.json",
                SMS_SID,
                json!({"To": TO, "From": FROM, "Body": "Order ready"}),
            ),
            (
                TwilioCallMessage::create("https://example.test/twiml")
                    .method("POST")
                    .into(),
                "Calls.json",
                CALL_SID,
                json!({"To": TO, "From": FROM, "Url": "https://example.test/twiml", "Method": "POST"}),
            ),
        ];
        for (message, resource, sid, expected_form) in cases {
            let (base, socket) = listener().await;
            let server = serve(
                socket,
                response(
                    201,
                    b"",
                    &json!({"sid": sid, "status": "queued", "account_sid": SID}),
                ),
            );
            let mut config = config(&base);
            let (user, password) = if api_key {
                config.username = Some(USERNAME.to_owned());
                config.password = Some(PASSWORD.to_owned());
                (USERNAME, PASSWORD)
            } else {
                // Incomplete but valid API key settings fall back to complete token auth.
                config.username = Some(USERNAME.to_owned());
                (SID, TOKEN)
            };
            let twilio = Twilio::from_config(&config);
            let result = twilio.send_message(message, TO, false).await.unwrap();
            assert_eq!(result.raw_status_code, 201);
            assert_eq!(result.sid, sid);
            assert_eq!(result.status.as_deref(), Some("queued"));
            assert_eq!(result.account_sid.as_deref(), Some(SID));
            let request = server.await.unwrap();
            assert_eq!(
                request.line,
                format!("POST /twilio-test/2010-04-01/Accounts/{SID}/{resource} HTTP/1.1\r\n")
            );
            assert_eq!(
                request.headers["content-type"],
                "application/x-www-form-urlencoded"
            );
            assert_eq!(request.form(), expected_form);
            assert_auth(&request, user, password);
        }
    }
}

#[tokio::test]
async fn transport_rejects_mismatched_destination() {
    let (base, socket) = listener().await;
    let other_base = base.replace("/twilio-test", "/elsewhere");
    let config = config(&base);
    let client = Client::new(
        TwilioTransport::new(&config).unwrap(),
        config.credentials().unwrap().unwrap(),
        Endpoint::parse(other_base).unwrap(),
        config.core_config(),
    );
    let error = client.send("Order ready", TO, false).await.unwrap_err();
    assert_eq!(error, Error::Communication("Request URL rejected".to_owned()));
    assert_no_connection(&socket).await;
}

#[tokio::test]
async fn transport_rejects_redirect_without_following_or_reading_body() {
    let (base, socket) = listener().await;
    let (location, destination) = listener().await;
    // The truncated body would cause a read error if the transport tried to consume it.
    let server = serve(
        socket,
        format!(
            "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 100\r\nConnection: close\r\n\r\n"
        )
        .into_bytes(),
    );
    let twilio = Twilio::from_config(&config(&base));
    let err = twilio.send_message("Order ready", TO, false).await.unwrap_err();
    assert_eq!(
        err.downcast_ref::<Error>(),
        Some(&Error::Communication("redirect rejected".to_owned()))
    );
    server.await.unwrap();
    assert_no_connection(&destination).await;
}

#[tokio::test]
async fn transport_sanitizes_errors_and_rejects_ambiguous_retry_after() {
    for (status, code, headers, retry_after) in [
        (400, 21211, b"".as_slice(), None),
        (401, 20003, b"".as_slice(), None),
        (
            429,
            20429,
            b"Retry-After: 6\r\n".as_slice(),
            Some(Duration::from_secs(6)),
        ),
        (
            429,
            20429,
            b"Retry-After: 6\r\nRetry-After: \xff\r\n".as_slice(),
            None,
        ),
    ] {
        let (base, socket) = listener().await;
        let server = serve(
            socket,
            response(
                status,
                headers,
                &json!({"code": code, "message": format!("{base}/{TOKEN}")}),
            ),
        );
        let twilio = Twilio::from_config(&config(&base));
        let error = twilio.send_message("Order ready", TO, false).await.unwrap_err();
        assert_eq!(
            error.downcast_ref::<Error>(),
            Some(&Error::Api {
                status,
                code: Some(code),
                description: WITHHELD_DESCRIPTION.to_owned(),
                retry_after,
            })
        );
        let output = format!("{error} {error:?}");
        assert!(!output.contains(TOKEN) && !output.contains(&base));
        server.await.unwrap();
    }
}

#[tokio::test]
async fn transport_caps_the_stream_before_the_end_of_the_body() {
    let (base, socket) = listener().await;
    let mut reply =
        b"HTTP/1.1 201 Created\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
    reply.extend_from_slice(format!("{MAX_RESPONSE_BYTES:x}\r\n").as_bytes());
    reply.resize(reply.len() + MAX_RESPONSE_BYTES, b'x');
    // Cross the cap and omit the terminal chunk to detect a transport that waits for EOF.
    reply.extend_from_slice(b"\r\n1\r\ny\r\n");
    let server = serve(socket, reply);
    let twilio = Twilio::from_config(&config(&base));
    let error = twilio.send_message("Order ready", TO, false).await.unwrap_err();
    assert_eq!(error.downcast_ref::<Error>(), Some(&Error::ResponseTooLarge));
    server.await.unwrap();
}

#[tokio::test]
async fn transport_bypasses_ambient_proxy_for_http_loopback() {
    const CHILD: &str = "TWILIO_PROXY_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "transport_bypasses_ambient_proxy_for_http_loopback",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("HTTP_PROXY", "http://127.0.0.1:0")
            .env("http_proxy", "http://127.0.0.1:0")
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        return;
    }
    let (base, socket) = listener().await;
    let server = serve(socket, response(201, b"", &json!({"sid": SMS_SID})));
    let twilio = Twilio::from_config(&config(&base));
    assert_eq!(
        twilio.send_message("Order ready", TO, false).await.unwrap().sid,
        SMS_SID
    );
    assert!(server.await.unwrap().line.starts_with("POST /"));
}

#[tokio::test]
async fn fake_guard_checks_configuration_records_and_restores_live_transport() {
    let (base, socket) = listener().await;
    let mut config = config(&base);
    config.debug_to = Some(DEBUG_TO.to_owned());
    config.from = None;
    config.username = Some(USERNAME.to_owned());
    config.password = Some(PASSWORD.to_owned());
    let service = Twilio::from_config(&config);

    let previous = testing::fake_for(&service);
    let fake = testing::fake_for(&service);
    drop(previous);
    fake.assert_nothing_sent();
    fake.fail_next_with(Error::Communication(TOKEN.to_owned()));
    for (message, to, expected) in [
        (TwilioMessage::from("Order ready"), TO, Error::MissingFrom),
        (
            TwilioSmsMessage::create("Order ready").from(FROM).into(),
            " \t",
            Error::InvalidReceiver,
        ),
    ] {
        let error = service.send_message(message, to, false).await.unwrap_err();
        assert_eq!(error.downcast_ref::<Error>(), Some(&expected));
    }
    fake.assert_nothing_sent();

    let message = TwilioSmsMessage::create(TOKEN).from(FROM);
    let error = service
        .send_message(message.clone(), TO, false)
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<Error>(),
        Some(&Error::Communication(WITHHELD_DESCRIPTION.to_owned()))
    );
    let result = service.send_message(message.clone(), TO, false).await.unwrap();
    assert_eq!(result.sid, SMS_SID);
    fake.assert_sent_count(2);
    fake.assert_sent(|send| {
        send.to == DEBUG_TO
            && send.endpoint_path == "Messages.json"
            && send.form
                == [
                    ("To".to_owned(), DEBUG_TO.to_owned()),
                    ("Body".to_owned(), TOKEN.to_owned()),
                    ("From".to_owned(), FROM.to_owned()),
                ]
            && matches!(send.message, TwilioMessage::Sms(_))
    });

    let transport = TwilioTransport::new(&config).unwrap();
    for rendered in [
        format!("{config:?}"),
        format!("{service:?}"),
        format!("{transport:?}"),
        format!("{fake:?}"),
        format!("{:?}", fake.recorded()),
    ] {
        for sensitive in [SID, TOKEN, USERNAME, PASSWORD, &base, DEBUG_TO, FROM] {
            assert!(!rendered.contains(sensitive));
        }
    }
    assert_no_connection(&socket).await;
    drop(fake);
    let server = serve(
        socket,
        response(201, b"", &json!({"sid": SMS_SID, "status": "sent"})),
    );
    assert_eq!(
        service
            .send_message(message, TO, false)
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("sent")
    );
    assert_eq!(server.await.unwrap().form()["To"], DEBUG_TO);
}

#[tokio::test]
async fn channel_reports_local_errors_and_applies_wildcard_after_dispatch() {
    let app = app("testing", &[("TWILIO_IGNORED_ERROR_CODES", "*")])
        .try_create()
        .unwrap();
    let fake = testing::fake(&app).await.unwrap();
    app.scope(async || {
        let events = event::fake();
        for target in [TwilioTarget::new(" \t"), TwilioTarget::new(TO)] {
            notification::to(&target)
                .send(Sms("Order ready".to_owned()))
                .await
                .unwrap();
        }
        fake.fail_next_with(Error::Communication(TOKEN.to_owned()));
        <TwilioChannel as Channel>::send(
            TwilioRoute::to(TO),
            TwilioSmsMessage::create("Order ready").from(FROM).into(),
        )
        .await
        .unwrap();
        let failures = events.dispatched::<NotificationFailed>();
        assert_eq!(failures.len(), 3);
        assert_eq!(failures[0].error, Error::InvalidReceiver);
        assert_eq!(failures[1].error, Error::MissingFrom);
        assert_eq!(
            failures[2].error,
            Error::Communication(WITHHELD_DESCRIPTION.to_owned())
        );
    })
    .await;
    fake.assert_sent_count(1);

    let disabled = self::app("testing", &[("TWILIO_ENABLED", "false")])
        .try_create()
        .unwrap();
    let fake = testing::fake(&disabled).await.unwrap();
    let service = disabled.resolve::<Twilio>().await;
    let skipped = service.send_message("Order ready", "", false).await.unwrap();
    assert!(skipped.sid.is_empty());
    assert_eq!(skipped.raw_status_code, 0);
    fake.assert_nothing_sent();
}

#[test]
fn typed_route_and_message_round_trip_for_queued_notifications() {
    let route = TwilioRoute::to("whatsapp:+12025550101").with_alphanumeric_sender(true);
    let restored: TwilioRoute = serde_json::from_value(serde_json::to_value(&route).unwrap()).unwrap();
    assert_eq!(restored, route);

    let core = CoreConfig {
        from: Some(FROM.to_owned()),
        ..CoreConfig::default()
    };
    let messages: [TwilioMessage; 5] = [
        "Message for the queue".into(),
        TwilioSmsMessage::create("Price limit").max_price(f64::NAN).into(),
        laravel_rust_twilio::TwilioMmsMessage::create("Image")
            .media_url("https://example.test/receipt.png")
            .into(),
        laravel_rust_twilio::TwilioContentTemplateMessage::create("Template")
            .content_sid("HX00000000000000000000000000000001")
            .content_variables(BTreeMap::from([("1".to_owned(), "Order 42".to_owned())]))
            .into(),
        TwilioCallMessage::create("https://example.test/twiml").into(),
    ];
    for original in messages {
        let restored: TwilioMessage =
            serde_json::from_value(serde_json::to_value(&original).unwrap()).unwrap();
        assert_eq!(
            restored.request_form(&core, TO, false).unwrap(),
            original.request_form(&core, TO, false).unwrap()
        );
    }
}

#[test]
fn route_and_target_debug_redact_recipient() {
    let route = TwilioRoute::to(TO).with_alphanumeric_sender(true);
    let target = TwilioTarget::new(TO).with_alphanumeric_sender(true);
    let rendered = format!("{route:?} {target:?}");
    assert!(!rendered.contains(TO));
    assert!(rendered.contains("has_recipient: true"));
    assert!(rendered.contains("alphanumeric_sender: true"));
}

#[tokio::test]
async fn nested_fake_guards_keep_interception_active_until_outer_drops() {
    let app = app("testing", &[("TWILIO_FROM", FROM)]).try_create().unwrap();
    let service = app.resolve::<Twilio>().await;
    let outer = testing::fake_for(&service);
    {
        let inner = testing::fake_for(&service);
        service.send_message("Inner", TO, false).await.unwrap();
        inner.assert_sent_count(1);
        outer.assert_nothing_sent();
    }
    // Dropping `inner` restores `outer` rather than exposing the live client.
    service.send_message("Outer", TO, false).await.unwrap();
    outer.assert_sent_count(1);
    drop(outer);

    let err = service.send_message("Live", TO, false).await.unwrap_err();
    assert_eq!(err.downcast_ref::<Error>(), Some(&Error::MissingConfig));
}

#[tokio::test]
async fn notification_failed_listener_receives_dispatched_event() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let observed = Arc::new(AtomicUsize::new(0));
    let observed_for_listener = Arc::clone(&observed);
    let app = app("testing", &[("TWILIO_IGNORED_ERROR_CODES", "*")])
        .with_events(move |events, _| {
            let counter = Arc::clone(&observed_for_listener);
            events.listen(move |failed: laravel::event::Event<NotificationFailed>| {
                let counter = Arc::clone(&counter);
                async move {
                    if failed.error == Error::InvalidReceiver {
                        counter.fetch_add(1, Ordering::SeqCst);
                    }
                }
            });
        })
        .try_create()
        .unwrap();
    let _fake = testing::fake(&app).await.unwrap();
    app.scope(async || {
        notification::to(&TwilioTarget::missing())
            .send(Sms("Missing recipient".to_owned()))
            .await
            .unwrap();
    })
    .await;
    assert_eq!(observed.load(Ordering::SeqCst), 1);
}
