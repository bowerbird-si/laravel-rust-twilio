use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::{Twilio, TwilioConfig};

/// Registers configuration and the Twilio singleton, like PHP's `TwilioProvider`.
///
/// ```
/// use laravel_rust_twilio::TwilioServiceProvider;
/// let _builder = laravel::Application::configure().with_providers(|providers| {
///     providers.add(TwilioServiceProvider::new());
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct TwilioServiceProvider;

impl TwilioServiceProvider {
    /// Creates the equivalent of PHP's `TwilioProvider`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ServiceProvider for TwilioServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(|app: Container| async move {
            Ok(Twilio::from_config(app.config().section::<TwilioConfig>()))
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        Ok(app
            .resolve::<Twilio>()
            .await?
            .check(app.config().app.env.is_production())?)
    }
}
