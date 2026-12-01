# Lilyco NLECloud (`nlecloud-core` + `lnle`)

新大陆物联网云平台（NLECloud）的 **零信任强类型 Rust SDK** 与 **Lilyco 四端一体化调试工具（CLI / TUI / Web GUI / MCP）**。

> **Lilyco 愿景**：将计算机前的一切工作和时间归还给人类 — 写一次 Rust 核心，自动获得 CLI、TUI、Web 可视化面板、AI MCP 接口，并可直接复用于 Windows 桌面端与 Android 移动端。

---

## 安装（支持 `cargo binstall` 秒装）

```bash
# 方式 1：cargo binstall 直接拉取预编译二进制（推荐，2 秒完成）
cargo binstall lilyco-nlecloud

# 方式 2：从 crates.io 源码编译安装
cargo install lilyco-nlecloud

# 方式 3：作为 Rust SDK 嵌入项目
cargo add nlecloud-core
```

## 快速开始

### 1. 准备配置（TOML 外置，零硬编码密钥）

```bash
cp config/nlecloud.example.toml config/nlecloud.toml
# 填入你的 NLECloud 账号密码，或直接通过环境变量注入：
# export NLECLOUD_ACCOUNT="your_account"
# export NLECLOUD_PASSWORD="your_password"
```

### 2. 四端运行 `lnle`

> `--tui` / `--gui` / `--mcp` 三个后端开关由 `lilyco` 框架在 clap 解析之前拦截，
> 因此**不会出现在 `lnle --help` 的 Options 列表里**，但均可正常使用。
> 也可以用环境变量 `LILYCO_UI=tui|web|mcp|cli` 切换。

```bash
# 查看所有命令与 JSON Schema（Agent 可消费）
cargo run -p lilyco-nlecloud -- --schema

# CLI：终端快速联调
cargo run -p lilyco-nlecloud -- login
cargo run -p lilyco-nlecloud -- projects
cargo run -p lilyco-nlecloud -- devices --project-id 123
cargo run -p lilyco-nlecloud -- status --dev-ids 1001,1002
cargo run -p lilyco-nlecloud -- sensors --dev-ids 1001,1002
cargo run -p lilyco-nlecloud -- data --device-id 1001 --api-tags temp --page-size 20
cargo run -p lilyco-nlecloud -- cmd --device-id 1001 --api-tag relay --value 1

# TUI：交互式表单（小组成员免背参数）
cargo run -p lilyco-nlecloud -- --tui

# Web GUI：可视化调试面板 + 实时遥测
cargo run -p lilyco-nlecloud -- --gui

# MCP：直接接入 AI Agent 控制物联网设备
cargo run -p lilyco-nlecloud -- --mcp
```

### 3. 输出格式（脚本 / 管道 / Agent 必读）

CLI 子命令**默认输出完整 JSON**，不截断、不丢字段：

```bash
lnle projects                 # 直接得到完整 JSON
lnle projects --json-stream   # 带进度事件的事件流（每行一个 JSON）
```

这样默认的原因：`lilyco-cli` 的 Human 渲染器会丢弃超过 500 字符的结果（只留一行
`Done in Nms`），而 `projects` / `login` / `sensors` 的返回必然超过该长度，
在管道、重定向与 Agent 调用下会表现为"查不到数据"。`lnle` 因此在入口处把
CLI 路径的默认格式改写为 `--json`，避免这个陷阱。

显式给 `--json` / `--json-stream` / `--schema` / `--openai-tool` 等任一格式开关时，
`lnle` 不会做任何改写；`--tui` / `--gui` / `--mcp` 或设置了 `LILYCO_UI` 时也保持原样。

### 4. 作为纯 Rust SDK 嵌入其他项目（Windows Tauri / Android `cargo-ndk`）

```rust
use nlecloud_core::prelude::*;

#[tokio::main]
async fn main() -> NleResult<()> {
    let cfg = NleConfig::load_auto(None)?;
    let client = NleClient::new(cfg)?;

    let latest = client
        .get_devices_latest_data(&[DeviceId::new(1001)?])
        .await?;
    println!("{latest:#?}");
    Ok(())
}
```

### 4. 无头 OpenAPI 3.1 后端 + 自由组合 `shadcn/ui` 实时大屏（推荐）

```bash
# 终端 1：启动无头 OpenAPI 3.1 REST 服务（后端零 UI，带 CORS）
cargo run -p nlecloud-server
# → OpenAPI 3.1 规范：http://127.0.0.1:4810/openapi.json

# 终端 2：启动独立 React + shadcn/ui + Recharts 物联网实时大屏
cd web && pnpm install && pnpm dev
# → 打开 http://localhost:5173
```

---

## 测试与架构

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```

详细架构、四原则合规与 API 映射见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。
