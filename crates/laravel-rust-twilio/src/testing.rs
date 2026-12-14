//! Records calls to PHP's `Twilio::sendMessage()` equivalent in tests.

use std::{
    collections::VecDeque,
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use laravel::{Application, config::app::Environment};

use crate::{
    CoreConfig, Error, HttpResponse, SendResponse, Twilio, TwilioMessage, WITHHELD_DESCRIPTION,
    decode_response,
};

/// Records the PHP SDK create parameters for one attempted delivery.
#[derive(Clone)]
pub struct RecordedSend {
    /// Effective recipient, including PHP's `debug_to` override when applicable.
    pub to: String,
    /// Relative PHP SDK resource name, `Messages.json` or `Calls.json`.
    pub endpoint_path: String,
    /// Ordered form parameters, including repeated values when present.
    pub form: Vec<(String, String)>,
    /// Message supplied to PHP's `Twilio::sendMessage()` equivalent.
    pub message: TwilioMessage,
}

impl fmt::Debug for RecordedSend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordedSend")
            .field("endpoint_path", &self.endpoint_path)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Record {
    sends: Vec<RecordedSend>,
    failures: VecDeque<Error>,
}

#[derive(Default)]
pub(crate) struct FakeState(Mutex<Record>);

impl FakeState {
    pub(crate) fn send(
        &self,
        message: TwilioMessage,
        config: &CoreConfig,
        to: &str,
        use_alphanumeric_sender: bool,
    ) -> Result<SendResponse, Error> {
        let (endpoint_path, form) = message.request_form(config, to, use_alphanumeric_sender)?;
        let mut record = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let effective_to = form
            .iter()
            .find(|(key, _)| key == "To")
            .map_or(to, |(_, value)| value);
        record.sends.push(RecordedSend {
            to: effective_to.to_owned(),
            endpoint_path: endpoint_path.to_owned(),
            form,
            message,
        });
        if let Some(error) = record.failures.pop_front() {
            return Err(error);
        }

        let sid = if endpoint_path == "Calls.json" {
            "CA00000000000000000000000000000001"
        } else {
            "SM00000000000000000000000000000001"
        };
        decode_response(
            HttpResponse {
                status: 201,
                headers: Vec::new(),
                body: serde_json::json!({ "sid": sid, "status": "queued" })
                    .to_string()
                    .into_bytes(),
            },
            &[],
        )
    }
}

/// Intercepts PHP's `Twilio::sendMessage()` equivalent until this guard is dropped.
pub struct TwilioFake {
    service: Twilio,
    state: Arc<FakeState>,
}

impl fmt::Debug for TwilioFake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwilioFake").finish_non_exhaustive()
    }
}

impl Drop for TwilioFake {
    fn drop(&mut self) {
        let mut fakes = self.service.fakes.lock().unwrap_or_else(PoisonError::into_inner);
        fakes.retain(|state| !Arc::ptr_eq(state, &self.state));
    }
}

impl TwilioFake {
    /// Returns attempted PHP-style sends in recording order.
    #[must_use]
    pub fn recorded(&self) -> Vec<RecordedSend> {
        self.state
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sends
            .clone()
    }

    /// Queues a failure for the next validated send, e.g. `Error::ResponseTooLarge`.
    ///
    /// Supplied diagnostic text is replaced so failure events cannot expose test data.
    pub fn fail_next_with(&self, error: Error) {
        let error = match error {
            Error::Api {
                status,
                code,
                retry_after,
                ..
            } => Error::Api {
                status,
                code,
                retry_after,
                description: WITHHELD_DESCRIPTION.to_owned(),
            },
            Error::Communication(_) => Error::Communication(WITHHELD_DESCRIPTION.to_owned()),
            Error::Serialization(_) => Error::Serialization(WITHHELD_DESCRIPTION.to_owned()),
            Error::InvalidCredentials(_) => Error::InvalidCredentials(WITHHELD_DESCRIPTION),
            Error::InvalidEndpoint(_) => Error::InvalidEndpoint(WITHHELD_DESCRIPTION),
            Error::InvalidResponse(_) => Error::InvalidResponse(WITHHELD_DESCRIPTION),
            other => other,
        };
        self.state
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .failures
            .push_back(error);
    }

    /// Asserts that a recorded PHP-style send satisfies the predicate.
    #[track_caller]
    pub fn assert_sent(&self, predicate: impl Fn(&RecordedSend) -> bool) {
        assert!(self.recorded().iter().any(predicate), "No matching Twilio send");
    }

    /// Asserts that PHP's send equivalent was called exactly `count` times.
    #[track_caller]
    pub fn assert_sent_count(&self, count: usize) {
        let actual = self
            .state
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sends
            .len();
        assert_eq!(actual, count, "Twilio send count");
    }

    /// Asserts that no PHP-style sends were recorded.
    #[track_caller]
    pub fn assert_nothing_sent(&self) {
        self.assert_sent_count(0);
    }
}

/// Fakes PHP's `Twilio::sendMessage()` equivalent in a Laravel testing application.
///
/// Requires `APP_ENV=testing` and [`crate::TwilioServiceProvider`].
pub async fn fake(app: &Application) -> laravel::Result<TwilioFake> {
    app.boot().await?;
    app.scope(async || {
        if laravel::config().app.env != Environment::Testing {
            return Err(laravel::abort_with(
                500,
                "The Twilio fake requires APP_ENV=testing.",
            ));
        }
        let service = laravel::resolve::<Twilio>().await?;
        Ok(fake_for(&service))
    })
    .await
}

/// Fakes PHP's send equivalent on an explicit service instance.
///
/// While active, this guard intercepts sends for `service`; dropping it restores any previous
/// active fake guard (or the live transport when no outer guard remains).
#[must_use]
pub fn fake_for(service: &Twilio) -> TwilioFake {
    let state = Arc::new(FakeState::default());
    service
        .fakes
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Arc::clone(&state));
    TwilioFake {
        service: service.clone(),
        state,
    }
}
