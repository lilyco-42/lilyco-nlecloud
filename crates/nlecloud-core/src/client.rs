use std::sync::Arc;
use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder};
use serde::de::DeserializeOwned;
use serde::Serialize;
use tokio::sync::RwLock;

use crate::config::{ApiConfig, AuthConfig, NleConfig};
use crate::error::{NleError, NleResult};
use crate::types::{
    AccessToken, ApiEnvelope, ApiTag, CommandReceipt, DeviceId, DeviceInfo, DeviceLatestData,
    DeviceOnlineStatus, DeviceQuery, DeviceUpsert, GroupedDataQuery, LoginRequest, LoginResult,
    PagerSet, PageParams, ProjectId, ProjectInfo, ProjectQuery, SensorDataPage, SensorDataQuery,
    SensorInfo, SensorUploadBatch, SensorUpsert, SensorValue,
};

/// 聚合查询等慢接口的专用超时（云平台聚合计算实测 9s 以上）
const AGGREGATE_TIMEOUT: Duration = Duration::from_secs(60);

/// 异步 NLECloud 客户端（Rule of 4: 4 fields）
#[derive(Clone)]
pub struct NleClient {
    http: Client,
    api: ApiConfig,
    auth: AuthConfig,
    token: Arc<RwLock<Option<AccessToken>>>,
}

impl NleClient {
    /// 按配置创建客户端（零 unwrap，构建期校验 URL/超时）
    pub fn new(config: NleConfig) -> NleResult<Self> {
        config.api.validate()?;
        let http = Client::builder()
            .timeout(config.api.timeout())
            .build()
            .map_err(|err| NleError::Config {
                message: format!("初始化 HTTP 客户端失败: {err}"),
                hint: "检查系统 TLS/网络配置".into(),
            })?;

        let initial_token = match config.auth.initial_token() {
            Some(raw) => Some(AccessToken::new(raw)?),
            None => None,
        };

        Ok(Self {
            http,
            api: config.api,
            auth: config.auth,
            token: Arc::new(RwLock::new(initial_token)),
        })
    }

    /// 显式设置缓存的 AccessToken
    pub async fn set_token(&self, token: AccessToken) {
        let mut guard = self.token.write().await;
        *guard = Some(token);
    }

    /// 读取当前缓存的 AccessToken（不触发网络请求）
    pub async fn cached_token(&self) -> Option<AccessToken> {
        self.token.read().await.clone()
    }

    /// 用户登录并缓存 AccessToken（POST /users/login）
    pub async fn login(&self, account: &str, password: &str) -> NleResult<LoginResult> {
        if account.trim().is_empty() || password.trim().is_empty() {
            return Err(NleError::Validation {
                field: "account/password",
                reason: "账号和密码均不能为空".into(),
            });
        }
        let body = LoginRequest {
            account: account.trim().to_owned(),
            password: password.trim().to_owned(),
            is_remember_me: true,
        };
        let url = self.endpoint("users/login");
        let res: LoginResult = self
            .execute_with_retry(&url, || self.http.post(&url).json(&body))
            .await?;
        self.set_token(res.access_token.clone()).await;
        Ok(res)
    }

    /// 查询单个项目（GET /projects/{projectId}）
    pub async fn get_project(&self, project_id: ProjectId) -> NleResult<ProjectInfo> {
        let url = self.endpoint(&format!("projects/{project_id}"));
        self.authed_request(Method::GET, &url, &[], None::<&()>)
            .await
    }

    /// 模糊分页查询项目（GET /projects）
    pub async fn list_projects(&self, query: &ProjectQuery) -> NleResult<PagerSet<ProjectInfo>> {
        let url = self.endpoint("projects");
        let mut params = vec![
            ("PageIndex".to_owned(), query.page.page_index.to_string()),
            ("PageSize".to_owned(), query.page.page_size.to_string()),
        ];
        if let Some(kw) = &query.keyword {
            params.push(("Keyword".to_owned(), kw.clone()));
        }
        if let Some(tag) = &query.project_tag {
            params.push(("ProjectTag".to_owned(), tag.clone()));
        }
        if let Some(kind) = &query.network_kind {
            params.push(("NetWorkKind".to_owned(), kind.clone()));
        }
        self.authed_request(Method::GET, &url, &params, None::<&()>)
            .await
    }

