# 架构总览

## 1. 项目定位

**shop-system-rust** 是一个基于微服务架构的电商后端练习项目，演示：

- HTTP 网关聚合 REST API
- 服务间 gRPC 通信（Protobuf）
- 订单 Saga 式编排（Temporal  durable workflow）
- 统一错误码与分层代码组织

## 2. Cargo Workspace

根目录 `Cargo.toml` 定义 workspace，包含 6 个成员 crate：

| Crate | 类型 | 说明 |
|-------|------|------|
| `shop-proto` | 库 | Protobuf IDL + 生成 gRPC 桩代码 |
| `shared` | 库 | 公共错误码、订单状态、SQLite、figment 配置 |
| `gateway` | 二进制 | HTTP → gRPC 网关 |
| `user-service` | 二进制 | 用户注册/登录/查询 |
| `stock-service` | 二进制 | 库存查询/预占/释放 |
| `order-service` | 二进制 | 订单 CRUD + Temporal Worker |

## 3. 端口与外部依赖

| 组件 | 地址 | 协议 |
|------|------|------|
| gateway | `0.0.0.0:8080` | HTTP/JSON |
| user-service | `0.0.0.0:8881` | gRPC |
| stock-service | `0.0.0.0:8882` | gRPC |
| order-service | `0.0.0.0:8883` | gRPC |
| Temporal Server | `127.0.0.1:7233` | gRPC |
| Temporal Web UI | `http://localhost:8233` | HTTP |

Temporal 配置：

- Namespace: `default`
- Task Queue: `shop-order`
- 持久化：`data/temporal.db`（dev 启动：`temporal server start-dev --db-filename data/temporal.db`）

## 4. 技术栈

| 层次 | 技术 | 用途 |
|------|------|------|
| HTTP | axum 0.8 | Gateway REST |
| HTTP 中间件 | tower-http | CORS |
| RPC | tonic 0.12 | gRPC Server/Client |
| 序列化 | prost 0.13 | Protobuf 消息 |
| 代码生成 | tonic-build 0.12 | 从 `.proto` 生成 Rust |
| 工作流 | temporalio-sdk 0.4 | Workflow/Activity/Worker |
| 异步运行时 | tokio | 全项目 async |
| 密码 | bcrypt | user-service 密码哈希 |
| ID | uuid | 订单 ID、Token |
| 错误聚合 | anyhow | 主函数/连接错误 |
| 配置 | figment + serde | `config/default.toml` + env |
| DB | sqlx + SQLite | `shared::db`，各服务独立 `data/*.db` |

## 5. 分层模式（各微服务通用）

每个业务服务采用与 Go 版类似的分层：

```
src/
  main.rs           # figment 加载配置、启动、依赖注入
  error.rs          # AppError + errno 映射
  repo/             # SQLite 数据访问（sqlx）
  service/          # gRPC Handler（实现 proto 生成的 Service trait）
```

`order-service` 额外包含：

```
  clients.rs        # 调用 user/stock 的 gRPC 客户端
  temporal/         # Temporal Workflow + Activity
```

## 6. 请求路径概览

1. 外部客户端 → **gateway**（REST JSON）
2. gateway → **user/stock/order-service**（gRPC）
3. 创建/取消订单时，order-service → **Temporal** 启动 Workflow
4. Temporal Worker（运行在 order-service 进程内）执行 Activity
5. Activity 内再 gRPC 调用 user-service / stock-service，并更新 order repo

## 7. 配置

统一由 `shared::config::load(profile)` 加载，详见 [配置管理](../development/configuration.md)。

- 默认：`config/default.toml`
- 本地：`config/local.toml`（gitignore）
- 环境变量：`SHOP_<PROFILE>__<KEY>`

## 8. 当前限制（实现阶段）

- Gateway 登录路由为 `/api/v1/user/login`（Go 版为 `/api/v1/users/login`，需注意差异）
- Cancel 流程未实现 Go 版的 RefundPayment Activity
- 已接入 OpenTelemetry，见 [可观测性](../development/observability.md)
- 服务注册/限流/熔断尚未实现，见 [微服务治理](./service-governance.md)（含推荐选型）
