# 错误码规范

## 1. 定义位置

`shared/src/errno.rs`

## 2. 错误码表

| 常量 | 值 | message | 典型场景 |
|------|-----|---------|----------|
| `OK` | 0 | ok | 成功 |
| `ERR_INTERNAL` | 10001 | internal error | 未预期错误、gRPC transport 失败 |
| `ERR_INVALID_PARAM` | 10002 | invalid parameter | 参数为空、qty≤0 |
| `ERR_NOT_FOUND` | 10003 | not found | 用户/订单/SKU 不存在 |
| `ERR_UNAUTHORIZED` | 10004 | unauthorized | 登录密码错误 |
| `ERR_CONFLICT` | 10005 | conflict | 用户已存在、订单不可取消 |
| `ERR_INSUFFICIENT` | 10006 | insufficient stock | 库存不足 |

与 Go 版 `shared/errno` 保持一致。

## 3. 各层使用方式

### 微服务内部

每个服务定义 `AppError` 枚举，`to_code_msg()` 映射到 errno:

```rust
AppError::NotFound => (errno::ERR_NOT_FOUND, errno::message(...).to_string())
```

gRPC Handler 返回 **HTTP 200 的 gRPC OK**，在 `BaseResp.code` 中携带业务错误码（非 gRPC Status error）。

### Gateway HTTP 状态码映射

参考 Go gateway `handler.go`:

| 场景 | HTTP Status |
|------|-------------|
| 参数/业务错误（Register/CreateOrder） | 400 |
| 登录失败 | 401 |
| 资源不存在（GetStock/GetOrder） | 404 |
| 取消冲突 | 409 |
| gRPC 连接/transport 失败 | 500 |

JSON body 始终含 `code` 字段（int）。

## 4. Temporal Activity 错误

Activity 内业务失败:

```rust
ApplicationFailure::non_retryable(anyhow!(...)).into()  // ActivityError
```

支付失败等可预期错误使用 non_retryable，避免无意义重试。

Workflow 内对 Activity 结果 `.is_err()` 时走补偿分支（如 `mark_failed`、`release_stock`）。

## 5. 规划错误码（未实现）

以下错误码为 [微服务治理](../architecture/service-governance.md) 中限流/降级方案的**设计预留**，当前 `shared/src/errno.rs` **尚未定义**。

| 常量（规划） | 值 | message | 典型场景 | HTTP |
|--------------|-----|---------|----------|------|
| `ERR_RATE_LIMITED` | 10007 | rate limited | Gateway / gRPC 限流 | 429 |
| `ERR_UNAVAILABLE` | 10008 | service unavailable | 下游熔断、超时、过载 | 503 |

实现时需同步更新 `shared/src/errno.rs`、Gateway handler 映射与本文档错误码表。
