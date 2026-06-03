use serde::{Deserialize, Serialize};
pub const TASK_QUEUE: &str = "shop-order";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderItemInput {
    pub sku_id: String,
    pub qty: i32,
    pub price: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateOrderInput {
    pub order_id: String,
    pub user_id: i64,
    pub items: Vec<OrderItemInput>,
    pub simulate_pay_fail: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CancelOrderInput {
    pub order_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderIdArg {
    pub order_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetWorkflowIdArg {
    pub order_id: String,
    pub workflow_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetProgressArg {
    pub order_id: String,
    pub progress: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateStatusArg {
    pub order_id: String,
    pub status: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReserveStockArg {
    pub order_id: String,
    pub items: Vec<OrderItemInput>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessPaymentArg {
    pub order_id: String,
    pub simulate_fail: bool,
}


pub fn create_order_workflow_id(order_id: &str) -> String {
    format!("create-order-{order_id}")
}
pub fn cancel_order_workflow_id(order_id: &str) -> String {
    format!("cancel-order-{order_id}")
}