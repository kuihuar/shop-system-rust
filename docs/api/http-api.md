# HTTP API（Gateway）

Base URL: `http://127.0.0.1:8080`

## 通用响应

**成功:**

```json
{
  "code": 0,
  "message": "ok",
  "data": { }
}
```

**失败:**

```json
{
  "code": 10002,
  "message": "invalid parameter"
}
```

## 接口列表

### POST /api/v1/users/register

注册新用户。

**Request:**

```json
{
  "username": "alice",
  "password": "pass123"
}
```

**Response data:**

```json
{
  "user_id": 1,
  "token": "uuid-string"
}
```

---

### POST /api/v1/user/login

用户登录。

> 注意：当前 Rust gateway 路径为 `/api/v1/user/login`（单数 user），Go 版为 `/api/v1/users/login`。

**Request:** 同 register

**Response data:** 同 register

---

### GET /api/v1/stock/{sku_id}

查询 SKU 库存。

**Response data:**

```json
{
  "sku_id": "SKU001",
  "name": "Widget A",
  "total_qty": 100,
  "available_qty": 100
}
```

---

### POST /api/v1/orders

创建订单（触发 Temporal CreateOrderWorkflow）。

**Request:**

```json
{
  "user_id": 1,
  "simulate_pay_fail": false,
  "items": [
    { "sku_id": "SKU001", "qty": 1, "price": 100 }
  ]
}
```

- `price` 省略或 ≤0 时，order-service 默认 100

**Response data:**

```json
{
  "order_id": "uuid-string"
}
```

订单异步编排，约 2 秒后可通过 GetOrder 看到 `PAID` 或 `FAILED`。

---

### GET /api/v1/orders/{id}

查询单个订单。

**Response data:** Order 对象（含 status、progress、items、workflow_id 等）

---

### GET /api/v1/orders

分页列表。

**Query:**

| 参数 | 说明 | 默认 |
|------|------|------|
| user_id | 用户 ID | 必填 |
| page | 页码 | 1 |
| page_size | 页大小 | 10 |

**Response data:**

```json
{
  "orders": [ ... ],
  "total": 1
}
```

---

### POST /api/v1/orders/{id}/cancel

取消订单（触发 CancelOrderWorkflow）。

**Response data:**

```json
{
  "cancelled": true
}
```

## curl 示例

```bash
# 注册
curl -X POST http://127.0.0.1:8080/api/v1/users/register \
  -H 'Content-Type: application/json' \
  -d '{"username":"alice","password":"pass123"}'

# 查库存
curl http://127.0.0.1:8080/api/v1/stock/SKU001

# 下单
curl -X POST http://127.0.0.1:8080/api/v1/orders \
  -H 'Content-Type: application/json' \
  -d '{"user_id":1,"items":[{"sku_id":"SKU001","qty":1,"price":100}]}'

# 查单
curl http://127.0.0.1:8080/api/v1/orders/<order_id>

# 模拟支付失败
curl -X POST http://127.0.0.1:8080/api/v1/orders \
  -H 'Content-Type: application/json' \
  -d '{"user_id":1,"simulate_pay_fail":true,"items":[{"sku_id":"SKU001","qty":1}]}'
```

## CORS

Gateway 配置了 `CorsLayer`，允许任意 Origin/Method/Header，便于前端调试。
