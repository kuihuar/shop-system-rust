use std::time::{SystemTime, UNIX_EPOCH};

use shared::model::order_status::OrderStatus;
use shared::sqlx::Row;
use shared::SqlitePool;

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct OrderItemRecord {
    pub sku_id: String,
    pub qty: i32,
    pub price: i32,
}

#[derive(Clone, Debug)]
pub struct OrderRecord {
    pub id: String,
    pub user_id: i64,
    pub status: String,
    pub workflow_id: String,
    pub pay_fail: bool,
    pub progress: String,
    pub items: Vec<OrderItemRecord>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone)]
pub struct OrderRepo {
    pool: SqlitePool,
}

impl OrderRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(
        &self,
        order_id: &str,
        user_id: i64,
        pay_fail: bool,
        items: Vec<OrderItemRecord>,
    ) -> Result<(), AppError> {
        let now = now_ts();

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        let exists: i64 = shared::sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE id = ?")
            .bind(order_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        if exists > 0 {
            return Err(AppError::Conflict);
        }

        shared::sqlx::query(
            "INSERT INTO orders (id, user_id, status, workflow_id, pay_fail, progress, created_at, updated_at) \
             VALUES (?, ?, ?, '', ?, 'created', ?, ?)",
        )
        .bind(order_id)
        .bind(user_id)
        .bind(OrderStatus::Created.as_str())
        .bind(pay_fail as i32)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        for it in &items {
            shared::sqlx::query(
                "INSERT INTO order_items (order_id, sku_id, qty, price) VALUES (?, ?, ?, ?)",
            )
            .bind(order_id)
            .bind(&it.sku_id)
            .bind(it.qty)
            .bind(it.price)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(())
    }

    pub async fn set_workflow_id(&self, order_id: &str, workflow_id: &str) -> Result<(), AppError> {
        let r = shared::sqlx::query(
            "UPDATE orders SET workflow_id = ?, updated_at = ? WHERE id = ?",
        )
        .bind(workflow_id)
        .bind(now_ts())
        .bind(order_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        if r.rows_affected() == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub async fn set_progress(&self, order_id: &str, progress: &str) -> Result<(), AppError> {
        let r = shared::sqlx::query("UPDATE orders SET progress = ?, updated_at = ? WHERE id = ?")
            .bind(progress)
            .bind(now_ts())
            .bind(order_id)
            .execute(&self.pool)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        if r.rows_affected() == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub async fn update_status(&self, order_id: &str, status: &str) -> Result<(), AppError> {
        let r = shared::sqlx::query("UPDATE orders SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status)
            .bind(now_ts())
            .bind(order_id)
            .execute(&self.pool)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        if r.rows_affected() == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub async fn get(&self, order_id: &str) -> Result<OrderRecord, AppError> {
        let row = shared::sqlx::query(
            "SELECT id, user_id, status, workflow_id, pay_fail, progress, created_at, updated_at \
             FROM orders WHERE id = ?",
        )
        .bind(order_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
        .ok_or(AppError::NotFound)?;

        let items = self.fetch_items(order_id).await?;
        Ok(row_to_order(row, items))
    }

    pub async fn list(
        &self,
        user_id: i64,
        page: i32,
        page_size: i32,
    ) -> Result<(Vec<OrderRecord>, i32), AppError> {
        let page = if page < 1 { 1 } else { page };
        let page_size = if page_size < 1 { 10 } else { page_size };
        let offset = (page - 1) * page_size;

        let total: i32 = shared::sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        let rows = shared::sqlx::query(
            "SELECT id, user_id, status, workflow_id, pay_fail, progress, created_at, updated_at \
             FROM orders WHERE user_id = ? ORDER BY created_at DESC LIMIT ? OFFSET ?",
        )
        .bind(user_id)
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        let mut orders = Vec::with_capacity(rows.len());
        for row in rows {
            let id: String = row.get("id");
            let items = self.fetch_items(&id).await?;
            orders.push(row_to_order(row, items));
        }

        Ok((orders, total))
    }

    async fn fetch_items(&self, order_id: &str) -> Result<Vec<OrderItemRecord>, AppError> {
        let rows = shared::sqlx::query(
            "SELECT sku_id, qty, price FROM order_items WHERE order_id = ?",
        )
        .bind(order_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| OrderItemRecord {
                sku_id: r.get("sku_id"),
                qty: r.get("qty"),
                price: r.get("price"),
            })
            .collect())
    }
}

fn row_to_order(row: shared::sqlx::sqlite::SqliteRow, items: Vec<OrderItemRecord>) -> OrderRecord {
    OrderRecord {
        id: row.get("id"),
        user_id: row.get("user_id"),
        status: row.get("status"),
        workflow_id: row.get("workflow_id"),
        pay_fail: row.get::<i32, _>("pay_fail") != 0,
        progress: row.get("progress"),
        items,
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
