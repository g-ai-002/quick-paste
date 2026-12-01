# 开源软件版本统计

本仓库使用到的所有开源软件的版本统计，以及 **MAJOR 最新版本**、 **MINOR 最新版本**、 **PATCH 最新版本**。

版本来源：`Cargo.toml` 与 `rust-toolchain.toml`（全部固定版本号，不使用 `^` / `~` 等范围约束）。

---

## 1. 编译工具链

| 组件        | 版本      | MAJOR 最新版本       | MINOR 最新版本       | PATCH 最新版本       | 查询地址                                                   | 引用文件              | 说明                                                     |
|-------------|-----------|----------------------|----------------------|----------------------|------------------------------------------------------------|-----------------------|----------------------------------------------------------|
| Rust 稳定版 | `1.100.1` | `1.100.1` (已是最新) | `1.100.1` (已是最新) | `1.100.1` (已是最新) | https://static.rust-lang.org/dist/channel-rust-stable.toml | `rust-toolchain.toml` | Rust 稳定版工具链 (含 rustfmt / clippy, minimal profile) |

---

## 2. 运行时依赖

`[dependencies]` 中的跨平台依赖：

| 组件              | 版本      | MAJOR 最新版本       | MINOR 最新版本       | PATCH 最新版本       | 查询地址                                   | 引用文件     | 说明                                    |
|-------------------|-----------|----------------------|----------------------|----------------------|--------------------------------------------|--------------|-----------------------------------------|
| async-channel     | `2.5.0`   | `2.5.0` (已是最新)   | `2.5.0` (已是最新)   | `2.5.0` (已是最新)   | https://crates.io/crates/async-channel     | `Cargo.toml` | 异步通道                                |
| atomic-write-file | `0.3.1`   | `0.3.1` (已是最新)   | `0.3.1` (已是最新)   | `0.3.1` (已是最新)   | https://crates.io/crates/atomic-write-file | `Cargo.toml` | 原子写文件 (本地状态写回)               |
| directories       | `6.0.0`   | `6.0.0` (已是最新)   | `6.0.0` (已是最新)   | `6.0.0` (已是最新)   | https://crates.io/crates/directories       | `Cargo.toml` | 标准用户目录定位                        |
| global-hotkey     | `0.10.0`  | `0.10.0` (已是最新)  | `0.10.0` (已是最新)  | `0.10.0` (已是最新)  | https://crates.io/crates/global-hotkey     | `Cargo.toml` | 全局热键注册与切换                      |
| gpui-kit          | `0.12.0`  | `0.12.0` (已是最新)  | `0.12.0` (已是最新)  | `0.12.0` (已是最新)  | https://crates.io/crates/gpui-kit          | `Cargo.toml` | GPUI Kit 界面框架 (基于 gpui)           |
| image             | `0.25.10` | `0.25.10` (已是最新) | `0.25.10` (已是最新) | `0.25.10` (已是最新) | https://crates.io/crates/image             | `Cargo.toml` | 图像解码 (仅启用 png 特性)              |
| raw-window-handle | `0.6.2`   | `0.6.2` (已是最新)   | `0.6.2` (已是最新)   | `0.6.2` (已是最新)   | https://crates.io/crates/raw-window-handle | `Cargo.toml` | 跨平台窗口句柄抽象                      |
| serde             | `1.0.229` | `1.0.229` (已是最新) | `1.0.229` (已是最新) | `1.0.229` (已是最新) | https://crates.io/crates/serde             | `Cargo.toml` | 序列化框架 (derive)                     |
| serde_yaml        | `0.9.34`  | `0.9.34` (已是最新)  | `0.9.34` (已是最新)  | `0.9.34` (已是最新)  | https://crates.io/crates/serde_yaml        | `Cargo.toml` | YAML 解析与写回 (上游已标记 deprecated) |
| thiserror         | `2.0.21`  | `2.0.21` (已是最新)  | `2.0.21` (已是最新)  | `2.0.21` (已是最新)  | https://crates.io/crates/thiserror         | `Cargo.toml` | 错误类型派生宏                          |
| ureq              | `3.5.2`   | `3.5.2` (已是最新)   | `3.5.2` (已是最新)   | `3.5.2` (已是最新)   | https://crates.io/crates/ureq              | `Cargo.toml` | HTTP 客户端 (远端数据源, NativeTls)     |

---

## 3. Windows 专用依赖

`[target.'cfg(target_os = "windows")'.dependencies]` 中的依赖：

