# Texas Hold’em LLM · 德州扑克

[English](README.md) · **简体中文**　|　[本地启动](#本地启动) · [接入大模型](#接入大模型) · [存档与恢复](#存档与恢复)

在浏览器里和 1～8 名电脑对手打无限注德州扑克。可以开一桌固定盲注的快速游戏，也可以参加盲注逐级上涨的单桌锦标赛。**无需 API Key 就能开局**，所有筹码均为虚拟筹码，仅支持单人游戏。

![六人桌翻牌圈，底池为 300，轮到玩家行动](docs/previews/table.jpg)

## 本地启动

当前版本使用 Rust 构建。Dioxus Web 在浏览器中运行牌局，Axum 在本机提供页面和模型接口。无需安装 Node.js 或 npm。

### 第一次运行

1. 安装 [Git](https://git-scm.com/downloads) 和 [Rustup](https://rustup.rs/)。Windows 用户按 Rustup 提示安装 MSVC 的 C++ 生成工具，完成后重新打开终端。
2. 在终端运行以下命令。如果已经下载并解压了 GitHub 上的源码 ZIP，请直接进入包含 `Cargo.toml` 的目录，从 `rustup show` 开始。

```sh
git clone --branch Rust-remake https://github.com/Wings-030/Texas-Poker-LLM.git
cd Texas-Poker-LLM
rustup show
cargo install dioxus-cli --version 0.7.10 --locked
```

仓库通过 [rust-toolchain.toml](rust-toolchain.toml) 指定 Rust 1.100.1 和 `wasm32-unknown-unknown` 目标。首次安装和构建需要联网，下载及编译可能需要几分钟。

### 每次打开游戏

| 系统 | 在项目根目录启动 |
| --- | --- |
| Windows | 双击 `start.bat`，或在 PowerShell 运行 `.\start.bat` |
| macOS / Linux | 在终端运行 `./start.sh`。若 ZIP 解压后没有执行权限，运行 `sh start.sh` |

看到终端输出 `Running` 和 `poker-server` 后，**手动打开 [http://127.0.0.1:3000/](http://127.0.0.1:3000/)**。游玩时保持终端开启，按 Ctrl+C 停止服务。直接双击 `index.html` 无法启动游戏。

**本地 API 访问**　两个启动脚本默认允许内网模型地址和 Clash / Mihomo 的 Fake-IP。使用 Fake-IP 时需保持代理的 TUN 路由生效。任何能访问该服务的访客都可借此请求内网地址。对外共享或使用反向代理前，请设置 `AI_ALLOW_PRIVATE_ENDPOINTS=false` 并重启。直接运行服务二进制时默认仅允许公网地址。

<details>
<summary>页面打不开怎么办？</summary>

- 找不到 `dx` 时，重新打开终端并运行 `dx --version`，确认安装成功且 Cargo 的 bin 目录已加入 PATH。
- 打开 [健康检查](http://127.0.0.1:3000/api/health)。服务正常时会返回含 `"ok":true` 的 JSON。无法连接时，请查看启动窗口中的第一条错误。
- 如果 3000 端口被占用，macOS / Linux 可运行 `PORT=3001 sh start.sh`。Windows PowerShell 先运行 `$env:PORT = "3001"`，再运行 `.\start.bat`。之后访问 [http://127.0.0.1:3001/](http://127.0.0.1:3001/)。更换端口后，浏览器会使用独立的存档空间。

</details>

## 第一手牌

`Rust-remake` 默认打开私人牌室。点 **快速入座**，即可与五名对手在 5,000 筹码、25/50 盲注的牌桌上开局。要换对手、盲注或速度，点 **牌桌设置**。想玩逐级升盲的比赛，点 **锦标赛**，配置好后点 **坐下并开始**。

![私人牌室大厅，左侧快速入座，右侧是迎宾台灯](docs/previews/lobby.jpg)

- **下注** 的快捷额和滑杆只调整本街目标总额。全下前会显示实际投入，焦点默认落在「取消」。Tab 和 Shift+Tab 在两个选项间循环，Esc 取消并将焦点送回全下按钮。
- **牌局信息** 可查看行动记录和各底池的分配。行动位有文字和细线提示，窄屏自动分排。[双人桌](docs/previews/heads-up.jpg) · [九人桌](docs/previews/nine.jpg) · [手机端](docs/previews/mobile.jpg)
- **偏好设置** 可以调整动画、音效、自动下一手和新手辅助。大厅底部的「中 / EN」切换语言。关闭动画、选择即时速度或启用系统减少动态效果，可跳过人物动作和牌筹飞行。
- **统计** 可查看入池率、翻牌前加注率和筹码盈亏。**历史复盘** 可逐步回看行动，未公开的对手底牌保持隐藏。

## 接入大模型

这是可选功能。需要支持 OpenAI Chat Completions 的服务商。**测试连接和模型决策可能产生费用。**

1. 打开 **偏好设置 → API 连接**，填写服务商的 API Base URL 和 API Key。地址通常以 `/v1` 结尾。
2. 点 **获取模型列表**，也可以直接填写模型名称。点 **测试连接** 验证。这两项操作只使用草稿。更换地址时需重新填写密钥、自定义请求头和参数。
3. 在 **角色与提示词** 中检查每位对手的「启用大模型」开关。只想让一位对手调用模型时，请关闭其他角色的开关。各角色共用连接配置，可以分别设置性格、打法和附加提示词，并可预览系统提示词。
4. 点击 **保存更改** 一起应用各页设置。取消或关闭窗口会放弃草稿。清空日志会立即生效。

服务不可用时，游戏会使用内置策略继续。等待模型时也可手动取消请求。**模型配置和密钥只保存在服务进程内存中**，重启服务后需重新填写。同源标签页共用浏览器的访客凭据。服务器按访客保存日志，详细日志可能包含牌局内容。

## 存档与恢复

浏览器会在 IndexedDB 中保存当前牌局、设置、累计统计和最近 300 手记录。用同一浏览器和相同地址重新打开，点击 **继续上次牌局**。升级时请保持协议、主机名和端口一致，`localhost` 和 `127.0.0.1` 的存档相互独立。

- 换设备或清除站点数据前，在 **统计 → 导出存档** 下载 JSON v1 文件。在新环境中选择 **统计 → 导入存档**。导出文件不含模型密钥或访客凭据。
- 旧版 localStorage 存档仅在 IndexedDB 无记录时迁移。读取失败请先重试，保留原有站点数据。自动保存失败时，请在关闭页面前重试或导出当前进度。

## 开发与部署

[Web 客户端](apps/web) 负责浏览器存储、音效与网络请求。[Axum 服务](apps/server) 托管静态资源和 API。[crates](crates) 包含规则引擎、本地 AI、模型协议、会话和界面。

[「私人牌室」前端架构方案](FRONTEND.zh-CN.md) 包含大厅和第一人称牌桌的设计稿、组件边界与分阶段验收标准。上图均为运行中的 Web 界面。[美术来源](public/art/private-room/README.md) · [浏览器验收和性能记录](docs/private-room-validation.zh-CN.md)

```sh
cargo test --locked --workspace --exclude poker-web
cargo check --locked -p poker-web --target wasm32-unknown-unknown
dx build --package poker-web --platform web --release --locked
cargo build --locked --release -p poker-server
```

如需回退旧版布局，执行下方构建命令，再直接运行服务二进制并指定静态目录。启动脚本会重新构建默认新版。两种布局共用 v1 存档，跨版本验证前请导出备份并保持浏览器访问地址不变。

```sh
dx build --package poker-web --platform web --release --locked --no-default-features
```

直接运行服务二进制时，将 `POKER_DIST` 指向 `target/dx/poker-web/release/web/public`。启动脚本已自动设置此路径。服务监听 `127.0.0.1`，`PORT` 默认值为 `3000`，`AI_LOG_DIR` 默认为 `logs`。`DEBUG_AI=true` 会开启健康接口的调试标记。对外部署时请使用 HTTPS 反向代理，关闭 SSE 响应缓冲，并限制日志目录访问权限。

### 本地模拟模型

用本地启动脚本打开游戏，另开终端运行 `cargo run --locked -p poker-mock-provider`。填写 `http://127.0.0.1:3999/v1`、虚构密钥和模型 `mock-stream`，开启流式响应。

## 许可与美术

Copyright (c) 2026 Texas Hold’em LLM contributors.

采用 [GNU AGPL-3.0-only](LICENSE)。[大厅背景图](public/art/poker-room.png) 由 OpenAI 图像生成工具制作。

[私人牌室美术与来源](public/art/private-room/README.md)。
