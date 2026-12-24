//! The account an evaluation signs in with.

use axum::extract::FromRef;
use serde_json::json;

use super::service::{AuthService, Device, Registration};
use crate::modules::identity::NewAccount;
use crate::state::AppState;

/// Creates the demo account when it was turned on. It never stops the start of the
/// server: on the second start the account is already there.
pub async fn seed_demo_account(app: &AppState) {
    let Some(demo) = &app.config.demo_account else { return };
    app.logger.warn(
        "demo account enabled",
        json!({
            "email": demo.email,
            "risk": "This is a real account with the usual permissions. Anyone who can reach the panel can \
                sign in as it, create an organization, and publish artifacts. Do not leave it on for a \
                deployment you would mind a stranger publishing into.",
        }),
    );
    let registration = Registration {
        account: NewAccount { handle: demo.handle.clone(), display_name: "Demo".to_owned(), email: demo.email.clone() },
        password: demo.password.clone(),
    };
    let device = Device { label: Some("seed".to_owned()), ..Device::default() };
    match AuthService::from_ref(app).register(registration, device).await {
        Ok(_) => app.logger.info("demo account created", json!({ "handle": demo.handle })),
        Err(error) => app.logger.info(
            "demo account not created; assuming it already exists",
            json!({ "handle": demo.handle, "reason": error.to_string() }),
        ),
    }
}
