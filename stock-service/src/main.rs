mod error;
mod repo;
mod service;

use anyhow::Result;
use repo::stock_repo::StockRepo;
use service::stock_service::GrpcStockService;
use shared::config::{StockServiceConfig, load, load_telemetry};
use shared::telemetry::{init, server_interceptor};
use tonic::transport::Server;

use shop_proto::shop::stock::stock_service_server::StockServiceServer;

#[tokio::main]
async fn main() -> Result<()> {
    let telemetry_cfg = load_telemetry()?;
    let _telemetry = init("stock-service", &telemetry_cfg)?;

    let cfg: StockServiceConfig = load("stock_service")?;

    let pool = shared::db::open(&cfg.db_path).await?;
    shared::db::migrate(&pool, include_str!("../migrations/schema.sql")).await?;

    let addr = cfg.listen_addr.parse()?;
    let repo = StockRepo::new(pool);
    let svc = GrpcStockService::new(repo);

    tracing::info!(
        listen_addr = %cfg.listen_addr,
        db_path = %cfg.db_path,
        "stock-service listening"
    );

    Server::builder()
        .add_service(StockServiceServer::with_interceptor(svc, server_interceptor))
        .serve(addr)
        .await?;

    Ok(())
}
