use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Form;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use tokio::sync::Mutex;
use tokio::task::spawn_blocking;
use tower_sessions::Session;
use tower_sessions::session::Error as SessionError;

use crate::OwnerPassword;
use crate::pages::sign_in_page;
use crate::review_server::{Failure, Review};

const SIGNED_IN: &str = "signed_in";
const TRIES_BEFORE_A_PAUSE: u32 = 5;

#[derive(Debug)]
pub(crate) struct Gate {
    password: OwnerPassword,
    pause: Duration,
    tries: Arc<Mutex<Tries>>,
}

#[derive(Debug, Default)]
struct Tries {
    failed: u32,
    paused_at: Option<Instant>,
}

enum Verdict {
    Welcome,
    Wrong,
    Paused,
}

#[derive(Deserialize)]
pub(crate) struct SignInForm {
    password: String,
}

impl Gate {
    pub(crate) fn new(password: OwnerPassword, pause: Duration) -> Self {
        Self {
            password,
            pause,
            tries: Arc::default(),
        }
    }

    async fn check(&self, typed: String) -> Result<Verdict, Failure> {
        let mut tries = Arc::clone(&self.tries).lock_owned().await;
        let password = self.password.clone();
        let pause = self.pause;
        spawn_blocking(move || tries.judge(&password, &typed, pause))
            .await
            .map_err(|_| Failure::Internal)
    }
}

impl Tries {
    fn judge(&mut self, password: &OwnerPassword, typed: &str, pause: Duration) -> Verdict {
        if self
            .paused_at
            .is_some_and(|start| start.elapsed().checked_sub(pause).is_none())
        {
            return Verdict::Paused;
        }
        self.paused_at = None;
        if password.is(typed) {
            *self = Self::default();
            return Verdict::Welcome;
        }
        self.failed = self.failed.saturating_add(1);
        if self.failed >= TRIES_BEFORE_A_PAUSE {
            *self = Self {
                failed: 0,
                paused_at: Some(Instant::now()),
            };
        }
        Verdict::Wrong
    }
}

pub(crate) async fn require_sign_in(
    session: Session,
    request: Request,
    next: Next,
) -> Result<Response, Failure> {
    let is_signed_in = session.get(SIGNED_IN).await?.unwrap_or(false);
    if is_signed_in {
        session.set_expiry(session.expiry());
        return Ok(next.run(request).await);
    }
    Ok(Redirect::to("/sign-in").into_response())
}

pub(crate) async fn show_sign_in() -> Response {
    sign_in_page(None).into_response()
}

pub(crate) async fn sign_in(
    State(review): State<Review>,
    session: Session,
    Form(form): Form<SignInForm>,
) -> Result<Response, Failure> {
    let refused = |status, reason| (status, sign_in_page(Some(reason))).into_response();
    Ok(match review.gate.check(form.password).await? {
        Verdict::Welcome => {
            session.cycle_id().await?;
            session.insert(SIGNED_IN, true).await?;
            Redirect::to("/").into_response()
        }
        Verdict::Wrong => refused(StatusCode::UNAUTHORIZED, "That is not the password."),
        Verdict::Paused => refused(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many wrong passwords. Wait a minute and try again.",
        ),
    })
}

pub(crate) async fn sign_out(session: Session) -> Result<Redirect, Failure> {
    session.flush().await?;
    Ok(Redirect::to("/sign-in"))
}

impl From<SessionError> for Failure {
    fn from(_: SessionError) -> Self {
        Self::Internal
    }
}
