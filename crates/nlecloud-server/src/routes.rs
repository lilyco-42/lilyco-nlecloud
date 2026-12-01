use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::response::Html;
use axum::routing::{get, post};
use axum::{Json, Router};
use nlecloud_core::prelude::*;
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use utoipa::{IntoParams, OpenApi, ToSchema};

use crate::error::{ApiErrorBody, ServerError};
use crate::state::AppState;

/// 健康检查响应（Rule of 4: 3 fields）
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
}

/// 分页查询参数（Rule of 4: 3 fields）
#[derive(Debug, Deserialize, IntoParams)]
pub struct ListParams {
    pub keyword: Option<String>,
    pub page_index: Option<u32>,
    pub page_size: Option<u32>,
}

/// 批量设备 ID 查询参数（Rule of 4: 1 field）
#[derive(Debug, Deserialize, IntoParams)]
pub struct BatchIdsParams {
    /// 逗号分隔的设备 ID，如 1539870,1539266,1537737
    pub dev_ids: String,
}

/// 历史传感数据查询参数（Rule of 4: 3 fields）
#[derive(Debug, Deserialize, IntoParams)]
pub struct HistoryParams {
    pub api_tags: Option<String>,
    pub page_index: Option<u32>,
    pub page_size: Option<u32>,
}

/// 下发控制命令请求体（零信任 deny_unknown_fields，Rule of 4: 2 fields）
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandBody {
    pub api_tag: String,
    pub value: String,
}

/// 上报传感数据请求体（零信任 deny_unknown_fields，Rule of 4: 2 fields）
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UploadBody {
    pub api_tag: String,
    pub value: String,
}

/// 通用成功包裹（Rule of 4: 2 fields）
#[derive(Debug, Serialize, ToSchema)]
pub struct ApiOk<T: Serialize> {
    pub ok: bool,
    pub data: T,
}

impl<T: Serialize> ApiOk<T> {
    fn wrap(data: T) -> Json<Self> {
        Json(Self { ok: true, data })
    }
}

/// 编译期自动生成 OpenAPI 3.1 规范文档
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Lilyco NLECloud OpenAPI",
        version = "0.1.0",
        description = "零 UI、强类型新大陆物联网云平台 REST API，供任意前端框架（React/shadcn/Vue/Tauri/Android）自由组合消费。"
    ),
    paths(
        health,
        list_projects,
        list_project_sensors,
        list_devices,
        get_device,
        get_devices_status,
        get_devices_latest,
        list_device_sensors,
        query_device_data,
        send_device_command,
        upload_device_data
    ),
    components(schemas(HealthResponse, CommandBody, UploadBody, ApiErrorBody))
)]
pub struct ApiDoc;

/// 构建完整无头 REST + OpenAPI 3.1 路由（带 CORS；若存在 `./web/dist` 或 `NLECLOUD_STATIC_DIR` 自动托管静态 SPA）
pub fn build_router(state: Arc<AppState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let router = Router::new()
        .route("/health", get(health))
        .route("/docs", get(docs_page))
        .route("/openapi.json", get(openapi_json))
        .route("/api/v1/projects", get(list_projects))
        .route("/api/v1/projects/{id}/sensors", get(list_project_sensors))
        .route("/api/v1/devices", get(list_devices))
        .route("/api/v1/devices/status", get(get_devices_status))
        .route("/api/v1/devices/latest", get(get_devices_latest))
        .route("/api/v1/devices/{id}", get(get_device))
        .route("/api/v1/devices/{id}/sensors", get(list_device_sensors))
        .route("/api/v1/devices/{id}/data", get(query_device_data))
        .route("/api/v1/devices/{id}/cmd", post(send_device_command))
        .route("/api/v1/devices/{id}/upload", post(upload_device_data))
        .layer(cors)
        .with_state(state);

    let static_dir = std::env::var("NLECLOUD_STATIC_DIR")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| {
            let default_dist = PathBuf::from("web/dist");
            default_dist.is_dir().then_some(default_dist)
        });

    if let Some(dir) = static_dir {
        let index = dir.join("index.html");
        router.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
    } else {
        router
    }
}

