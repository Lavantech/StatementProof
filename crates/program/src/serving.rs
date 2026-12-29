use std::future::pending;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use statementproof_local_processor::HomeAddress;
use statementproof_mcp_server::{
    ASSISTANT_PATH, AssistantKey, ServerStopped, assistant_router, serve_assistant,
};
use statementproof_review_server::{OwnerPassword, ReviewOptions, review_router};
use tokio::net::TcpListener;
use tokio::signal::ctrl_c;
use tokio::signal::unix::{SignalKind, signal};

use crate::settings::{
    describe, open_processor, read_configuration, review_settings, server_settings,
};

pub(crate) async fn serve_mcp(config: &Path) -> Result<(), String> {
    let processor = open_processor(&read_configuration(config)?)?;
    serve_assistant(processor, tokio::io::stdin(), tokio::io::stdout())
        .await
        .map_err(|ServerStopped| "the connection to the assistant failed".to_owned())
}

pub(crate) async fn serve_review(config: &Path) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let review = review_settings(&configuration)?;
    let password = OwnerPassword::read(&review.password_file).map_err(describe)?;
    let processor = Arc::new(open_processor(&configuration)?);
    let router = review_router(processor, password, ReviewOptions::default());
    let listener = listen((Ipv4Addr::LOCALHOST, review.port).into(), "[review]").await?;
    let address = listener.local_addr().map_err(describe)?;
    eprintln!("statementproof: the review page is open at http://{address}. Press Ctrl+C to stop.");
    serve(listener, router).await
}

pub(crate) async fn serve_home(config: &Path) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let server = server_settings(&configuration)?;
    let review = review_settings(&configuration)?;
    let password = OwnerPassword::read(&review.password_file).map_err(describe)?;
    let key = AssistantKey::read(&server.assistant_key_file).map_err(describe)?;
    let processor = Arc::new(open_processor(&configuration)?);
    let options = ReviewOptions {
        address: server.address.clone(),
        ..ReviewOptions::default()
    };
    let router = review_router(Arc::clone(&processor), password, options).merge(assistant_router(
        processor,
        key,
        server.address.as_ref(),
    ));
    let listener = listen(server.listen, "[server]").await?;
    let port = listener.local_addr().map_err(describe)?.port();
    let url = server
        .address
        .as_ref()
        .map_or_else(|| format!("http://localhost:{port}"), HomeAddress::url);
    eprintln!(
        "statementproof: the review page is open at {url} and an assistant can connect to \
        {url}{ASSISTANT_PATH}."
    );
    serve(listener, router).await
}

async fn listen(address: SocketAddr, table: &str) -> Result<TcpListener, String> {
    TcpListener::bind(address).await.map_err(|_| {
        let port = address.port();
        format!("port {port} is in use. Set another one under {table}")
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
