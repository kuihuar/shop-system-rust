use std::time::Duration;

use anyhow::Context as _;
use opentelemetry::{global, trace::TracerProvider as _};
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{LogExporter, MetricExporter, SpanExporter, WithExportConfig};
use opentelemetry_sdk::logs::LoggerProvider;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use opentelemetry_sdk::trace::{Sampler, TracerProvider};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_opentelemetry::OpenTelemetryLayer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, Registry};

use crate::config::TelemetryConfig;
use crate::telemetry::grpc::{init_propagator, resource_attributes};
use crate::telemetry::metrics;

pub struct TelemetryGuard {
    tracer_provider: Option<TracerProvider>,
    meter_provider: Option<SdkMeterProvider>,
    logger_provider: Option<LoggerProvider>,
    _log_guard: Option<tracing_appender::non_blocking::WorkerGuard>,
}

impl Drop for TelemetryGuard {
    fn drop(&mut self) {
        if let Some(provider) = self.logger_provider.take() {
            if let Err(e) = provider.shutdown() {
                eprintln!("logger provider shutdown error: {e}");
            }
        }
        if let Some(provider) = self.tracer_provider.take() {
            if let Err(e) = provider.shutdown() {
                eprintln!("tracer provider shutdown error: {e}");
            }
        }
        if let Some(provider) = self.meter_provider.take() {
            if let Err(e) = provider.shutdown() {
                eprintln!("meter provider shutdown error: {e}");
            }
        }
    }
}

pub fn init(service_name: &str, cfg: &TelemetryConfig) -> anyhow::Result<TelemetryGuard> {
    init_propagator();

    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(cfg.log_level.as_str()))
        .context("invalid log_level filter")?;

    let mut log_guard = None;
    let mut tracer_provider = None;
    let mut meter_provider = None;
    let mut logger_provider = None;

    let mut layers: Vec<Box<dyn Layer<Registry> + Send + Sync>> = Vec::new();

    if cfg.log_to_stdout {
        if cfg.log_json {
            layers.push(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_writer(std::io::stdout)
                    .boxed(),
            );
        } else {
            layers.push(
                tracing_subscriber::fmt::layer()
                    .with_writer(std::io::stdout)
                    .boxed(),
            );
        }
    }

    if cfg.log_to_file {
        std::fs::create_dir_all(&cfg.log_file_dir).context("create log_file_dir")?;
        let file_appender = RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .max_log_files(cfg.log_file_max_files)
            .filename_prefix(service_name)
            .filename_suffix("log")
            .build(&cfg.log_file_dir)
            .context("build rolling file appender")?;
        let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
        log_guard = Some(guard);
        if cfg.log_json {
            layers.push(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_writer(non_blocking)
                    .boxed(),
            );
        } else {
            layers.push(
                tracing_subscriber::fmt::layer()
                    .with_writer(non_blocking)
                    .boxed(),
            );
        }
    }

    if cfg.enabled {
        let resource = resource_attributes(service_name, cfg);

        let sampler = match cfg.trace_sampler.as_str() {
            "always_off" => Sampler::AlwaysOff,
            "parentbased_traceidratio" => Sampler::ParentBased(Box::new(Sampler::TraceIdRatioBased(
                0.1,
            ))),
            _ => Sampler::AlwaysOn,
        };

        let span_exporter = SpanExporter::builder()
            .with_tonic()
            .with_endpoint(cfg.otlp_endpoint.clone())
            .build()
            .context("build span exporter")?;

        let tp = TracerProvider::builder()
            .with_resource(resource.clone())
            .with_sampler(sampler)
            .with_batch_exporter(span_exporter, opentelemetry_sdk::runtime::Tokio)
            .build();

        global::set_tracer_provider(tp.clone());
        let tracer = tp.tracer(service_name.to_string());
        layers.push(OpenTelemetryLayer::new(tracer).boxed());
        tracer_provider = Some(tp);

        let metric_exporter = MetricExporter::builder()
            .with_tonic()
            .with_endpoint(cfg.otlp_endpoint.clone())
            .build()
            .context("build metric exporter")?;

        let reader = PeriodicReader::builder(
            metric_exporter,
            opentelemetry_sdk::runtime::Tokio,
        )
        .with_interval(Duration::from_secs(cfg.metrics_export_interval_secs))
        .build();

        let mp = SdkMeterProvider::builder()
            .with_resource(resource.clone())
            .with_reader(reader)
            .build();
        global::set_meter_provider(mp.clone());
        meter_provider = Some(mp);

        let log_exporter = LogExporter::builder()
            .with_tonic()
            .with_endpoint(cfg.otlp_endpoint.clone())
            .build()
            .context("build log exporter")?;

        let lp = LoggerProvider::builder()
            .with_resource(resource)
            .with_batch_exporter(log_exporter, opentelemetry_sdk::runtime::Tokio)
            .build();
        layers.push(OpenTelemetryTracingBridge::new(&lp).boxed());
        logger_provider = Some(lp);

        metrics::init(service_name);
    }

    Registry::default()
        .with(layers)
        .with(filter)
        .init();

    tracing::info!(
        service = service_name,
        otlp_enabled = cfg.enabled,
        otlp_endpoint = %cfg.otlp_endpoint,
        log_to_file = cfg.log_to_file,
        "telemetry initialized"
    );

    Ok(TelemetryGuard {
        tracer_provider,
        meter_provider,
        logger_provider,
        _log_guard: log_guard,
    })
}