async fn docs_page() -> Html<&'static str> {
    Html(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Lilyco NLECloud · OpenAPI Docs</title>
</head>
<body>
  <script id="api-reference" data-url="/openapi.json"></script>
  <script src="https://cdn.jsdelivr.net/npm/@scalar/api-reference"></script>
</body>
</html>"#,
    )
}

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[utoipa::path(
    get,
    path = "/health",
    responses((status = 200, description = "Service healthy", body = HealthResponse))
)]
async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "nlecloud-server",
        version: state.version,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/projects",
    params(ListParams),
    responses(
        (status = 200, description = "Paginated NLECloud projects"),
        (status = 502, description = "Upstream error", body = ApiErrorBody)
    )
)]
async fn list_projects(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ListParams>,
) -> Result<Json<ApiOk<PagerSet<ProjectInfo>>>, ServerError> {
    let query = ProjectQuery {
        keyword: q.keyword,
        page: PageParams {
            page_index: q.page_index.unwrap_or(1),
            page_size: q.page_size.unwrap_or(20),
        },
        ..Default::default()
    };
    let data = state.client.list_projects(&query).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    get,
    path = "/api/v1/projects/{id}/sensors",
    params(("id" = i32, Path, description = "Project ID")),
    responses((status = 200, description = "All sensors in project"))
)]
async fn list_project_sensors(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
) -> Result<Json<ApiOk<Vec<SensorInfo>>>, ServerError> {
    let pid = ProjectId::new(id)?;
    let data = state.client.list_project_sensors(pid).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    get,
    path = "/api/v1/devices",
    params(ListParams),
    responses((status = 200, description = "Paginated NLECloud devices"))
)]
async fn list_devices(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ListParams>,
) -> Result<Json<ApiOk<PagerSet<DeviceInfo>>>, ServerError> {
    let query = DeviceQuery {
        keyword: q.keyword,
        page: PageParams {
            page_index: q.page_index.unwrap_or(1),
            page_size: q.page_size.unwrap_or(20),
        },
        ..Default::default()
    };
    let data = state.client.list_devices(&query).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    get,
    path = "/api/v1/devices/{id}",
    params(("id" = i32, Path, description = "Device ID")),
    responses((status = 200, description = "Single device detail with sensors"))
)]
async fn get_device(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
) -> Result<Json<ApiOk<DeviceInfo>>, ServerError> {
    let did = DeviceId::new(id)?;
    let data = state.client.get_device(did).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    get,
    path = "/api/v1/devices/status",
    params(BatchIdsParams),
    responses((status = 200, description = "Batch device online status"))
)]
async fn get_devices_status(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BatchIdsParams>,
) -> Result<Json<ApiOk<Vec<DeviceOnlineStatus>>>, ServerError> {
    let ids = parse_ids(&q.dev_ids)?;
    let data = state.client.get_devices_status(&ids).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    get,
    path = "/api/v1/devices/latest",
    params(BatchIdsParams),
    responses((status = 200, description = "Batch latest sensor values"))
)]
async fn get_devices_latest(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BatchIdsParams>,
) -> Result<Json<ApiOk<Vec<DeviceLatestData>>>, ServerError> {
    let ids = parse_ids(&q.dev_ids)?;
    let data = state.client.get_devices_latest_data(&ids).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    get,
    path = "/api/v1/devices/{id}/sensors",
    params(("id" = i32, Path, description = "Device ID")),
    responses((status = 200, description = "Sensors on device"))
)]
async fn list_device_sensors(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
) -> Result<Json<ApiOk<Vec<SensorInfo>>>, ServerError> {
    let did = DeviceId::new(id)?;
    let data = state.client.list_sensors(did, None).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    get,
    path = "/api/v1/devices/{id}/data",
    params(("id" = i32, Path, description = "Device ID"), HistoryParams),
    responses((status = 200, description = "Historical sensor data page"))
)]
async fn query_device_data(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    Query(q): Query<HistoryParams>,
) -> Result<Json<ApiOk<SensorDataPage>>, ServerError> {
    let did = DeviceId::new(id)?;
    let query = SensorDataQuery {
        device_id: did,
        api_tags: q.api_tags,
        filter: SensorDataFilter::default(),
        page: PageParams {
            page_index: q.page_index.unwrap_or(1),
            page_size: q.page_size.unwrap_or(20),
        },
    };
    let data = state.client.query_sensor_data(&query).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    post,
    path = "/api/v1/devices/{id}/cmd",
    params(("id" = i32, Path, description = "Device ID")),
    request_body = CommandBody,
    responses(
        (status = 200, description = "Command dispatched"),
        (status = 400, description = "Validation error", body = ApiErrorBody)
    )
)]
async fn send_device_command(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    Json(body): Json<CommandBody>,
) -> Result<Json<ApiOk<CommandReceipt>>, ServerError> {
    let did = DeviceId::new(id)?;
    let tag = ApiTag::new(&body.api_tag)?;
    let val = SensorValue::parse_literal(&body.value);
    let data = state.client.send_command(did, &tag, &val).await?;
    Ok(ApiOk::wrap(data))
}

#[utoipa::path(
    post,
    path = "/api/v1/devices/{id}/upload",
    params(("id" = i32, Path, description = "Device ID")),
    request_body = UploadBody,
    responses((status = 200, description = "Data point uploaded"))
)]
async fn upload_device_data(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    Json(body): Json<UploadBody>,
) -> Result<Json<ApiOk<CommandReceipt>>, ServerError> {
    let did = DeviceId::new(id)?;
    let tag = ApiTag::new(&body.api_tag)?;
    let batch = SensorUploadBatch {
        datas_dto: vec![SensorSeries {
            api_tag: tag.to_string(),
            point_dto: vec![SensorDataPoint {
                value: SensorValue::parse_literal(&body.value),
                record_time: None,
            }],
        }],
    };
    let data = state.client.upload_sensor_data(did, &batch).await?;
    Ok(ApiOk::wrap(data))
}

fn parse_ids(raw: &str) -> Result<Vec<DeviceId>, NleError> {
    let mut ids = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let num: i32 = trimmed.parse().map_err(|_| NleError::Validation {
            field: "dev_ids",
            reason: format!("无效设备 ID `{trimmed}`"),
        })?;
        ids.push(DeviceId::new(num)?);
    }
    if ids.is_empty() {
        return Err(NleError::Validation {
            field: "dev_ids",
            reason: "dev_ids 不能为空".into(),
        });
    }
    Ok(ids)
}
