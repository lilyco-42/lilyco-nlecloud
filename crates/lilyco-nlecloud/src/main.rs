//! `lnle` — 新大陆物联网云平台（NLECloud）四端一体化工具：
//! - CLI：`lnle sensors --dev-ids 1001,1002`
//! - TUI：`lnle --tui`（交互式表单，小组成员免背参数）
//! - Web：`lnle --gui`（可视化调试面板 + 实时遥测）
//! - MCP：`lnle --mcp`（AI Agent 直接调用云平台设备与传感器）
//!
//! TUI / Web / MCP 三个后端由 `lilyco` 框架在 clap 解析之前拦截，
//! 因此不会出现在 `lnle --help` 的 Options 列表里，但均可正常使用。

mod commands;

use std::ffi::OsString;

use commands::{
    NleCmd, NleData, NleDevices, NleGroupData, NleLogin, NleProjectSensors, NleProjects,
    NleSensorInfo, NleSensors, NleStatus, NleUpload,
};
use lilyco::prelude::*;

/// 注入的默认输出格式。
///
/// 背景：`lilyco-cli` 的 Human 渲染器对超过 500 字符的结果**静默丢弃**
/// （只留一行 stderr 的 `Done in Nms`），导致 `lnle projects` / `lnle login`
/// 这类必然超过 500 字符的命令在管道、脚本、Agent 调用下看起来"查不到数据"。
/// 这里把 CLI 子命令的默认输出统一成 `--json`，全文不过滤、不截断；
/// 需要进度 tick 的场景仍可显式 `--json-stream`。
const DEFAULT_FORMAT_FLAG: &str = "--json";

/// 由框架拦截的后端开关：出现任一即交回 `lilyco::run_registry` 自动分发。
const BACKEND_FLAGS: [&str; 4] = ["--tui", "--gui", "--web", "--mcp"];

/// 已显式指定输出/元信息格式的开关：出现任一即不再注入默认格式。
const FORMAT_FLAGS: [&str; 8] = [
    "--json",
    "--json-stream",
    "--schema",
    "--openai-tool",
    "--anthropic-tool",
    "--openai-responses-tool",
    "--openai-strict-tool",
    "--gemini-tool",
];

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

/// 参数里是否出现过指定开关（同时兼容 `--flag` 与 `--flag=value`）。
fn has_flag(argv: &[OsString], flags: &[&str]) -> bool {
    argv.iter().any(|a| {
        let s = a.to_string_lossy();
        flags.iter().any(|f| s == *f || s.starts_with(&format!("{f}=")))
    })
}

/// 第一个位置参数是否为子命令（clap 要求子命令出现在根级选项之后的首个非选项位）。
fn has_subcommand(argv: &[OsString]) -> bool {
    argv.get(1)
        .map(|a| !a.to_string_lossy().starts_with('-'))
        .unwrap_or(false)
}

/// 是否应改写为纯 CLI 路径并注入默认输出格式。
///
/// 只在"用户没要求其他后端、没指定 `LILYCO_UI`、没显式给格式、且确实带了子命令"时注入，
/// 其余情况一律交回框架，保持 TUI / Web / MCP 与 `--schema` 行为不变。
fn should_inject_default_format(argv: &[OsString]) -> bool {
    has_subcommand(argv)
        && !has_flag(argv, &BACKEND_FLAGS)
        && !has_flag(argv, &FORMAT_FLAGS)
        && std::env::var_os("LILYCO_UI").is_none()
}

fn main() {
    let reg = match build_registry() {
        Ok(r) => r,
        Err(msg) => {
            eprintln!("[E_INIT] {msg}");
            std::process::exit(1);
        }
    };

    let mut argv: Vec<OsString> = std::env::args_os().collect();
    if should_inject_default_format(&argv) {
        argv.push(OsString::from(DEFAULT_FORMAT_FLAG));
        lilyco::run_cli_registry_from("lnle", reg, argv);
    } else {
        lilyco::run_registry("lnle", reg);
    }
}
