# 配置管理（figment）

本项目使用 [figment](https://docs.rs/figment) 统一管理各服务配置，对标 Go 版的 **viper** 多源合并模式。

## 1. 配置文件位置

```
shop-system-rust/
├── config/
│   ├── default.toml    # 默认值（进 Git）
│   └── local.toml      # 本地覆盖（.gitignore，不进 Git）
└── shared/src/config.rs
```

**重要：** 各服务需从**项目根目录**启动（`cargo run -p <crate>`），才能正确读取 `config/`。

可通过环境变量指定配置目录：

```bash
export SHOP_CONFIG_DIR=config   # 默认即为 config
```

## 2. 加载顺序

后者覆盖前者：

1. `config/default.toml` 中对应 profile 段
2. `config/local.toml`（若存在）
3. 环境变量 `SHOP_<PROFILE>__<KEY>`（双下划线分隔层级）
4. 兼容旧版单服务环境变量（见下文）

实现见 `shared::config::load(profile)`。

## 3. Profile 与各服务

| Profile | 服务 | Config 类型 |
|---------|------|-------------|
| `gateway` | gateway | `GatewayConfig` |
| `user_service` | user-service | `UserServiceConfig` |
| `stock_service` | stock-service | `StockServiceConfig` |
| `order_service` | order-service | `OrderServiceConfig` |

各服务 `main.rs` 示例：

```rust
let cfg: UserServiceConfig = shared::config::load("user_service")?;
```

## 4. 配置项说明

### `[gateway]`

| 键 | 默认值 | 说明 |
|----|--------|------|
| `listen_addr` | `0.0.0.0:8080` | HTTP 监听地址 |
| `user_service_url` | `http://127.0.0.1:8881` | user gRPC 地址 |
| `stock_service_url` | `http://127.0.0.1:8882` | stock gRPC 地址 |
| `order_service_url` | `http://127.0.0.1:8883` | order gRPC 地址 |

### `[user_service]`

| 键 | 默认值 | 说明 |
|----|--------|------|
| `listen_addr` | `0.0.0.0:8881` | gRPC 监听地址 |
| `db_path` | `sqlite://data/user.db?mode=rwc` | SQLite 连接串 |

### `[stock_service]`

| 键 | 默认值 | 说明 |
|----|--------|------|
| `listen_addr` | `0.0.0.0:8882` | gRPC 监听地址 |
| `db_path` | `sqlite://data/stock.db?mode=rwc` | SQLite 连接串 |

### `[order_service]`

| 键 | 默认值 | 说明 |
|----|--------|------|
| `listen_addr` | `0.0.0.0:8883` | gRPC 监听地址 |
| `db_path` | `sqlite://data/order.db?mode=rwc` | SQLite 连接串 |
| `temporal_url` | `http://127.0.0.1:7233` | Temporal Server 地址 |
| `temporal_namespace` | `default` | Temporal namespace |
| `user_service_url` | `http://127.0.0.1:8881` | Activity 调 user |
| `stock_service_url` | `http://127.0.0.1:8882` | Activity 调 stock |

## 5. 环境变量覆盖

前缀 `SHOP_`，双下划线 `__` 表示 profile 与字段：

```bash
# 覆盖 user_service.db_path
export SHOP_USER_SERVICE__DB_PATH=sqlite://data/user.db?mode=rwc

# 覆盖 gateway 监听地址
export SHOP_GATEWAY__LISTEN_ADDR=0.0.0.0:8080

# 覆盖 order_service Temporal 地址
export SHOP_ORDER_SERVICE__TEMPORAL_URL=http://127.0.0.1:7233
```

命名规则：`SHOP_{PROFILE大写}__{字段大写}`，profile 中 `_` 保留（如 `USER_SERVICE`）。

## 6. 本地覆盖文件

创建 `config/local.toml`（已被 `.gitignore` 忽略）：

```toml
[user_service]
db_path = "sqlite://data/user-dev.db?mode=rwc"

[gateway]
listen_addr = "127.0.0.1:8080"
```

## 7. 兼容旧环境变量

迁移期间仍支持：

| 旧变量 | 等价 figment 覆盖 |
|--------|-------------------|
| `USER_DB_PATH` | `user_service.db_path` |
| `STOCK_DB_PATH` | `stock_service.db_path` |
| `ORDER_DB_PATH` | `order_service.db_path` |

## 8. 与 Go viper 对照

| 能力 | Go (viper) | Rust (figment) |
|------|------------|----------------|
| 默认 TOML | `ReadInConfig` | `Toml::file(...).nested()` |
| 本地覆盖 | 多文件 merge | `local.toml` merge |
| 环境变量 | `AutomaticEnv` | `Env::prefixed("SHOP_").split("__")` |
| 反序列化到 struct | `Unmarshal` | `figment.extract::<T>()` |
| 按服务/profile 选段 | 手动或 key 前缀 | `figment.select("user_service")` |

## 9. 常见问题

| 现象 | 排查 |
|------|------|
| 启动报 `MissingField` | 是否在项目根目录运行；`config/default.toml` 是否存在 |
| 改了 env 不生效 | 检查变量名是否为 `SHOP_USER_SERVICE__DB_PATH`（双下划线） |
| 本地配置不生效 | 确认文件名为 `config/local.toml` 且路径正确 |
| K8s 部署 | ConfigMap 挂载 `default.toml` 或直接用 env 注入 |

## 11. 规划配置项（未实现）

以下配置段为 [微服务治理](../architecture/service-governance.md) 文档中的**设计预留**，当前 `shared/src/config.rs` 与 `config/default.toml` **尚未包含**，仅供后续实现参考。

### `[rate_limit]`（规划）

| 键 | 建议默认值 | 说明 |
|----|------------|------|
| `enabled` | `false` | 是否启用限流 |
| `global_rps` | `100` | Gateway 全局限流（req/s） |
| `per_ip_rps` | `20` | 按客户端 IP 限流（req/s） |

```toml
# 规划示例 — 当前无效
[rate_limit]
enabled = true
global_rps = 100
per_ip_rps = 20
```

环境变量（规划）：`SHOP_RATE_LIMIT__GLOBAL_RPS=100`

### `[resilience]`（规划）

| 键 | 建议默认值 | 说明 |
|----|------------|------|
| `grpc_timeout_secs` | `10` | 出站 gRPC 请求超时 |
| `retry_max` | `2` | 幂等读请求最大重试次数 |
| `circuit_breaker_threshold` | `5` | 连续失败次数触发熔断 |

```toml
# 规划示例 — 当前无效
[resilience]
grpc_timeout_secs = 10
retry_max = 2
circuit_breaker_threshold = 5
```

实现时需：在 `shared/src/config.rs` 增加 struct、`load("rate_limit")` / `load("resilience")`，并在 gateway / clients 中消费。

## 10. 扩展新配置项

1. 在 `config/default.toml` 对应 profile 增加字段
2. 在 `shared/src/config.rs` 的 struct 增加字段（`Deserialize`）
3. 在服务代码中使用 `cfg.new_field`
4. 更新本文档配置项表
