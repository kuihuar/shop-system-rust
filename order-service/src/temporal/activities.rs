use crate::clients::ExternalClients;
use crate::error::AppError;
use crate::repo::order_repo::{OrderItemRecord, OrderRepo};
use crate::temporal::types::{
    OrderIdArg, OrderItemInput, ProcessPaymentArg, ReserveStockArg, SetProgressArg,
    SetWorkflowIdArg, UpdateStatusArg,
};
use shared::model::order_status::OrderStatus;
use std::sync::Arc;
use std::time::Duration;
use temporalio_common::error::ApplicationFailure;
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct OrderActivities {
    pub repo: OrderRepo,
    pub clients: Arc<Mutex<ExternalClients>>,
}

#[activities]
impl OrderActivities {
    #[activity]
    pub async fn get_order_status(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: OrderIdArg,
    ) -> Result<String, ActivityError> {
        let o = self.repo.get(&arg.order_id).await.map_err(Self::map_error)?;
        Ok(o.status)
    }

    #[activity]
    pub async fn get_order_items(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: OrderIdArg,
    ) -> Result<Vec<OrderItemInput>, ActivityError> {
        let o = self.repo.get(&arg.order_id).await.map_err(Self::map_error)?;
        Ok(o
            .items
            .into_iter()
            .map(|it| OrderItemInput {
                sku_id: it.sku_id,
                qty: it.qty,
                price: it.price,
            })
            .collect())
    }

    #[activity]
    pub async fn set_workflow_id(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: SetWorkflowIdArg,
    ) -> Result<(), ActivityError> {
        self.repo
            .set_workflow_id(&arg.order_id, &arg.workflow_id)
            .await
            .map_err(Self::map_error)
    }

    #[activity]
    pub async fn set_progress(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: SetProgressArg,
    ) -> Result<(), ActivityError> {
        self.repo
            .set_progress(&arg.order_id, &arg.progress)
            .await
            .map_err(Self::map_error)
    }

    #[activity]
    pub async fn update_status(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: UpdateStatusArg,
    ) -> Result<(), ActivityError> {
        self.repo
            .update_status(&arg.order_id, &arg.status)
            .await
            .map_err(Self::map_error)
    }

    #[activity]
    pub async fn mark_failed(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: OrderIdArg,
    ) -> Result<(), ActivityError> {
        self.repo
            .update_status(&arg.order_id, OrderStatus::Failed.as_str())
            .await
            .map_err(Self::map_error)?;

        self.repo
            .set_progress(&arg.order_id, "failed")
            .await
            .map_err(Self::map_error)
    }

    #[activity]
    #[tracing::instrument(skip(self, _ctx), fields(user_id))]
    pub async fn validate_user(
        self: Arc<Self>,
        _ctx: ActivityContext,
        user_id: i64,
    ) -> Result<(), ActivityError> {
        self.clients
            .lock()
            .await
            .validate_user(user_id)
            .await
            .map_err(Self::map_error)
    }

    #[activity]
    #[tracing::instrument(skip(self, _ctx), fields(order_id = %arg.order_id))]
    pub async fn reserve_stock(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: ReserveStockArg,
    ) -> Result<(), ActivityError> {
        let items: Vec<OrderItemRecord> = arg
            .items
            .into_iter()
            .map(|it| OrderItemRecord {
                sku_id: it.sku_id,
                qty: it.qty,
                price: it.price,
            })
            .collect();

        self.clients
            .lock()
            .await
            .reserve_stock(&arg.order_id, &items)
            .await
            .map_err(Self::map_error)
    }

    #[activity]
    pub async fn release_stock(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: ReserveStockArg,
    ) -> Result<(), ActivityError> {
        let items: Vec<OrderItemRecord> = arg
            .items
            .into_iter()
            .map(|it| OrderItemRecord {
                sku_id: it.sku_id,
                qty: it.qty,
                price: it.price,
            })
            .collect();

        self.clients
            .lock()
            .await
            .release_stock(&arg.order_id, &items)
            .await
            .map_err(Self::map_error)
    }

    #[activity]
    #[tracing::instrument(skip(self, _ctx), fields(order_id = %arg.order_id))]
    pub async fn process_payment(
        self: Arc<Self>,
        _ctx: ActivityContext,
        arg: ProcessPaymentArg,
    ) -> Result<(), ActivityError> {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if arg.simulate_fail {
            return Err(ApplicationFailure::non_retryable(anyhow::anyhow!("payment failed")).into());
        }
        Ok(())
    }
}

impl OrderActivities {
    fn map_error(e: AppError) -> ActivityError {
        let (code, msg) = e.to_code_msg();
        ApplicationFailure::non_retryable(anyhow::anyhow!("code={code}, msg={msg}")).into()
    }
}
