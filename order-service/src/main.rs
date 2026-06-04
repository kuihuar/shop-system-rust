mod clients;
mod error;
mod repo;
mod service;
mod temporal;

use std::sync::Arc;

use anyhow::Result;
use shared::config::{OrderServiceConfig, load, load_telemetry};
use shared::telemetry::{init, server_interceptor};
use temporalio_sdk::{Worker, WorkerOptions};
use temporalio_sdk_core::{CoreRuntime, RuntimeOptions};

use crate::{
    clients::ExternalClients,
    repo::order_repo::OrderRepo,
    service::order_service::GrpcOrderService,
    temporal::{activities::OrderActivities, client::connect_temporal},
};

use tonic::transport::Server;

use crate::temporal::types::TASK_QUEUE;
use crate::temporal::workflows::{CancelOrderWorkflow, CreateOrderWorkflow};
use shop_proto::shop::order::order_service_server::OrderServiceServer;

#[tokio::main]
async fn main() -> Result<()> {
    let telemetry_cfg = load_telemetry()?;
    let _telemetry = init("order-service", &telemetry_cfg)?;

    let cfg: OrderServiceConfig = load("order_service")?;

    let pool = shared::db::open(&cfg.db_path).await?;
    shared::db::migrate(&pool, include_str!("../migrations/schema.sql")).await?;

    let runtime = CoreRuntime::new_assume_tokio(
        RuntimeOptions::builder()
            .build()
            .map_err(|e| anyhow::anyhow!("failed to build runtime options: {e}"))?,
    )
    .map_err(|e| anyhow::anyhow!("failed to create core runtime: {e}"))?;

    let temporal_client = connect_temporal(&cfg).await?;
    let clients = ExternalClients::connect(&cfg.user_service_url, &cfg.stock_service_url).await?;
    let repo = OrderRepo::new(pool);

    let activities = OrderActivities {
        repo: repo.clone(),
        clients: Arc::new(tokio::sync::Mutex::new(clients.clone())),
    };

    let worker_client = temporal_client.clone();
    let worker_options = WorkerOptions::new(TASK_QUEUE)
        .register_activities(activities)
        .register_workflow::<CreateOrderWorkflow>()
        .register_workflow::<CancelOrderWorkflow>()
        .build();

    let mut worker = Worker::new(&runtime, worker_client, worker_options)
        .map_err(|e| anyhow::anyhow!("failed to create temporal worker: {e}"))?;

    let svc = GrpcOrderService::new(repo, clients, Arc::new(temporal_client));
    let addr = cfg.listen_addr.parse()?;

    tracing::info!(
        listen_addr = %cfg.listen_addr,
        db_path = %cfg.db_path,
        temporal_url = %cfg.temporal_url,
        "order-service listening"
    );

    let grpc = Server::builder()
        .add_service(OrderServiceServer::with_interceptor(svc, server_interceptor))
        .serve(addr);

    tokio::select! {
        result = worker.run() => {
            if let Err(e) = result {
                tracing::error!(error = %e, "temporal worker exited");
            }
        }
        result = grpc => {
            result?;
        }
    }

    Ok(())
}
