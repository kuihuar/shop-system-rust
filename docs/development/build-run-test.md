# 构建、运行与验证

## 1. 环境要求

- Rust 1.75+（edition 2024）
- Temporal CLI：`brew install temporal`
- 可选：`brew install protobuf`（shop-proto 编译）
- 可选：`brew install grpcurl`（直连 gRPC 调试）

## 2. 编译

```bash
cd /Users/jianfenliu/Workspace/shop-system-rust

# 全 workspace
cargo build

# 单服务
cargo build -p gateway
cargo build -p user-service
cargo build -p stock-service
cargo build -p order-service

# 检查（不产出二进制）
cargo check

# 测试
cargo test
cargo test -p shared
```

## 3. 重新生成 Protobuf

```bash
cd shop-proto && cargo build
```

修改 `idl/*.proto` 后执行，并提交 `src/gen/` 变更。

## 4. 启动顺序

**终端 1 — Temporal**

```bash
# 在项目根目录执行；workflow 历史写入 data/temporal.db
temporal server start-dev --db-filename data/temporal.db
# gRPC :7233, UI http://localhost:8233
```

若在 Workspace 上级目录启动，使用：

```bash
temporal server start-dev --db-filename shop-system-rust/data/temporal.db
```

**终端 2 — user-service**

```bash
cargo run -p user-service
# listening on 0.0.0.0:8881
```

**终端 3 — stock-service**

```bash
cargo run -p stock-service
# listening on 0.0.0.0:8882
```

**终端 4 — order-service**

```bash
cargo run -p order-service
# gRPC :8883 + Temporal Worker (shop-order)
```

**终端 5 — gateway**

```bash
cargo run -p gateway
# listening on 0.0.0.0:8080
```

## 5. 健康检查

```bash
lsof -i :7233 -i :8080 -i :8881 -i :8882 -i :8883
```

## 6. 端到端验证（HTTP，推荐）

```bash
# 1. 注册
curl -s -X POST http://127.0.0.1:8080/api/v1/users/register \
  -H 'Content-Type: application/json' \
  -d '{"username":"alice","password":"pass123"}'

# 2. 查库存
curl -s http://127.0.0.1:8080/api/v1/stock/SKU001

# 3. 下单
curl -s -X POST http://127.0.0.1:8080/api/v1/orders \
  -H 'Content-Type: application/json' \
  -d '{"user_id":1,"items":[{"sku_id":"SKU001","qty":1,"price":100}]}'

# 4. 查单（替换 ORDER_ID，等待 2~3 秒）
curl -s http://127.0.0.1:8080/api/v1/orders/ORDER_ID

# 5. 取消
curl -s -X POST http://127.0.0.1:8080/api/v1/orders/ORDER_ID/cancel

# 6. 支付失败场景
curl -s -X POST http://127.0.0.1:8080/api/v1/orders \
  -H 'Content-Type: application/json' \
  -d '{"user_id":1,"simulate_pay_fail":true,"items":[{"sku_id":"SKU001","qty":1}]}'
```

期望：

- 正常单：`status=PAID`, `progress=paid`, SKU001 available 减少后恢复（若取消）
- 失败单：`status=FAILED`, `progress=failed`

## 7. gRPC 直连验证（可选）

```bash
grpcurl -plaintext -import-path shop-proto/idl -proto user.proto \
  -d '{"username":"bob","password":"pass123"}' \
  127.0.0.1:8881 shop.user.UserService/Register
```

## 8. Temporal 验证

- Web UI: http://localhost:8233
- 搜索 Workflow ID: `create-order-<uuid>` 或 `cancel-order-<uuid>`
- CLI:

```bash
temporal workflow list
temporal workflow show --workflow-id create-order-<uuid>
```

## 9. 常见问题

| 现象 | 排查 |
|------|------|
| order 创建后一直 CREATED | Temporal 未启动或 Worker 未运行 |
| connection refused 8881 | user-service 未启动 |
| workflow start 失败 | 检查 7233 Temporal、namespace default |
| 重启后用户/订单丢失 | 检查各服务是否使用 `data/*.db`；Temporal 需带 `--db-filename` |
| gateway 404 login | 确认路径 `/api/v1/user/login`（非 users） |

## 10. 与 Go 版启动对照

Go 版 README:

```bash
temporal server start-dev --db-filename shop-system-rust/data/temporal.db
go run ./app/user
go run ./app/stock
go run ./app/order
go run ./app/gateway
./scripts/seed.sh
```

Rust 版用 `cargo run -p <crate>` 替代，无 seed 脚本时需手动 curl 注册。