    /// 查询项目下所有传感器
    ///
    /// 实测 NLECloud 的 `GET /projects/{id}/sensors` 返回空数组，
    /// 因此改为遍历项目下设备、聚合设备详情里的 `sensors` 字段。
    pub async fn list_project_sensors(&self, project_id: ProjectId) -> NleResult<Vec<SensorInfo>> {
        let mut page_index = 1u32;
        let mut devices = Vec::new();
        loop {
            let query = DeviceQuery {
                keyword: None,
                project_id: Some(project_id),
                is_online: None,
                page: PageParams {
                    page_index,
                    page_size: 100,
                },
            };
            let set = self.list_devices(&query).await?;
            let page_count = set.page_count.max(1);
            devices.extend(set.page_set);
            if page_index >= page_count {
                break;
            }
            page_index += 1;
        }
        let mut sensors = Vec::new();
        for device in devices {
            let device_id = DeviceId::new(device.device_id)?;
            sensors.extend(self.get_device(device_id).await?.sensors);
        }
        Ok(sensors)
    }

    /// 查询单个设备详情（GET /devices/{deviceId}）
    pub async fn get_device(&self, device_id: DeviceId) -> NleResult<DeviceInfo> {
        let url = self.endpoint(&format!("devices/{device_id}"));
        self.authed_request(Method::GET, &url, &[], None::<&()>)
            .await
    }

    /// 模糊分页查询设备（GET /devices）
    ///
    /// NLECloud 实测规则：若所有过滤条件均为空，服务端会拒绝请求，
    /// 因此无条件时自动补齐 `StartDate=2000-01-01 00:00:00` 兜底。
    pub async fn list_devices(&self, query: &DeviceQuery) -> NleResult<PagerSet<DeviceInfo>> {
        let url = self.endpoint("devices");
        let mut params = vec![
            ("PageIndex".to_owned(), query.page.page_index.to_string()),
            ("PageSize".to_owned(), query.page.page_size.to_string()),
        ];
        let mut has_filter = false;
        if let Some(kw) = &query.keyword {
            params.push(("Keyword".to_owned(), kw.clone()));
            has_filter = true;
        }
        if let Some(pid) = query.project_id {
            params.push(("ProjectKeyWord".to_owned(), pid.to_string()));
            has_filter = true;
        }
        if let Some(online) = query.is_online {
            params.push(("IsOnline".to_owned(), online.to_string()));
            has_filter = true;
        }
        if !has_filter {
            params.push(("StartDate".to_owned(), "2000-01-01 00:00:00".to_owned()));
        }
        self.authed_request(Method::GET, &url, &params, None::<&()>)
            .await
    }

    /// 批量查询设备在线状态（GET /devices/status?devIds=...）
    pub async fn get_devices_status(
        &self,
        device_ids: &[DeviceId],
    ) -> NleResult<Vec<DeviceOnlineStatus>> {
        let ids = join_device_ids(device_ids)?;
        let url = self.endpoint("devices/status");
        let params = vec![("devIds".to_owned(), ids)];
        self.authed_request(Method::GET, &url, &params, None::<&()>)
            .await
    }

    /// 批量查询设备最新传感数据（GET /devices/datas?devIds=...）
    pub async fn get_devices_latest_data(
        &self,
        device_ids: &[DeviceId],
    ) -> NleResult<Vec<DeviceLatestData>> {
        let ids = join_device_ids(device_ids)?;
        let url = self.endpoint("devices/datas");
        let params = vec![("devIds".to_owned(), ids)];
        self.authed_request(Method::GET, &url, &params, None::<&()>)
            .await
    }

