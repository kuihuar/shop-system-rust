use std::str::FromStr;

use anyhow::Result;
use shared::config::OrderServiceConfig;
use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions};
use temporalio_sdk_core::Url;

pub async fn connect_temporal(cfg: &OrderServiceConfig) -> Result<Client> {
    let connection = Connection::connect(
        ConnectionOptions::new(Url::from_str(&cfg.temporal_url)?)
            .identity("order-service".to_string())
            .build(),
    )
    .await?;

    Client::new(
        connection,
        ClientOptions::new(&cfg.temporal_namespace).build(),
    )
    .map_err(Into::into)
}
