use std::str::FromStr;

use anyhow::Result;
use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions};
use temporalio_sdk_core::Url;

pub async fn connect_temporal() -> Result<Client> {
    let connection = Connection::connect(
        ConnectionOptions::new(Url::from_str("http://127.0.0.1:7233")?)
            .identity("order-service".to_string())
            .build(),
    )
    .await?;

    Client::new(connection, ClientOptions::new("default").build()).map_err(Into::into)
}
