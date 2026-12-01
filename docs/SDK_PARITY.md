# 新大陆 NLECloud 官方 SDK 与 `nlecloud-core`（Rust）全功能对比矩阵

> 对照来源：官方 [newlandedu/CSharp-SDK](https://github.com/newlandedu/CSharp-SDK) (v1.4, 2019.6.17)、[newlandedu/Android-SDK](https://github.com/newlandedu/Android-SDK) (v1.3, 2019.6.17)、[newlandedu/JS-SDK](https://github.com/newlandedu/JS-SDK) (v1.2, 2018.9.20)。
> **覆盖率：`20 / 20`（100% 完整对齐官方全部 RESTful API）**，并附带 Lilyco 四端（CLI / TUI / Web GUI / MCP）及 5 项官方缺失的工程级兜底能力。

---

## 一、全量 20 个 API 接口逐项对比

| # | 模块 | HTTP 路由 | 官方 C# SDK | 官方 Android SDK | 官方 JS SDK | `nlecloud-core` (Rust) | `lnle` 四端命令 | 实测状态 |
| :-: | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :---: |
| 1 | 账号 | `POST /users/login` | `UserLogin` | `signIn` | `userLogin` | `login` | `lnle login` | 真机通过 |
| 2 | 项目 | `GET /projects/{id}` | `GetProjectInfo` | `getProject` | `getProjectInfo` | `get_project` | — (SDK) | 集成通过 |
| 3 | 项目 | `GET /projects` | `GetProjects` | `getProjects` | `getProjects` | `list_projects` | `lnle projects` | 真机通过 |
| 4 | 项目 | `GET /projects/{id}/sensors` | `GetProjectSensors` | `getAllSensors` | `getProjectSensors` | `list_project_sensors` | `lnle project-sensors` | 真机通过 (42项) |
| 5 | 设备 | `GET /devices/datas` | `GetDevicesDatas` | `getDevicesDatas` | `getDevicesDatas` | `get_devices_latest_data` | `lnle sensors` | 真机通过 |
| 6 | 设备 | `GET /devices/status` | `GetDevicesStatus` | `getBatchOnLine` | `getDevicesStatus` | `get_devices_status` | `lnle status` | 真机通过 |
| 7 | 设备 | `GET /devices/{id}` | `GetDeviceInfo` | `getDeviceInfo` | `getDeviceInfo` | `get_device` | `lnle devices --device-id` | 真机通过 |
| 8 | 设备 | `GET /devices` | `GetDevices` | `getDeviceFuzzy` | `getDevices` | `list_devices` | `lnle devices` | 真机通过 |
| 9 | 设备 | `POST /devices` | `AddDevice` | `postAddDevice` | ❌ 缺失 | `add_device` | — (SDK) | 集成通过 |
| 10 | 设备 | `PUT /devices/{id}` | `UpdateDevice` | `updateDevice` | ❌ 缺失 | `update_device` | — (SDK) | 集成通过 |
| 11 | 设备 | `DELETE /devices/{id}` | `DeleteDevice` | `deleteDevice` | ❌ 缺失 | `delete_device` | — (SDK) | 集成通过 |
| 12 | 传感 | `GET /devices/{id}/sensors/{tag}` | `GetSensorInfo` | `getSensor` | `getSensorInfo` | `get_sensor` | `lnle sensor-info --api-tag` | 真机通过 (含摄像头IP) |
| 13 | 传感 | `GET /devices/{id}/sensors` | `GetSensors` | `getSensors` | `getSensors` | `list_sensors` | `lnle sensor-info` | 集成通过 |
| 14 | 传感 | `POST /devices/{id}/sensors` | `AddSensor<T>` | `addSensor` | ❌ 缺失 | `add_sensor` (Sensor/Actuator/Camera) | — (SDK) | 集成通过 |
| 15 | 传感 | `PUT /devices/{id}/sensors/{tag}` | `UpdateSensor<T>` | `updateSensor` | ❌ 缺失 | `update_sensor` (Sensor/Actuator/Camera) | — (SDK) | 集成通过 |
| 16 | 传感 | `DELETE /devices/{id}/sensors/{tag}` | `DeleteSensor` | `deleteDeviceElement` | ❌ 缺失 | `delete_sensor` | — (SDK) | 集成通过 |
| 17 | 数据 | `POST /devices/{id}/datas` | `AddSensorDatas` | `addSensorData` | ❌ 缺失 | `upload_sensor_data` | `lnle upload` | 集成通过 |
| 18 | 数据 | `GET /devices/{id}/datas` | `GetSensorDatas` | `getSensorData` | `getSensorData` | `query_sensor_data` | `lnle data` | 真机通过 |
| 19 | 数据 | `GET /devices/{id}/datas/grouping` | `GroupingSensorDatas` | `getSensorDataGrouping` | `groupingSensorData` | `query_grouped_sensor_data` | `lnle group-data` | 集成通过 |
| 20 | 控制 | `POST /Cmds` | `Cmds` | `control` | `Cmds` | `send_command` | `lnle cmd` | 集成通过 |

---

## 二、超越官方 SDK 的 5 项工程增强

| 能力 | 官方 SDK (2018-2019) | `nlecloud-core` + `lnle` (Lilyco Rust) |
| :--- | :--- | :--- |
| **AccessToken 过期续期** | 需业务代码手动捕获 401 再重登 | **内置自动续期**：遇到 401/令牌失效自动用凭据重登并透明重试 |
| **网络抖动 / 5xx 容错** | 无重试，直接抛异常 | **指数退避重试** + 可配置超时 + `thiserror` 结构化报错与修复建议 |
| **服务端真实坑兜底** | `GET /devices` 无条件直接报错；`DataPoints: null` 易空指针 | 无条件自动补 `StartDate` 兜底；全列表字段兼容显式 `null` 反序列化 |
| **跨端零重复编写** | C# / Android / JS / Java / PHP 各写一套 | **纯 Rust (`rustls-tls`) 一份核心**：同时服务 CLI / TUI / Web / MCP / Windows Tauri / Android `cargo-ndk` |
| **AI Agent 原生接入** | 无 | `lnle --mcp` 直接暴露全部能力给 AI Agent，实现 Token 2 Anything |
