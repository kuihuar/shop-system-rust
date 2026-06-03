use shop_proto::shop::{
    order::order_service_client::OrderServiceClient, 
    stock::stock_service_client::StockServiceClient, 
    user::user_service_client::UserServiceClient
};

use anyhow::Result;



#[derive(Clone)]
pub struct GrpcClients{
    pub user:UserServiceClient<tonic::transport::Channel>,
    pub stock: StockServiceClient<tonic::transport::Channel>,
    pub order: OrderServiceClient<tonic::transport::Channel>,
}
impl GrpcClients {
    pub async fn connect() -> Result<Self> {
        Ok(Self { 
            user: UserServiceClient::connect("http://127.0.0.1:8881").await?, 
            stock: StockServiceClient::connect("http://127.0.0.1:8882").await?,
            order: OrderServiceClient::connect("http://127.0.0.1:8883").await?,
        })
    }
}


