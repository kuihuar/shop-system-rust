use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;
use std::path::Path;

/// 打开（或创建）一个 SQLite 数据库，返回连接池。
pub async fn open(path: &str) -> anyhow::Result<SqlitePool> {
    let file_path = path
        .strip_prefix("sqlite://")
        .unwrap_or(path)
        .split('?')
        .next()
        .unwrap_or(path);

    if let Some(parent) = Path::new(file_path).parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect(path)
        .await?;

    sqlx::query("PRAGMA foreign_keys = ON;")
        .execute(&pool)
        .await?;

    Ok(pool)
}

/// 执行 DDL 迁移（支持多条 SQL，按 `;` 分割）
pub async fn migrate(pool: &SqlitePool, schema: &'static str) -> anyhow::Result<()> {
    for stmt in schema.split(';') {
        let s = stmt.trim();
        if s.is_empty() {
            continue;
        }
        sqlx::query(s).execute(pool).await?;
    }
    Ok(())
}
