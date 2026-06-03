# Protobuf 与 gRPC

## 1. IDL 文件

路径: `shop-proto/idl/`

| 文件 | package | 内容 |
|------|---------|------|
| `base.proto` | `shop.base` | `BaseResp { code, message }` |
| `user.proto` | `shop.user` | User 实体 + `UserService` |
| `stock.proto` | `shop.stock` | SkuStock + `StockService` |
| `order.proto` | `shop.order` | Order/OrderItem + `OrderService` |

`user/stock/order` 均 `import "base.proto"`，响应消息第一个字段为 `shop.base.BaseResp base`。

## 2. gRPC 服务定义

### UserService

```protobuf
service UserService {
  rpc Register(RegisterReq) returns (RegisterResp);
  rpc Login(LoginReq) returns (LoginResp);
  rpc GetUser(GetUserReq) returns (GetUserResp);
}
```

### StockService

```protobuf
service StockService {
  rpc GetStock(GetStockReq) returns (GetStockResp);
  rpc ReserveStock(ReserveStockReq) returns (ReserveStockResp);
  rpc ReleaseStock(ReleaseStockReq) returns (ReleaseStockResp);
}
```

### OrderService

```protobuf
service OrderService {
  rpc CreateOrder(CreateOrderReq) returns (CreateOrderResp);
  rpc GetOrder(GetOrderReq) returns (GetOrderResp);
  rpc CancelOrder(CancelOrderReq) returns (CancelOrderResp);
  rpc ListOrders(ListOrdersReq) returns (ListOrdersResp);
}
```

## 3. 代码生成流程

```
idl/*.proto
    │
    ▼  shop-proto/build.rs (tonic_build 0.12)
    │
src/gen/shop.base.rs
src/gen/shop.user.rs    ← 含 message + tonic client/server
src/gen/shop.stock.rs
src/gen/shop.order.rs
    │
    ▼  shop-proto/src/lib.rs (include!)
    │
shop_proto::shop::user::user_service_server::UserService
shop_proto::shop::user::user_service_client::UserServiceClient
...
```

**重新生成:**

```bash
cd shop-proto && cargo build
```

**注意:**

- 生成代码已提交到 Git，日常改 proto 后需重新 build 并提交 `src/gen/`
- `shop-proto` 使用 edition 2021；其余 crate 使用 edition 2024
- 全 workspace tonic 版本应对齐 **0.12**（与 prost 0.13 匹配）

## 4. Rust 中的使用方式

**实现 gRPC Server:**

```rust
use shop_proto::shop::user::user_service_server::{UserService, UserServiceServer};

#[tonic::async_trait]
impl UserService for GrpcUserService { ... }

Server::builder()
    .add_service(UserServiceServer::new(svc))
    .serve(addr)
    .await?;
```

**gRPC Client:**

```rust
use shop_proto::shop::user::user_service_client::UserServiceClient;

let mut client = UserServiceClient::connect("http://127.0.0.1:8881").await?;
let resp = client.register(RegisterReq { ... }).await?.into_inner();
```

## 5. BaseResp 约定

所有业务 Response 均检查:

```rust
if let Some(base) = resp.base {
    if base.code != 0 {
        // 业务错误，非 transport 错误
    }
}
```

`code == 0` 表示成功；非零见 [错误码规范](./error-codes.md)。

## 6. 与 Go/Thrift 版对比

| 项目 | Go shop-system | Rust shop-system-rust |
|------|----------------|------------------------|
| IDL | Thrift (.thrift) | Protobuf (.proto) |
| RPC 框架 | Kitex | tonic |
| 类型命名 | Thrift 生成 | prost 生成（snake_case 字段） |

API 语义对齐，IDL 格式不同。
