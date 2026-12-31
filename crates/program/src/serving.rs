use std::future::pending;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use statementproof_local_processor::HomeAddress;
use statementproof_mcp_server::{
    ASSISTANT_PATH, AssistantKey, ServerStopped, assistant_router, serve_assistant,
};
use tokio::net::TcpListener;
use tokio::signal::ctrl_c;
use tokio::signal::unix::{SignalKind, signal};

use crate::settings::{describe, open_processor, read_configuration, server_settings};

pub(crate) async fn serve_mcp(config: Option<&Path>) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let processor = open_processor(&configuration)?;
    let settings = configuration.assistant;
    serve_assistant(processor, settings, tokio::io::stdin(), tokio::io::stdout())
        .await
        .map_err(|ServerStopped| "the connection to the assistant failed".to_owned())
}

pub(crate) async fn serve_home(config: Option<&Path>) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let server = server_settings(&configuration)?;
    let key = AssistantKey::read(&server.assistant_key_file).map_err(describe)?;
    let router = assistant_router(
        Arc::new(open_processor(&configuration)?),
        configuration.assistant,
        key,
        server.address.as_ref(),
    );
    let listener = listen(server.listen).await?;
    let port = listener.local_addr().map_err(describe)?.port();
    let url = server
        .address
        .as_ref()
        .map_or_else(|| format!("http://localhost:{port}"), HomeAddress::url);
    eprintln!("statementproof: an assistant can connect to {url}{ASSISTANT_PATH}");
    serve(listener, router).await
}

async fn listen(address: SocketAddr) -> Result<TcpListener, String> {
    TcpListener::bind(address).await.map_err(|_| {
        let port = address.port();
        format!("port {port} is in use. Set another one under [server]")
    })
}

async fn serve(listener: TcpListener, router: Router) -> Result<(), String> {
    axum::serve(listener, router)
        .with_graceful_shutdown(stopped())
        .await
        .map_err(describe)
}

async fn stopped() {
    let Ok(mut terminated) = signal(SignalKind::terminate()) else {
        return pending().await;
    };
    tokio::select! {
        _ = ctrl_c() => {}
        _ = terminated.recv() => {}
    }
}
