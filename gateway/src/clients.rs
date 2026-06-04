use shop_proto::shop::{
    order::order_service_client::OrderServiceClient,
    stock::stock_service_client::StockServiceClient,
    user::user_service_client::UserServiceClient,
};

use anyhow::Result;
use shared::config::GatewayConfig;
use shared::telemetry::client_interceptor;

type InterceptedChannel = tonic::service::interceptor::InterceptedService<
    tonic::transport::Channel,
    fn(tonic::Request<()>) -> Result<tonic::Request<()>, tonic::Status>,
>;

#[derive(Clone)]
pub struct GrpcClients {
    pub user: UserServiceClient<InterceptedChannel>,
    pub stock: StockServiceClient<InterceptedChannel>,
    pub order: OrderServiceClient<InterceptedChannel>,
}

impl GrpcClients {
    pub async fn connect(cfg: &GatewayConfig) -> Result<Self> {
        let user_channel = tonic::transport::Channel::from_shared(cfg.user_service_url.clone())?
            .connect()
            .await?;
        let stock_channel = tonic::transport::Channel::from_shared(cfg.stock_service_url.clone())?
            .connect()
            .await?;
        let order_channel = tonic::transport::Channel::from_shared(cfg.order_service_url.clone())?
            .connect()
            .await?;

        Ok(Self {
            user: UserServiceClient::with_interceptor(user_channel, client_interceptor),
            stock: StockServiceClient::with_interceptor(stock_channel, client_interceptor),
            order: OrderServiceClient::with_interceptor(order_channel, client_interceptor),
        })
    }
}
