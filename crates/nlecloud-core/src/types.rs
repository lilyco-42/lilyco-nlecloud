use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{NleError, NleResult};

/// 容错反序列化：NLECloud 在无数据时常返回显式 `null` 而非 `[]`
fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

/// 强类型项目 ID（零信任校验 > 0）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectId(i32);

impl ProjectId {
    pub fn new(id: i32) -> NleResult<Self> {
        if id <= 0 {
            return Err(NleError::Validation {
                field: "project_id",
                reason: format!("必须大于 0，收到 {id}"),
            });
        }
        Ok(Self(id))
    }

    pub fn get(self) -> i32 {
        self.0
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// 强类型设备 ID（零信任校验 > 0）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeviceId(i32);

impl DeviceId {
    pub fn new(id: i32) -> NleResult<Self> {
        if id <= 0 {
            return Err(NleError::Validation {
                field: "device_id",
                reason: format!("必须大于 0，收到 {id}"),
            });
        }
        Ok(Self(id))
    }

    pub fn get(self) -> i32 {
        self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// 强类型传感器标识（禁止空串与空白字符）
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApiTag(String);

impl ApiTag {
    pub fn new(tag: impl Into<String>) -> NleResult<Self> {
        let s = tag.into().trim().to_owned();
        if s.is_empty() {
            return Err(NleError::Validation {
                field: "api_tag",
                reason: "传感器标识不能为空".into(),
            });
        }
        Ok(Self(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ApiTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 访问令牌 Newtype（Debug 自动脱敏，防止日志泄露密钥）
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccessToken(String);

impl AccessToken {
    pub fn new(token: impl Into<String>) -> NleResult<Self> {
        let s = token.into().trim().to_owned();
        if s.is_empty() {
            return Err(NleError::Auth {
                message: "AccessToken 不能为空".into(),
                hint: "请先登录或在配置中提供有效 AccessToken".into(),
            });
        }
        Ok(Self(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let len = self.0.len();
        write!(f, "AccessToken(***len={len}***)")
    }
}

/// 强类型传感器数值（替代裸 serde_json::Value，覆盖 NLECloud 布尔/整数/浮点/文本四类）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SensorValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Null,
}

impl SensorValue {
    /// 将 CLI/表单字符串解析为最精确的强类型传感器值
    pub fn parse_literal(raw: &str) -> Self {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("true") {
            return Self::Bool(true);
        }
        if trimmed.eq_ignore_ascii_case("false") {
            return Self::Bool(false);
        }
        if let Ok(v) = trimmed.parse::<i64>() {
            return Self::Int(v);
        }
        if let Ok(v) = trimmed.parse::<f64>() {
            return Self::Float(v);
        }
        Self::Text(trimmed.to_owned())
    }
}

/// NLECloud 统一响应信封（DTO 镜像：映射官方 ResultMsg<T>）
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase", bound(deserialize = "T: Deserialize<'de>"))]
pub struct ApiEnvelope<T> {
    #[serde(default)]
    pub status: i32,
    #[serde(default)]
    pub status_code: i32,
    #[serde(default)]
    pub msg: Option<String>,
    #[serde(default)]
    pub result_obj: Option<T>,
}

/// 分页查询公共参数（Rule of 4: 2 fields）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageParams {
    pub page_index: u32,
    pub page_size: u32,
}

impl Default for PageParams {
    fn default() -> Self {
        Self {
            page_index: 1,
            page_size: 20,
        }
    }
}

/// 分页结果镜像（DTO 镜像：映射官方 ListPagerSet<T>）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", bound(deserialize = "T: Deserialize<'de>"))]
pub struct PagerSet<T> {
    #[serde(default)]
    pub page_count: u32,
    #[serde(default)]
    pub page_index: u32,
    #[serde(default)]
    pub page_size: u32,
    #[serde(default)]
    pub record_count: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub page_set: Vec<T>,
}

/// 登录请求（Rule of 4: 3 fields）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct LoginRequest {
    pub account: String,
    pub password: String,
    pub is_remember_me: bool,
}

/// 登录结果（DTO 镜像：映射官方 AccountLoginResultDTO，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LoginResult {
    #[serde(default, rename = "UserID")]
    pub user_id: i32,
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub telphone: Option<String>,
    #[serde(default)]
    pub role_name: Option<String>,
    pub access_token: AccessToken,
}

/// 项目查询条件（Rule of 4: 4 fields）
#[derive(Debug, Clone, Default, Serialize)]
pub struct ProjectQuery {
    pub keyword: Option<String>,
    pub project_tag: Option<String>,
    pub network_kind: Option<String>,
    pub page: PageParams,
}

/// 项目信息（DTO 镜像：映射官方 ProjectInfoDTO，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ProjectInfo {
    #[serde(rename = "ProjectID")]
    pub project_id: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub industry: Option<String>,
    #[serde(default)]
    pub net_work_kind: Option<String>,
    #[serde(default)]
    pub project_tag: Option<String>,
    #[serde(default)]
    pub create_date: Option<String>,
    #[serde(default)]
    pub remark: Option<String>,
}

/// 设备查询条件（Rule of 4: 4 fields）
#[derive(Debug, Clone, Default, Serialize)]
pub struct DeviceQuery {
    pub keyword: Option<String>,
    pub project_id: Option<ProjectId>,
    pub is_online: Option<bool>,
    pub page: PageParams,
}

/// 设备在线状态（DTO 镜像：映射官方 OnlineDataDTO）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct DeviceOnlineStatus {
    #[serde(rename = "DeviceID")]
    pub device_id: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub is_online: bool,
    #[serde(default, rename = "LastOnlineIP")]
    pub last_online_ip: Option<String>,
}

/// 传感器/执行器/摄像头元信息（DTO 镜像：合并 SensorInfoDTO / ActuatorInfoDTO / CameraInfoDTO，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SensorInfo {
    pub api_tag: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub groups: u8,
    #[serde(default)]
    pub protocol: u8,
    #[serde(default)]
    pub data_type: u8,
    #[serde(default)]
    pub sensor_type: Option<String>,
    #[serde(default, rename = "DeviceID")]
    pub device_id: i32,
    #[serde(default)]
    pub create_date: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub oper_type: Option<u8>,
    #[serde(default)]
    pub oper_type_attrs: Option<String>,
    #[serde(default)]
    pub http_ip: Option<String>,
    #[serde(default)]
    pub http_port: Option<u16>,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
}

/// 设备详情（DTO 镜像：映射官方 DeviceInfoDTO，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct DeviceInfo {
    #[serde(rename = "DeviceID")]
    pub device_id: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub security_key: Option<String>,
    #[serde(default, rename = "ProjectID")]
    pub project_id: i32,
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub is_online: bool,
    #[serde(default, rename = "LastOnlineIP")]
    pub last_online_ip: Option<String>,
    #[serde(default)]
    pub last_online_time: Option<String>,
    #[serde(default)]
    pub create_date: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sensors: Vec<SensorInfo>,
}

/// 单个传感数据点（Rule of 4: 2 fields）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SensorDataPoint {
    pub value: SensorValue,
    #[serde(default)]
    pub record_time: Option<String>,
}

/// 设备最新传感值项（Rule of 4: 3 fields）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SensorLatestValue {
    pub api_tag: String,
    pub value: SensorValue,
    #[serde(default)]
    pub record_time: Option<String>,
}

