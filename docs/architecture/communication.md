# 通信与业务流程

## 1. 整体通信拓扑

```mermaid
flowchart TB
    Client[HTTP Client]
    GW[gateway :8080]
    US[user-service :8881]
    SS[stock-service :8882]
    OS[order-service :8883]
    TS[Temporal :7233]

    Client -->|REST JSON| GW
    GW -->|gRPC| US
    GW -->|gRPC| SS
    GW -->|gRPC| OS
    OS -->|start_workflow| TS
    TS -->|poll shop-order| OS
    OS -->|Activity: validate_user| US
    OS -->|Activity: reserve/release| SS
```

## 2. Gateway → 后端 gRPC 映射

| HTTP 方法与路径 | gRPC 服务与方法 | 后端端口 |
|----------------|-----------------|----------|
| `POST /api/v1/users/register` | `shop.user.UserService/Register` | 8881 |
| `POST /api/v1/user/login` | `shop.user.UserService/Login` | 8881 |
| `GET /api/v1/stock/{sku_id}` | `shop.stock.StockService/GetStock` | 8882 |
| `POST /api/v1/orders` | `shop.order.OrderService/CreateOrder` | 8883 |
| `GET /api/v1/orders?user_id=&page=&page_size=` | `shop.order.OrderService/ListOrders` | 8883 |
| `GET /api/v1/orders/{id}` | `shop.order.OrderService/GetOrder` | 8883 |
| `POST /api/v1/orders/{id}/cancel` | `shop.order.OrderService/CancelOrder` | 8883 |

**响应格式（Gateway）:**

成功:

```json
{ "code": 0, "message": "ok", "data": { ... } }
```

失败:

```json
{ "code": 10002, "message": "invalid parameter" }
```

**gRPC 响应（各微服务）:** 每个 Response 内嵌 `shop.base.BaseResp { code, message }`，业务字段与 Go 版一致。

## 3. 用户注册/登录流程

```mermaid
sequenceDiagram
    participant C as Client
    participant G as gateway
    participant U as user-service

    C->>G: POST /users/register
    G->>U: Register(username, password)
    U->>U: bcrypt hash + 写入 SQLite + 生成 token
    U-->>G: BaseResp + user_id + token
    G-->>C: JSON { code:0, data:{ user_id, token } }
```

登录流程类似，密码错误返回 `ERR_UNAUTHORIZED`（10004）。

## 4. 创建订单流程（Temporal）

```mermaid
sequenceDiagram
    participant C as Client
    participant G as gateway
    participant O as order-service gRPC
    participant T as Temporal
    participant W as Worker/Workflow
    participant U as user-service
    participant S as stock-service

    C->>G: POST /orders
    G->>O: CreateOrder
    O->>O: repo.create (status=CREATED)
    O->>T: start CreateOrderWorkflow
    O-->>G: order_id
    G-->>C: { order_id }

    T->>W: CreateOrderWorkflow task
    W->>W: set_workflow_id, set_progress
    W->>U: Activity validate_user
    W->>S: Activity reserve_stock
    W->>W: update STOCK_RESERVED → PAYING
    W->>W: Activity process_payment (sleep 2s)
    alt 支付成功
        W->>W: update PAID, progress=paid
    else simulate_pay_fail
        W->>S: Activity release_stock
        W->>W: mark_failed
    end
```

**Workflow ID:** `create-order-{order_id}`（`temporal/types.rs` 中 `create_order_workflow_id()`）

**Progress 字段变化:** `validating_user` → `reserving_stock` → `stock_reserved` → `paying` → `paid` 或 `failed`

## 5. 取消订单流程

```mermaid
sequenceDiagram
    participant C as Client
    participant G as gateway
    participant O as order-service
    participant T as Temporal
    participant W as CancelOrderWorkflow
    participant S as stock-service

    C->>G: POST /orders/{id}/cancel
    G->>O: CancelOrder
    O->>O: 校验 can_cancel(status)
    O->>T: start CancelOrderWorkflow
    O-->>G: ok
    T->>W: CancelOrderWorkflow
    W->>W: get_order_status + get_order_items
    alt STOCK_RESERVED / PAYING / PAID
        W->>S: release_stock
    end
    W->>W: update CANCELLED, progress=cancelled
```

**Workflow ID:** `cancel-order-{order_id}`

## 6. 库存预占与释放

- **ReserveStock:** order-service Activity 对每个 `OrderItem` 调用 stock-service
- **ReleaseStock:** 支付失败补偿或取消订单时调用；release 使用 reservation 内记录的数量，非请求 qty
- **幂等:** 同一 `(order_id, sku_id)` 重复 reserve（status=reserved）直接成功

## 7. 与 Go 版流程差异

| 点 | Go | Rust 当前 |
|----|-----|-----------|
| 下单编排 | Temporal Go SDK | Temporal Rust SDK 0.4 |
| 支付失败 | Release + Failed | 相同 |
| 取消已支付订单 | Refund + Release | 仅 Release |
| GetOrder progress | Temporal Query | repo 中 progress 字段（Activity 写入） |
| 数据 | SQLite 持久化 | SQLite（`data/*.db`） |
| 配置 | viper | figment（`config/default.toml`） |

## 8. 服务寻址方式

本项目**不使用** Consul / Nacos 等注册中心，采用 **figment 静态 URL** 点对点连接。

```mermaid
sequenceDiagram
    participant GW as gateway
    participant CFG as config_default.toml
    participant US as user-service

    Note over GW: 启动时
    GW->>CFG: load gateway profile
    CFG-->>GW: user_service_url=http://127.0.0.1:8881
    GW->>US: Channel connect once
    Note over GW,US: 运行期不刷新地址
```

| 调用方 | 配置键 | 默认值 |
|--------|--------|--------|
| gateway → user | `gateway.user_service_url` | `http://127.0.0.1:8881` |
| gateway → stock | `gateway.stock_service_url` | `http://127.0.0.1:8882` |
| gateway → order | `gateway.order_service_url` | `http://127.0.0.1:8883` |
| order Activity → user/stock | `order_service.user_service_url` 等 | 同上 |

实现位置：

- [`gateway/src/clients.rs`](../../gateway/src/clients.rs) — 启动时 `Channel::from_shared(...).connect()`
- [`order-service/src/clients.rs`](../../order-service/src/clients.rs) — 同上

**当前未实现：** 动态服务发现、多实例负载均衡、连接失败自动切换。

生产环境推荐与进阶选型见 [微服务治理 — 服务注册与发现](./service-governance.md#3-服务注册与发现)。
