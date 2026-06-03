use axum::{
    Router,
    routing::{get, post},
};
use tower_http::cors::{Any, Cors, CorsLayer};

use crate::{clients::GrpcClients, handler::{AppState, cancel_order, create_order, get_order, get_stock, list_orders, login, register}};

mod handler;
mod response;
mod clients;

// fn main() {
//     println!("Hello, world!");
// }




#[tokio::main]
async fn main()->anyhow::Result<()> {
    let clients = GrpcClients::connect().await?;

    let state = AppState{clients};

    let cors = CorsLayer::new()
    .allow_origin(Any).allow_methods(Any).allow_headers(Any);

    let app = Router::new()
       .route("/api/v1/users/register", post(register))
       .route("/api/v1/user/login",post(login) )
       .route("/api/v1/stock/{sku_id}", get(get_stock))
        .route("/api/v1/orders", post(create_order).get(list_orders))
        .route("/api/v1/orders/{id}", get(get_order))
        .route("/api/v1/orders/{id}/cancel", post(cancel_order))
       .layer(cors).with_state(state);
    let addr = "0.0.0.0:8080";

    println!("gateway listening on {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}