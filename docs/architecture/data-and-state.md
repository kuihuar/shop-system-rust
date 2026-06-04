# 数据与状态

## 1. 存储方案总览

| 服务 | 实现 | 数据库文件 | 持久化 |
|------|------|-----------|--------|
| user-service | `UserRepo` + sqlx | `data/user.db` | 是 |
| stock-service | `StockRepo` + sqlx | `data/stock.db` | 是 |
| order-service | `OrderRepo` + sqlx | `data/order.db` | 是 |
| Temporal | dev server | `data/temporal.db` | 是（workflow 历史） |

数据库路径由 figment 配置 `[*_service].db_path` 控制，详见 [配置管理](../development/configuration.md)。

各 repo 持有 `SqlitePool`（`max_connections=1`），schema 在启动时通过 `shared::db::migrate()` 执行。

## 2. user-service 数据模型

```rust
UserRecord {
    id, username, password_hash, created_at
}
```

- 密码：`bcrypt` 哈希，不明文存储
- Token：UUID hex，每次登录/注册生成，**不持久化**（与 Go 版一致）

## 3. stock-service 数据模型

```rust
SkuRecord { sku_id, name, total_qty, reserved_qty }
-- reservations 表: order_id, sku_id, qty, status ('reserved' | 'released')
```

**available_qty** = `total_qty - reserved_qty`

**种子数据**（`migrations/schema.sql` 中 `INSERT OR IGNORE`）:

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

- `orders` 与 `order_items` 分表存储
- 创建订单时 `status = CREATED`，`progress = "created"`，后续由 Temporal Activity 更新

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

由 Activity `set_progress` 写入 repo，供 `GetOrder` 返回：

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

## 7. `shared::db` 工具

`shared/src/db.rs` 提供:

- `open(path)` — 打开 SQLite，自动创建 `data/` 目录
- `migrate(schema)` — 执行 DDL（支持多语句）
- 外键：`PRAGMA foreign_keys = ON`

## 8. `data/` 目录文件

| 文件 | 用途 | 配置/启动 |
|------|------|-----------|
| `user.db` | user-service | `[user_service].db_path` |
| `stock.db` | stock-service | `[stock_service].db_path` |
| `order.db` | order-service | `[order_service].db_path` |
| `temporal.db` | Temporal workflow 历史 | `temporal server start-dev --db-filename data/temporal.db` |

以上文件已在 `.gitignore` 中忽略，不会提交到 Git。
