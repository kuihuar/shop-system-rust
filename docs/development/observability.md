# 可观测性（OpenTelemetry）

本项目使用 **OpenTelemetry（OTel）** 实现 Traces、Metrics、Logs 三信号，对标 Go 版的 otel 方案。

## 1. 架构概览

```mermaid
flowchart LR
    subgraph apps [Microservices]
        GW[gateway]
        US[user-service]
        SS[stock-service]
        OS[order-service]
    end
    GW -->|OTLP_gRPC| COL[OTel_Collector]
    US -->|OTLP_gRPC| COL
    SS -->|OTLP_gRPC| COL
    OS -->|OTLP_gRPC| COL
    GW -->|tracing-appender| LogGW["logs/gateway.log"]
    US --> LogUS["logs/user-service.log"]
    COL --> Jaeger[Jaeger_UI]
    COL --> Prom[Prometheus]
    COL --> TraceFile["logs/traces/"]
    COL --> Loki[Loki_optional]
```

| 信号 | 应用内 API | 导出方式 | 本地文件 |
|------|-----------|----------|----------|
| **Traces** | `tracing` + `tracing-opentelemetry` | OTLP → Collector → Jaeger | Collector **file exporter** → `logs/traces/` |
| **Metrics** | `opentelemetry` metrics | OTLP → Collector → Prometheus | 一般不写本地文件 |
| **Logs** | `tracing::info!` 等 | OTLP → Collector → Loki（可选） | **`tracing-appender`** → `logs/{service}.log` |

## 2. 配置（figment）

配置段 `[telemetry]` 位于 [`config/default.toml`](../../config/default.toml)，由 `shared::config::load_telemetry()` 加载。

```toml
[telemetry]
enabled = true
otlp_endpoint = "http://127.0.0.1:4317"
service_version = "0.1.0"
environment = "dev"
log_level = "info"
trace_sampler = "always_on"
metrics_export_interval_secs = 60
log_to_stdout = true
log_to_file = true
log_file_dir = "logs"
log_file_max_mb = 100
log_file_max_files = 7
log_json = false
```

### 环境变量覆盖

```bash
export SHOP_TELEMETRY__ENABLED=true
export SHOP_TELEMETRY__OTLP_ENDPOINT=http://127.0.0.1:4317
export SHOP_TELEMETRY__LOG_TO_FILE=true
export SHOP_TELEMETRY__LOG_LEVEL=debug
```

### 各服务初始化

每个服务 `main.rs` 启动时调用：

```rust
let telemetry_cfg = shared::config::load_telemetry()?;
let _telemetry = shared::telemetry::init("user-service", &telemetry_cfg)?;
```

`TelemetryGuard` 需持有至进程结束，Drop 时 flush OTLP。

## 3. 启动顺序（含可观测组件）

**终端 0 — OTel Collector + Jaeger（推荐 docker）**

```bash
docker compose -f deploy/docker-compose.observability.yml up -d
```

或本地 Collector：

```bash
otelcol-contrib --config deploy/otel-collector.yaml
```

**终端 1 — Temporal**

```bash
temporal server start-dev --db-filename data/temporal.db
```

**终端 2~5 — 微服务 + 网关**（从项目根目录）

```bash
cargo run -p user-service
cargo run -p stock-service
cargo run -p order-service
cargo run -p gateway
```

## 4. 分布式 Trace 链路

一次 `POST /api/v1/orders` 期望在 Jaeger 中看到：

```
gateway HTTP POST /api/v1/orders
  └── order-service gRPC CreateOrder
        └── Activity validate_user
              └── user-service gRPC GetUser
        └── Activity reserve_stock
              └── stock-service gRPC ReserveStock
        └── Activity process_payment
```

### 上下文传播

- HTTP 入口：`tower_http::trace::TraceLayer`（gateway）
- gRPC 出站/入站：W3C `traceparent` 写入/读出 tonic metadata（`shared::telemetry::grpc`）
- SQLite：sqlx `tracing` feature 自动产生 `db` span

## 5. Log 文件

启用 `log_to_file = true` 时，各服务写入：

```
logs/
├── gateway.log
├── user-service.log
├── stock-service.log
└── order-service.log
```

- 滚动策略：按大小/天数（见 `log_file_max_*`）
- 与 stdout、OTLP **并行**，互不影响
- 目录已加入 `.gitignore`

日志示例（fmt 人类可读）：

```
2026-05-29T10:00:00.123456Z  INFO user_service: listening on 0.0.0.0:8881 db=sqlite://data/user.db
```

JSON 格式：设置 `log_json = true`。

## 6. Trace 文件

Trace **不在应用内直写完整链路文件**，由 Collector 的 file exporter 输出：

```
logs/traces/traces.json   # OTLP JSON 编码的 span 批次
```

配置见 [`deploy/otel-collector.yaml`](../../deploy/otel-collector.yaml) 中 `file/traces` exporter。

用途：归档、离线分析；日常排查请用 **Jaeger UI**（http://localhost:16686）。

## 7. Metrics

Collector 导出至 Prometheus（`:8889` 或 compose 内置）。

常用查询（示例）：

```promql
# HTTP 请求耗时（gateway）
http_server_request_duration_seconds

# gRPC 服务端耗时
rpc_server_duration_seconds

# 业务 counter
shop_orders_created_total
```

## 8. 验证步骤

1. 启动 Collector + Jaeger
2. 启动全栈服务
3. 执行 curl 注册 + 下单（见 [build-run-test.md](./build-run-test.md)）
4. **Traces：** Jaeger → Service=`gateway` → 找最新 trace，确认 4 个 service 同 trace_id
5. **Logs：** `tail -f logs/gateway.log`，确认有 `trace_id` 字段（若 span 活跃）
6. **Metrics：** `curl localhost:8889/metrics` 或 Prometheus UI
7. **Trace 文件：** 确认 `logs/traces/` 有新内容（启用 file exporter 时）

## 9. 关闭 / 降级

仅本地开发、无 Collector 时：

```toml
[telemetry]
enabled = false
log_to_stdout = true
log_to_file = true
```

`enabled = false` 时仅保留 fmt stdout/file，不发送 OTLP。

## 10. 与 Go otel 对照

| 能力 | Go | Rust（本项目） |
|------|-----|----------------|
| Trace 导出 | otlp gRPC | `opentelemetry-otlp` + tonic |
| Log | slog + otel log | `tracing` + appender-tracing |
| HTTP 自动埋点 | middleware | `tower_http::TraceLayer` |
| gRPC 传播 | otelgrpc | 手写 tonic interceptor |
| 本地 log 文件 | lumberjack 等 | `tracing-appender` |
| Trace 文件 | 少见 | Collector file exporter |

## 11. 相关代码

| 路径 | 说明 |
|------|------|
| `shared/src/telemetry/` | OTel 初始化、TelemetryGuard、gRPC 传播、Metrics |
| `shared/src/telemetry/init.rs` | Traces/Metrics/Logs 初始化 |
| `shared/src/telemetry/grpc.rs` | gRPC metadata inject/extract |
| `shared/src/telemetry/metrics.rs` | HTTP/gRPC 业务 metrics |
| `shared/src/config.rs` | `TelemetryConfig`、`load_telemetry()` |
| `deploy/otel-collector.yaml` | Collector 配置 |
| `deploy/docker-compose.observability.yml` | 本地 Jaeger + Collector + Prometheus |
