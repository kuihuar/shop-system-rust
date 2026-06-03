use std::time::{SystemTime, UNIX_EPOCH};

use bcrypt::{hash, verify, DEFAULT_COST};
use shared::sqlx::Row;
use shared::SqlitePool;
use uuid::Uuid;

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct UserRecord {
    pub id: i64,
    pub username: String,
    pub created_at: i64,
    password_hash: String,
}

#[derive(Clone)]
pub struct UserRepo {
    pool: SqlitePool,
}

impl UserRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn register(
        &self,
        username: &str,
        password: &str,
    ) -> Result<(i64, String), AppError> {
        let password_hash =
            hash(password, DEFAULT_COST).map_err(|e| AppError::Internal(e.to_string()))?;
        let created_at = now_ts();
        let token = Uuid::new_v4().to_string();

        let result = shared::sqlx::query(
            "INSERT INTO users (username, password_hash, created_at) VALUES (?, ?, ?)",
        )
        .bind(username)
        .bind(&password_hash)
        .bind(created_at)
        .execute(&self.pool)
        .await;

        match result {
            Ok(r) => Ok((r.last_insert_rowid(), token)),
            Err(e) => Err(map_sqlx_err(e)),
        }
    }

    pub async fn login(&self, username: &str, password: &str) -> Result<(i64, String), AppError> {
        let row = shared::sqlx::query("SELECT id, password_hash FROM users WHERE username = ?")
            .bind(username)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?
            .ok_or(AppError::Unauthorized)?;

        let id: i64 = row.get("id");
        let password_hash: String = row.get("password_hash");

        let ok = verify(password, &password_hash)
            .map_err(|e| AppError::Internal(e.to_string()))?;
        if !ok {
            return Err(AppError::Unauthorized);
        }

        Ok((id, Uuid::new_v4().to_string()))
    }

    pub async fn get_user(&self, user_id: i64) -> Result<UserRecord, AppError> {
        let row = shared::sqlx::query(
            "SELECT id, username, password_hash, created_at FROM users WHERE id = ?",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
        .ok_or(AppError::NotFound)?;

        Ok(UserRecord {
            id: row.get("id"),
            username: row.get("username"),
            password_hash: row.get("password_hash"),
            created_at: row.get("created_at"),
        })
    }
}

fn map_sqlx_err(e: shared::sqlx::Error) -> AppError {
    if let shared::sqlx::Error::Database(db) = &e {
        if db.is_unique_violation() {
            return AppError::Conflict;
        }
    }
    AppError::Internal(e.to_string())
}

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
