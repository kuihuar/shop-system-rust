# 服务说明

## shop-proto

**路径:** `shop-proto/`

**职责:** 定义全系统 RPC 契约，生成 client/server 桩代码。

| 路径 | 说明 |
|------|------|
| `idl/*.proto` | Protobuf 源文件 |
| `build.rs` | `tonic_build` 编译脚本 |
| `src/gen/*.rs` | 生成代码（已提交仓库） |
| `src/lib.rs` | 暴露 `shop_proto::shop::{base,user,stock,order}` |

详见 [Protobuf 与 gRPC](./proto.md)。

---

## shared

**路径:** `shared/`

**职责:** 跨服务公共类型与工具。

| 模块 | 文件 | 说明 |
|------|------|------|
| `config` | `src/config.rs` | figment 加载、`GatewayConfig` 等 struct |
| `errno` | `src/errno.rs` | 统一错误码常量与 `message()` |
| `model::order_status` | `src/model/order_status.rs` | 订单状态枚举、`can_cancel()` |
| `db` | `src/db.rs` | SQLite `open/migrate` |

---

## gateway

**路径:** `gateway/`  
**端口:** `8080`（可配置 `[gateway].listen_addr`）

**职责:** 将 REST JSON 请求转换为后端 gRPC 调用。

| 模块 | 说明 |
|------|------|
| `clients.rs` | 按配置连接 user/stock/order gRPC |
| `handler.rs` | axum handler：参数解析、RPC 调用、错误映射 |
| `response.rs` | 统一 JSON 响应 `{ code, message, data? }` |
| `main.rs` | `load("gateway")`、路由注册、CORS、启动 HTTP |

**依赖:** axum, tower-http, tonic, shop-proto, shared

---

## user-service

**路径:** `user-service/`  
**端口:** `8881`

**职责:** 用户注册、登录、按 ID 查询。

| RPC | 说明 |
|-----|------|
| `Register` | bcrypt 哈希密码，生成 token |
| `Login` | 校验密码，签发新 token |
| `GetUser` | 按 user_id 查询（不含密码） |

| 模块 | 说明 |
|------|------|
| `repo/user_repo.rs` | SQLite 存用户（bcrypt 密码哈希） |
| `service/user_service.rs` | 实现 `UserService` trait |

**配置 profile:** `user_service`（`listen_addr`, `db_path`）

**依赖:** bcrypt, uuid, tonic, shop-proto, shared

---

## stock-service

**路径:** `stock-service/`  
**端口:** `8882`

**职责:** SKU 库存管理与订单预占/释放。

| RPC | 说明 |
|-----|------|
| `GetStock` | 查询 SKU，返回 total/available |
| `ReserveStock` | 按 order_id 预占（幂等：同一 order+sku 重复 reserved 成功） |
| `ReleaseStock` | 释放预占（按 reservation 记录数量回滚） |

**种子数据:** 启动时写入 `SKU001`（100）、`SKU002`（50）。

| 模块 | 说明 |
|------|------|
| `repo/stock_repo.rs` | SQLite SKU + reservation 模型 |
| `service/stock_service.rs` | 实现 `StockService` trait |

**配置 profile:** `stock_service`（`listen_addr`, `db_path`）

---

## order-service

**路径:** `order-service/`  
**端口:** `8883`

**职责:** 订单生命周期 + Temporal 编排。

| RPC | 说明 |
|-----|------|
| `CreateOrder` | 写 repo → 启动 `CreateOrderWorkflow` |
| `GetOrder` | 查询订单（含 progress） |
| `CancelOrder` | 校验可取消 → 启动 `CancelOrderWorkflow` |
| `ListOrders` | 按 user_id 分页列表 |

| 模块 | 说明 |
|------|------|
| `repo/order_repo.rs` | SQLite 订单 + order_items |
| `service/order_service.rs` | gRPC + Temporal Client |
| `clients.rs` | 按配置连接 user/stock gRPC |
| `temporal/` | Worker、Workflow、Activity |

**配置 profile:** `order_service`（`listen_addr`, `db_path`, `temporal_*`, `*_service_url`）

**进程内并发:** `tokio::select!` 同时运行 gRPC Server 与 Temporal Worker。

**依赖:** temporalio-* 0.4, uuid, tonic, shop-proto, shared, futures

详见 [Temporal 工作流](./temporal.md)。
