use std::time::Duration;

use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{ActivityOptions, WorkflowContext, WorkflowContextView, WorkflowResult};

use crate::temporal::types::{CreateOrderInput, ProcessPaymentArg, SetWorkflowIdArg, create_order_workflow_id};

use crate::temporal::{
    activities::OrderActivities,
    types::{OrderIdArg, ReserveStockArg, SetProgressArg, UpdateStatusArg},
};
use shared::model::order_status::OrderStatus;

#[workflow]
pub struct CreateOrderWorkflow {
    input: CreateOrderInput,
}
#[workflow_methods]
impl CreateOrderWorkflow {
    #[init]
    fn new(_ctx: &WorkflowContextView, input: CreateOrderInput) -> Self {
        Self { input }
    }
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let input = ctx.state(|s| s.input.clone());
        let order_id = input.order_id.clone();
        let wf_id = create_order_workflow_id(&order_id);
        let ao = ActivityOptions::start_to_close_timeout(Duration::from_secs(30));

        ctx.start_activity(
            OrderActivities::set_workflow_id,
            SetWorkflowIdArg {
                order_id: order_id.clone(),
                workflow_id: wf_id,
            },
            ao.clone(),
        )
        .await?;

        ctx.start_activity(
            OrderActivities::set_progress,
            SetProgressArg {
                order_id: order_id.clone(),
                progress: "validating_user".into(),
            },
            ao.clone(),
        )
        .await?;

        if ctx
            .start_activity(OrderActivities::validate_user, input.user_id, ao.clone())
            .await
            .is_err()
        {
            ctx.start_activity(OrderActivities::mark_failed, OrderIdArg { order_id }, ao)
                .await?;
            return Ok(());
        }
        ctx.start_activity(
            OrderActivities::set_progress,
            SetProgressArg {
                order_id: order_id.clone(),
                progress: "reserving_stock".into(),
            },
            ao.clone(),
        )
        .await?;

        let reserve_arg = ReserveStockArg {
            order_id: order_id.clone(),
            items: input.items.clone(),
        };

        if ctx
            .start_activity(
                OrderActivities::reserve_stock,
                reserve_arg.clone(),
                ao.clone(),
            )
            .await
            .is_err()
        {
            ctx.start_activity(OrderActivities::mark_failed, OrderIdArg { order_id }, ao)
                .await?;
            return Ok(());
        }

        ctx.start_activity(
            OrderActivities::update_status,
            UpdateStatusArg {
                order_id: order_id.clone(),
                status: OrderStatus::StockReserved.as_str().to_string(),
            },
            ao.clone(),
        )
        .await?;

        ctx.start_activity(
            OrderActivities::set_progress,
            SetProgressArg {
                order_id: order_id.clone(),
                progress: "stock_reserved".into(),
            },
            ao.clone(),
        )
        .await?;

        ctx.start_activity(
            OrderActivities::update_status,
            UpdateStatusArg {
                order_id: order_id.clone(),
                status: OrderStatus::Paying.as_str().to_string(),
            },
            ao.clone(),
        )
        .await?;
        ctx.start_activity(
            OrderActivities::set_progress,
            SetProgressArg {
                order_id: order_id.clone(),
                progress: "paying".into(),
            },
            ao.clone(),
        )
        .await?;

        if ctx.start_activity(OrderActivities::process_payment, ProcessPaymentArg{
            order_id: order_id.clone(),
            simulate_fail: input.simulate_pay_fail,
        }, ao.clone()).await.is_err() {

            let _ = ctx.start_activity(OrderActivities::release_stock, reserve_arg, ao.clone()).await;
            ctx.start_activity(OrderActivities::mark_failed, OrderIdArg { order_id }, ao)
                .await?;
            return Ok(());
        }

        ctx.start_activity(OrderActivities::update_status, UpdateStatusArg{order_id:order_id.clone(), status: OrderStatus::Paid.as_str().to_string()}, ao.clone())
        .await?;

        ctx.start_activity(
            OrderActivities::set_progress,
            SetProgressArg {
                order_id: order_id.clone(),
                progress: "paid".into(),
            },
            ao,
        ).await?;
        Ok(())
    }
}
