use anyhow::Result;

use shop_proto::shop::stock::{
    ReleaseStockReq, ReserveStockReq, stock_service_client::StockServiceClient,
};
use shop_proto::shop::user::{GetUserReq, user_service_client::UserServiceClient};
use shared::telemetry::client_interceptor;

use crate::error::AppError;
use crate::repo::order_repo::OrderItemRecord;

type InterceptedChannel = tonic::service::interceptor::InterceptedService<
    tonic::transport::Channel,
    fn(tonic::Request<()>) -> Result<tonic::Request<()>, tonic::Status>,
>;

#[derive(Clone)]
pub struct ExternalClients {
    user: UserServiceClient<InterceptedChannel>,
    stock: StockServiceClient<InterceptedChannel>,
}

impl ExternalClients {
    pub async fn connect(user_service_url: &str, stock_service_url: &str) -> Result<Self> {
        let user_channel = tonic::transport::Channel::from_shared(user_service_url.to_string())?
            .connect()
            .await?;
        let stock_channel = tonic::transport::Channel::from_shared(stock_service_url.to_string())?
            .connect()
            .await?;

        Ok(Self {
            user: UserServiceClient::with_interceptor(user_channel, client_interceptor),
            stock: StockServiceClient::with_interceptor(stock_channel, client_interceptor),
        })
    }

    pub async fn validate_user(&mut self, user_id: i64) -> Result<(), AppError> {
        let resp = self
            .user
            .get_user(GetUserReq { user_id })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?
            .into_inner();
        if let Some(base) = resp.base {
            if base.code != 0 {
                if base.code == shared::errno::ERR_NOT_FOUND {
                    return Err(AppError::NotFound);
                }
            }
        }
        if resp.user.is_none() {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub async fn reserve_stock(
        &mut self,
        order_id: &str,
        items: &[OrderItemRecord],
    ) -> Result<(), AppError> {
        for it in items {
            let resp = self
                .stock
                .reserve_stock(ReserveStockReq {
                    sku_id: it.sku_id.clone(),
                    qty: it.qty,
                    order_id: order_id.to_string(),
                })
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?
                .into_inner();

            if let Some(base) = resp.base {
                if base.code != 0 {
                    if base.code == shared::errno::ERR_INSUFFICIENT {
                        return Err(AppError::Insufficient);
                    }
                    return Err(AppError::Internal(base.message));
                }
            }
        }
        Ok(())
    }

    pub async fn release_stock(
        &mut self,
        order_id: &str,
        items: &[OrderItemRecord],
    ) -> Result<(), AppError> {
        for it in items {
            let resp = self
                .stock
                .release_stock(ReleaseStockReq {
                    sku_id: it.sku_id.clone(),
                    qty: it.qty,
                    order_id: order_id.to_string(),
                })
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?
                .into_inner();
            if let Some(base) = resp.base {
                if base.code != 0 {
                    return Err(AppError::Internal(base.message));
                }
            }
        }
        Ok(())
    }
}
