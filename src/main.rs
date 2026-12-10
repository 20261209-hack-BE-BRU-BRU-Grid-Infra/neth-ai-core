mod api;
mod application;
mod cards;
mod config;
mod domain;
mod infrastructure;
mod labels;
mod signals;

use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};
use config::Config;
use reqwest::{Client, redirect::Policy};
use std::{sync::Arc, time::Duration};

pub struct State {
    config: Config,
    client: Client,
    identity_client: Client,
    inflight: Arc<tokio::sync::Semaphore>,
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status":"ok","service":"neth-ai-core"}))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let address = config.listen;
    let client = Client::builder()
        .user_agent("Neth-Market-Intelligence/0.1")
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(22))
        .build()?;
    let identity_client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(3))
        .build()?;
    let state = Arc::new(State {
        config,
        client,
        identity_client,
        inflight: Arc::new(tokio::sync::Semaphore::new(32)),
    });
    let app = Router::new()
        .route("/v1/analyze", post(api::analyze))
        .route("/v1/signals", get(api::signals))
        .route("/health", get(health))
        .route("/healthz", get(health))
        .layer(DefaultBodyLimit::max(96 * 1024))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
