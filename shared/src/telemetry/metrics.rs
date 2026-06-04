use std::sync::OnceLock;
use std::time::Duration;

use opentelemetry::global;
use opentelemetry::metrics::{Counter, Histogram};
use opentelemetry::KeyValue;

pub struct ServiceMetrics {
    http_request_duration: Histogram<f64>,
    http_requests_total: Counter<u64>,
    grpc_server_duration: Histogram<f64>,
    orders_created_total: Counter<u64>,
}

static METRICS: OnceLock<ServiceMetrics> = OnceLock::new();

pub fn init(service_name: &str) {
    let meter_name: &'static str = Box::leak(service_name.to_string().into_boxed_str());
    let meter = global::meter(meter_name);
    METRICS.get_or_init(|| ServiceMetrics {
        http_request_duration: meter
            .f64_histogram("http.server.request.duration")
            .with_description("HTTP request duration in seconds")
            .with_unit("s")
            .build(),
        http_requests_total: meter
            .u64_counter("http.server.requests")
            .with_description("Total HTTP requests")
            .build(),
        grpc_server_duration: meter
            .f64_histogram("rpc.server.duration")
            .with_description("gRPC server request duration in seconds")
            .with_unit("s")
            .build(),
        orders_created_total: meter
            .u64_counter("shop.orders.created")
            .with_description("Total orders created")
            .build(),
    });
}

pub fn record_http_request(method: &str, path: &str, status: u16, duration: Duration) {
    let Some(m) = METRICS.get() else {
        return;
    };
    let attrs = [
        KeyValue::new("http.request.method", method.to_string()),
        KeyValue::new("url.path", path.to_string()),
        KeyValue::new("http.response.status_code", status as i64),
    ];
    m.http_requests_total.add(1, &attrs);
    m.http_request_duration
        .record(duration.as_secs_f64(), &attrs);
}

pub fn record_grpc_server(method: &str, duration: Duration) {
    let Some(m) = METRICS.get() else {
        return;
    };
    let attrs = [KeyValue::new("rpc.method", method.to_string())];
    m.grpc_server_duration
        .record(duration.as_secs_f64(), &attrs);
}

pub fn record_order_created() {
    if let Some(m) = METRICS.get() {
        m.orders_created_total.add(1, &[]);
    }
}
