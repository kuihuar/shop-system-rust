use figment::{
    Figment,
    providers::{Env, Format, Toml},
};
use serde::Deserialize;
use std::path::Path;

/// Gateway HTTP 服务配置
#[derive(Debug, Clone, Deserialize)]
pub struct GatewayConfig {
    pub listen_addr: String,
    pub user_service_url: String,
    pub stock_service_url: String,
    pub order_service_url: String,
}

/// user-service 配置
#[derive(Debug, Clone, Deserialize)]
pub struct UserServiceConfig {
    pub listen_addr: String,
    pub db_path: String,
}

/// stock-service 配置
#[derive(Debug, Clone, Deserialize)]
pub struct StockServiceConfig {
    pub listen_addr: String,
    pub db_path: String,
}

/// order-service 配置
#[derive(Debug, Clone, Deserialize)]
pub struct OrderServiceConfig {
    pub listen_addr: String,
    pub db_path: String,
    pub temporal_url: String,
    pub temporal_namespace: String,
    pub user_service_url: String,
    pub stock_service_url: String,
}

/// OpenTelemetry / tracing 全局配置
#[derive(Debug, Clone, Deserialize)]
pub struct TelemetryConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_otlp_endpoint")]
    pub otlp_endpoint: String,
    #[serde(default = "default_service_version")]
    pub service_version: String,
    #[serde(default = "default_environment")]
    pub environment: String,
    #[serde(default = "default_log_level")]
    pub log_level: String,
    #[serde(default = "default_trace_sampler")]
    pub trace_sampler: String,
    #[serde(default = "default_metrics_interval")]
    pub metrics_export_interval_secs: u64,
    #[serde(default = "default_true")]
    pub log_to_stdout: bool,
    #[serde(default)]
    pub log_to_file: bool,
    #[serde(default = "default_log_file_dir")]
    pub log_file_dir: String,
    #[serde(default = "default_log_file_max_mb")]
    pub log_file_max_mb: u64,
    #[serde(default = "default_log_file_max_files")]
    pub log_file_max_files: usize,
    #[serde(default)]
    pub log_json: bool,
}

fn default_true() -> bool {
    true
}

fn default_otlp_endpoint() -> String {
    "http://127.0.0.1:4317".to_string()
}

fn default_service_version() -> String {
    "0.1.0".to_string()
}

fn default_environment() -> String {
    "dev".to_string()
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_trace_sampler() -> String {
    "always_on".to_string()
}

fn default_metrics_interval() -> u64 {
    60
}

fn default_log_file_dir() -> String {
    "logs".to_string()
}

fn default_log_file_max_mb() -> u64 {
    100
}

fn default_log_file_max_files() -> usize {
    7
}

/// 加载 `[telemetry]` 配置段
pub fn load_telemetry() -> Result<TelemetryConfig, figment::Error> {
    load("telemetry")
}

/// 从 figment 加载指定 profile 的配置。
///
/// 加载顺序（后者覆盖前者）：
/// 1. `config/default.toml` 中 `[profile]` 段
/// 2. `config/local.toml`（若存在）
/// 3. 环境变量 `SHOP_<PROFILE>__<KEY>`（双下划线表示嵌套，如 `SHOP_USER_SERVICE__DB_PATH`）
/// 4. 兼容旧环境变量（见各 profile）
pub fn load<T: for<'de> Deserialize<'de>>(profile: &str) -> Result<T, figment::Error> {
    let mut figment = base_figment(profile);

    // 兼容旧版单服务环境变量
    match profile {
        "user_service" => {
            if let Ok(v) = std::env::var("USER_DB_PATH") {
                figment = figment.merge(("db_path", v));
            }
        }
        "stock_service" => {
            if let Ok(v) = std::env::var("STOCK_DB_PATH") {
                figment = figment.merge(("db_path", v));
            }
        }
        "order_service" => {
            if let Ok(v) = std::env::var("ORDER_DB_PATH") {
                figment = figment.merge(("db_path", v));
            }
        }
        _ => {}
    }

    figment.extract()
}

fn base_figment(profile: &str) -> Figment {
    let dir = std::env::var("SHOP_CONFIG_DIR").unwrap_or_else(|_| "config".to_string());
    let default = format!("{dir}/default.toml");
    let local = format!("{dir}/local.toml");

    let mut figment = Figment::new()
        .merge(Toml::file(default).nested())
        .merge(Env::prefixed("SHOP_").split("__"));

    if Path::new(&local).exists() {
        figment = figment.merge(Toml::file(local).nested());
    }

    figment.select(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use figment::providers::Format;

    #[test]
    fn load_user_service_defaults() {
        let config_dir = format!("{}/../config", env!("CARGO_MANIFEST_DIR"));
        let default = format!("{config_dir}/default.toml");
        let cfg: UserServiceConfig = Figment::new()
            .merge(Toml::file(default).nested())
            .select("user_service")
            .extract()
            .expect("load user_service config");
        assert_eq!(cfg.listen_addr, "0.0.0.0:8881");
        assert!(cfg.db_path.contains("user.db"));
    }
}
