use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use nlecloud_core::error::NleError;
use serde::Serialize;
use utoipa::ToSchema;

/// 统一结构化 HTTP 错误体（Rule of 4: 3 fields）
#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorBody {
    pub code: &'static str,
    pub message: String,
    pub hint: String,
}

/// 服务端错误包装（映射 NleError -> 精确 HTTP 状态码）
#[derive(Debug)]
pub struct ServerError(pub NleError);

impl From<NleError> for ServerError {
    fn from(value: NleError) -> Self {
        Self(value)
    }
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        let (status, code, hint) = match &self.0 {
            NleError::Validation { .. } => (
                StatusCode::BAD_REQUEST,
                "E_VALIDATION",
                "请检查路径参数、查询参数或 JSON 字段类型",
            ),
            NleError::Config { .. } => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "E_CONFIG",
                "请检查 config/nlecloud.toml 或环境变量配置",
            ),
            NleError::Auth { .. } => (
                StatusCode::UNAUTHORIZED,
                "E_AUTH",
                "请检查云平台账号密码或 AccessToken 是否有效",
            ),
            NleError::Api { .. } => (
                StatusCode::BAD_GATEWAY,
                "E_UPSTREAM_API",
                "新大陆云平台业务拒绝，请核对设备在线状态与 ApiTag",
            ),
            NleError::Http { .. } | NleError::HttpStatus { .. } => (
                StatusCode::BAD_GATEWAY,
                "E_UPSTREAM_HTTP",
                "云平台网络超时或不可达，可稍后重试",
            ),
            NleError::Parse { .. } => (
                StatusCode::BAD_GATEWAY,
                "E_UPSTREAM_PARSE",
                "云平台返回了非预期 JSON 结构",
            ),
        };

        let body = ApiErrorBody {
            code,
            message: self.0.to_string(),
            hint: hint.to_owned(),
        };
        (status, Json(body)).into_response()
    }
}
