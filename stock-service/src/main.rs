mod error;
mod repo;
mod service;

use anyhow::Result;
use repo::stock_repo::StockRepo;
use service::stock_service::GrpcStockService;

use tonic::transport::Server;

use shop_proto::shop::stock::stock_service_server::StockServiceServer;

#[tokio::main]
async fn main() -> Result<()> {
    let db_path = std::env::var("STOCK_DB_PATH")
        .unwrap_or_else(|_| "sqlite://data/stock.db?mode=rwc".to_string());

    let pool = shared::db::open(&db_path).await?;
    shared::db::migrate(&pool, include_str!("../migrations/schema.sql")).await?;

    let addr = "0.0.0.0:8882".parse()?;
    let repo = StockRepo::new(pool);
    let svc = GrpcStockService::new(repo);

    println!("stock-service listening on {} (db={})", addr, db_path);

    Server::builder()
        .add_service(StockServiceServer::new(svc))
        .serve(addr)
        .await?;

    Ok(())
}