| 组件      | 版本      | MAJOR 最新版本       | MINOR 最新版本       | PATCH 最新版本       | 查询地址                           | 引用文件     | 说明                                  |
|-----------|-----------|----------------------|----------------------|----------------------|------------------------------------|--------------|---------------------------------------|
| tray-icon | `0.27.0`  | `0.27.0` (已是最新)  | `0.27.0` (已是最新)  | `0.27.0` (已是最新)  | https://crates.io/crates/tray-icon | `Cargo.toml` | 托盘图标与原生菜单                    |
| winreg    | `0.56`    | `0.56.0` (已是最新)  | `0.56.0` (已是最新)  | `0.56.0` (已是最新)  | https://crates.io/crates/winreg    | `Cargo.toml` | Windows 注册表 (开机自启 Run 键)      |
| windows   | `0.101.0` | `0.101.0` (已是最新) | `0.101.0` (已是最新) | `0.101.0` (已是最新) | https://crates.io/crates/windows   | `Cargo.toml` | Win32 API 绑定 (microsoft/windows-rs) |

---

## 4. 构建与开发依赖

`[build-dependencies]`、`[dev-dependencies]` 与打包工具：

| 组件           | 版本     | MAJOR 最新版本      | MINOR 最新版本      | PATCH 最新版本      | 查询地址                                | 引用文件                           | 说明                            |
|----------------|----------|---------------------|---------------------|---------------------|-----------------------------------------|------------------------------------|---------------------------------|
| embed-resource | `3.0.12` | `3.0.12` (已是最新) | `3.0.12` (已是最新) | `3.0.12` (已是最新) | https://crates.io/crates/embed-resource | `Cargo.toml`, `build.rs`           | 构建期把 icon.rc 嵌入可执行文件 |
| tempfile       | `3.27.0` | `3.27.0` (已是最新) | `3.27.0` (已是最新) | `3.27.0` (已是最新) | https://crates.io/crates/tempfile       | `Cargo.toml`                       | 单元测试临时文件 / 目录         |
| cargo-packager | `0.11.8` | `0.11.8` (已是最新) | `0.11.8` (已是最新) | `0.11.8` (已是最新) | https://crates.io/crates/cargo-packager | `README.md`, `scripts/package.ps1` | 打包 NSIS setup 与 portable     |

---

## 备注

- **MAJOR 最新版本**：上游最新主版本线（可能跨大版本）的最新发布版本。
- **MINOR 最新版本**：当前使用的主版本线内的最新发布版本。
- **PATCH 最新版本**：当前使用的次版本线（major.minor）内的最新发布版本。
- 标注为 "已是最新" 表示当前版本即为该版本线的最新版本。
- 所有列出的版本均为正式发布版本，不包含预发布版（RC / Beta 等非正式版本）
  与已撤回（yanked）的版本。
- **0.x 版本的组件**（gpui-kit、tray-icon、winreg、windows 等）：按 Rust
  语义化版本惯例，`0.y` 中 y 的变化即为破坏性变更，跨 y 升级等同跨主版本升级，
  需阅读上游 changelog 并同步适配代码。2026-12-01 的升级即包含
  gpui-kit 0.10 → 0.12、tray-icon 0.24 → 0.27、windows 0.62 → 0.101 三处跨 y 变更。
- **Rust 稳定版**：`rust-toolchain.toml` 固定 `1.100.1`，与 README 的构建说明
  保持一致；Rust 不发布补丁版本，1.100 线最新即 `1.100.1`。升级工具链属于
  大版本线切换，需确认 clippy / rustfmt 无新告警后再合入。
- **gpui-kit**：0.11 / 0.12 的破坏性变更（`WindowBounds::centered` 改收
  `Option<DisplayId>`、`gpui-pre` 与 `web-threads` 成为默认特性等）已随升级
  适配；上游 `windows` 绑定仍固定 0.62，与本仓库直接依赖的 `windows` 0.101
  各自独立解析，互不影响。
- **ureq**：已从 2.x 线迁到重写后的 3.x 线（`3.5.2`）。ureq 3 默认使用
  rustls + 内置 webpki 根证书，为保证自签名 HTTPS 证书仍走 Windows 系统证书库
  校验，`Cargo.toml` 关闭默认特性并显式选择 `TlsProvider::NativeTls`；
  超时配置由 `timeout_read` 改为 `timeout_recv_response` + `timeout_recv_body`。
- **serde_yaml**：上游在 `0.9.34` 之后停止维护并标记 `deprecated`
  （crates.io 上以 `0.9.34+deprecated` 标注），当前功能稳定可继续使用；
  后续如需迁移，可考虑社区维护的替代 crate，但 API 不完全兼容。
- **windows** crate 版本号跳变频繁（`0.62.2` → `0.101.0`），本次升级核对过
  本仓库用到的全部 Win32 函数签名，无需改代码；后续再升级仍需逐一核对
  `Win32_*` 特性下的 API。
- **cargo-packager**：用于生成 setup / portable 安装包，README 与
  `scripts/package.ps1` 指定 `cargo install --version 0.11.8 --locked`
  固定安装，当前即为最新正式版本。
- 版本数据查询时间：2026-12-01（Asia/Shanghai），数据来源为 crates.io API 与
  Rust 发布频道清单
  （[channel-rust-stable.toml](https://static.rust-lang.org/dist/channel-rust-stable.toml)）。
