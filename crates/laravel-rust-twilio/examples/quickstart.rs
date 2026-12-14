//! Send an SMS through Laravel's Twilio fake without contacting Twilio.

use laravel::{Application, config::Env};
use laravel_rust_twilio::{Twilio, TwilioServiceProvider, TwilioSmsMessage, testing};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "testing")]))
        .with_providers(|providers| {
            providers.add(TwilioServiceProvider::new());
        })
        .try_create()?;
    let fake = testing::fake(&app).await.map_err(|error| error.to_string())?;
    let message = TwilioSmsMessage::create("Order ready").from("+12025550100");
    app.resolve::<Twilio>()
        .await
        .send_message(message, "+12025550101", false)
        .await
        .map_err(|error| error.to_string())?;

    fake.assert_sent_count(1);
    fake.assert_sent(|send| send.to == "+12025550101" && send.endpoint_path == "Messages.json");
    Ok(())
}
