use std::time::Instant;

use opentelemetry::propagation::{Extractor, Injector};
use opentelemetry::{Context, KeyValue};
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::Resource;
use tonic::{Request, Status, metadata::MetadataMap};
use tracing::Instrument;
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::telemetry::metrics;

pub fn init_propagator() {
    opentelemetry::global::set_text_map_propagator(TraceContextPropagator::new());
}

pub struct MetadataExtractor<'a>(pub &'a MetadataMap);

impl Extractor for MetadataExtractor<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|v| v.to_str().ok())
    }

    fn keys(&self) -> Vec<&str> {
        self.0
            .keys()
            .map(|k| match k {
                tonic::metadata::KeyRef::Ascii(key) => key.as_str(),
                tonic::metadata::KeyRef::Binary(key) => key.as_str(),
            })
            .collect()
    }
}

pub struct MetadataInjector<'a>(pub &'a mut MetadataMap);

impl Injector for MetadataInjector<'_> {
    fn set(&mut self, key: &str, value: String) {
        if let Ok(meta_key) = tonic::metadata::MetadataKey::from_bytes(key.as_bytes()) {
            if let Ok(meta_value) = value.parse() {
                self.0.insert(meta_key, meta_value);
            }
        }
    }
}

pub fn inject_context(metadata: &mut MetadataMap) {
    opentelemetry::global::get_text_map_propagator(|prop| {
        prop.inject(&mut MetadataInjector(metadata));
    });
}

pub fn extract_context(metadata: &MetadataMap) -> Context {
    opentelemetry::global::get_text_map_propagator(|prop| {
        prop.extract(&MetadataExtractor(metadata))
    })
}

pub fn client_interceptor(mut req: Request<()>) -> Result<Request<()>, Status> {
    inject_context(req.metadata_mut());
    Ok(req)
}

pub fn server_interceptor(mut req: Request<()>) -> Result<Request<()>, Status> {
    let parent_cx = extract_context(req.metadata());
    req.extensions_mut().insert(parent_cx);
    Ok(req)
}

pub fn grpc_server_span<T>(method: &str, request: &Request<T>) -> tracing::Span {
    let parent = request
        .extensions()
        .get::<Context>()
        .cloned()
        .unwrap_or_else(Context::new);
    let span = tracing::info_span!(
        "grpc.request",
        rpc.system = "grpc",
        rpc.method = method,
        otel.kind = "server"
    );
    span.set_parent(parent);
    span
}

pub async fn run_grpc_server<T, F, Fut, R>(method: &str, request: Request<T>, f: F) -> R
where
    F: FnOnce(Request<T>) -> Fut,
    Fut: std::future::Future<Output = R>,
{
    let span = grpc_server_span(method, &request);
    let start = Instant::now();
    let result = f(request).instrument(span).await;
    metrics::record_grpc_server(method, start.elapsed());
    result
}

pub fn resource_attributes(
    service_name: &str,
    cfg: &crate::config::TelemetryConfig,
) -> Resource {
    Resource::new([
        KeyValue::new("service.name", service_name.to_string()),
        KeyValue::new("service.version", cfg.service_version.clone()),
        KeyValue::new("deployment.environment", cfg.environment.clone()),
    ])
}
