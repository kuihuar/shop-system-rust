// use crate::{
//     clients::ExternalClients,
//     repo::order_repo::{OrderItemRecord, OrderRepo},
// };
// use shared::model::order_status::OrderStatus;
// use tokio::time::{Duration, sleep};

// pub async fn run_create_order(
//     repo: OrderRepo,
//     mut clients: ExternalClients,
//     order_id: String,
//     user_id: i64,
//     items: Vec<OrderItemRecord>,
//     simulate_pay_fail: bool,
// ) {
//     let wf_id = format!("create-order-{order_id}");
//     let _ = repo.set_workflow_id(&order_id, &wf_id);
//     let _ = repo.set_progress(&order_id, "validating_user");

//     if clients.validate_user(user_id).await.is_err() {
//         let _ = repo.update_status(&order_id, OrderStatus::Failed.as_str());
//         let _ = repo.set_progress(&order_id, "failed");
//         return;
//     }

//     let _ = repo.set_progress(&order_id, "reserving_stock");
//     if clients.reserve_stock(&order_id, &items).await.is_err() {
//         let _ = repo.update_status(&order_id, OrderStatus::Failed.as_str());
//         let _ = repo.set_progress(&order_id, "failed");
//         return;
//     }
//     let _ = repo.update_status(&order_id, OrderStatus::StockReserved.as_str());
//     let _ = repo.set_progress(&order_id, "stock_reserved");

//     let _ = repo.update_status(&order_id, OrderStatus::Paying.as_str());
//     let _ = repo.set_progress(&order_id, "paying");

//     sleep(Duration::from_secs(2)).await;
//     if simulate_pay_fail {
//         let _ = clients.release_stock(&order_id, &items).await;
//         let _ = repo.update_status(&order_id, OrderStatus::Failed.as_str());
//         let _ = repo.set_progress(&order_id, "failed");
//         return;
//     }
//     let _ = repo.update_status(&order_id, OrderStatus::Paid.as_str());
//     let _ = repo.set_progress(&order_id, "paid");
// }
// pub async fn run_cancel_order(
//     repo: OrderRepo,
//     mut clients: ExternalClients,
//     order_id: String,
//     items: Vec<OrderItemRecord>,
// ) {
//     let _ = clients.release_stock(&order_id, &items).await;
//     let _ = repo.update_status(&order_id, OrderStatus::Cancelled.as_str());
//     let _ = repo.set_progress(&order_id, "cancelled");
// }
