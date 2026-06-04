# 微服务治理

本文说明 **shop-system-rust** 在服务注册/发现、限流、降级与韧性方面的**当前实现**与**推荐技术选型**。与 [可观测性](../development/observability.md) 类似，以架构与落地方案为主，**治理相关代码尚未实现**的部分会明确标注。

## 1. 范围与术语

### 1.1 本文覆盖

| 治理项 | 说明 |
|--------|------|
| **服务注册/发现** | 微服务实例如何被寻址、连接 |
| **限流** | 保护 gateway / gRPC 不被流量打垮 |
| **降级与韧性** | 超时、重试、熔断、兜底响应 |

### 1.2 术语澄清（避免混淆）

| 名称 | 含义 | 是否「微服务注册」 |
|------|------|-------------------|
| `POST /api/v1/users/register` | 用户注册（业务 API） | 否 |
| axum 路由注册 | HTTP 路由表挂载 | 否 |
| Temporal `register_workflow` / `register_activities` | Worker 向 Temporal 注册工作流/活动 | 否 |
| **服务注册（本文）** | 微服务实例地址写入注册中心或可被客户端发现 | 是 |

### 1.3 总览

```mermaid
flowchart TB
    subgraph current [当前已实现]
        Figment[figment_static_URL]
        GW[gateway_axum]
        Tonic[tonic_gRPC]
        Saga[Temporal_Saga_compensation]
        OTelDegrade[telemetry_enabled_false]
    end

    subgraph recommended [推荐选型_未实现]
        K8sDNS[K8s_Service_DNS]
        GovHTTP[tower_governor_gateway]
        GovGRPC[tonic_interceptor_quota]
        TowerRes[tower_timeout_retry_breaker]
        Edge[nginx_envoy_edge_limit]
    end

    Figment --> GW --> Tonic
    GW -.->|"推荐生产"| K8sDNS
    GW -.-> GovHTTP
    Tonic -.-> GovGRPC
    Tonic -.-> TowerRes
    GW -.-> Edge
```

---

## 2. 当前架构

### 2.1 静态拓扑

本项目采用 **配置驱动的点对点 gRPC**：gateway 与 order-service 在启动时按固定 URL 连接后端，各服务只 `bind(listen_addr)`，**不向注册中心上报**。

```mermaid
flowchart LR
    Client[HTTP_Client]
    GW[gateway_8080]
    US[user-service_8881]
    SS[stock-service_8882]
    OS[order-service_8883]
    TMP[Temporal_7233]

    Client --> GW
    GW -->|"static URL"| US
    GW -->|"static URL"| SS
    GW -->|"static URL"| OS
    OS -->|"static URL"| US
    OS -->|"static URL"| SS
    OS --> TMP
```

| 项 | 实现 | 代码 |
|----|------|------|
| 寻址 | 静态 URL | [`config/default.toml`](../../config/default.toml) |
| 加载 | figment profile + env | [`shared/src/config.rs`](../../shared/src/config.rs) |
| Gateway 出站 | 启动时 `Channel::connect` 一次 | [`gateway/src/clients.rs`](../../gateway/src/clients.rs) |
| Order 出站 | 同上 | [`order-service/src/clients.rs`](../../order-service/src/clients.rs) |
| 服务自注册 | 无 | 各 service `main.rs` 仅 `serve(listen_addr)` |