/// 设备最新数据集（Rule of 4: 3 fields）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct DeviceLatestData {
    #[serde(rename = "DeviceID")]
    pub device_id: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub datas: Vec<SensorLatestValue>,
}

/// 传感历史数据序列（Rule of 4: 2 fields）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SensorSeries {
    pub api_tag: String,
    #[serde(
        default,
        alias = "PointDTO",
        deserialize_with = "deserialize_null_default"
    )]
    pub point_dto: Vec<SensorDataPoint>,
}

/// 传感历史查询分页响应（DTO 镜像：映射官方 SensorDataInfoDTO，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SensorDataPage {
    #[serde(default)]
    pub count: i32,
    #[serde(default, rename = "DeviceId", alias = "DeviceID")]
    pub device_id: i32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub data_points: Vec<SensorSeries>,
    #[serde(default)]
    pub page_count: i32,
    #[serde(default)]
    pub page_index: i32,
    #[serde(default)]
    pub record_count: i32,
}

/// 历史传感数据附加过滤条件（Rule of 4: 4 fields）
#[derive(Debug, Clone, Default)]
pub struct SensorDataFilter {
    pub method: Option<u8>,
    pub time_ago: Option<f64>,
    pub time_range: Option<(String, String)>,
    pub sort: Option<String>,
}

/// 历史传感数据查询参数（Rule of 4: 4 fields）
#[derive(Debug, Clone)]
pub struct SensorDataQuery {
    pub device_id: DeviceId,
    pub api_tags: Option<String>,
    pub filter: SensorDataFilter,
    pub page: PageParams,
}

/// 聚合统计查询选项（Rule of 4: 3 fields）
#[derive(Debug, Clone, Default)]
pub struct GroupOptions {
    pub group_by: u8,
    pub func: Option<String>,
    pub time_range: Option<(String, String)>,
}

/// 聚合传感数据查询参数（Rule of 4: 3 fields）
#[derive(Debug, Clone)]
pub struct GroupedDataQuery {
    pub device_id: DeviceId,
    pub api_tags: Option<String>,
    pub options: GroupOptions,
}

/// 新增/更新设备请求体（DTO 镜像：映射官方 DeviceAddUpdateDTO，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct DeviceUpsert {
    pub name: String,
    pub tag: String,
    pub protocol: u8,
    pub is_trans: bool,
    pub project_id_or_tag: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coordinate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_img: Option<String>,
    pub is_share: bool,
}

/// 新增/更新传感器请求体（DTO 镜像：映射官方 SensorAddUpdate，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SensorCreatePayload {
    pub name: String,
    pub api_tag: String,
    pub trans_type: u8,
    pub data_type: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_attrs: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub precision: u8,
}

/// 新增/更新执行器请求体（DTO 镜像：映射官方 ActuatorAddUpdate，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct ActuatorCreatePayload {
    pub name: String,
    pub api_tag: String,
    pub trans_type: u8,
    pub data_type: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_attrs: Option<String>,
    pub oper_type: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oper_type_attrs: Option<String>,
    pub serial_number: i32,
}

/// 新增/更新摄像头请求体（DTO 镜像：映射官方 CameraAddUpdate，>4 字段为上游协议要求）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct CameraCreatePayload {
    pub name: String,
    pub api_tag: String,
    pub trans_type: u8,
    pub data_type: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_attrs: Option<String>,
    pub http_ip: String,
    pub http_port: u16,
    pub user_name: String,
    pub password: String,
}

/// 传感器/执行器/摄像头统一强类型创建/更新载荷
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum SensorUpsert {
    Sensor(SensorCreatePayload),
    Actuator(ActuatorCreatePayload),
    Camera(CameraCreatePayload),
}

/// 上传传感器数据请求体（DTO 镜像：映射官方 SensorDataListAddDTO）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SensorUploadBatch {
    pub datas_dto: Vec<SensorSeries>,
}

/// 命令下发结果（Rule of 4: 2 fields）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandReceipt {
    pub status_code: i32,
    pub message: String,
}
