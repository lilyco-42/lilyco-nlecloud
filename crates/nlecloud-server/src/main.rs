//! `lnle-server` — 无头 OpenAPI 3.1 + REST API 后端（严格遵守后端零 UI、优雅停机）。

mod error;
mod routes;
mod state;

use std::net::SocketAddr;
use std::path::PathBuf;

use nlecloud_core::prelude::{NleClient, NleConfig};

use crate::routes::build_router;
use crate::state::AppState;

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:4810";

#[tokio::main]
async fn main() {
    if let Err(msg) = run().await {
        eprintln!("[E_SERVER] {msg}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let cfg_path = std::env::var("NLECLOUD_CONFIG").ok().map(PathBuf::from);
    let cfg = NleConfig::load_auto(cfg_path.as_deref()).map_err(|e| e.to_string())?;
    let client = NleClient::new(cfg).map_err(|e| e.to_string())?;

    let bind_raw = std::env::var("NLECLOUD_SERVER_ADDR").unwrap_or_else(|_| DEFAULT_BIND_ADDR.into());
    let addr: SocketAddr = bind_raw
        .parse()
        .map_err(|e| format!("无效监听地址 `{bind_raw}`: {e}"))?;

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("绑定地址 `{addr}` 失败: {e}"))?;

    let actual = listener
        .local_addr()
        .map_err(|e| format!("读取监听地址失败: {e}"))?;
    println!("lnle-server ready: http://{actual}");
    println!("OpenAPI 3.1 spec : http://{actual}/openapi.json");

    let app = build_router(AppState::new(client));
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| format!("HTTP 服务异常退出: {e}"))
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    eprintln!("lnle-server: received shutdown signal, draining connections...");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn dummy_router() -> axum::Router {
        let client = NleClient::new(NleConfig::default()).unwrap();
        build_router(AppState::new(client))
    }

    #[tokio::test]
    async fn health_and_openapi_endpoints_work() {
        let app = dummy_router();

        let resp = app
            .clone()
            .oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let resp = app
            .oneshot(Request::get("/openapi.json").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(doc["info"]["title"], "Lilyco NLECloud OpenAPI");
        assert!(doc["paths"]["/api/v1/projects"].is_object());
        assert!(doc["paths"]["/api/v1/devices/{id}/cmd"].is_object());
    }

    #[tokio::test]
    async fn invalid_device_id_returns_400_structured_error() {
        let app = dummy_router();
        let resp = app
            .oneshot(Request::get("/api/v1/devices/0").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let err: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(err["code"], "E_VALIDATION");
    }
}
