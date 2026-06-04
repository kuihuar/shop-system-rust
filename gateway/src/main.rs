use axum::{
    Router,
    routing::{get, post},
};
use shared::config::{GatewayConfig, load, load_telemetry};
use shared::telemetry::{init, metrics};
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};

use crate::{
    clients::GrpcClients,
    handler::{
        AppState, cancel_order, create_order, get_order, get_stock, list_orders, login, register,
    },
};

mod clients;
mod handler;
mod response;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let telemetry_cfg = load_telemetry()?;
    let _telemetry = init("gateway", &telemetry_cfg)?;

    let cfg: GatewayConfig = load("gateway")?;
    let clients = GrpcClients::connect(&cfg).await?;
    let state = AppState { clients };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let trace_layer = TraceLayer::new_for_http()
        .make_span_with(|request: &axum::http::Request<_>| {
            tracing::info_span!(
                "http.request",
                http.method = %request.method(),
                http.route = %request.uri().path(),
                otel.kind = "server"
            )
        })
        .on_response(
            |response: &axum::http::Response<_>,
             latency: std::time::Duration,
             _span: &tracing::Span| {
                // method/path are not available in on_response; metrics recorded in handlers if needed
                metrics::record_http_request("HTTP", "gateway", response.status().as_u16(), latency);
            },
        );

    let app = Router::new()
        .route("/api/v1/users/register", post(register))
        .route("/api/v1/user/login", post(login))
        .route("/api/v1/stock/{sku_id}", get(get_stock))
        .route("/api/v1/orders", post(create_order).get(list_orders))
        .route("/api/v1/orders/{id}", get(get_order))
        .route("/api/v1/orders/{id}/cancel", post(cancel_order))
        .layer(trace_layer)
        .layer(cors)
        .with_state(state);

    tracing::info!(listen_addr = %cfg.listen_addr, "gateway listening");

    let listener = tokio::net::TcpListener::bind(&cfg.listen_addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
