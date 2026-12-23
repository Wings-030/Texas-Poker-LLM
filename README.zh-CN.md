# Texas Hold’em LLM

[English](README.md) | 简体中文

一款具有私人牌室风格的单人无限注德州扑克游戏。与 1～8 位电脑对手同桌，打一场快速游戏，或参加单桌锦标赛，再通过统计与回放复盘每一手牌。也可以接入大模型 API，为对手赋予不同的性格、打法和牌桌发言。

打开浏览器即可试玩，也支持在自己的电脑上运行。使用内置策略无需 API Key。所有筹码均为虚拟筹码，不涉及真实货币交易，也不包含多人联网对战。

## 界面预览

墨绿绒面、香槟金细节、定制卡背与八枚角色图标，贯穿大厅和牌桌。布局适配桌面与手机屏幕。

**游戏大厅**

![游戏大厅：模式选择、对手配置与扑克主视觉](docs/previews/lobby.jpg)

**牌桌对局**

![九人牌桌：公共牌、筹码与下注操作区](docs/previews/table.jpg)

## 功能亮点

- **无限注规则**：支持盲注、最小加注、全下、摊牌、平局分池与多人边池结算。
- **两种游戏模式**：固定盲注的快速游戏，以及盲注逐级上涨、玩家逐步淘汰的单桌锦标赛。
- **自定义牌局**：选择 1～8 位对手，调整初始筹码、盲注、AI 难度与游戏速度。
- **可选大模型对手**：按角色启用模型决策，自定义性格、打法和附加提示词；也可直接使用内置启发式策略。
- **统计与复盘**：记录 VPIP、PFR、WTSD、W$SD、筹码盈亏、连胜连败与起手牌表现，按行动逐步回放；未摊牌的对手底牌保持隐藏。
- **自动存档**：在浏览器中保存当前牌局与最多 300 手牌历史，支持 JSON 导入和导出。
- **中英文界面**：可在页头切换语言，提供响应式布局、动画、音效与可选的新手辅助。

## 本地运行

通过 [rustup](https://rustup.rs/) 安装 Rust，在仓库根目录运行以下命令。仓库锁定 Rust 1.100.1 和 WASM 目标。首次构建需要联网下载依赖和 Dioxus 工具。

```sh
rustup show
cargo install dioxus-cli --version 0.7.10 --locked
```

Linux 和 macOS 运行 `./start.sh`，Windows 运行 `start.bat`。脚本构建 Dioxus Web 并启动 Axum。用浏览器访问 http://127.0.0.1:3000/ ，按 Ctrl+C 停止。无需 Node.js。

## 接入大模型

后端支持 OpenAI Chat Completions 协议。填写兼容服务商的 API Base URL、API Key 和模型名称即可接入。

1. 打开“偏好设置 → AI API 设置”。
2. 填写连接信息，例如以 `/v1` 结尾的 API Base URL。
3. 点击“获取模型列表”，页面会先保存当前填写的连接信息，再立即获取模型，模型名称可先留空。选好模型后测试连接；测试也会先保存当前表单。若服务商不支持获取列表，可手动填写模型名称。
4. 在“角色 AI”中为各个对手启用大模型，并填写附加提示词。
5. 在“默认提示词”中编辑各角色的性格与打法。

**同一浏览器配置下，各角色共用 API 连接、模型和采样参数。** 角色级设置控制是否使用模型以及角色提示词，不单独选择模型。

模型动作仍需经过规则引擎校验。未配置 API、请求失败或响应不合法时，会回退到合法动作；格式异常的响应也可能经过重试或修复。模型表现和速度取决于服务商。API 调用（包括测试连接）使用你填写的服务商账户，可能产生费用。

## 存档与恢复

牌局、设置、统计和最近 300 手记录保存在浏览器同源 IndexedDB。升级时保持协议、主机名和端口一致。首次读取仅在数据库无记录时迁移旧 localStorage。切换设备或清除站点数据前，请在「统计」导出 JSON v1，并在新设备导入后继续牌局。读取失败时请先重试，避免清除数据。写入失败时可重试或先导出当前进度。

浏览器在 localStorage 保存随机访客凭据，同源标签页共用。模型配置与 API Key 仅驻留服务进程内存，重启后需要重新填写。导出文件不含该凭据或密钥。访问日志按访客保存在服务器，详细日志可能含对局内容。请限制日志目录权限。

## 开发与部署

`apps/web` 负责 WASM 浏览器适配，`apps/server` 提供 HTTP 和 SSE。规则、AI、协议、会话、界面与模型服务位于 `crates/`。以下命令分别验证原生和浏览器目标，再构建发布包。

```sh
cargo test --locked --workspace --exclude poker-web
cargo check --locked -p poker-web --target wasm32-unknown-unknown
dx build --package poker-web --platform web --release --locked
cargo build --locked --release -p poker-server
```

直接运行服务二进制时，将 `POKER_DIST` 指向 `target/dx/poker-web/release/web/public`（服务默认读取 `dist`）。服务监听 127.0.0.1，`PORT` 默认为 3000，`AI_LOG_DIR` 默认为 `logs`，`DEBUG_AI=true` 设置健康接口的调试标记。公网部署请使用 HTTPS 反向代理，关闭 SSE 响应缓冲。

仅在可信本地测试中运行 `cargo run --locked -p poker-mock-provider`，另开终端执行 `AI_ALLOW_PRIVATE_ENDPOINTS=true ./start.sh`。填入 `http://127.0.0.1:3999/v1`、虚构密钥与 `mock-stream` 模型，开启流式响应。该开关允许所有访客访问内网目标，公网部署请保持关闭。

## 开源协议与美术

Copyright (c) 2026 Texas Hold’em LLM contributors.

项目采用 [GNU Affero General Public License version 3](LICENSE)（AGPL-3.0-only）。视觉资源、大厅主视觉的生成提示词与验证记录见[美术说明](docs/ART_DIRECTION.md)。
