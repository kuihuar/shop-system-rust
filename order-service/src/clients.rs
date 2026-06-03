use anyhow::Result;

use shop_proto::shop::stock::{
    ReleaseStockReq, ReserveStockReq, stock_service_client::StockServiceClient,
};
use shop_proto::shop::user::{GetUserReq, user_service_client::UserServiceClient};

use crate::error::AppError;
use crate::repo::order_repo::OrderItemRecord;

#[derive(Clone)]
pub struct ExternalClients {
    user: UserServiceClient<tonic::transport::Channel>,
    stock: StockServiceClient<tonic::transport::Channel>,
}

impl ExternalClients {
    pub async fn connect() -> Result<Self> {
        let user = UserServiceClient::connect("http://127.0.0.1:8881").await?;
        let stock = StockServiceClient::connect("http://127.0.0.1:8882").await?;
        Ok(Self { user, stock })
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
