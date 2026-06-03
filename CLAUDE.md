# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build and Run Commands

```bash
# Build the entire workspace
cargo build

# Build a specific service
cargo build -p gateway
cargo build -p user-service
cargo build -p order-service
cargo build -p stock-service

# Run a specific service (start Temporal first)
temporal server start-dev --db-filename data/temporal.db
cargo run -p user-service
cargo run -p stock-service
cargo run -p order-service
cargo run -p gateway

# Run tests for the entire workspace
cargo test

# Run tests for a specific crate
cargo test -p shared

# Regenerate protobuf stubs (run inside shop-proto/)
cd shop-proto && cargo build
```

## Architecture

This is a Rust Cargo workspace implementing a microservices-based e-commerce backend. Services communicate via gRPC (tonic/prost). External clients hit the HTTP gateway (axum).

### Crate Map

| Crate | Role | Key Deps |
|-------|------|----------|
| `shop-proto` | Protobuf IDL definitions (`shop-proto/idl/*.proto`) + generated gRPC client/server stubs | tonic 0.12, prost 0.13 |
| `shared` | Common library: error types (`thiserror`), async DB access (`sqlx`), utilities (`anyhow`) | sqlx, tokio |
| `gateway` | HTTP API gateway — axum-based REST server that translates HTTP requests into gRPC calls to backend services | axum, tower-http |
| `user-service` | User auth microservice: register, login (bcrypt hashing), get user | bcrypt, uuid |
| `order-service` | Order lifecycle microservice: create, get, cancel, list orders | tonic 0.14 |
| `stock-service` | Inventory microservice: get stock, reserve/release stock for orders | - |

### Proto Services (defined in `shop-proto/idl/`)

- **`shop.user.UserService`**: `Register`, `Login`, `GetUser`
- **`shop.order.OrderService`**: `CreateOrder`, `GetOrder`, `CancelOrder`, `ListOrders`
- **`shop.stock.StockService`**: `GetStock`, `ReserveStock`, `ReleaseStock`
- **`shop.base.BaseResp`**: Shared response type with `code` (int32) and `message` (string) — every response embeds this.

Generated Rust code lives in `shop-proto/src/gen/` and is committed to the repo. Each service gets two files: a `.rs` with message structs and a `.tonic.rs` with client/server gRPC code. The `shop-proto/src/lib.rs` uses `include!()` to pull these into a `shop::*` module tree matching the proto package hierarchy.

### Version Note

`shop-proto` is on edition 2021 with tonic 0.12/prost 0.13. The workspace crates use edition 2024, and `order-service` depends on tonic 0.14 directly. When regenerating protos or updating dependencies, ensure tonic/prost versions are compatible across the workspace.
