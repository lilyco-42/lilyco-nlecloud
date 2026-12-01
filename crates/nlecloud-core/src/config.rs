use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{NleError, NleResult};

pub const DEFAULT_BASE_URL: &str = "http://api.nlecloud.com";
pub const DEFAULT_TIMEOUT_MS: u64 = 8_000;
pub const DEFAULT_MAX_RETRIES: u8 = 2;

/// 接口连接与超时配置（Rule of 4: 3 fields）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiConfig {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default = "default_max_retries")]
    pub max_retries: u8,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            base_url: default_base_url(),
            timeout_ms: default_timeout_ms(),
            max_retries: default_max_retries(),
        }
    }
}

impl ApiConfig {
    pub fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms)
    }

    pub fn validate(&self) -> NleResult<()> {
        let parsed = Url::parse(&self.base_url).map_err(|err| NleError::Config {
            message: format!("无效的 base_url `{}`: {err}", self.base_url),
            hint: "请配置以 http:// 或 https:// 开头的完整云平台地址".into(),
        })?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(NleError::Config {
                message: format!("不支持的协议 `{}`", parsed.scheme()),
                hint: "base_url 仅允许 http 或 https".into(),
            });
        }
        if self.timeout_ms < 200 || self.timeout_ms > 120_000 {
            return Err(NleError::Config {
                message: format!("timeout_ms={} 超出安全范围 (200..=120000)", self.timeout_ms),
                hint: "推荐设置为 5000~15000 毫秒".into(),
            });
        }
        Ok(())
    }
}

/// 认证凭据配置（Rule of 4: 3 fields）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthConfig {
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub access_token: String,
}

impl AuthConfig {
    pub fn has_credentials(&self) -> bool {
        !self.account.trim().is_empty() && !self.password.trim().is_empty()
    }

    pub fn initial_token(&self) -> Option<String> {
        let trimmed = self.access_token.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    }
}

/// 顶层 TOML 配置（Rule of 4: 2 fields）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NleConfig {
    #[serde(default)]
    pub api: ApiConfig,
    #[serde(default)]
    pub auth: AuthConfig,
}

impl NleConfig {
    /// 从 TOML 文件加载，并自动叠加环境变量覆盖（零硬编码密钥）
    pub fn load_from_file(path: &Path) -> NleResult<Self> {
        let raw = std::fs::read_to_string(path).map_err(|err| NleError::Config {
            message: format!("读取配置文件 `{}` 失败: {err}", path.display()),
            hint: "可复制 config/nlecloud.example.toml 为 config/nlecloud.toml".into(),
        })?;
        let mut cfg: Self = toml::from_str(&raw).map_err(|err| NleError::Config {
            message: format!("解析 TOML 失败: {err}"),
            hint: "检查键名拼写，系统已开启 deny_unknown_fields 零信任校验".into(),
        })?;
        cfg.apply_env_overrides();
        cfg.api.validate()?;
        Ok(cfg)
    }

    /// 仅从默认值 + 环境变量构造配置（无文件时的兜底）
    pub fn from_env() -> NleResult<Self> {
        let mut cfg = Self::default();
        cfg.apply_env_overrides();
        cfg.api.validate()?;
        Ok(cfg)
    }

    /// 自动加载：优先指定路径 -> 默认 `config/nlecloud.toml` -> 纯环境变量
    pub fn load_auto(explicit_path: Option<&Path>) -> NleResult<Self> {
        if let Some(path) = explicit_path {
            return Self::load_from_file(path);
        }
        let default_path = Path::new("config/nlecloud.toml");
        if default_path.exists() {
            return Self::load_from_file(default_path);
        }
        Self::from_env()
    }

    fn apply_env_overrides(&mut self) {
        if let Ok(v) = std::env::var("NLECLOUD_BASE_URL") {
            if !v.trim().is_empty() {
                self.api.base_url = v.trim().to_owned();
            }
        }
        if let Ok(v) = std::env::var("NLECLOUD_ACCOUNT") {
            if !v.trim().is_empty() {
                self.auth.account = v.trim().to_owned();
            }
        }
        if let Ok(v) = std::env::var("NLECLOUD_PASSWORD") {
            if !v.trim().is_empty() {
                self.auth.password = v.trim().to_owned();
            }
        }
        if let Ok(v) = std::env::var("NLECLOUD_TOKEN") {
            if !v.trim().is_empty() {
                self.auth.access_token = v.trim().to_owned();
            }
        }
    }
}

fn default_base_url() -> String {
    DEFAULT_BASE_URL.to_owned()
}

fn default_timeout_ms() -> u64 {
    DEFAULT_TIMEOUT_MS
}

fn default_max_retries() -> u8 {
    DEFAULT_MAX_RETRIES
}
