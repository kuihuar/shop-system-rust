mod error;
mod repo;
mod service;

use anyhow::Result;
use repo::user_repo::UserRepo;
use service::user_service::GrpcUserService;
use shared::config::{UserServiceConfig, load, load_telemetry};
use shared::telemetry::{init, server_interceptor};
use tonic::transport::Server;

use shop_proto::shop::user::user_service_server::UserServiceServer;

#[tokio::main]
async fn main() -> Result<()> {
    let telemetry_cfg = load_telemetry()?;
    let _telemetry = init("user-service", &telemetry_cfg)?;

    let cfg: UserServiceConfig = load("user_service")?;

    let pool = shared::db::open(&cfg.db_path).await?;
    shared::db::migrate(&pool, include_str!("../migrations/schema.sql")).await?;

    let addr = cfg.listen_addr.parse()?;
    let repo = UserRepo::new(pool);
    let svc = GrpcUserService::new(repo);

    tracing::info!(
        listen_addr = %cfg.listen_addr,
        db_path = %cfg.db_path,
        "user-service listening"
    );

    Server::builder()
        .add_service(UserServiceServer::with_interceptor(svc, server_interceptor))
        .serve(addr)
        .await?;

    Ok(())
}