    /// 新增设备（POST /devices），返回新建设备 ID
    pub async fn add_device(&self, device: &DeviceUpsert) -> NleResult<i32> {
        let url = self.endpoint("devices");
        self.authed_request(Method::POST, &url, &[], Some(device))
            .await
    }

    /// 更新设备信息（PUT /devices/{deviceId}）
    pub async fn update_device(
        &self,
        device_id: DeviceId,
        device: &DeviceUpsert,
    ) -> NleResult<CommandReceipt> {
        let url = self.endpoint(&format!("devices/{device_id}"));
        self.authed_receipt(Method::PUT, &url, &[], Some(device))
            .await
    }

    /// 删除设备（DELETE /devices/{deviceId}）
    pub async fn delete_device(&self, device_id: DeviceId) -> NleResult<CommandReceipt> {
        let url = self.endpoint(&format!("devices/{device_id}"));
        self.authed_receipt(Method::DELETE, &url, &[], None::<&()>)
            .await
    }

    /// 查询设备单个传感器（GET /devices/{deviceId}/sensors/{apiTag}）
    pub async fn get_sensor(&self, device_id: DeviceId, api_tag: &ApiTag) -> NleResult<SensorInfo> {
        let url = self.endpoint(&format!("devices/{device_id}/sensors/{api_tag}"));
        self.authed_request(Method::GET, &url, &[], None::<&()>)
            .await
    }

    /// 查询设备下传感器列表
    ///
    /// 实测 NLECloud：`GET /devices/{id}/sensors` 不带过滤条件时返回 HTTP 405，
    /// 带 `apiTags` 才 200。所以无过滤条件时回退到设备详情里的 `sensors` 字段。
    pub async fn list_sensors(
        &self,
        device_id: DeviceId,
        api_tags: Option<&str>,
    ) -> NleResult<Vec<SensorInfo>> {
        let Some(tags) = api_tags.map(str::trim).filter(|tags| !tags.is_empty()) else {
            return Ok(self.get_device(device_id).await?.sensors);
        };
        let url = self.endpoint(&format!("devices/{device_id}/sensors"));
        let params = vec![("apiTags".to_owned(), tags.to_owned())];
        self.authed_request(Method::GET, &url, &params, None::<&()>)
            .await
    }

    /// 新增传感器/执行器/摄像头（POST /devices/{deviceId}/sensors），返回新建传感 ID
    pub async fn add_sensor(&self, device_id: DeviceId, sensor: &SensorUpsert) -> NleResult<i32> {
        let url = self.endpoint(&format!("devices/{device_id}/sensors"));
        self.authed_request(Method::POST, &url, &[], Some(sensor))
            .await
    }

    /// 更新传感器/执行器/摄像头（PUT /devices/{deviceId}/sensors/{apiTag}）
    pub async fn update_sensor(
        &self,
        device_id: DeviceId,
        api_tag: &ApiTag,
        sensor: &SensorUpsert,
    ) -> NleResult<CommandReceipt> {
        let url = self.endpoint(&format!("devices/{device_id}/sensors/{api_tag}"));
        self.authed_receipt(Method::PUT, &url, &[], Some(sensor))
            .await
    }

    /// 删除传感器/执行器/摄像头（DELETE /devices/{deviceId}/sensors/{apiTag}）
    pub async fn delete_sensor(
        &self,
        device_id: DeviceId,
        api_tag: &ApiTag,
    ) -> NleResult<CommandReceipt> {
        let url = self.endpoint(&format!("devices/{device_id}/sensors/{api_tag}"));
        self.authed_receipt(Method::DELETE, &url, &[], None::<&()>)
            .await
    }

    /// 查询设备历史传感数据（GET /devices/{deviceId}/datas）
    pub async fn query_sensor_data(&self, query: &SensorDataQuery) -> NleResult<SensorDataPage> {
        let url = self.endpoint(&format!("devices/{}/datas", query.device_id));
        let params = build_sensor_data_params(query);
        self.authed_request(Method::GET, &url, &params, None::<&()>)
            .await
    }

