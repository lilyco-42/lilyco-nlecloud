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
    run = "run_login"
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
    run = "run_projects"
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
    run = "run_devices"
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
    run = "run_status"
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
    run = "run_sensors"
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
    run = "run_data"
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
        time_range: None,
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

/// 向设备执行器下发控制命令（Rule of 4: 4 fields）
#[derive(App)]
#[app(
    name = "cmd",
    about = "向 NLECloud 设备执行器下发控制指令（如开关 1/0、数值或文本）",
    run = "run_cmd"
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
