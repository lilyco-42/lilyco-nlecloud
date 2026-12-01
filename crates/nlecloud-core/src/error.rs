use thiserror::Error;

/// NLECloud SDK 结构化错误类型（零吞错、带错误码与修复建议）
#[derive(Debug, Error)]
pub enum NleError {
    #[error("[E_CONFIG] 配置错误: {message} (建议: {hint})")]
    Config { message: String, hint: String },

    #[error("[E_VALIDATION] 参数校验失败 ({field}): {reason}")]
    Validation { field: &'static str, reason: String },

    #[error("[E_AUTH] 鉴权失败: {message} (建议: {hint})")]
    Auth { message: String, hint: String },

    #[error("[E_HTTP] 网络请求失败 ({url}): {source}")]
    Http {
        url: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("[E_HTTP_STATUS] 上游 HTTP 异常 ({status}) {url}: {body}")]
    HttpStatus {
        status: u16,
        url: String,
        body: String,
    },

    #[error("[E_API] 云平台业务拒绝 (Status={status}, StatusCode={status_code}): {message}")]
    Api {
        status: i32,
        status_code: i32,
        message: String,
    },

    #[error("[E_PARSE] 响应 JSON 解析失败 ({url}): {message}")]
    Parse { url: String, message: String },
}

impl NleError {
    /// 判断是否为可重试的瞬时网络错误（超时 / 连接失败）
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Http { source, .. } => source.is_timeout() || source.is_connect(),
            Self::HttpStatus { status, .. } => *status >= 500 || *status == 429,
            _ => false,
        }
    }

    /// 判断是否为 Token 失效类错误（触发自动续期兜底）
    pub fn is_token_expired(&self) -> bool {
        match self {
            Self::HttpStatus { status, .. } => *status == 401,
            Self::Api { message, .. } => {
                let lower = message.to_ascii_lowercase();
                lower.contains("token") || message.contains("令牌") || message.contains("未登录")
            }
            _ => false,
        }
    }
}

pub type NleResult<T> = Result<T, NleError>;
