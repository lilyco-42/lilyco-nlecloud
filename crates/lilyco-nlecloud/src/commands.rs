//! Lilyco 四端派生命令：一个 struct 自动生成 CLI / TUI / Web GUI / MCP。

use std::future::Future;
use std::path::Path;

use lilyco::prelude::*;
use nlecloud_core::prelude::*;

/// 登录新大陆云平台并获取 AccessToken（Rule of 4: 3 fields）
#[derive(App)]
#[app(
    name = "login",
    about = "登录新大陆云平台（NLECloud）并获取 AccessToken",
    run = "run_login",
    ui_messages = "../i18n/login.toml"
)]
pub struct NleLogin {
    /// 账号（留空则从 config/nlecloud.toml 或 NLECLOUD_ACCOUNT 读取）
    pub account: Option<String>,
    /// 密码（留空则从 config/nlecloud.toml 或 NLECLOUD_PASSWORD 读取）
    pub password: Option<String>,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_login(app: &NleLogin, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let cfg = load_cfg(app.config.as_deref())?;
    let account = app
        .account
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| cfg.auth.account.clone());
    let password = app
        .password
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| cfg.auth.password.clone());

    let client = NleClient::new(cfg).map_err(to_app_err)?;
    let res = block_on(client.login(&account, &password))?;
    let out = serde_json::to_value(&res).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 查询云平台项目列表（Rule of 4: 3 fields）
