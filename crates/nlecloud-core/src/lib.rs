//! `nlecloud-core` — 零信任强类型新大陆物联网云平台（NLECloud）异步 Rust SDK。
//!
//! 严格遵循 `lyco_dev` 六大工程铁律：
//! - 零 UI 依赖，可同时复用于 CLI / TUI / Web / MCP / Tauri 桌面 / Android (`cargo-ndk`)；
//! - 强类型 Newtype (`ProjectId` / `DeviceId` / `ApiTag` / `AccessToken` / `SensorValue`)；
//! - 自动登录与 AccessToken 过期透明续期 + 瞬时网络/5xx 指数退避重试；
//! - 配置彻底外置 TOML + 环境变量覆盖，生产代码零 `.unwrap()`。

pub mod client;
pub mod config;
pub mod error;
pub mod types;

pub mod prelude {
    pub use crate::client::NleClient;
    pub use crate::config::{ApiConfig, AuthConfig, NleConfig};
    pub use crate::error::{NleError, NleResult};
    pub use crate::types::{
        AccessToken, ActuatorCreatePayload, ApiTag, CameraCreatePayload, CommandReceipt, DeviceId,
        DeviceInfo, DeviceLatestData, DeviceOnlineStatus, DeviceQuery, DeviceUpsert, GroupOptions,
        GroupedDataQuery, LoginResult, PageParams, PagerSet, ProjectId, ProjectInfo, ProjectQuery,
        SensorCreatePayload, SensorDataFilter, SensorDataPage, SensorDataPoint, SensorDataQuery,
        SensorInfo, SensorLatestValue, SensorSeries, SensorUploadBatch, SensorUpsert, SensorValue,
    };
}
