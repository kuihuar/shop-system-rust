


use serde::{Deserialize,Serialize};
use serde_json::{Value, json};
use shop_proto::shop::{order::{CancelOrderReq, CreateOrderReq, GetOrderReq, ListOrdersReq, OrderItem}, stock::GetStockReq, user::{LoginReq, RegisterReq}};

use crate::{clients::GrpcClients, response::json_err};

use axum::{
    Json, body, extract::{Path, Query, State}, http::StatusCode, response::Response
    // request::Request,
};
use crate::response::json_ok;

#[derive(Clone)]
pub struct AppState {
    pub clients: GrpcClients,
}


#[derive(Deserialize)]
pub struct RegisterBody{
    pub username:String,
    pub password:String,
}
#[derive(Deserialize)]
pub struct LoginBody {
    pub username: String,
    pub password: String,
}
#[derive(Deserialize)]
pub struct OrderItemBody {
    pub sku_id:String,
    pub qty:i32,
    pub price:i32,
}
#[derive(Deserialize)]
pub struct CreateOrderBody{
    pub user_id: i64,
    pub simulate_pay_fail: Option<bool>,
    pub items: Vec<OrderItemBody>,
}
#[derive(Deserialize)]
pub struct ListOrdersQuery {
    pub user_id: i64,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

pub async fn register(
    State(state) : State<AppState>,
    Json(body):Json<RegisterBody>
)-> Response {
    let mut client = state.clients.user.clone();
    let resp = match client.register(RegisterReq{
        username:body.username,
        password: body.password,
    }).await {
        Ok(r) =>r.into_inner(),
        Err(e)=>{
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                 shared::errno::ERR_INTERNAL, 
                 e.to_string(),
                )
        }
    };
    if let Some(base) = resp.base{
        if base.code !=0 {
            return json_err(StatusCode::BAD_REQUEST, base.code, base.message);
        }
    }
     json_ok(json!({
        "user_id": resp.user_id,
        "token": resp.token
    }))
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginBody>
)->Response {

    let mut client = state.clients.user.clone();
    let resp = match client.login(LoginReq{
        username:body.username,
        password:body.password,
    }).await{
        Ok(r)=>r.into_inner(),
        Err(e) => {
            return json_err(StatusCode::INTERNAL_SERVER_ERROR, shared::errno::ERR_INTERNAL, e.to_string(),
            )
        }
    };
    if let Some(base) = resp.base {
        if base.code != 0 {
            return json_err(
                StatusCode::UNAUTHORIZED, base.code, base.message)
        }
    }
    json_ok(json!({
        "user_id":resp.user_id,
        "token":resp.token,
    }))
}


pub async fn get_stock(
    State(state): State<AppState>, 
    Path(sku_id): Path<String>
) -> Response{
    let mut client = state.clients.stock.clone();
    let resp = match client.get_stock(GetStockReq{sku_id}).await {
        Ok(r)=>r.into_inner(),
        Err(e)=> {
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR, 
                shared::errno::ERR_INTERNAL, 
                e.to_string(),
            )
       }
    };


    if let Some(base) = resp.base {
        if base.code != 0{
            return json_err(StatusCode::NOT_FOUND, base.code, base.message);
        }
    }
    let stock = resp.stock.unwrap_or_default();
    json_ok(json!({
        "sku_id": stock.sku_id,
        "name": stock.name,
        "total_qty": stock.total_qty,
        "available_qty": stock.available_qty
    }))

}

pub async fn create_order(
    State(state): State<AppState>,
    Json(body): Json<CreateOrderBody>,
)->Response {

    let items: Vec<OrderItem> = body
        .items
        .into_iter()
        .map(|it| OrderItem {
            sku_id: it.sku_id,
            qty: it.qty,
            price: it.price,
        })
        .collect();

    let mut client = state.clients.order.clone();

    let resp = match client.create_order(
        CreateOrderReq{
            user_id: body.user_id,
            items,
            simulate_pay_fail: body.simulate_pay_fail.unwrap_or(false),
        })
        .await {
        Ok(r)=>r.into_inner(),
        Err(e)=>{
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR, 
                shared::errno::ERR_INTERNAL, 
                e.to_string(),
            )
        }
    };

    if let Some(base) = resp.base {
        if base.code != 0 {
            return json_err(StatusCode::BAD_REQUEST, base.code, base.message);
        }
    }

    json_ok(json!({"order_id":resp.order_id}))
}

pub async fn get_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let mut client = state.clients.order.clone();
    let resp = match client.get_order(GetOrderReq { order_id: id }).await {
        Ok(r) => r.into_inner(),
        Err(e) => {
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                shared::errno::ERR_INTERNAL,
                e.to_string(),
            )
        }
    };
    if let Some(base) = resp.base {
        if base.code != 0 {
            return json_err(StatusCode::NOT_FOUND, base.code, base.message);
        }
    }
    let o = resp.order.unwrap_or_default();
    json_ok(order_to_json(&o))
}
pub async fn list_orders(
    State(state): State<AppState>,
    Query(q): Query<ListOrdersQuery>,
) -> axum::response::Response {
    let mut client = state.clients.order.clone();
    let resp = match client
        .list_orders(ListOrdersReq {
            user_id: q.user_id,
            page: q.page.unwrap_or(1),
            page_size: q.page_size.unwrap_or(10),
        })
        .await
    {
        Ok(r) => r.into_inner(),
        Err(e) => {
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                shared::errno::ERR_INTERNAL,
                e.to_string(),
            )
        }
    };
    if let Some(base) = resp.base {
        if base.code != 0 {
            return json_err(StatusCode::BAD_REQUEST, base.code, base.message);
        }
    }
    let orders: Vec<Value> = resp.orders.iter().map(order_to_json).collect();
    json_ok(json!({
        "orders": orders,
        "total": resp.total
    }))
}
pub async fn cancel_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let mut client = state.clients.order.clone();
    let resp = match client.cancel_order(CancelOrderReq { order_id: id }).await {
        Ok(r) => r.into_inner(),
        Err(e) => {
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                shared::errno::ERR_INTERNAL,
                e.to_string(),
            )
        }
    };
    if let Some(base) = resp.base {
        if base.code != 0 {
            return json_err(StatusCode::CONFLICT, base.code, base.message);
        }
    }
    json_ok(json!({ "cancelled": true }))
}


fn order_to_json(o: &shop_proto::shop::order::Order) -> Value{
    json!({
        "id":o.id,
        "user_id":o.user_id,
        "status":o.status,
        "workflow_id": o.workflow_id,
        "items":o.items.iter().map(
            |it|json!({
                "sku_id":it.sku_id,
                "price":it.price,
                "qty":it.qty,
            })
        ).collect::<Vec<_>>(),
        "created_at": o.created_at,
        "updated_at": o.updated_at,
        "progress":o.progress
    })
}