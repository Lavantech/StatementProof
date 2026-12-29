use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use statementproof_application::StoreProblem;
use statementproof_local_processor::{
    HomeAddress, LocalProcessor, LocalWorkspace, ProcessingProblem, known_hosts,
};
use tokio::task::spawn_blocking;
use tower_http::csrf::CsrfLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_sessions::cookie::SameSite;
use tower_sessions::cookie::time;
use tower_sessions::{Expiry, SessionManagerLayer};

use crate::OwnerPassword;
use crate::known_hosts::require_known_host;
use crate::open_sessions::OpenSessions;
use crate::pages::{failure_page, home_page};
use crate::sign_in::{Gate, require_sign_in, show_sign_in, sign_in, sign_out};
use crate::statement_routes::{
    answer_again, process_again, read_again, save_categories, save_decision, show_item,
    show_statement,
};

const STYLE: &str = include_str!("style.css");
const SESSION_COOKIE: &str = "statementproof_review";
const HEADERS: [(HeaderName, HeaderValue); 5] = [
    (
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; style-src 'self'; form-action 'self'; \
            frame-ancestors 'none'; base-uri 'none'",
        ),
    ),
    (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
    (
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    ),
    (
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    ),
    (header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
];

#[derive(Debug, Clone)]
pub struct ReviewOptions {
    pub address: Option<HomeAddress>,
    pub signed_in_for: Duration,
    pub pause_after_wrong_passwords: Duration,
}

#[derive(Debug, Clone)]
pub(crate) struct Review {
    pub(crate) processor: Arc<LocalProcessor>,
    pub(crate) gate: Arc<Gate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    NotFound,
    Outdated,
    TooManyFiles,
    State,
    Internal,
}

impl Default for ReviewOptions {
    fn default() -> Self {
        Self {
            address: None,
            signed_in_for: Duration::from_mins(15),
            pause_after_wrong_passwords: Duration::from_mins(1),
        }
    }
}

pub fn review_router(
    processor: Arc<LocalProcessor>,
    password: OwnerPassword,
    options: ReviewOptions,
) -> Router {
    let hosts: Arc<[String]> = known_hosts(options.address.as_ref()).into();
    let review = Review {
        processor,
        gate: Arc::new(Gate::new(password, options.pause_after_wrong_passwords)),
    };
    let signed_in_for =
        time::Duration::try_from(options.signed_in_for).unwrap_or(time::Duration::ZERO);
    let sessions = SessionManagerLayer::new(OpenSessions::default())
        .with_name(SESSION_COOKIE)
        .with_same_site(SameSite::Strict)
        .with_secure(options.address.is_some())
        .with_expiry(Expiry::OnInactivity(signed_in_for));
    let owner_only = Router::new()
        .route("/", get(show_home))
        .route("/sign-out", post(sign_out))
        .route("/workspaces/{workspace}/process", post(process_again))
        .route(
            "/workspaces/{workspace}/items/{sources}",
            get(show_item).post(save_decision),
        )
        .route(
            "/workspaces/{workspace}/items/{sources}/read-again",
            post(read_again),
        )
        .route(
            "/workspaces/{workspace}/items/{sources}/answer-again",
            post(answer_again),
        )
        .route(
            "/workspaces/{workspace}/statements/{number}",
            get(show_statement).post(save_categories),
        )
        .route_layer(from_fn(require_sign_in));
    let router = owner_only
        .route("/sign-in", get(show_sign_in).post(sign_in))
        .route("/style.css", get(show_style))
        .with_state(review)
        .layer(sessions)
        .layer(CsrfLayer::new())
        .layer(from_fn_with_state(hosts, require_known_host));
    HEADERS.into_iter().fold(router, |router, (name, value)| {
        router.layer(SetResponseHeaderLayer::overriding(name, value))
    })
}

async fn show_home(State(review): State<Review>) -> Result<Response, Failure> {
    let processor = Arc::clone(&review.processor);
    let page = run_blocking(move || Ok(home_page(&processor))).await?;
    Ok(page.into_response())
}

async fn show_style() -> Response {
    ([(header::CONTENT_TYPE, "text/css")], STYLE).into_response()
}

impl Review {
    pub(crate) async fn in_workspace<T: Send + 'static>(
        &self,
        name: String,
        work: impl FnOnce(&str, &LocalWorkspace) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        let processor = Arc::clone(&self.processor);
        run_blocking(move || {
            let workspace = processor.workspaces().get(&name).ok_or(Failure::NotFound)?;
            work(&name, workspace)
        })
        .await
    }
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    spawn_blocking(work).await.map_err(|_| Failure::Internal)?
}

impl From<StoreProblem> for Failure {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::ChangedMeanwhile => Self::Outdated,
            StoreProblem::Unavailable | StoreProblem::Damaged => Self::State,
        }
    }
}

impl From<ProcessingProblem> for Failure {
    fn from(problem: ProcessingProblem) -> Self {
        match problem {
            ProcessingProblem::TooManyFiles => Self::TooManyFiles,
            ProcessingProblem::Store(problem) => problem.into(),
        }
    }
}

impl Failure {
    pub(crate) fn describe(&self) -> (StatusCode, &'static str) {
        match self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "This page does not exist any more. The files may have changed.",
            ),
            Self::Outdated => (
                StatusCode::CONFLICT,
                "Something changed since you opened the page, so nothing was saved. \
                Look at the current version and decide again.",
            ),
            Self::TooManyFiles => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "The statement folders hold more than 10,000 files and folders.",
            ),
            Self::State => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "The database of this workspace cannot be used.",
            ),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Something went wrong in StatementProof.",
            ),
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, reason) = self.describe();
        (status, failure_page(reason)).into_response()
    }
}
