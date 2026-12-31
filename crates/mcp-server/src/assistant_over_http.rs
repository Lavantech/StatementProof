use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::{StreamableHttpServerConfig, StreamableHttpService};
use statementproof_local_processor::{AssistantSettings, HomeAddress, LocalProcessor, known_hosts};

use crate::AssistantKey;
use crate::mcp_server::McpServer;

const LONGEST_SILENCE: Duration = Duration::from_hours(24);

pub const ASSISTANT_PATH: &str = "/mcp";

pub fn assistant_router(
    processor: Arc<LocalProcessor>,
    settings: AssistantSettings,
    key: AssistantKey,
    address: Option<&HomeAddress>,
) -> Router {
    let configuration = StreamableHttpServerConfig::default()
        .with_json_response(true)
        .with_allowed_hosts(known_hosts(address))
        .enforce_origin_validation();
    let server = McpServer::new(processor, settings);
    let mut sessions = LocalSessionManager::default();
    sessions.session_config.keep_alive = Some(LONGEST_SILENCE);
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(sessions),
        configuration,
    );
    Router::new()
        .route_service(ASSISTANT_PATH, service)
        .route_layer(from_fn_with_state(Arc::new(key), require_key))
}

async fn require_key(
    State(key): State<Arc<AssistantKey>>,
    request: Request,
    next: Next,
) -> Response {
    if key_in(request.headers()).is_some_and(|given| key.is(given)) {
        return next.run(request).await;
    }
    let how = [(header::WWW_AUTHENTICATE, "Bearer")];
    (StatusCode::UNAUTHORIZED, how).into_response()
}

fn key_in(headers: &HeaderMap) -> Option<&str> {
    let (scheme, key) = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(key)
}
