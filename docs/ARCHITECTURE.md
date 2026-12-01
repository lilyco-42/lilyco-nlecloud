# Lilyco NLECloud — 架构设计文档

## 1. 目标（Goal）

1. **填补生态空白**：提供零信任、强类型、无 UI 依赖的新大陆物联网云平台（NLECloud）异步 Rust SDK (`nlecloud-core`)。
2. **一次编写、全端复用**：通过 `lilyco` 框架的 `#[derive(App)]` 与 `Registry`，一个二进制 (`lnle`) 自动派生 **CLI / TUI / Web GUI / MCP** 四端，同时 `nlecloud-core` 可直接复用于后续的 **Tauri Windows 图表客户端**与 **Android (`cargo-ndk`) 原生应用**，彻底消除多语言重复封装 API。

---

## 2. 分层架构

```mermaid
flowchart TD
    CFG["config/nlecloud.toml + 环境变量"] --> CORE["crates/nlecloud-core<br/>(纯 Rust 异步 SDK，零 UI 依赖)"]
    CORE --> APP["crates/lilyco-nlecloud (`lnle`)"]
    CORE -.-> WIN["Phase 2: Windows shadcn/ui 图表客户端 (Tauri)"]
    CORE -.-> AND["Phase 3: Android 纯 CLI 监控端 (cargo-ndk)"]
    APP --> CLI["CLI 终端调试"]
    APP --> TUI["TUI 交互表单"]
    APP --> WEB["Web GUI 可视化面板"]
    APP --> MCP["MCP stdio (AI Agent 直控)"]
```

---

## 3. `lyco_dev` 六大工程铁律落地清单

| 铁律 | 本仓库落实方式 |
| :--- | :--- |
| **稳定性 & 零信任** | `ProjectId` / `DeviceId` / `ApiTag` / `AccessToken` 强类型 Newtype 构造期校验；`SensorValue` 强类型枚举替代裸 `Value`；`#[serde(deny_unknown_fields)]` 严格校验 TOML；`thiserror` 结构化错误；生产代码零 `.unwrap()`；内置 **401/令牌过期自动续期** 与 **瞬时网络/5xx 指数退避重试**。 |
| **可维护性（四原则）** | 目录深度 ≤ 4×4；核心配置、领域结构与命令结构体 ≤ 4 字段；函数参数 ≤ 4；控制流嵌套 ≤ 4；业务配置全部外置 `config/nlecloud.toml` + 环境变量。 |
| **模块化** | `nlecloud-core` 严禁引入任何 UI/TUI/Web 依赖；`lilyco-nlecloud` 仅作薄四端壳层，只依赖 `lilyco` 门面与 `nlecloud-core`。 |
| **安全性** | `AccessToken` 自定义 `Debug` 自动脱敏（只打印长度），`config/nlecloud.toml` 已加入 `.gitignore`，避免密钥入库。 |
| **生态复用** | 全量采用成熟 MIT/Apache-2.0 crate（`reqwest` + `rustls-tls` 零 OpenSSL 跨平台、`tokio`、`serde`、`thiserror`、`toml`），不手搓 HTTP/TLS。 |

---

## 4. NLECloud RESTful API 映射表

所有接口契约均对照官方 [newlandedu/CSharp-SDK](https://github.com/newlandedu/CSharp-SDK) 与 [newlandedu/JS-SDK](https://github.com/newlandedu/JS-SDK) 核实：

| 方法 | HTTP 路由 | 说明 |
| :--- | :--- | :--- |
| `login` | `POST /users/login` | 登录并缓存 `AccessToken` |
| `get_project` / `list_projects` | `GET /projects/{id}` / `GET /projects` | 单个或分页查询项目 |
| `list_project_sensors` | `GET /projects/{id}/sensors` | 查询项目下全部传感器 |
| `get_device` / `list_devices` | `GET /devices/{id}` / `GET /devices` | 单个或分页查询设备 |
| `get_devices_status` | `GET /devices/status?devIds=...` | 批量查在线状态（1..=100） |
| `get_devices_latest_data` | `GET /devices/datas?devIds=...` | 批量查最新传感器值（1..=100） |
| `get_sensor` / `list_sensors` | `GET /devices/{id}/sensors[/{tag}]` | 查询设备传感器元信息 |
| `query_sensor_data` / `query_grouped_sensor_data` | `GET /devices/{id}/datas[/grouping]` | 查询历史/聚合传感数据 |
| `upload_sensor_data` | `POST /devices/{id}/datas` | 上报传感数据点 |
| `send_command` | `POST /Cmds?deviceId=...&apiTag=...` | 向执行器下发控制指令 |
