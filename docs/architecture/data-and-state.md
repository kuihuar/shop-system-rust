# 数据与状态

## 1. 存储方案总览

| 服务 | 当前实现 | 数据结构 | 持久化 |
|------|----------|----------|--------|
| user-service | `UserRepo` | `HashMap` + bcrypt | 否（内存） |
| stock-service | `StockRepo` | SKU + reservation `HashMap` | 否（内存） |
| order-service | `OrderRepo` | `HashMap<String, OrderRecord>` | 否（内存） |
| shared | `db` 模块 | sqlx SQLite API | **未接入** |

所有 repo 使用 `Arc<Mutex<RepoInner>>` 保证多线程/异步并发安全。

**影响:** 任意服务重启后数据清空；Temporal 中正在运行的 Workflow 可能因 Activity 读不到订单而失败。

## 2. user-service 数据模型

```rust
UserRecord {
    id, username, password_hash, created_at
}
// tokens: token -> user_id（登录/注册时写入）
```

- 密码：`bcrypt` 哈希，不明文存储
- Token：UUID hex，每次登录/注册生成新 token

## 3. stock-service 数据模型

```rust
SkuRecord { sku_id, name, total_qty, reserved_qty }
Reservation { qty, status: Reserved | Released }
// key: (order_id, sku_id)
```

**available_qty** = `total_qty - reserved_qty`

**种子数据:**

| SKU | 名称 | 总量 |
|-----|------|------|
| SKU001 | Widget A | 100 |
| SKU002 | Widget B | 50 |

## 4. order-service 数据模型

```rust
OrderRecord {
    id, user_id, status, workflow_id, pay_fail,
    progress, items[], created_at, updated_at
}

OrderItemRecord { sku_id, qty, price }
```

创建订单时 `status = CREATED`，`progress = "created"`，后续由 Temporal Activity 更新。

## 5. 订单状态机

定义于 `shared/src/model/order_status.rs`:

| 状态 | 字符串 | 说明 |
|------|--------|------|
| Created | `CREATED` | 刚创建 |
| StockReserved | `STOCK_RESERVED` | 库存已预占 |
| Paying | `PAYING` | 支付中 |
| Paid | `PAID` | 支付成功 |
| Cancelled | `CANCELLED` | 已取消 |
| Failed | `FAILED` | 失败（校验/库存/支付） |

**可取消状态**（`can_cancel()`）:

- CREATED, STOCK_RESERVED, PAYING, PAID

不可取消: CANCELLED, FAILED

## 6. Progress 字段

非 Temporal Query，而是由 Activity `set_progress` 写入 repo，供 `GetOrder` 返回：

| progress 值 | 阶段 |
|-------------|------|
| `created` | 订单入库 |
| `validating_user` | 校验用户 |
| `reserving_stock` | 预占库存 |
| `stock_reserved` | 库存已占 |
| `paying` | 支付中 |
| `paid` | 完成 |
| `failed` | 失败 |
| `cancelled` | 已取消 |

## 7. 未来 SQLite 接入（shared::db）

`shared/src/db.rs` 提供:

- `open(path)` — 打开 SQLite
- `migrate(schema_path)` — 执行 schema SQL
- `with_tx` — 事务封装

Go 版使用 `data/user.db`、`data/stock.db`、`data/order.db` 及 `migrations/` 下 schema。Rust 版已接入 SQLite，**Temporal Workflow 逻辑无需改动**。

## 8. `data/` 目录文件

| 文件 | 用途 | 启动方式 |
|------|------|----------|
| `user.db` | user-service | `cargo run -p user-service` |
| `stock.db` | stock-service | `cargo run -p stock-service` |
| `order.db` | order-service | `cargo run -p order-service` |
| `temporal.db` | Temporal workflow 历史 | `temporal server start-dev --db-filename data/temporal.db` |

以上文件已在 `.gitignore` 中忽略，不会提交到 Git。
