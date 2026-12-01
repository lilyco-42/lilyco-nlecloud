//! `lnle` — 新大陆物联网云平台（NLECloud）四端一体化工具：
//! - CLI：`lnle sensors --dev-ids 1001,1002`
//! - TUI：`lnle --tui`（交互式表单，小组成员免背参数）
//! - Web：`lnle --gui`（可视化调试面板 + 实时遥测）
//! - MCP：`lnle --mcp`（AI Agent 直接调用云平台设备与传感器）

mod commands;

use commands::{
    NleCmd, NleData, NleDevices, NleGroupData, NleLogin, NleProjectSensors, NleProjects,
    NleSensorInfo, NleSensors, NleStatus, NleUpload,
};
use lilyco::prelude::*;

fn build_registry() -> Result<Registry, String> {
    let mut reg = Registry::new();
    let cmds = [
        RegisteredCommand::from_app::<NleLogin>(),
        RegisteredCommand::from_app::<NleProjects>().alias("proj"),
        RegisteredCommand::from_app::<NleProjectSensors>().alias("psen"),
        RegisteredCommand::from_app::<NleDevices>().alias("dev"),
        RegisteredCommand::from_app::<NleStatus>().alias("st"),
        RegisteredCommand::from_app::<NleSensors>().alias("sen"),
        RegisteredCommand::from_app::<NleSensorInfo>().alias("sinfo"),
        RegisteredCommand::from_app::<NleData>(),
        RegisteredCommand::from_app::<NleGroupData>().alias("gdata"),
        RegisteredCommand::from_app::<NleUpload>(),
        RegisteredCommand::from_app::<NleCmd>(),
    ];
    for cmd in cmds {
        reg.register(cmd)
            .map_err(|e| format!("注册命令失败: {e}"))?;
    }
    Ok(reg)
}

fn main() {
    let reg = match build_registry() {
        Ok(r) => r,
        Err(msg) => {
            eprintln!("[E_INIT] {msg}");
            std::process::exit(1);
        }
    };
    lilyco::run_registry("lnle", reg);
}
