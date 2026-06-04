use shop_proto::shop::base::BaseResp;
use shop_proto::shop::order::{
    CancelOrderReq, CancelOrderResp, CreateOrderReq, CreateOrderResp, GetOrderReq, GetOrderResp,
    ListOrdersReq, ListOrdersResp, Order, OrderItem, order_service_server::OrderService,
};
use tonic::{Request, Response, Status};
use uuid::Uuid;

use shared::model::order_status::OrderStatus;

use crate::clients::ExternalClients;
use crate::error::AppError;
use crate::repo::order_repo::{OrderItemRecord, OrderRecord, OrderRepo};

// use crate::workflow::{run_cancel_order, run_create_order};
use crate::temporal::workflows::{CancelOrderWorkflow, CreateOrderWorkflow};
use std::sync::Arc;
use temporalio_client::{Client, WorkflowStartOptions};

use crate::temporal::types::{CancelOrderInput, CreateOrderInput, OrderItemInput, TASK_QUEUE, cancel_order_workflow_id, create_order_workflow_id};

#[derive(Clone)]
pub struct GrpcOrderService {
    repo: OrderRepo,
    clients: ExternalClients,
    temporal_client: Arc<Client>,
}

impl GrpcOrderService {
    pub fn new(repo: OrderRepo, clients: ExternalClients, temporal_client: Arc<Client>) -> Self {
        Self {
            repo,
            clients,
            temporal_client,
        }
    }
}