#[derive(App)]
#[app(
    name = "projects",
    about = "分页或按关键字查询 NLECloud 项目列表",
    run = "run_projects",
    ui_messages = "../i18n/projects.toml"
)]
pub struct NleProjects {
    /// 项目关键字过滤
    pub keyword: Option<String>,
    /// 页码（默认 1）
    pub page: Option<u32>,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_projects(app: &NleProjects, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let client = build_client(app.config.as_deref())?;
    let query = ProjectQuery {
        keyword: app.keyword.clone(),
        page: PageParams {
            page_index: app.page.unwrap_or(1),
            page_size: 20,
        },
        ..Default::default()
    };
    let pager = block_on(client.list_projects(&query))?;
    let out = serde_json::to_value(&pager).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 查询设备列表或单个设备详情（Rule of 4: 4 fields）
#[derive(App)]
#[app(
    name = "devices",
    about = "查询单个设备详情或按项目/关键字分页列出设备",
    run = "run_devices",
    ui_messages = "../i18n/devices.toml"
)]
pub struct NleDevices {
    /// 指定设备 ID（提供则查单个设备详情）
    pub device_id: Option<i32>,
    /// 按项目 ID 过滤
    pub project_id: Option<i32>,
    /// 关键字过滤
    pub keyword: Option<String>,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_devices(app: &NleDevices, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let client = build_client(app.config.as_deref())?;
    if let Some(raw_id) = app.device_id {
        let id = DeviceId::new(raw_id).map_err(to_app_err)?;
        let info = block_on(client.get_device(id))?;
        let out = serde_json::to_value(&info).map_err(|e| AppError::Runtime(e.to_string()))?;
        ctx.done(out.clone(), 0);
        return Ok(out);
    }

    let project_id = match app.project_id {
        Some(pid) => Some(ProjectId::new(pid).map_err(to_app_err)?),
        None => None,
    };
    let query = DeviceQuery {
        keyword: app.keyword.clone(),
        project_id,
        ..Default::default()
    };
    let pager = block_on(client.list_devices(&query))?;
    let out = serde_json::to_value(&pager).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 批量查询设备在线状态（Rule of 4: 2 fields）
#[derive(App)]
#[app(
    name = "status",
    about = "批量查询设备在线状态（dev_ids 用逗号分隔，最多 100 个）",
    run = "run_status",
    ui_messages = "../i18n/status.toml"
)]
pub struct NleStatus {
    /// 设备 ID 列表，逗号分隔，如 1001,1002
    pub dev_ids: String,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_status(app: &NleStatus, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let ids = parse_device_ids(&app.dev_ids)?;
    let client = build_client(app.config.as_deref())?;
    let list = block_on(client.get_devices_status(&ids))?;
    for item in &list {
        ctx.telemetry(
            format!("device_{}_online", item.device_id),
            serde_json::json!(item.is_online),
        );
    }
    let out = serde_json::to_value(&list).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 批量查询设备最新传感器数据（Rule of 4: 2 fields）
#[derive(App)]
#[app(
    name = "sensors",
    about = "读取设备最新传感器数据并实时上报遥测",
    run = "run_sensors",
    ui_messages = "../i18n/sensors.toml"
)]
pub struct NleSensors {
    /// 设备 ID 列表，逗号分隔，如 1001,1002
    pub dev_ids: String,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_sensors(app: &NleSensors, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let ids = parse_device_ids(&app.dev_ids)?;
    let client = build_client(app.config.as_deref())?;
    let list = block_on(client.get_devices_latest_data(&ids))?;
    for dev in &list {
        for s in &dev.datas {
            ctx.telemetry(
                format!("dev{}_{}", dev.device_id, s.api_tag),
                serde_json::json!(s.value),
            );
        }
    }
    let out = serde_json::to_value(&list).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 查询设备传感器历史数据（Rule of 4: 4 fields）
#[derive(App)]
#[app(
    name = "data",
    about = "分页查询单个设备的历史传感数据",
    run = "run_data",
    ui_messages = "../i18n/data.toml"
)]
pub struct NleData {
    /// 设备 ID
    pub device_id: i32,
    /// 传感器 ApiTag（多个用逗号分隔，留空查全部）
    pub api_tags: Option<String>,
    /// 每页条数（默认 20）
    pub page_size: Option<u32>,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_data(app: &NleData, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let device_id = DeviceId::new(app.device_id).map_err(to_app_err)?;
    let client = build_client(app.config.as_deref())?;
    let query = SensorDataQuery {
        device_id,
        api_tags: app.api_tags.clone(),
        filter: SensorDataFilter::default(),
        page: PageParams {
            page_index: 1,
            page_size: app.page_size.unwrap_or(20),
        },
    };
    let page = block_on(client.query_sensor_data(&query))?;
    let out = serde_json::to_value(&page).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 查询项目下所有设备的传感器列表（Rule of 4: 2 fields）
#[derive(App)]
#[app(
    name = "project-sensors",
    about = "查询指定项目下全部设备的传感器/执行器/摄像头元信息",
    run = "run_project_sensors",
    ui_messages = "../i18n/project-sensors.toml"
)]
pub struct NleProjectSensors {
    /// 项目 ID
    pub project_id: i32,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_project_sensors(
    app: &NleProjectSensors,
    ctx: &Context,
) -> Result<serde_json::Value, AppError> {
    let pid = ProjectId::new(app.project_id).map_err(to_app_err)?;
    let client = build_client(app.config.as_deref())?;
    let list = block_on(client.list_project_sensors(pid))?;
    let out = serde_json::to_value(&list).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 查询设备单个或全部传感器元信息（含摄像头 HttpIp/HttpPort）（Rule of 4: 3 fields）
#[derive(App)]
#[app(
    name = "sensor-info",
    about = "查询设备传感器/执行器/摄像头元信息（填 api_tag 查单个，留空查全部）",
    run = "run_sensor_info",
    ui_messages = "../i18n/sensor-info.toml"
)]
pub struct NleSensorInfo {
    /// 设备 ID
    pub device_id: i32,
    /// 单个传感器 ApiTag（留空则查询设备下全部传感器）
    pub api_tag: Option<String>,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_sensor_info(app: &NleSensorInfo, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let did = DeviceId::new(app.device_id).map_err(to_app_err)?;
    let client = build_client(app.config.as_deref())?;
    let out = match app.api_tag.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(tag) => {
            let api_tag = ApiTag::new(tag).map_err(to_app_err)?;
            let info = block_on(client.get_sensor(did, &api_tag))?;
            serde_json::to_value(&info).map_err(|e| AppError::Runtime(e.to_string()))?
        }
        None => {
            let list = block_on(client.list_sensors(did, None))?;
            serde_json::to_value(&list).map_err(|e| AppError::Runtime(e.to_string()))?
        }
    };
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 聚合查询历史传感数据（Rule of 4: 4 fields）
#[derive(App)]
#[app(
    name = "group-data",
    about = "按时间粒度聚合查询传感器历史数据（GroupBy: 1=分钟 2=小时 3=天 4=月）",
    run = "run_group_data",
    ui_messages = "../i18n/group-data.toml"
)]
pub struct NleGroupData {
    /// 设备 ID
    pub device_id: i32,
    /// 传感器 ApiTag（逗号分隔）
    pub api_tags: Option<String>,
    /// 聚合粒度（1=分钟 2=小时 3=天 4=月，默认 2）
    pub group_by: Option<u8>,
    /// 起始时间，格式 "2026-11-01 00:00:00"（需与 --end-date 同时提供；不传则服务端通常返回空）
    pub start_date: Option<String>,
    /// 结束时间，格式 "2026-12-02 23:59:59"（需与 --start-date 同时提供）
    pub end_date: Option<String>,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_group_data(app: &NleGroupData, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let device_id = DeviceId::new(app.device_id).map_err(to_app_err)?;
    let time_range = match (app.start_date.as_deref(), app.end_date.as_deref()) {
        (Some(start), Some(end)) => Some((start.trim().to_owned(), end.trim().to_owned())),
        (None, None) => None,
        _ => {
            return Err(AppError::Runtime(
                "--start-date 与 --end-date 必须同时提供".into(),
            ))
        }
    };
    let client = build_client(app.config.as_deref())?;
    let query = GroupedDataQuery {
        device_id,
        api_tags: app.api_tags.clone(),
        options: GroupOptions {
            group_by: app.group_by.unwrap_or(2),
            func: Some("AVG".into()),
            time_range,
        },
    };
    let page = block_on(client.query_grouped_sensor_data(&query))?;
    let out = serde_json::to_value(&page).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 上报单个传感器测试数据点（Rule of 4: 4 fields）
#[derive(App)]
#[app(
    name = "upload",
    about = "向指定设备的传感器上报一条测试数据点",
    run = "run_upload",
    ui_messages = "../i18n/upload.toml"
)]
pub struct NleUpload {
    /// 设备 ID
    pub device_id: i32,
    /// 传感器 ApiTag
    pub api_tag: String,
    /// 上报值（自动识别 true/false、整数、浮点或文本）
    pub value: String,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_upload(app: &NleUpload, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let device_id = DeviceId::new(app.device_id).map_err(to_app_err)?;
    let api_tag = ApiTag::new(&app.api_tag).map_err(to_app_err)?;
    let val = SensorValue::parse_literal(&app.value);
    let batch = SensorUploadBatch {
        datas_dto: vec![SensorSeries {
            api_tag: api_tag.to_string(),
            point_dto: vec![SensorDataPoint {
                value: val,
                record_time: None,
            }],
        }],
    };
    let client = build_client(app.config.as_deref())?;
    let receipt = block_on(client.upload_sensor_data(device_id, &batch))?;
    let out = serde_json::to_value(&receipt).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

/// 向设备执行器下发控制命令（Rule of 4: 4 fields）
#[derive(App)]
#[app(
    name = "cmd",
    about = "向 NLECloud 设备执行器下发控制指令（如开关 1/0、数值或文本）",
    run = "run_cmd",
    ui_messages = "../i18n/cmd.toml"
)]
pub struct NleCmd {
    /// 目标设备 ID
    pub device_id: i32,
    /// 执行器 ApiTag
    pub api_tag: String,
    /// 指令值（自动识别 true/false、整数、浮点或文本）
    pub value: String,
    /// 配置文件路径（默认 config/nlecloud.toml）
    pub config: Option<String>,
}