    /// 聚合查询设备历史传感数据（GET /devices/{deviceId}/datas/grouping）
    ///
    /// 云平台聚合计算较慢（实测 9s 以上），单独放宽超时，
    /// 避免被默认 8s 超时误判为网络故障。
    pub async fn query_grouped_sensor_data(
        &self,
        query: &GroupedDataQuery,
    ) -> NleResult<SensorDataPage> {
        let url = self.endpoint(&format!("devices/{}/datas/grouping", query.device_id));
        let params = build_grouped_data_params(query);
        self.authed_request_with_timeout(
            Method::GET,
            &url,
            &params,
            None::<&()>,
            AGGREGATE_TIMEOUT,
        )
        .await
    }

    /// 上报传感数据点（POST /devices/{deviceId}/datas）
    pub async fn upload_sensor_data(
        &self,
        device_id: DeviceId,
        batch: &SensorUploadBatch,
    ) -> NleResult<CommandReceipt> {
        let url = self.endpoint(&format!("devices/{device_id}/datas"));
        self.authed_receipt(Method::POST, &url, &[], Some(batch))
            .await
    }

    /// 向设备执行器下发控制命令（POST /Cmds?deviceId=...&apiTag=...）
    pub async fn send_command(
        &self,
        device_id: DeviceId,
        api_tag: &ApiTag,
        value: &SensorValue,
    ) -> NleResult<CommandReceipt> {
        let url = self.endpoint("Cmds");
        let params = vec![
            ("deviceId".to_owned(), device_id.to_string()),
            ("apiTag".to_owned(), api_tag.to_string()),
        ];
        self.authed_receipt(Method::POST, &url, &params, Some(value))
            .await
    }

    async fn ensure_token(&self) -> NleResult<AccessToken> {
        if let Some(tok) = self.cached_token().await {
            return Ok(tok);
        }
        if self.auth.has_credentials() {
            let res = self.login(&self.auth.account, &self.auth.password).await?;
            return Ok(res.access_token);
        }
        Err(NleError::Auth {
            message: "未检测到 AccessToken，且未配置自动登录凭据".into(),
            hint: "请在 config/nlecloud.toml 或环境变量中配置 NLECLOUD_TOKEN 或 NLECLOUD_ACCOUNT/NLECLOUD_PASSWORD".into(),
        })
    }

    async fn authed_request<B, T>(
        &self,
        method: Method,
        url: &str,
        params: &[(String, String)],
        body: Option<&B>,
    ) -> NleResult<T>
    where
        B: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let token = self.ensure_token().await?;
        let first = self
            .execute_with_retry(url, || {
                build_authed_req(&self.http, method.clone(), url, &token, params, body)
            })
            .await;

