# shop-system-rust 技术文档

本目录是 **shop-system-rust** 项目的技术架构与知识点说明，对应 Go 版 [shop-system](https://github.com) 的微服务电商练习项目，使用 Rust 重写。

## 文档索引

| 文档 | 说明 |
|------|------|
| [架构总览](./architecture/overview.md) | 系统目标、分层、端口、技术栈 |
| [服务说明](./architecture/services.md) | 各 Crate 职责、模块结构、依赖 |
| [通信与流程](./architecture/communication.md) | HTTP/gRPC 调用链、下单/取消时序 |
| [Temporal 工作流](./architecture/temporal.md) | Workflow、Activity、Task Queue |
| [Protobuf 与 gRPC](./architecture/proto.md) | IDL、代码生成、接口定义 |
| [数据与状态](./architecture/data-and-state.md) | 存储方案、订单状态机 |
| [错误码规范](./architecture/error-codes.md) | 统一 errno 与 HTTP 映射 |
| [微服务治理](./architecture/service-governance.md) | 服务发现、限流、降级与韧性（现状 + 推荐选型） |
| [HTTP API](./api/http-api.md) | Gateway REST 接口 |
| [Rust 知识点](./knowledge-points/rust-stack.md) | 项目中用到的 Rust/框架要点 |
| [构建与运行](./development/build-run-test.md) | 编译、启动、验证命令 |
| [配置管理](./development/configuration.md) | figment 配置、环境变量、profile |
| [可观测性](./development/observability.md) | OpenTelemetry Traces/Metrics/Logs、日志文件 |

## 快速架构图

```
                    ┌─────────────┐
                    │   Client    │
                    │ curl/浏览器  │
                    └──────┬──────┘
                           │ HTTP :8080
                    ┌──────▼──────┐
                    │   gateway   │  axum REST
                    └──────┬──────┘
           gRPC :8881      │      gRPC :8882 / :8883
      ┌──────────┐   ┌─────┴─────┐   ┌──────────┐
      │user-svc  │   │ stock-svc │   │order-svc │
      └──────────┘   └───────────┘   └────┬─────┘
                                          │ Temporal :7233
                                   ┌──────▼──────┐
                                   │  Temporal   │
                                   │   Server    │
                                   └─────────────┘
```

## 与 Go 版对照

| 维度 | Go (shop-system) | Rust (shop-system-rust) |
|------|------------------|-------------------------|
| HTTP 网关 | Hertz | axum |
| RPC | Kitex + Thrift | tonic + Protobuf |
| 工作流 | Temporal Go SDK | Temporal Rust SDK 0.4 |
| 配置 | viper | figment（`config/default.toml` + env） |
| 持久化 | SQLite 各服务独立库 | SQLite（`data/*.db`） |
| 端口 | 8080 / 8881-8883 / 7233 | 相同 |

## 快速启动

```bash
# 0. 配置（可选，默认读 config/default.toml）
# 详见 docs/development/configuration.md

# 1. Temporal（workflow 历史持久化到 data/temporal.db）
temporal server start-dev --db-filename data/temporal.db

# 2. 各微服务 + 网关（从项目根目录启动）
cargo run -p user-service
cargo run -p stock-service
cargo run -p order-service
cargo run -p gateway
```

若在 Workspace 上级目录启动 Temporal，路径改为 `--db-filename shop-system-rust/data/temporal.db`。