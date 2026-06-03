mod error;
mod repo;
mod service;

use anyhow::Result;
use repo::user_repo::UserRepo;
use service::user_service::GrpcUserService;
use tonic::transport::Server;

use shop_proto::shop::user::user_service_server::UserServiceServer;

#[tokio::main]
async fn main() -> Result<()> {
    let db_path = std::env::var("USER_DB_PATH")
        .unwrap_or_else(|_| "sqlite://data/user.db?mode=rwc".to_string());

    let pool = shared::db::open(&db_path).await?;
    shared::db::migrate(&pool, include_str!("../migrations/schema.sql")).await?;
    let addr = "0.0.0.0:8881".parse()?;
    let repo = UserRepo::new(pool);
    let svc = GrpcUserService::new(repo);

    println!("user-service listening on {} (db={})", addr, db_path);

    Server::builder()
        .add_service(UserServiceServer::new(svc))
        .serve(addr)
        .await?;

    Ok(())
}
