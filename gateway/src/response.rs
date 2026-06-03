use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};

pub fn json_ok(data: Value) -> Response {
    (
        StatusCode::OK,
        Json(json!({
            "code": 0,
            "message": "ok",
            "data": data
        })),
    ).into_response()
}

pub fn json_err(http: StatusCode, code: i32, message: impl Into<String>) -> Response {
    (
        http,
        Json(json!({
            "code": code,
            "message": message.into()
        })),
    ).into_response()
}