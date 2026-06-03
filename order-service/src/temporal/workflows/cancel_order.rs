use std::time::Duration;

use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{ActivityOptions, WorkflowContext, WorkflowContextView, WorkflowResult};

use crate::temporal::{
    activities::OrderActivities,
    types::{CancelOrderInput, OrderIdArg, ReserveStockArg, SetProgressArg, UpdateStatusArg},
};

use shared::model::order_status::OrderStatus;

#[workflow]
pub struct CancelOrderWorkflow {
    input: CancelOrderInput,
}
#[workflow_methods]
impl CancelOrderWorkflow {
    #[init]
    fn new(_ctx: &WorkflowContextView, input: CancelOrderInput) -> Self {
        Self { input }
    }
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let order_id = ctx.state(|s| s.input.order_id.clone());

        let ao = ActivityOptions::start_to_close_timeout(Duration::from_secs(30));
        let status = ctx
            .start_activity(
                OrderActivities::get_order_status,
                OrderIdArg {
                    order_id: order_id.clone(),
                },
                ao.clone(),
            )
            .await?;

        let items = ctx
            .start_activity(
                OrderActivities::get_order_items,
                OrderIdArg {
                    order_id: order_id.clone(),
                },
                ao.clone(),
            )
            .await?;
        let reserve_arg = ReserveStockArg {
            order_id: order_id.clone(),
            items,
        };
        match status.as_str() {
            s if s == OrderStatus::StockReserved.as_str() || s == OrderStatus::Paying.as_str() => {
                ctx.start_activity(OrderActivities::release_stock, reserve_arg, ao.clone())
                    .await?;
            }
            s if s ==  OrderStatus::Paid.as_str() => {
                ctx.start_activity(OrderActivities::release_stock, reserve_arg, ao.clone())
                    .await?;
            }
            _ => {}
        }
        ctx.start_activity(
            OrderActivities::update_status,
            UpdateStatusArg {
                order_id: order_id.clone(),
                status: OrderStatus::Cancelled.as_str().to_string(),
            },
            ao.clone(),
        )
        .await?;

        ctx.start_activity(
            OrderActivities::set_progress,
            SetProgressArg {
                order_id,
                progress: "cancelled".into(),
            },
            ao,
        )
        .await?;
        Ok(())
    }
}