        match first {
            Ok(data) => Ok(data),
            Err(err) if err.is_token_expired() && self.auth.has_credentials() => {
                let refreshed = self.login(&self.auth.account, &self.auth.password).await?;
                self.execute_with_retry(url, || {
                    build_authed_req(
                        &self.http,
                        method.clone(),
                        url,
                        &refreshed.access_token,
                        params,
                        body,
                    )
                })
                .await
            }
            Err(err) => Err(err),
        }
    }

    /// 与 [`Self::authed_request`] 相同，但为本次请求单独指定超时
    async fn authed_request_with_timeout<B, T>(
        &self,
        method: Method,
        url: &str,
        params: &[(String, String)],
        body: Option<&B>,
        timeout: Duration,
    ) -> NleResult<T>
    where
        B: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let token = self.ensure_token().await?;
        let first = self
            .execute_with_retry(url, || {
                build_authed_req(&self.http, method.clone(), url, &token, params, body)
                    .timeout(timeout)
            })
            .await;

        match first {
            Ok(data) => Ok(data),
            Err(err) if err.is_token_expired() && self.auth.has_credentials() => {
                let refreshed = self.login(&self.auth.account, &self.auth.password).await?;
                self.execute_with_retry(url, || {
                    build_authed_req(
                        &self.http,
                        method.clone(),
                        url,
                        &refreshed.access_token,
                        params,
                        body,
                    )
                    .timeout(timeout)
                })
                .await
            }
            Err(err) => Err(err),
        }
    }

    async fn authed_receipt<B>(
        &self,
        method: Method,
        url: &str,
        params: &[(String, String)],
        body: Option<&B>,
    ) -> NleResult<CommandReceipt>
    where
        B: Serialize + ?Sized,
    {
        let token = self.ensure_token().await?;
        let first = self
            .execute_receipt_with_retry(url, || {
                build_authed_req(&self.http, method.clone(), url, &token, params, body)
            })
            .await;

        match first {
            Ok(receipt) => Ok(receipt),
            Err(err) if err.is_token_expired() && self.auth.has_credentials() => {
                let refreshed = self.login(&self.auth.account, &self.auth.password).await?;
                self.execute_receipt_with_retry(url, || {
                    build_authed_req(
                        &self.http,
                        method.clone(),
                        url,
                        &refreshed.access_token,
                        params,
                        body,
                    )
                })
                .await
            }
            Err(err) => Err(err),
        }
    }

    async fn execute_with_retry<T, F>(&self, url: &str, make_req: F) -> NleResult<T>
    where
        T: DeserializeOwned,
        F: Fn() -> RequestBuilder,
    {
        let max_attempts = usize::from(self.api.max_retries) + 1;
        for attempt in 0..max_attempts {
            let envelope = self.send_envelope::<T>(url, make_req()).await;
            match envelope {
                Ok(env) => return unwrap_envelope(url, env),
                Err(err) if err.is_retryable() && attempt + 1 < max_attempts => {
                    tokio::time::sleep(backoff_delay(attempt)).await;
                }
                Err(err) => return Err(err),
            }
        }
        Err(NleError::Config {
            message: "重试循环异常终止".into(),
            hint: "检查 max_retries 配置".into(),
        })
    }

    async fn execute_receipt_with_retry<F>(
        &self,
        url: &str,
        make_req: F,
    ) -> NleResult<CommandReceipt>
    where
        F: Fn() -> RequestBuilder,
    {
        let max_attempts = usize::from(self.api.max_retries) + 1;
        for attempt in 0..max_attempts {
            let envelope = self
                .send_envelope::<serde_json::Value>(url, make_req())
                .await;
            match envelope {
                Ok(env) if env.status == 0 => {
                    return Ok(CommandReceipt {
                        status_code: env.status_code,
                        message: env.msg.unwrap_or_else(|| "ok".into()),
                    });
                }
                Ok(env) => {
                    return Err(NleError::Api {
                        status: env.status,
                        status_code: env.status_code,
                        message: env.msg.unwrap_or_else(|| "云平台未返回错误描述".into()),
                    });
                }
                Err(err) if err.is_retryable() && attempt + 1 < max_attempts => {
                    tokio::time::sleep(backoff_delay(attempt)).await;
                }
                Err(err) => return Err(err),
            }
        }
        Err(NleError::Config {
            message: "重试循环异常终止".into(),
            hint: "检查 max_retries 配置".into(),
        })
    }

    async fn send_envelope<T: DeserializeOwned>(
        &self,
        url: &str,
        req: RequestBuilder,
    ) -> NleResult<ApiEnvelope<T>> {
        let resp = req.send().await.map_err(|source| NleError::Http {
            url: url.to_owned(),
            source,
        })?;
        let status = resp.status();
        let text = resp.text().await.map_err(|source| NleError::Http {
            url: url.to_owned(),
            source,
        })?;
        if !status.is_success() {
            return Err(NleError::HttpStatus {
                status: status.as_u16(),
                url: url.to_owned(),
                body: truncate_body(&text),
            });
        }
        serde_json::from_str(&text).map_err(|err| NleError::Parse {
            url: url.to_owned(),
            message: format!("{err}; body={}", truncate_body(&text)),
        })
    }

    fn endpoint(&self, path: &str) -> String {
        let base = self.api.base_url.trim_end_matches('/');
        let rel = path.trim_start_matches('/');
        format!("{base}/{rel}")
    }
}

