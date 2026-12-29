use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::uri::Authority;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

const UNKNOWN_HOST: &str = "Open this page at the address under [server] in the configuration.";

pub(crate) async fn require_known_host(
    State(hosts): State<Arc<[String]>>,
    request: Request,
    next: Next,
) -> Response {
    let asked_for = request
        .headers()
        .get(header::HOST)
        .and_then(|host| Authority::try_from(host.as_bytes()).ok());
    let is_known = asked_for.is_some_and(|asked_for| {
        hosts
            .iter()
            .any(|host| host.eq_ignore_ascii_case(asked_for.host()))
    });
    if is_known {
        return next.run(request).await;
    }
    (StatusCode::MISDIRECTED_REQUEST, UNKNOWN_HOST).into_response()
}