pub fn run_cmd(app: &NleCmd, ctx: &Context) -> Result<serde_json::Value, AppError> {
    let device_id = DeviceId::new(app.device_id).map_err(to_app_err)?;
    let api_tag = ApiTag::new(&app.api_tag).map_err(to_app_err)?;
    let val = SensorValue::parse_literal(&app.value);
    let client = build_client(app.config.as_deref())?;

    let receipt = block_on(client.send_command(device_id, &api_tag, &val))?;
    ctx.telemetry(
        format!("cmd_{}_{}", device_id, api_tag),
        serde_json::json!(val),
    );
    let out = serde_json::to_value(&receipt).map_err(|e| AppError::Runtime(e.to_string()))?;
    ctx.done(out.clone(), 0);
    Ok(out)
}

fn load_cfg(path: Option<&str>) -> Result<NleConfig, AppError> {
    let p = path.filter(|s| !s.trim().is_empty()).map(Path::new);
    NleConfig::load_auto(p).map_err(to_app_err)
}

fn build_client(path: Option<&str>) -> Result<NleClient, AppError> {
    let cfg = load_cfg(path)?;
    NleClient::new(cfg).map_err(to_app_err)
}

fn parse_device_ids(raw: &str) -> Result<Vec<DeviceId>, AppError> {
    let mut ids = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let num: i32 = trimmed
            .parse()
            .map_err(|_| AppError::Runtime(format!("无效设备 ID `{trimmed}`，应为正整数")))?;
        ids.push(DeviceId::new(num).map_err(to_app_err)?);
    }
    if ids.is_empty() {
        return Err(AppError::Runtime("请至少提供一个有效的设备 ID".into()));
    }
    Ok(ids)
}

fn block_on<T>(fut: impl Future<Output = NleResult<T>>) -> Result<T, AppError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| AppError::Runtime(format!("初始化异步运行时失败: {e}")))?;
    rt.block_on(fut).map_err(to_app_err)
}

fn to_app_err(err: NleError) -> AppError {
    AppError::Runtime(err.to_string())
}