fn build_authed_req<B: Serialize + ?Sized>(
    http: &Client,
    method: Method,
    url: &str,
    token: &AccessToken,
    params: &[(String, String)],
    body: Option<&B>,
) -> RequestBuilder {
    let mut req = http
        .request(method, url)
        .header("AccessToken", token.as_str());
    if !params.is_empty() {
        req = req.query(params);
    }
    if let Some(payload) = body {
        req = req.json(payload);
    }
    req
}

fn unwrap_envelope<T>(url: &str, env: ApiEnvelope<T>) -> NleResult<T> {
    if env.status != 0 {
        return Err(NleError::Api {
            status: env.status,
            status_code: env.status_code,
            message: env.msg.unwrap_or_else(|| "云平台未返回错误描述".into()),
        });
    }
    env.result_obj.ok_or_else(|| NleError::Parse {
        url: url.to_owned(),
        message: "云平台返回 Status=0 但 ResultObj 为空".into(),
    })
}

fn join_device_ids(ids: &[DeviceId]) -> NleResult<String> {
    if ids.is_empty() || ids.len() > 100 {
        return Err(NleError::Validation {
            field: "device_ids",
            reason: format!("批量查询设备数量必须在 1..=100 之间，收到 {}", ids.len()),
        });
    }
    let joined = ids
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    Ok(joined)
}

fn build_sensor_data_params(query: &SensorDataQuery) -> Vec<(String, String)> {
    let mut params = vec![
        ("PageIndex".to_owned(), query.page.page_index.to_string()),
        ("PageSize".to_owned(), query.page.page_size.to_string()),
    ];
    if let Some(tags) = &query.api_tags {
        if !tags.trim().is_empty() {
            params.push(("ApiTags".to_owned(), tags.trim().to_owned()));
        }
    }
    if let Some(method) = query.filter.method {
        params.push(("Method".to_owned(), method.to_string()));
    }
    if let Some(time_ago) = query.filter.time_ago {
        params.push(("TimeAgo".to_owned(), time_ago.to_string()));
    }
    if let Some((start, end)) = &query.filter.time_range {
        params.push(("StartDate".to_owned(), start.clone()));
        params.push(("EndDate".to_owned(), end.clone()));
    }
    if let Some(sort) = &query.filter.sort {
        params.push(("Sort".to_owned(), sort.clone()));
    }
    params
}

fn build_grouped_data_params(query: &GroupedDataQuery) -> Vec<(String, String)> {
    let mut params = vec![("GroupBy".to_owned(), query.options.group_by.to_string())];
    if let Some(tags) = &query.api_tags {
        if !tags.trim().is_empty() {
            params.push(("ApiTags".to_owned(), tags.trim().to_owned()));
        }
    }
    if let Some(func) = &query.options.func {
        if !func.trim().is_empty() {
            params.push(("Func".to_owned(), func.trim().to_owned()));
        }
    }
    if let Some((start, end)) = &query.options.time_range {
        params.push(("StartDate".to_owned(), start.clone()));
        params.push(("EndDate".to_owned(), end.clone()));
    }
    params
}

fn backoff_delay(attempt: usize) -> Duration {
    Duration::from_millis(200 * (1_u64 << attempt.min(4)))
}

fn truncate_body(body: &str) -> String {
    const MAX_CHARS: usize = 240;
    let mut chars = body.chars();
    let head: String = chars.by_ref().take(MAX_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}...")
    } else {
        head
    }
}