#[tonic::async_trait]
impl OrderService for GrpcOrderService {
    async fn create_order(
        &self,
        request: Request<CreateOrderReq>,
    ) -> Result<Response<CreateOrderResp>, Status> {
        shared::telemetry::run_grpc_server("CreateOrder", request, |request| async {
        let req = request.into_inner();
        if req.user_id <= 0 || req.items.is_empty() {
            return Ok(Response::new(CreateOrderResp {
                base: Some(to_base(&AppError::InvalidParam)),
                order_id: String::new(),
            }));
        }
        let mut items = Vec::new();
        for it in req.items {
            if it.sku_id.trim().is_empty() || it.qty <= 0 {
                return Ok(Response::new(CreateOrderResp {
                    base: Some(to_base(&AppError::InvalidParam)),
                    order_id: String::new(),
                }));
            }
            let price = if it.price <= 0 { 100 } else { it.price };

            items.push(OrderItemRecord {
                sku_id: it.sku_id,
                qty: it.qty,
                price,
            })
        }

        let order_id = Uuid::new_v4().to_string();
        if let Err(e) = self
            .repo
            .create(&order_id, req.user_id, req.simulate_pay_fail, items.clone())
            .await
        {
            return Ok(Response::new(CreateOrderResp {
                base: Some(to_base(&e)),
                order_id: String::new(),
            }));
        }

        // let repo = self.repo.clone();
        // let clients = self.clients.clone();
        let oid = order_id.clone();
        let pay_fail = req.simulate_pay_fail;
        let uid = req.user_id;
        // tokio::spawn(async move {
        //     run_create_order(repo, clients, oid, uid, items, pay_fail).await;
        // });

        let wf_id = create_order_workflow_id(&order_id);
        let items_input: Vec<OrderItemInput> = items
            .iter()
            .map(|it| OrderItemInput {
                sku_id: it.sku_id.clone(),
                qty: it.qty,
                price: it.price,
            })
            .collect();
        let input = CreateOrderInput {
            order_id: order_id.clone(),
            user_id: uid,
            items: items_input,
            simulate_pay_fail: pay_fail,
        };
        if let Err(e) = self
            .temporal_client
            .start_workflow(
                CreateOrderWorkflow::run,
                input,
                WorkflowStartOptions::new(TASK_QUEUE, wf_id.clone()).build(),
            )
            .await
        {
            let _ = self.repo.update_status(&order_id, "FAILED").await;
            return Ok(Response::new(CreateOrderResp {
                base: Some(BaseResp {
                    code: shared::errno::ERR_INTERNAL,
                    message: e.to_string(),
                }),
                order_id: String::new(),
            }));
        }
        let _ = self.repo.set_workflow_id(&order_id, &wf_id).await;
        shared::telemetry::metrics::record_order_created();
        Ok(Response::new(CreateOrderResp {
            base: Some(ok_base()),
            order_id,
        }))
        })
        .await
    }
    async fn cancel_order(
        &self,
        request: Request<CancelOrderReq>,
    ) -> Result<Response<CancelOrderResp>, Status> {
        shared::telemetry::run_grpc_server("CancelOrder", request, |request| async {
        let req = request.into_inner();
        let o = match self.repo.get(&req.order_id).await {
            Ok(o) => o,
            Err(e) => {
                return Ok(Response::new(CancelOrderResp {
                    base: Some(to_base(&e)),
                }));
            }
        };

        let status = parse_status(&o.status);
        if !status.can_cancel() {
            return Ok(Response::new(CancelOrderResp {
                base: Some(BaseResp {
                    code: shared::errno::ERR_CONFLICT,
                    message: "order cannot be cancelled".to_string(),
                }),
            }));
        }

        // let repo = self.repo.clone();
        let clients = self.clients.clone();
        let oid = o.id.clone();
        let items = o.items.clone();

        let wf_id = cancel_order_workflow_id(&req.order_id);

        if let Err(e) = self
            .temporal_client
            .start_workflow(
                CancelOrderWorkflow::run,
                CancelOrderInput {
                    order_id: oid.clone(),
                },
                WorkflowStartOptions::new(TASK_QUEUE, wf_id.clone()).build(),
            )
            .await
        {
            return Ok(Response::new(CancelOrderResp {
                base: Some(BaseResp {
                    code: shared::errno::ERR_INTERNAL,
                    message: e.to_string(),
                }),
            }));
        }

        // tokio::spawn(async move {
        //     run_cancel_order(repo, clients, oid, items).await;
        // });
        Ok(Response::new(CancelOrderResp {
            base: Some(ok_base()),
        }))
        })
        .await
    }
    async fn get_order(
        &self,
        request: Request<GetOrderReq>,
    ) -> Result<Response<GetOrderResp>, Status> {
        shared::telemetry::run_grpc_server("GetOrder", request, |request| async {
        let req = request.into_inner();
        if req.order_id.is_empty() {
            return Ok(Response::new(GetOrderResp {
                base: Some(to_base(&AppError::InvalidParam)),
                order: None,
            }));
        }
        match self.repo.get(&req.order_id).await {
            Ok(o) => Ok(Response::new(GetOrderResp {
                base: Some(ok_base()),
                order: Some(to_proto_order(&o)),
            })),
            Err(e) => Ok(Response::new(GetOrderResp {
                base: Some(to_base(&e)),
                order: None,
            })),
        }
        })
        .await
    }
    async fn list_orders(
        &self,
        request: Request<ListOrdersReq>,
    ) -> Result<Response<ListOrdersResp>, Status> {
        shared::telemetry::run_grpc_server("ListOrders", request, |request| async {
        let req = request.into_inner();
        match self.repo.list(req.user_id, req.page, req.page_size).await {
            Ok((orders, total)) => Ok(Response::new(ListOrdersResp {
                base: Some(ok_base()),
                orders: orders.iter().map(|o| to_proto_order(o)).collect(),
                total,
            })),
            Err(e) => Ok(Response::new(ListOrdersResp {
                base: Some(to_base(&e)),
                orders: vec![],
                total: 0,
            })),
        }
        })
        .await
    }
}

fn to_base(err: &AppError) -> BaseResp {
    let (code, message) = err.to_code_msg();
    BaseResp { code, message }
}
fn ok_base() -> BaseResp {
    BaseResp {
        code: shared::errno::OK,
        message: shared::errno::message(shared::errno::OK).to_string(),
    }
}

fn to_proto_order(o: &OrderRecord) -> Order {
    Order {
        id: o.id.clone(),
        user_id: o.user_id,
        status: o.status.clone(),
        workflow_id: o.workflow_id.clone(),
        items: o
            .items
            .iter()
            .map(|it| OrderItem {
                sku_id: it.sku_id.clone(),
                qty: it.qty,
                price: it.price,
            })
            .collect(),
        created_at: o.created_at,
        updated_at: o.updated_at,
        progress: o.progress.clone(),
    }
}

fn parse_status(s: &str) -> OrderStatus {
    match s {
        "STOCK_RESERVED" => OrderStatus::StockReserved,
        "PAYING" => OrderStatus::Paying,
        "PAID" => OrderStatus::Paid,
        "CANCELLED" => OrderStatus::Cancelled,
        "FAILED" => OrderStatus::Failed,
        _ => OrderStatus::Created,
    }
}