详见 [通信与流程 — 服务寻址方式](./communication.md#8-服务寻址方式)。

### 2.2 已有失败处理（不等于降级）

| 类型 | 已有能力 | 是否算「服务降级」 |
|------|----------|-------------------|
| **Temporal Saga 补偿** | `mark_failed` / `release_stock` | 否 — 工作流失败补偿 |
| **Gateway 错误映射** | gRPC 失败 → HTTP 500 | 否 — 无兜底响应 |
| **OTel 关闭** | `telemetry.enabled = false` | 否 — [可观测性降级](../development/observability.md#9-关闭--降级) |

### 2.3 治理相关已具备能力

| 能力 | 状态 | 位置 |
|------|------|------|
| 统一配置 | 已实现 | figment + [`shared/src/config.rs`](../../shared/src/config.rs) |
| 分布式 Trace | 已实现 | [`shared/src/telemetry/`](../../shared/src/telemetry/) |
| 统一错误码 | 已实现 | [`shared/src/errno.rs`](../../shared/src/errno.rs) |
| 工作流补偿 | 已实现 | Temporal（order-service） |

---

## 3. 服务注册与发现

### 3.1 当前：figment 静态 URL

**本地 / 练习环境保持现状即可。**

配置示例（[`config/default.toml`](../../config/default.toml)）：

```toml
[gateway]
user_service_url = "http://127.0.0.1:8881"
stock_service_url = "http://127.0.0.1:8882"
order_service_url = "http://127.0.0.1:8883"

[order_service]
user_service_url = "http://127.0.0.1:8881"
stock_service_url = "http://127.0.0.1:8882"
```

覆盖方式：

```bash
export SHOP_GATEWAY__USER_SERVICE_URL=http://127.0.0.1:8881
```

**特点：**

- 启动时连接一次，无动态刷新、无负载均衡、无健康检查选实例
- 与 Go 版固定端口（8080 / 8881–8883）一致，适合练习

**当前未实现：**

- Consul / etcd / Nacos / Eureka
- 多实例轮询、客户端重连

### 3.2 推荐：K8s Service + DNS（生产默认）

| 场景 | 推荐 | Rust 侧 |
|------|------|---------|
| K8s 部署 | Service 名 + 端口 | ConfigMap / env 注入 `http://user-service:8881` |
| 多实例 | K8s Service + readiness probe | 平台做负载均衡，应用仍用单一 Service URL |
| 额外 Rust 依赖 | 无 | 继续 `Channel::from_shared(url)` |

部署示意：

```yaml
# ConfigMap 或 env
SHOP_GATEWAY__USER_SERVICE_URL: "http://user-service:8881"
SHOP_GATEWAY__STOCK_SERVICE_URL: "http://stock-service:8882"
SHOP_GATEWAY__ORDER_SERVICE_URL: "http://order-service:8883"
```

readiness probe 示例（文档参考，未纳入 deploy）：

```yaml
readinessProbe:
  tcpSocket:
    port: 8881
  initialDelaySeconds: 5
  periodSeconds: 10
```

### 3.3 可选：Consul / Nacos + tonic resolver（进阶）

适合需要独立注册中心、多环境动态上下线的场景。

| 组件 | 作用 |
|------|------|
| Consul / Nacos | 服务实例注册、健康检查、DNS 或 HTTP API |
| tonic | 自定义 `Endpoint` 或定期刷新 `Channel` |

**相对当前代码的改造要点（设计级，未实现）：**

1. 各 service 启动后向 Consul 注册 `listen_addr` + 健康检查
2. gateway `GrpcClients` 从「启动 connect 一次」改为「resolver 解析实例列表 + 失败重连」
3. 可选 crate：`consul` client 或 HTTP 调 Nacos Open API

**本阶段不推荐：** etcd 直连、Eureka — 对练习项目过重。

---

## 4. 限流

### 4.1 当前：无

Gateway 仅有 `CorsLayer` + `TraceLayer`；gRPC interceptor 仅 OTel trace 传播（[`shared/src/telemetry/grpc.rs`](../../shared/src/telemetry/grpc.rs)）。

全仓库无 HTTP 429、governor、按 IP/用户配额等实现。

### 4.2 限流分层（推荐）

```mermaid
flowchart TB
    Client[Client]
    Edge[nginx_Envoy_可选]
    GW[gateway_tower_governor]
    Svc[gRPC_server_interceptor]

    Client --> Edge
    Edge -->|"limit_req"| GW
    GW -->|"global_rps_per_ip"| Svc
```

| 层级 | 推荐 crate / 组件 | 落点 | 策略示例 |
|------|---------------------|------|----------|
| **HTTP 入口（首选）** | **`tower-governor`**（基于 `governor`） | [`gateway/src/main.rs`](../../gateway/src/main.rs) axum layer | 全局 100 req/s；按 IP 20 req/s |
| **gRPC 服务端** | tonic **`server_interceptor`** | 新建 `shared/src/limit/grpc.rs` 或扩展现有 interceptor | 超限 → `Status::resource_exhausted` |
| **gRPC 客户端** | 一般不限流 | — | 由网关 + 服务端承担 |
| **边缘（可选）** | nginx `limit_req` / Envoy local rate limit | `deploy/nginx.conf` 示例 | 与应用解耦，保护 gateway |

**选型理由：** 项目已用 axum + tower-http；`tower-governor` 与 tower 生态一致。Go 版常用 hertz 中间件 / Sentinel；Rust 侧等价方案为 gateway 层 governor + gRPC interceptor。

### 4.3 配置项设计（未实现）

规划 figment 段 `[rate_limit]`，详见 [配置管理 — 规划配置项](../development/configuration.md#11-规划配置项未实现)：

```toml
[rate_limit]
enabled = true
global_rps = 100
per_ip_rps = 20
```

环境变量：`SHOP_RATE_LIMIT__GLOBAL_RPS=100`

### 4.4 响应约定（未实现）

| 场景 | HTTP | JSON `code` | gRPC |
|------|------|-------------|------|
| 限流 | **429** | `ERR_RATE_LIMITED`（10007，规划） | `RESOURCE_EXHAUSTED` |

Gateway 映射建议：gRPC `RESOURCE_EXHAUSTED` → HTTP 429；业务过载 → 503 + `ERR_UNAVAILABLE`（10008，规划）。

### 4.5 验证步骤（实现后）

```bash
# 启动 gateway 并启用限流配置
# 压测直至返回 429
for i in $(seq 1 200); do
  curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:8080/api/v1/stock/SKU001
done | sort | uniq -c
# 期望出现 429
```

nginx 边缘限流示例（文档参考）：

```nginx
limit_req_zone $binary_remote_addr zone=api:10m rate=20r/s;

location /api/ {
    limit_req zone=api burst=5 nodelay;
    proxy_pass http://127.0.0.1:8080;
}
```

---

## 5. 降级与韧性

### 5.1 与 Temporal Saga 的边界

| 机制 | 层级 | 行为 |
|------|------|------|
| **Temporal Saga** | 订单工作流 | 支付失败 → `release_stock` + `mark_failed`；不可取消时走业务错误码 |
| **API 降级** | Gateway / 客户端 | 下游不可用时返回友好兜底（通常仅读接口） |
| **熔断/超时** | gRPC 客户端 | 快速失败，避免级联阻塞 |

Temporal Activity 已有 `start_to_close_timeout(30s)`（[`order-service/src/temporal/workflows/`](../../order-service/src/temporal/workflows/)）。**出站 gRPC 客户端 timeout 应小于 Activity timeout**（例如 5–10s），否则 Worker 长时间挂起。

### 5.2 推荐技术选型（未实现）

```mermaid
flowchart LR
    GW[gateway_handler]
    CB[CircuitBreaker]
    TO[TimeoutLayer]
    RT[RetryLayer_只读]
    Down[downstream_gRPC]

    GW --> CB --> TO --> RT --> Down
```

| 能力 | 推荐 crate / 模式 | 落点 | 适用 |
|------|-------------------|------|------|
| **超时** | `tower::timeout::TimeoutLayer` + tonic `Endpoint::timeout` | [`gateway/src/clients.rs`](../../gateway/src/clients.rs)、order [`clients.rs`](../../order-service/src/clients.rs) | 所有出站 gRPC |
| **有限重试** | `tower::retry::RetryLayer` | Gateway 读接口、Activity 内读操作 | 仅幂等请求 |
| **熔断** | **`failsafe`** 或自研状态机 | 包装 `GrpcClients` 调用 | 连续失败快速失败 |
| **API 降级** | handler fallback | Gateway `get_stock` / `get_order` | 读路径；返回 503 + 文案 |
| **舱壁** | `tokio::sync::Semaphore` | order Activity 调 user/stock | 限制并发，防拖垮下游 |

### 5.3 读 / 写接口策略

| 路径类型 | 示例 | 降级策略 |
|----------|------|----------|
| **写** | 下单、预占库存、注册 | **不返回假成功**；失败 → 业务错误码或 Temporal 补偿 |
| **读** | 查库存、查订单 | 可返回 **503** + `ERR_UNAVAILABLE` +「服务繁忙，请稍后重试」 |

当前实现：下游 gRPC transport 失败 → Gateway **500** + `ERR_INTERNAL`，无兜底。

### 5.4 规划错误码

见 [错误码规范 — 规划错误码](./error-codes.md#5-规划错误码未实现)：

- `ERR_RATE_LIMITED` (10007) — 限流
- `ERR_UNAVAILABLE` (10008) — 下游熔断/超时/过载

---

## 6. 与 Go shop-system 对照

| 能力 | Go (shop-system) | Rust 当前 | Rust 推荐（文档） |
|------|------------------|-----------|-------------------|
| 服务发现 | 静态配置 / 部署约定 | figment 静态 URL | K8s Service DNS |
| 限流 | hertz 中间件 / Sentinel（视实现） | 无 | `tower-governor` + gRPC interceptor |
| 熔断/降级 | 视实现 | 无；Temporal Saga 有 | `tower` timeout/retry + failsafe |
| 配置 | viper | figment | 扩展 `[rate_limit]`、`[resilience]` |
| 失败补偿 | Temporal Go SDK | Temporal Rust SDK 0.4 | 保持 Saga，与 API 降级分离 |

---

## 7. 相关代码索引

| 路径 | 说明 |
|------|------|
| [`config/default.toml`](../../config/default.toml) | 静态服务 URL |
| [`shared/src/config.rs`](../../shared/src/config.rs) | GatewayConfig / OrderServiceConfig |
| [`gateway/src/clients.rs`](../../gateway/src/clients.rs) | Gateway gRPC 客户端 |
| [`gateway/src/main.rs`](../../gateway/src/main.rs) | CORS + TraceLayer |
| [`gateway/src/handler.rs`](../../gateway/src/handler.rs) | HTTP → gRPC + 错误映射 |
| [`order-service/src/clients.rs`](../../order-service/src/clients.rs) | Activity 出站 gRPC |
| [`order-service/src/temporal/workflows/`](../../order-service/src/temporal/workflows/) | Saga 补偿 |
| [`shared/src/telemetry/grpc.rs`](../../shared/src/telemetry/grpc.rs) | gRPC trace interceptor |
| [`shared/src/errno.rs`](../../shared/src/errno.rs) | 统一错误码 |
| [`docs/development/configuration.md`](../development/configuration.md) | figment 配置 + 规划项 |
| [`docs/development/observability.md`](../development/observability.md) | OTel（已实现） |

---

## 8. 实施优先级建议（若后续写代码）

1. **P0** — gateway `tower-governor` + `ERR_RATE_LIMITED` / HTTP 429  
2. **P1** — tonic 出站 timeout（gateway + order clients）  
3. **P2** — 读接口熔断 + 503 兜底（get_stock / get_order）  
4. **P3** — K8s 部署文档 + readiness；Consul 仅在有明确需求时做  

本次交付**仅文档**，不包含上述代码变更。
