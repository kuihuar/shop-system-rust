# Rust 技术栈与知识点

本文档归纳项目中涉及的核心 Rust 概念与框架用法，便于学习与面试复习。

## 1. Cargo Workspace

- 根 `Cargo.toml` 定义 `[workspace] members = [...]`
- crate 间依赖：`shop-proto = { path = "../shop-proto" }`
- 单独构建：`cargo build -p order-service`
- 单独运行：`cargo run -p gateway`

## 2. 异步编程（tokio）

- `#[tokio::main]` 启动多线程 runtime
- `async fn` + `.await` 非阻塞 IO
- `tokio::spawn` / `tokio::select!` 并发任务（order-service 中 Worker 与 gRPC 并存）
- `tokio::time::sleep` 模拟支付延迟

## 3. gRPC（tonic + prost）

| 概念 | 项目中的体现 |
|------|--------------|
| Protobuf 消息 | `RegisterReq`, `Order`, `BaseResp` 等 |
| Server trait | `UserService`, `OrderService`… |
| Client | `UserServiceClient::connect("http://...")` |
| 异步 RPC | `client.register(req).await?.into_inner()` |
| 嵌入错误 | `BaseResp.code` 而非 gRPC Status |

**build.rs 代码生成:** `tonic_build::configure().compile_protos(...)`

## 4. HTTP（axum）

| 概念 | 项目中的体现 |
|------|--------------|
| Router | `.route("/api/v1/...", post(handler))` |
| State | `AppState { clients }` 注入 gRPC 池 |
| Extractor | `Json<T>`, `Path<T>`, `Query<T>` |
| 中间件 | `tower_http::cors::CorsLayer` |
| 响应 | `IntoResponse` + `serde_json::json!` |

## 5. Temporal Rust SDK 0.4

| 概念 | 项目中的体现 |
|------|--------------|
| Workflow | `#[workflow]` + `#[workflow_methods]` + `#[run]` |
| Activity | `#[activities]` + `#[activity]` + `self: Arc<Self>` |
| Worker | `WorkerOptions::new(TASK_QUEUE).register_*` |
| Client | `Client::new` + `start_workflow(Workflow::run, input, opts)` |
| 错误 | `ApplicationFailure::non_retryable(...)` |
| 宏依赖 | 需 `futures`、`futures-util` crate |

**设计原则:** Workflow 只做编排；IO 与副作用放 Activity。

## 6. 所有权与并发

| 模式 | 用途 |
|------|------|
| `Arc<T>` | 跨 task 共享 Client、Activity 实例 |
| `Mutex<T>` / `tokio::sync::Mutex` | repo 与 gRPC client 内部可变 |
| `Clone` on repo |  cheap clone（内部 Arc） |
| `map_err` | `AppError` → `ActivityError` / HTTP 响应 |

**常见坑:** 构造 `SkuStock` 时先算 `available_qty` 再 move 字段，避免 partial move。

## 7. 错误处理

| 层次 | 方式 |
|------|------|
| 库/连接 | `anyhow::Result` + `?` |
| 业务 | `AppError` 枚举 + `to_code_msg()` |
| gRPC 响应 | `Ok(Response::new(...))` 内嵌错误码 |
| Temporal | `ActivityError` / `WorkflowResult` |

**注意:** Temporal SDK 部分 API 返回 `Box<dyn StdError>`，需 `.map_err(|e| anyhow!(...))?` 才能接入 anyhow。

## 8. 序列化

- **Protobuf:** prost 自动 derive（生成代码）
- **JSON:** serde `Serialize/Deserialize` on gateway request body
- **Temporal payload:** Workflow/Activity 参数需实现 Serialize/Deserialize

## 9. 安全

- **bcrypt:** 密码哈希与验证（user-service）
- **uuid:** 订单 ID、token 随机性
- Token 存内存 map，无 JWT 过期机制（练习项目）；用户数据已持久化到 SQLite

## 10. 分层架构模式

```
Handler (gRPC/HTTP)  →  校验参数、组装 Response
       ↓
Repo                 →  SQLite 持久化（sqlx）
       ↓
External Client    →  跨服务 gRPC（order → user/stock）
```

Temporal 将「长流程编排」从 Handler 中剥离到 Workflow，Handler 只负责「启动」与「查询」。

## 11. 配置（figment）

| 概念 | 项目中的体现 |
|------|--------------|
| 多源 merge | `Figment::new().merge(Toml::file(...)).merge(Env::...)` |
| Profile 选段 | `.select("user_service")` 对应 TOML `[user_service]` |
| 反序列化 | `shared::config::load::<UserServiceConfig>("user_service")` |
| 本地覆盖 | `config/local.toml`（gitignore） |
| env 覆盖 | `SHOP_USER_SERVICE__DB_PATH`（双下划线） |

详见 [配置管理](../development/configuration.md)。

## 12. 相关学习资源

- [tonic 文档](https://github.com/hyperium/tonic)
- [axum 文档](https://docs.rs/axum)
- [Temporal Rust SDK Quickstart](https://docs.temporal.io/develop/rust/quickstart)
- [Protobuf 语言指南](https://protobuf.dev/programming-guides/proto3/)
