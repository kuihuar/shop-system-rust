# Temporal 工作流

## 1. 角色说明

| 概念 | 在本项目中的实现 |
|------|------------------|
| **Temporal Server** | 本地 `temporal server start-dev --db-filename data/temporal.db`，`:7233` |
| **Client** | `order-service` 内 `connect_temporal(&cfg)`，地址来自 `[order_service].temporal_url` |
| **Worker** | 与 gRPC Server 同进程，`Worker::new` + `worker.run()` |
| **Task Queue** | `"shop-order"`（`temporal/types.rs::TASK_QUEUE`） |
| **Workflow** |  durable 编排逻辑，不含副作用 |
| **Activity** | 可重试的副作用：DB、gRPC、sleep |

## 2. 目录结构

```
order-service/src/temporal/
├── mod.rs
├── client.rs              # 连接 Temporal Server
├── types.rs               # Input 结构体、Workflow ID helper
├── activities.rs          # OrderActivities（10 个 Activity）
└── workflows/
    ├── mod.rs
    ├── create_order.rs    # CreateOrderWorkflow
    └── cancel_order.rs    # CancelOrderWorkflow
```

## 3. Workflow 列表

### CreateOrderWorkflow

**输入:** `CreateOrderInput { order_id, user_id, items, simulate_pay_fail }`

**步骤:**

1. `set_workflow_id` — 写入 `create-order-{order_id}`
2. `set_progress("validating_user")`
3. `validate_user` — 失败则 `mark_failed`
4. `set_progress("reserving_stock")`
5. `reserve_stock` — 失败则 `mark_failed`
6. `update_status(STOCK_RESERVED)` + `set_progress("stock_reserved")`
7. `update_status(PAYING)` + `set_progress("paying")`
8. `process_payment` — 内部 sleep 2s；`simulate_pay_fail` 则失败
9. 失败：`release_stock` + `mark_failed`
10. 成功：`update_status(PAID)` + `set_progress("paid")`

**Activity 超时:** `ActivityOptions::start_to_close_timeout(30s)`

### CancelOrderWorkflow

**输入:** `CancelOrderInput { order_id }`

**步骤:**

1. `get_order_status` + `get_order_items`
2. 若 status 为 `STOCK_RESERVED` / `PAYING` / `PAID` → `release_stock`
3. `update_status(CANCELLED)` + `set_progress("cancelled")`

## 4. Activity 列表

| Activity | 类型 | 说明 |
|----------|------|------|
| `get_order_status` | 读 repo | 返回 status 字符串 |
| `get_order_items` | 读 repo | 返回 items |
| `set_workflow_id` | 写 repo | 持久化 workflow id |
| `set_progress` | 写 repo | 供 GetOrder 展示 |
| `update_status` | 写 repo | 更新订单状态 |
| `mark_failed` | 写 repo | FAILED + progress failed |
| `validate_user` | gRPC | → user-service GetUser |
| `reserve_stock` | gRPC | → stock-service 逐 SKU |
| `release_stock` | gRPC | → stock-service 逐 SKU |
| `process_payment` | 模拟 | sleep 2s，可选失败 |

**Activity 实现要点（Rust SDK 0.4）:**

- 带状态的 Activity 接收者必须为 `self: Arc<Self>`
- `OrderActivities` 使用 `Arc<Mutex<ExternalClients>>` 共享 gRPC 客户端
- 业务错误通过 `ApplicationFailure::non_retryable(...).into()` 转为 `ActivityError`
- `map_error` 放在 `#[activities]` impl **之外** 的普通 impl 中

## 5. gRPC Handler 与 Temporal 的衔接

**CreateOrder**（`service/order_service.rs`）:

1. 校验参数 → `repo.create`
2. `temporal_client.start_workflow(CreateOrderWorkflow::run, input, WorkflowStartOptions::new(TASK_QUEUE, wf_id))`
3. 立即返回 `order_id`（异步编排）

**CancelOrder:**

1. `repo.get` + `can_cancel`
2. `start_workflow(CancelOrderWorkflow::run, ...)`

## 6. Worker 与 gRPC 并发

`main.rs` 使用 `tokio::select!` 同时运行:

- `worker.run()` — 消费 `shop-order` 队列
- `grpc.serve(addr)` — 对外提供 OrderService gRPC

二者任一退出会结束 select 分支。

## 7. 观测与调试

```bash
# Web UI
open http://localhost:8233

# CLI
temporal workflow list
temporal workflow show --workflow-id create-order-<uuid>
```

Workflow 执行历史可看到每个 Activity 的 schedule/start/complete 事件。

## 8. 遗留代码

`order-service/src/workflow.rs` 保留了注释掉的**非 Temporal** 版 `tokio` 内联编排，仅供对比，当前未使用。
