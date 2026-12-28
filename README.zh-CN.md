# Texas Hold’em LLM · 德州扑克

[English](README.md) · **简体中文**　|　[本地启动](#本地启动) · [接入大模型](#接入大模型) · [存档与恢复](#存档与恢复) · [开发与部署](#开发与部署)

在浏览器里开一间私人牌室，和 **1～8 名电脑对手** 打无限注德州扑克。你可以用提示词让台灯在河牌圈多诈唬几次，让茶杯打得更谨慎，也可以让整桌对手都用内置策略。**无需 API 密钥就能开局。** 游戏仅支持单人游玩，使用虚拟筹码。

![六人桌翻牌圈，五位对手都已过牌，底池有 300 筹码，轮到玩家行动](docs/previews/table.jpg)

[私人牌室大厅](docs/previews/lobby.jpg) · [双人桌](docs/previews/heads-up.jpg) · [九人桌](docs/previews/nine.jpg) · [手机端](docs/previews/mobile.jpg)

## 本地启动

安装 [Git](https://git-scm.com/downloads) 和 [Rustup](https://rustup.rs/)。Windows 用户按 Rustup 提示安装 MSVC 的 C++ 生成工具，完成后重新打开终端。项目使用 Rust 和 WebAssembly，无需安装 Node.js。

### 1. 获取源码

```sh
git clone https://github.com/Wings-030/Texas-Poker-LLM.git
cd Texas-Poker-LLM
```

在私人牌室版本合入 `main` 前，克隆后执行 `git switch Rust-remake` 即可切换到预览分支。如果下载的是源码 ZIP，解压后在包含 `Cargo.toml` 的目录打开终端，直接进行下一步。

### 2. 首次安装构建工具

```sh
rustup show
cargo install dioxus-cli --version 0.7.10 --locked
```

仓库通过 [rust-toolchain.toml](rust-toolchain.toml) 指定 Rust 1.100.1 和 `wasm32-unknown-unknown` 目标。首次安装和构建需要联网，下载与编译可能需要几分钟。

### 3. 启动游戏

| 系统 | 在项目根目录运行 |
| --- | --- |
| Windows | 双击 [start.bat](start.bat)，或在 PowerShell 运行 `.\start.bat` |
| macOS / Linux | 在终端运行 `sh start.sh`，使用 [start.sh](start.sh) 启动 |

看到终端输出 `Running` 和 `poker-server` 后，打开 **[http://127.0.0.1:3000/](http://127.0.0.1:3000/)**。游玩时保持终端开启，按 Ctrl+C 停止服务。

> [!WARNING]
> 两个启动脚本默认允许请求内网模型地址，包括 Clash / Mihomo 的 Fake-IP 地址。请仅在本机使用。通过反向代理对外开放前，务必设置 `AI_ALLOW_PRIVATE_ENDPOINTS=false` 并重启，否则其他访客也能通过服务请求内网地址。

<details>
<summary>页面打不开怎么办？</summary>

- **找不到 dx**　运行 `dx --version`。若命令不可用，重新打开终端，检查 Cargo 的 bin 目录是否已加入 PATH。
- **无法连接**　打开 [健康检查](http://127.0.0.1:3000/api/health)，正常时会返回含 `"ok":true` 的 JSON。连接失败时先看启动窗口中的第一条报错。直接双击 `index.html` 无法启动服务。
- **端口被占用**　macOS / Linux 可运行 `PORT=3001 sh start.sh`。Windows PowerShell 先运行 `$env:PORT = "3001"`，再运行 `.\start.bat`。之后访问 [3001 端口](http://127.0.0.1:3001/)。更换端口会使用独立的浏览器存档。
- **使用 Fake-IP**　请保持 Clash 或 Mihomo 的 TUN 路由生效。

</details>

## 第一手牌

在大厅底部用 **中 / EN** 切换语言，然后选择入座方式。

| 大厅入口 | 每人初始筹码 | 牌桌规则 |
| --- | ---: | --- |
| **快速入座** | 5,000 | 默认六人桌，固定盲注 25/50 |
| **牌桌设置** | 自定义 | 选择对手、盲注和速度，点 **坐下并开始** 入座 |
| **锦标赛** | 默认 10,000 | 默认从 50/100 开始，每 5 手升一级盲注 |

行动位下方有一条细线。点 **牌局信息** 可以查看行动顺序和各底池的分配。滑杆和快捷按钮只修改金额，点击下注或加注按钮才会提交。加注金额是这一轮的目标总额。例如，已经投入 50，选择加注到 150，就会再投入 100。全下前需要确认，按 Esc 可以取消。

在 **偏好设置 → 牌桌设置** 调整音效、动画和自动下一手。同时开启 **新手辅助** 和 **显示提示** 后，轮到你行动时可以打开 **学习助手**。选择即时速度或启用系统的减少动态效果选项，可以跳过角色动作和发牌、筹码飞行动画。

打完一手后，打开 **历史复盘** 逐步回看每次行动，或在 **统计** 中查看筹码盈亏、入池率和翻牌前加注率。复盘中仍会隐藏未公开的对手底牌。

## 接入大模型

支持兼容 OpenAI Chat Completions 的服务。**测试连接和模型决策可能产生费用。** 想先体验配置流程，可以使用[本地模拟模型](#本地模拟模型)。

1. 打开 **偏好设置 → API 连接**，填写服务商的接口地址和密钥。地址通常以 `/v1` 结尾。
2. 点 **获取模型列表**，或手动输入模型 ID。点 **测试连接** 会发送一次简短的对话请求，即使列表里没有这个模型也可以测试。两项操作都使用当前草稿，原有配置保持不变。
3. 打开 **角色与提示词**。只想让台灯调用模型时，就保留台灯的 **启用大模型** 开关，关闭其他角色的开关。所有角色共用一个服务连接，性格、打法和附加提示词可以分别修改。
4. 预览系统提示词，点 **保存更改** 一起应用各页设置。点 **取消** 或关闭窗口会放弃草稿。清空日志会立即生效。

![台灯的角色编辑器，上方可选择八位对手，下方可编辑角色性格、打牌风格和附加提示词](docs/previews/characters.png)

可以先给一位对手加上这条指令，打几手牌后在 **历史复盘** 里看看它在河牌圈的选择。

> 遇到经常跟注的对手，河牌圈少诈唬。牌桌发言尽量简短。

预览不含实时牌局数据。实际决策时，模型会收到当前角色的底牌、公开信息和合法动作。请求失败时，游戏会选取合法动作继续。等待期间也可以手动取消模型决策。

## 存档与恢复

| 数据 | 保存位置 | 如何使用 |
| --- | --- | --- |
| 当前牌局、偏好、角色提示词、累计统计和最近 300 手记录 | 浏览器 IndexedDB | 用原浏览器打开相同地址，点 **继续上次牌局** |
| 模型连接与密钥 | 服务器进程内存，按浏览器访客隔离 | 服务重启或更换接口地址后需重新填写，同源标签页共用配置 |
| 请求日志 | 服务器磁盘，按访客分开保存 | 在 **调试与日志** 查看、下载或清空。详细日志可能包含提示词和牌局数据 |

换设备前，在 **统计 → 导出存档** 下载 v1 JSON 文件。换到新设备后，选择 **导入存档**。确认导入会替换当前牌局、历史和偏好设置。存档包含自己编写的角色提示词，不含 API 密钥和访客凭据。

如果找不到存档，先检查协议、主机名和端口是否一致。`localhost` 和 `127.0.0.1` 使用各自的存档。仅在 IndexedDB 没有记录时，游戏才会迁移旧版 localStorage 存档。读取失败时请先重试，保留原数据。自动保存失败时，请在关闭页面前重试或导出当前进度。

## 开发与部署

[Dioxus Web 客户端](apps/web) 通过 WebAssembly 在浏览器里运行[扑克规则引擎](crates/poker-core)和[牌局会话](crates/poker-session)。[Axum 服务](apps/server) 提供页面并处理[模型请求](crates/poker-llm)。[界面](crates/poker-ui)与服务端共用[提示词和 API 数据结构](crates/poker-protocol)。

```sh
cargo test --locked --workspace --exclude poker-web
cargo check --locked -p poker-web --target wasm32-unknown-unknown
dx build --package poker-web --platform web --release --locked
cargo build --locked --release -p poker-server
```

### 本地模拟模型

用本地启动脚本打开游戏，再开一个终端运行 `cargo run --locked -p poker-mock-provider`。接口地址填 `http://127.0.0.1:3999/v1`，密钥填任意测试值，模型填 `mock-stream`。在 **模型参数** 中开启流式输出，再点 **测试连接**。

<details>
<summary>服务配置与旧版布局</summary>

服务监听 `127.0.0.1`。直接运行服务二进制时，需将 `POKER_DIST` 指向构建产物目录。启动脚本会自动设置该变量。

| 环境变量 | 独立运行服务时的默认值 | 用途 |
| --- | --- | --- |
| `POKER_DIST` | `dist` | 使用上方发布构建时，设为 `target/dx/poker-web/release/web/public` |
| `PORT` | `3000` | HTTP 端口 |
| `AI_LOG_DIR` | `logs` | 日志目录，须放在公开静态目录之外 |
| `AI_ALLOW_PRIVATE_ENDPOINTS` | `false` | 两个本地启动脚本默认设为 `true` |
| `DEBUG_AI` | `false` | 打开健康检查中的调试标记 |

对外部署请使用 HTTPS 反向代理，关闭服务端事件流（SSE）的响应缓冲，限制日志访问，并保持内网地址访问关闭。

如需构建旧版布局，运行 `dx build --package poker-web --platform web --release --locked --no-default-features`，再直接运行服务二进制加载对应目录。两种布局共用 v1 存档。切换前先导出备份，并保持浏览器访问地址一致。重新运行启动脚本会构建默认的私人牌室布局。

</details>

[前端架构方案](FRONTEND.zh-CN.md) · [浏览器验收记录](docs/private-room-validation.zh-CN.md) · [贡献指南](AGENTS.md)

## 许可与美术

Copyright (c) 2026 Texas Hold’em LLM contributors.

项目采用 [GNU AGPL-3.0-only](LICENSE)。角色、场景和牌桌材质的来源见[私人牌室美术说明](public/art/private-room/README.md)。[旧版大厅背景](public/art/poker-room.png) 由 OpenAI 图像生成工具制作。
