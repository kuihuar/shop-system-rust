use shared::sqlx::Row;
use shared::SqlitePool;

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct SkuRecord {
    pub sku_id: String,
    pub name: String,
    pub total_qty: i32,
    pub reserved_qty: i32,
}

#[derive(Clone)]
pub struct StockRepo {
    pool: SqlitePool,
}

impl StockRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn get_stock(&self, sku_id: &str) -> Result<SkuRecord, AppError> {
        let row = shared::sqlx::query(
            "SELECT sku_id, name, total_qty, reserved_qty FROM skus WHERE sku_id = ?",
        )
        .bind(sku_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
        .ok_or(AppError::NotFound)?;

        Ok(SkuRecord {
            sku_id: row.get("sku_id"),
            name: row.get("name"),
            total_qty: row.get("total_qty"),
            reserved_qty: row.get("reserved_qty"),
        })
    }

    pub async fn reserve_stock(
        &self,
        sku_id: &str,
        qty: i32,
        order_id: &str,
    ) -> Result<(), AppError> {
        if sku_id.trim().is_empty() || order_id.trim().is_empty() || qty <= 0 {
            return Err(AppError::InvalidParam);
        }

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        let existing = shared::sqlx::query(
            "SELECT status FROM reservations WHERE order_id = ? AND sku_id = ?",
        )
        .bind(order_id)
        .bind(sku_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        if let Some(row) = existing {
            let status: String = row.get("status");
            if status == "reserved" {
                tx.commit()
                    .await
                    .map_err(|e| AppError::Internal(e.to_string()))?;
                return Ok(());
            }
            return Err(AppError::Internal("bad reservation state".into()));
        }

        let sku = shared::sqlx::query("SELECT total_qty, reserved_qty FROM skus WHERE sku_id = ?")
            .bind(sku_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?
            .ok_or(AppError::NotFound)?;

        let total_qty: i32 = sku.get("total_qty");
        let reserved_qty: i32 = sku.get("reserved_qty");
        if total_qty - reserved_qty < qty {
            return Err(AppError::Insufficient);
        }

        let updated = shared::sqlx::query(
            "UPDATE skus SET reserved_qty = reserved_qty + ? \
             WHERE sku_id = ? AND (total_qty - reserved_qty) >= ?",
        )
        .bind(qty)
        .bind(sku_id)
        .bind(qty)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        if updated.rows_affected() == 0 {
            return Err(AppError::Insufficient);
        }

        shared::sqlx::query(
            "INSERT INTO reservations (order_id, sku_id, qty, status) VALUES (?, ?, ?, 'reserved')",
        )
        .bind(order_id)
        .bind(sku_id)
        .bind(qty)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(())
    }

    pub async fn release_stock(
        &self,
        sku_id: &str,
        order_id: &str,
        _qty: i32,
    ) -> Result<(), AppError> {
        if sku_id.trim().is_empty() || order_id.trim().is_empty() {
            return Err(AppError::InvalidParam);
        }

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        let row = shared::sqlx::query(
            "SELECT qty, status FROM reservations WHERE order_id = ? AND sku_id = ?",
        )
        .bind(order_id)
        .bind(sku_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        let Some(row) = row else {
            tx.commit()
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
            return Ok(());
        };

        let status: String = row.get("status");
        if status == "released" {
            tx.commit()
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
            return Ok(());
        }

        let release_qty: i32 = row.get("qty");

        shared::sqlx::query(
            "UPDATE reservations SET status = 'released' WHERE order_id = ? AND sku_id = ?",
        )
        .bind(order_id)
        .bind(sku_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

        shared::sqlx::query("UPDATE skus SET reserved_qty = reserved_qty - ? WHERE sku_id = ?")
            .bind(release_qty)
            .bind(sku_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(())
    }
}
