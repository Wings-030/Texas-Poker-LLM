# Texas Hold’em LLM · 纯 Go（go-app + Wails）重构方案

> 2026-12-17 · 基线 `main@fc8af4b` · 设计提案，尚未实施
>
> 首发目标为 Web 和 Windows。**全量使用单一语言 Go 重构，彻底移除 TypeScript、React、Vite 与 Node.js 运行及构建依赖。** 先证明两端能共用同一份 `go-app`（WASM）牌桌与引擎，再迁移规则、AI 与 LLM 服务，最后替换旧版入口。现有 React + Express 版本在迁移期间继续作为可运行的对照版本。

## 1. 决策与范围

**建议采用单模块纯 Go、`go-app`（WASM DOM UI）、Go 标准库 `net/http`、Wails v2（Windows WebView2 宿主）与零 CGo 原子本地存储（可选纯 Go SQLite）。** 牌局始终在玩家设备本地推进：Web 浏览器运行编译后的 `app.wasm` 并将模型请求发往同源 Go HTTP 服务；Windows 桌面版通过 Wails v2 在系统 WebView2 中运行**同一份 `app.wasm`**，并通过进程内 IPC 直接调用原生 Go 模型服务与本地存档，无需监听本地端口。用户关闭模型后，已安装的桌面版应能完全断网完成整场锦标赛。

与 Rust + Dioxus 重构方案（见 `Rust-remake` 分支）相比，本方案同样实现“**单一语言全栈重构、Web 与 Windows 共用同一套引擎与牌桌界面**”，但将工具链切换为 Go 生态：

- **消除编译与磁盘负担**：全链路纯 Go 且零 CGo，无需安装 MSVC Build Tools 或维护 10～20 GB 的多目标 `target/` 目录；原生与 WASM 增量编译均为秒级。
- **彻底告别前端 JS 工具链**：不混用 TypeScript、npm 或打包器；直接复用现有 `styles.css`、SVG 牌面与美术资源，通过 `go-app` 用 Go 声明式渲染原生 HTML DOM，保留完整的中文输入、剪贴板复制、无障碍与移动端响应式体验。
- **坦诚的权衡**：Go 编译出的 WASM 携带运行时与 GC，Web 端首屏需下载约 **2.5～4 MB（Brotli/Gzip 预压缩后）** 的 `app.wasm`，且需显式管理 `syscall/js` 回调释放与单线程让出。这在 P0 原型中作为核心验收门槛。

| 范围 | 首版交付 | 后续单独评估 |
| --- | --- | --- |
| 游戏 | 单人无限注、1～8 个电脑对手、快速游戏、单桌锦标赛、本地 AI、按角色启用模型 | 新策略、离线万局评测、提高模拟次数 |
| 体验 | 大厅、牌桌、统计、回放、设置、双语、音效、新手辅助、响应式布局 | 视觉改版、额外主题、系统托盘 |
| 数据 | Web 原址 IndexedDB 续玩、Windows 本地原子存档、双向 JSON v1 导入导出 | 云同步、账户体系、桌面端切纯 Go SQLite、系统凭据库持久密钥 |
| 分发 | 单文件 Go Web 二进制（内嵌 `app.wasm` 与资源）、Windows x64 安装包（NSIS）与便携 `.exe` | macOS、Linux、Android、iOS 客户端 |

保留虚拟筹码单机玩法。Web API 仅处理静态资源与模型代理，不演变为多人权威牌局服务器。Web 首版不承诺离线冷启动（不启用容易导致版本滞留的 Service Worker 拦截策略）。移动浏览器仍在首版验收范围内。

## 2. 基线与迁移对照

按 Git 跟踪的 `src/` 和 `server/` 文件统计物理行数，含空行、注释、CSS 和模拟服务，不含 `public/`、美术、依赖和构建产物：当前共 6,175 行，其中测试与辅助文件 1,104 行；基线 `npm test` 通过 23 个测试文件、114 项测试。该数字不代表浏览器或桌面验收。

| 现有入口 | 行数 | 迁移策略与主要风险 |
| --- | ---: | --- |
| [engine](../src/engine/) | 769 | 迁入 `internal/core` 与 `internal/ai`；短码全下、边池、名次和固定牌序逐项差分对照 |
| [server](../server/)（不含测试） | 1,181 | 拆为 `internal/config`、`transport`、`llm`、`coordinator`、`logs`、`httpapi`；保留模拟服务对照 |
| [components](../src/components/) | 639 | 迁入 `internal/ui`（`go-app` 组件），复用原 DOM 层级、CSS 类名、SVG 与交互语义 |
| [pages](../src/pages/)、[App](../src/App.tsx)、入口 | 522 | 抽离异步调度至 `internal/session`，避免组件刷新重复发起模型请求 |
| [utils](../src/utils/) | 465 | 牌面路径映射迁入 Go；DOM 测量、动画队列与 Web Audio 经 `internal/webbridge`（`syscall/js`）驱动 |
| [样式](../src/styles.css)、[语言](../src/i18n.tsx) | 889 | `styles.css` **直接复用**为静态资源；`i18n` 字典与历史文本归一化迁入 `internal/i18n` |
| [类型](../src/types/poker.ts)、[存储](../src/storage/localStorage.ts)、[API](../src/api/)、[角色](../src/data/)、环境声明 | 606 | v1 JSON 契约、IndexedDB 桥接、访客令牌、模型白名单视角与统计口径逐项对齐 |

建议从记录过基线的提交创建 `go-pure` 分支。每个阶段独立提交，迁移期间保留旧 React/Express 入口、测试与静态资源。先建立跨语言固定样例（fixtures），再迁移 Go 实现；如发现旧实现与规则预期冲突，记录复现样例并单独裁决，避免重写时悄然改变玩法。

## 3. 运行架构

```text
Web 浏览器                                     Windows 进程（Wails v2）
app.wasm（go-app + session + core + ai）       同一份 app.wasm（运行于系统 WebView2）
  ├─ WebSaveStore → syscall/js → IndexedDB       ├─ DesktopSaveStore → window.go IPC
  ├─ WebAiGateway → syscall/js → Fetch / SSE     └─ DesktopAiGateway → window.go IPC + Events
  └─ WebEffects   → syscall/js → DOM / Audio                         │
                       ↓                                             ├──→ internal/storage（原子 JSON）
      Go HTTP Server（go:embed 静态/压缩 WASM）                      │
          └─ 访客上下文（Token → Scope）                             │
                       ↓                                             ↓
                       └──────────────────→ internal/llm ←───────────┘
                                  （提示词、解析、重试、协调器、防 SSRF 传输、日志）
                                                     ↓
                                          Chat Completions 服务商
```

图中两端运行**完全相同的一份 `app.wasm`** 与**完全相同的一套原生 Go 模型服务包**。

- **为什么桌面端也在 WebView2 中运行 `app.wasm`**：牌桌界面、CSS 布局、DOM 动画与原生表单依赖浏览器引擎；把 `app.wasm` 交给 Wails v2 内嵌的 WebView2 渲染，同时把需要原生 OS/网络能力的 **LLM 代理、防 SSRF DNS 校验、日志落盘、原子存档、原生文件对话框** 留在原生 Go 宿主进程中，既能实现 **100% 纯 Go、零 TS、零本地监听端口**，又能保证 Web 与桌面两端 UI 和游戏逻辑彻底单一来源。
- **零 JS 业务代码**：桌面端与 Web 端均通过 Go 标准库 `syscall/js` 与浏览器 DOM / WebView2 注入的 `window.go`、`window.runtime` 通信，仓库内仅附带 Go 工具链自带的标准引导脚本 `wasm_exec.js`，不维护任何 `.ts` 或前端构建配置。

### 3.1 建议目录与依赖方向

```text
go.mod / go.sum
cmd/
  poker-wasm/          GOOS=js GOARCH=wasm 入口：挂载 go-app 根组件、检测 Web/Wails 运行环境
  poker-server/        Web 原生入口：Go net/http、访客隔离、go:embed 预压缩 WASM 与静态资源
  poker-desktop/       Windows Wails v2 原生入口：窗口生命周期、IPC 绑定、事件推送、原生文件框
internal/
  characters/          嵌入并解析 shared/ai-characters.json，前后端共享单一角色源
  core/                Card、GameState、合法动作、下注、分池、比牌、锦标赛、回放快照（纯计算）
  ai/                  本地策略、胜率蒙特卡洛与听牌分析 → core
  protocol/            公开配置视图、模型请求/响应、状态事件与结构化错误 DTO
  session/             唯一状态机、回合调度、统计、存档 v1 归一化、平台接口 → core、ai、protocol
  i18n/                中英文翻译表与历史牌谱文案归一化
  ui/                  go-app 声明式组件（大厅、牌桌、操作区、设置、统计、回放、牌面、头像）→ session
  webbridge/           //go:build js && wasm：DOM 测量、动画队列、Web Audio、IndexedDB、Fetch、Wails IPC
  config/              //go:build !wasm：配置归一化、敏感键脱敏、进程内存 VisitorStore
  transport/           //go:build !wasm：防 SSRF DialContext、IP 校验、禁重定向、禁隐式代理
  coordinator/         //go:build !wasm：双索引并发锁与 context.CancelFunc 取消管理
  logs/                //go:build !wasm：访客日志目录、文本分段格式、脱敏、截断与清理
  llm/                 //go:build !wasm：提示词、SSE/非流解析、修复校验、双层重试、模型/聊天服务
  httpapi/             //go:build !wasm：13 个 /api/* 路由、2 MiB 限制、SSE 写出与错误映射
  storage/             //go:build !wasm：Desktop 本地原子 JSON 存档（.tmp + .bak）与导入导出
  assets/              封装 go:embed（嵌入构建产物 app.wasm/.br/.gz、wasm_exec.js、styles.css、public/）
tests/fixtures/        跨语言牌局、存档、模型和接口对照样例
shared/                保留 ai-characters.json 单一来源
public/                保留 art/ 和 cards/
```

- **严格编译标签隔离**：原生网络/文件系统包标记 `//go:build !wasm`，浏览器桥接包标记 `//go:build js && wasm`；`core`、`ai`、`protocol`、`session`、`i18n`、`characters` 无平台标签，既可编译进 WASM 也可在原生 `go test -race` 中直接高速测试。
- **`internal/core` 纯净约束**：不读系统时间、不碰网络、文件或 DOM；牌序、时间戳、ID 全部通过接口注入，测试直接传入固定 52 张牌序，消除语言间随机算法差异。
- **零 CGo 原则**：全项目不引入任何 CGo 依赖，Windows 与 Linux 交叉编译均只需标准 Go 工具链与 `wails` CLI。
- **锁定构建版本**：在 `go.mod` 指定明确 Go 版本与 `go-app` / `wails` 版本，提交 `go.sum`，并在根脚本固化 `poker-wasm` → 预压缩 → `poker-server` / `poker-desktop` 的串联构建步骤。

### 3.2 会话层对外接口

| 接口 | 约定 | Web 实现（WASM） | Windows 实现（WASM + Wails IPC） |
| --- | --- | --- | --- |
| `GameSession.Dispatch(cmd)` | 唯一状态写入口，返回新快照、展示事件与待执行任务 | 纯 Go（`internal/session`） | 同一份纯 Go |
| `AiGateway` | 配置读写清、模型列表、测连、决策状态流、取消、stale、聊天、日志 | `syscall/js` 调 `fetch` + ReadableStream SSE | `syscall/js` 调 `window.go.desktop.App.*` + `window.runtime.EventsOn` |
| `SaveStore` | 加载、串行提交完整快照、报告失败、重试、导入导出 | `syscall/js` 调原 IndexedDB + 浏览器文件下载/读取 | `syscall/js` 调 `window.go.desktop.App` 原子文件 + 原生文件框 |
| `TableEffects` | 播放动画计划、取消、清理、完成回调、播放 6 种音效 | `syscall/js` 调 DOM / Web Audio（测试用空实现） | 同一套 WebView2 实现 |
| `Clock / DeckSource` | 毫秒时间、洗牌牌序、可控定时器 | 生产适配器与固定测试输入 | 同一套生产与测试适配器 |

## 4. 游戏规则、策略与异步调度

### 4.1 保留现有金额语义

[下注规则](../src/engine/betting.ts)、[牌局推进](../src/engine/gameFlow.ts) 与 [分池](../src/engine/pots.ts) 必须作为整体迁入 `internal/core`。引擎内部统一使用 `int64`（筹码字段非负校验、净收益有符号），所有筹码范围须落在 JavaScript 安全整数范围内（`±(2^53 - 1)`）以保持 v1 JSON 与旧版完全互通，所有加减运算检查溢出与负值。

**示例**　某玩家本轮已投 50，当前最高 100，最小加注增量 100。若筹码充足且具备加注权，最低加到 200。模型决策 `raise.amount = 200` 对应引擎 `RaiseTo(200)`，历史动作 `amount = 150`，动画移动筹码 150。恢复存档时不得再次扣除 200。

| 场景 | 需要保持的结果 |
| --- | --- |
| 单挑与多人 | 单挑庄位下小盲，跳过淘汰席；短大盲在单挑与多人局的跟注金额按现有回归样例逐项验证 |
| 加注权 | 已行动者遇不足额全下不立即重开加注权；累计增加达到上次完整加注量时重开；未行动者单独判断 |
| 全下与跟注 | 筹码恰好等于跟注额保留 `all-in` 语义；关闭加注权后仍可能允许全下跟注；无其他人能跟注时禁止加码 |
| 结算 | 进下一街前按原逻辑退回未跟注差额；按投入档位切边池，弃牌者贡献计入池额但无领奖权；平分余筹从庄位下一席顺时针分 |
| 锦标赛 | 对照 [tournament.ts](../src/engine/tournament.ts) 盲注表与排名，覆盖超预设级别、轮庄、同手出局按手前筹码排名、同筹码并列、玩家出局与冠军产生 |
| 信息可见性 | 未摊牌获胜不公开对手底牌；摊牌仅记录允许亮牌者；回放与模型请求分别通过白名单投影构造 |

守恒断言分阶段执行：结算前检查剩余筹码之和加底池等于手前总筹码；结算后仅累加玩家筹码并核对各池份额之和与净收益总和为零（旧版结算后保留展示用 `potTotal`，不得重复计入）。牌堆为 52 张唯一牌，已发牌与游标前缀严格对应。

### 4.2 分开持久牌局与瞬时任务

保持 v1 阶段字段 `preflop / flop / turn / river / showdown / finished`，另在 `internal/session` 维护运行时状态 `Ready / WaitingForAI / Animating / WaitingForNextHand / Suspended`，确保存档仅记录可恢复牌局，重启后不恢复半截动画、在途请求或过期定时器。

1. UI 从当前快照派生合法动作。提交命令附带本地会话代次（`generation`）与 `turnId`，引擎二次校验，非法输入原样忽略。
2. 单次动作可能连续触发多街发牌与结算。`core` 一次算出最终状态与事件序列，`session` 同步更新牌局、历史与统计并入队存档；展示层按前后快照顺序播放动画，防止提前亮出河牌。
3. 动画播放期间锁定下注与 AI 调度；动画完成、跳过或失败都必须释放锁。只接受当前代次回调，下一手定时器全局最多一个。
4. 返回大厅、重开、导入或页面切换时递增代次，取消旧请求、定时器与动画；已结算手按 `{gameId}-hand-{handNumber}` 去重，避免重复计入统计。
5. 存档失败保留最新内存快照并持续显示重试与导出；读档失败禁止用默认空局自动覆盖。

### 4.3 本地 AI 与单线程 WASM 调度

迁移 [ai.ts](../src/engine/ai.ts) 与 [odds.ts](../src/engine/odds.ts) 时沿用三档 `30 / 65 / 110` 次模拟与新手提示 `70` 次，平局权益沿用 `1 / 并列人数`，严格只使用本方底牌与公共牌抽样。

固定抽样牌序与随机输入对照 TS 与 Go 权益及决策输出。因 Go WASM 运行于浏览器单线程事件循环中，须在桌面与移动浏览器实测 2 / 6 / 9 人局翻牌前与河牌的 P50/P95 耗时：若单次模拟耗时超过帧预算（16 ms），在模拟循环中按批调用 `time.Sleep(0)` 让出主线程并校验 `context.Context` 取消状态，防止阻塞 UI 渲染或提交过期结果。

## 5. Go 模型服务与 13 个 HTTP 接口

以 [server.js](../server/server.js)、[aiBackend.ts](../src/api/aiBackend.ts) 与 8 个后端测试文件为契约。第一轮联调用**旧 React 前端直连新 Go HTTP 服务**，第二轮用**新 `go-app` 前端直连旧 Express 服务**，最后组合新前后端，清晰隔离协议问题与界面问题。

| 方法 | 路径 | 兼容要求 |
| --- | --- | --- |
| GET | `/api/health` | 无需访客凭据，保留 `{ ok, service, version, timestamp, debugAi }` |
| GET | `/api/config` | 仅返回脱敏 `publicConfig`、已配置标志与密钥预览 |
| POST | `/api/config` | 保留未替换密钥和 `[REDACTED]` 自定义字段，按上下限裁剪参数并清理过期日志 |
| DELETE | `/api/config` | 仅清除当前访客配置并返回默认值 |
| POST | `/api/test` | 使用已保存配置测试 `/models`（容忍不支持）与最小 `chat/completions`，记录日志 |
| GET | `/api/models` | 允许未选模型时拉取模型列表；未识别时返回 502 `INVALID_RESPONSE` |
| POST | `/api/ai/decision` | 根据 `config.stream` 走 SSE 或 JSON，保留 `decision`、`fallback`、`error`、`debug` |
| POST | `/api/ai/chat` | 独立聊天请求与响应格式，校验非空 `messages` |
| DELETE | `/api/ai/requests/{requestId}` | 按访客取消请求，返回 `{ ok, requestId }` |
| POST | `/api/ai/stale` | 记录过期响应至服务日志，不推进游戏 |
| GET | `/api/logs` | 当前访客请求日志摘要列表 |
| GET | `/api/logs/{filename}` | 默认返回 JSON；`?download=1` 返回 `text/plain` 附件，严防路径穿越 |
| DELETE | `/api/logs` | 请求体须含 `{"confirm":"CLEAR"}`，缺失时返回 400 `CONFIRMATION_REQUIRED` |

### 5.1 两段流式协议与双层重试

- **服务商到 Go 模型库（`internal/llm`）**：
  - 兼容 OpenAI Chat Completions，保持 [apiClient.js](../server/apiClient.js) 的 `compactObject` 请求体裁剪与禁用头过滤（`host`、`content-length`、`connection`）。
  - 使用 `bufio.Reader` 逐行读取 SSE（不受 `bufio.Scanner` 64 KiB 单行上限限制），处理 `\r\n`、UTF-8 分片、`[DONE]`、增量 `delta` 与累积文本合并、`reasoning` 提取与 `usage`。意外断流归类为 `STREAM_INTERRUPTED`（HTTP 502）；缺少 `[DONE]` 与 `finish_reason` 时记录 `STREAM_WARNING`。
  - **保留两层独立重试循环**：内层网络/状态码重试（`429/500/502/503/504`、网络/DNS/断流，默认 `maxRetries = 2`、`retryDelayMs = 1500 * attempt`、单次超时 `120000 ms`）；外层解析/非法动作纠错重试（`JSON_PARSE_FAILED`、`INVALID_AI_ACTION`、`INVALID_BET_AMOUNT`）。测试核对真实上游请求次数，退避等待通过 `select` 响应 `ctx.Done()`。
  - 沿用 [promptBuilder.js](../server/promptBuilder.js) 与 [responseParser.js](../server/responseParser.js) 语义，覆盖围栏 JSON、非法动作、金额取整与上下限修复、非下注金额归零与 `safeFallback`（`check` → `call` → `fold` → 其余合法项）。
- **Go 到前端**：
  - **Web（SSE）**：`Content-Type: text/event-stream; charset=utf-8`、`Cache-Control: no-store, no-transform`、`X-Accel-Buffering: no`，经 `http.Flusher` 实时发送 `status` 事件，终态发送一次 `final` 或 `error`；HTTP 200 后的业务错误走流内 `error` 事件，流结束无终态按失败处理。
  - **Windows（Wails IPC）**：原生 Go 直接通过 `runtime.EventsEmit(ctx, "ai:status:"+requestId, payload)` 推送状态事件，方法返回值直接交付 `DecisionResponse` JSON，不经过 SSE 文本编解码。

### 5.2 并发协调与一次性提交

对照 [requestCoordinator.js](../server/requestCoordinator.js) 与 [pokerAiService.js](../server/pokerAiService.js)，原生 Go 侧以 `sync.Mutex` 维护 `(scope, gameId, characterId)` 与 `(scope, requestId)` 两张索引表，原子登记、`defer` 释放，冲突返回 409 `CONCURRENT_REQUEST`。取消信号穿透至 `http.NewRequestWithContext`、流读取与退避定时器。

前端 `session` 同时核对 `generation / gameId / handId / turnId / characterId / requestId`（保持 `handId = {gameId}-hand-{handNumber}` 与 `turnId = {handId}-{phase}-{actions.length}-{characterId}`）：

| 事件 | 当前回合唯一允许的处理 |
| --- | --- |
| 未启用模型 | 按本地难度行动一次 |
| 正常 `final` | 校验标识、代次与合法性后提交一次 |
| 服务返回 `fallback: true` | 使用返回的保底动作并展示错误，不再触发第二次本地 AI |
| 传输失败或流无终态 | 若回合与代次仍匹配，运行本地策略一次 |
| 点击“取消并使用本地 AI” | 先取得本回合提交权，再通知取消并由本地策略接手 |
| 离桌、重开、导入、新回合或迟到响应 | 作废旧任务，不替旧局行动；可上报 stale，失败不影响新局 |

### 5.3 访客隔离、凭据与防 SSRF 传输层

> **文档与源码核对说明**：[中文 README](../README.zh-CN.md) 密钥说明段提及服务器文件，但部署段与 [configManager.js](../server/configManager.js) 实际仅在进程内存 Map 中保存配置。本方案以源码为准，发布时同步修订中英文 README。

- **访客上下文（Web）**：前端在 `localStorage` 复用 `poker-ai-client-token`（32 随机字节小写 64 位 hex）。除 `/api/health` 外，Go 中间件校验 `X-Poker-Client-Token`（不合法返回 401 `VISITOR_REQUIRED`），计算 SHA-256 得到 `scope` 隔离内存配置、协调器与 `logs/visitors/<scope>/`。统一返回 `Cache-Control: no-store`、`X-Request-ID`，请求体以 `http.MaxBytesReader` 限 2 MiB。禁止记录原令牌。
- **桌面作用域（Windows）**：Wails 进程内固定使用 `desktop` 作用域，配置与 API Key 同样仅存进程内存，不落盘至存档、SQLite 或日志。
- **防 SSRF 传输层（`internal/transport`）**：
  - 对齐 [providerTransport.js](../server/providerTransport.js) 的 `isPublicAddress`：以 `net/netip.Addr` 解析并 `Unmap()`，IPv4 拒绝私网、回环、链路本地、多播、未指定、CGNAT（`100.64.0.0/10`）与保留段；IPv6 仅允许 `2000::/3` 全局单播并排除文档段。
  - **单次解析并直连已验证 IP**：自定义 `http.Transport` 显式设置 `Proxy: nil`（杜绝环境变量代理绕过）；`DialContext` 调用 `LookupIPAddr` 校验目标域名**全部** IP，任一非公网即返回 400 `BLOCKED_API_ADDRESS`；全通过后直接拨号已验证 IP，同时保留原 URL 域名作为 TLS SNI 与证书校验目标。
  - **禁止重定向**：`http.Client.CheckRedirect` 固定返回 `http.ErrUseLastResponse`，遇到 3xx 关闭响应体并返回 400 `INVALID_BASE_URL`。
  - **私有端点显式放行**：Web 仅在环境变量 `AI_ALLOW_PRIVATE_ENDPOINTS=true` 时开启；Windows 桌面版在设置页提供独立内存级显式开关（默认关闭，不随存档导入改变），方便连接本机模拟服务或本地模型（Ollama / LM Studio 等）。
- **日志脱敏（`internal/logs`）**：保持原目录结构、分段文本格式、13 个敏感键递归脱敏、Header 正则擦除、8000 字符截断与过期清理。

## 6. 存档、回放与统计

### 6.1 数据契约与双端存储

首版继续使用 [SaveData v1](../src/types/poker.ts)（`version: 1`、`settings`、`statistics`、`history`、`activeGame`）。独立的 Go `v1` DTO 显式处理 camelCase、`all-in`、字符串点数、毫秒时间戳、`null` 指针字段与历史文案归一化，避免引擎内部重构破坏旧档。

| 平台 | 读取与写入方案 | 失败行为 |
| --- | --- | --- |
| Web | 经 `internal/webbridge`（`syscall/js`）复用原 IndexedDB 库 `solo-texas-holdem`、v1、对象仓库 `saves`、键 `solo-texas-holdem-save`，继续写入原生 JS 对象（通过 `JSON.parse` 转换后入库，确保旧版可回读） | 打开或事务失败保留原数据并提示重试；仅确认无记录时迁移同名 `localStorage` 旧档 |
| Windows | 原生 Go 在 `os.UserConfigDir()` 下创建 `TexasHoldemLLM\save.v1.json`，使用“写 `.tmp` → `Sync()` → 备份 `.bak` → 原子重命名”策略；接口抽象为 `storage.Store`，后续可无痛切换纯 Go `modernc.org/sqlite` | 写入失败不破坏原档，保留内存局并提示重试与导出；关闭窗口前在 Wails `OnBeforeClose` 冲刷写队列；读档损坏时禁止静默清空 |
| 跨端 | 显式导出/导入 JSON v1 文件（Web 走浏览器下载/文件选择，Windows 走 Wails 原生文件对话框） | 校验版本号、牌序、座位引用与金额安全整数范围，非法文件报错且原局不变 |

1. Web 保持同源协议、域名与端口即可原址续玩；开发端口不同或迁往 Windows 通过 JSON 交接。
2. 补齐默认设置、统计与角色信息，归一化旧玩家名与回放文案；旧 `localStorage` 仅在 IndexedDB 事务完成并回读成功后移除。加载完成前不启动自动保存。
3. 写入采用串行队列并带本地修订号，导入前取消旧任务并阻止迟到写入覆盖新局。导出内容仅含游戏数据，排除 API Key 与访客令牌。

### 6.2 统计口径与往返样例

严格对齐 [App.tsx](../src/App.tsx) 与 [localStorage.ts](../src/storage/localStorage.ts) 的统计口径：开局计模式场数，手牌按 `{gameId}-hand-{handNumber}` 去重，历史保留最新 300 条且累计统计独立更新。逐项核对 VPIP、PFR、WTSD、W$SD、盈亏、连胜连败、起手牌分类、锦标赛冠军次数与最佳名次。

准备脱敏固定样例执行“**旧版写 → 纯 Go 读 → 纯 Go 写 → 旧版读**”双向往返，并在 Windows 验证导出后 Web 续玩同一手：

- 空档、缺失新增设置字段旧档、旧 `localStorage` 档、损坏 JSON、未知版本。
- 翻牌前短盲、转牌面对不足额全下、多人边池尚未结算（继续同一组动作对比后续公共牌与最终筹码）。
- 摊牌、未摊牌、锦标赛同手淘汰、已结算待下一手（反复打开不重复累加统计）。
- 第 301 手截断、英文界面、自定义角色提示词、写失败重试与写队列在途时导入。

## 7. `go-app` 界面、动画与 Wails 打包

### 7.1 从一张牌桌验证双端可行性

首个原型（P0）使用同一份固定牌局快照，以 `go-app` 渲染 2 人与 9 人牌桌、操作区与一次加注收池，在 Web 与 Windows Wails 同时验证：

- `app.wasm` 构建、Brotli/Gzip 预压缩体积与首次加载耗时。
- 复用原 `styles.css` 后的视觉还原度、窗口缩放（125%/150% DPI）与中文输入。
- `syscall/js` 坐标测量、动画中途取消与 `js.Func.Release()` 清理。
- Wails WebView2 中 `app.wasm` 调用 `window.go` IPC 方法与订阅 `window.runtime.EventsOn` 的延迟和稳定性。

| 原 React 入口 | `go-app` 设计 | 人工验收重点 |
| --- | --- | --- |
| [HomePage](../src/pages/HomePage.tsx) | 配置草稿独立于进行中牌局，保留继续游戏与对手选择 | 1～8 个对手、模式切换、盲注校验、双语长文本 |
| [GamePage](../src/pages/GamePage.tsx) | 订阅 `session` 只读快照，座位按稳定玩家 ID 渲染，加注输入保留组件局部状态 | 合法按钮、滑块、手动取消、桌边发言、自动下一手 |
| [SettingsModal](../src/components/SettingsModal/) | 连接配置与角色配置分开；获取模型或测试前先保存表单；桌面端显式展示本机端点开关 | 密钥遮罩回填、错误提示、日志查看下载、清空确认 |
| [Statistics](../src/pages/StatisticsPage.tsx) 与 [Replay](../src/pages/ReplayPage.tsx) | 统计读累计结构，回放按 `ReplayStep` 只读展示 | 首尾步、跨街、隐藏底牌、刷新后继续当前局 |
| [Card](../src/components/Card/) 与 [PlayerSeat](../src/components/PlayerSeat/) | 直接复用原 CSS 类、资源路径与内联 SVG 结构 | 正反牌、经典/简约牌面、8 个头像、资源缺失兜底 |

流式 AI 文本更新仅刷新独立的思考/状态区域组件（调用该子组件的 `ctx.Update()`），避免触发整张九人牌桌重绘。沿用 [美术说明](ART_DIRECTION.md)、[大厅参考](previews/lobby.jpg) 与 [牌桌参考](previews/table.jpg)，迁移前另存固定分辨率基线截图用于对照。

### 7.2 动画、音效与 WASM 优化

1. **动画计划与执行**：`internal/session` 生成结构化事件序列（发底牌、下注、弃牌、收筹码、翻公共牌、逐池派奖）。`internal/webbridge` 通过 `syscall/js` 在 DOM 更新后读取牌桌、目标座位与底池矩形，统一转换为局部坐标并仅动画 `transform` 与 `opacity`。所有注册到浏览器的 `js.Func` 回调在事件结束或取消时必须调用 `.Release()`，防止 WASM 内存泄露。若 P0 实测逐元素 `syscall/js` 查询在九人桌边池动画中产生明显掉帧，则回退为在静态资源中提供极薄无状态 DOM 批量测量辅助脚本。
2. **速度与无障碍**：沿用正常 `1`、快速 `0.52`、即时/关闭动画 `0`，尊重 `prefers-reduced-motion`。关闭动画或窗口缩放取消旧动画时仍同步至终态并触发完成通知。
3. **Web Audio 合成音效**：沿用 [sound.ts](../src/utils/sound.ts) 的动态振荡器合成逻辑，在 `internal/webbridge` 用 `syscall/js` 驱动浏览器原生 `AudioContext`；首次用户点击后解锁，验收发牌、下注、收池、翻牌、弃牌、获胜 6 种声音及静音开关。
4. **WASM 体积与加载体验**：
   - 使用 `-trimpath -ldflags="-s -w"` 编译 `app.wasm`。
   - 构建脚本预生成 `app.wasm.br`（Brotli 最高级）与 `app.wasm.gz`，通过 `go:embed` 打入 `cmd/poker-server`，HTTP 响应按 `Accept-Encoding` 直接零 CPU 吐出预压缩流，配合内容哈希 URL 与 `Cache-Control: public, max-age=31536000, immutable`；首次加载提供极轻内联 HTML 骨架屏。
   - Windows Wails 端直接从内存读取内嵌资源，无网络下载耗时。

### 7.3 与 Rust + Dioxus 方案的关键指标对照

| 维度 | Rust + Dioxus（纯 Rust） | **Go + `go-app` + Wails（纯 Go）** |
| --- | --- | --- |
| 语言统一性 | 100% Rust（+ 薄 JS 动画桥） | **100% Go**（仅附带标准 `wasm_exec.js`，零 TS/npm） |
| 工具链与磁盘占用 | Rustup + wasm32 + dx + MSVC（**8～20 GB+**） | Go + Wails CLI，零 CGo/MSVC（**~400～900 MB**） |
| 编译速度 | 冷编译数分钟；增量数秒～十余秒 | 冷编译数秒；增量 **1～3 秒** |
| Web WASM 传输体积 | 较小（通常 ~1～2 MB 压缩后） | 偏大（**~2.5～4 MB** Brotli 压缩后，开强缓存仅首次下载） |
| 桌面端底层渲染 | Dioxus Desktop（系统 WebView2） | Wails v2（系统 WebView2） |
| 并发与后端开发效率 | 需协调 `!Send` WASM 与 `Send` Tokio | 标准库 `net/http` + `context` + `goroutine`，极其顺手 |
| 预估双端总投入 | 22～35 人日（4.5～7 周） | **14～22 人日（3～4.5 周）** |

## 8. 交付顺序和投入

估算单位为一名熟悉 Go 与现有玩法的开发者的人日（含单元测试，不含视觉改版、代码签名证书或移动端上架）。以下为实施建议，尚未初始化 `go.mod` 或生成代码。

| 阶段 | 交付内容 | 完成条件 | 人日 |
| --- | --- | --- | ---: |
| P0 | 固定旧版契约样例、初始化 `go.mod`、双端（Web + Wails）`go-app` 牌桌原型 | 同一份 `app.wasm` 在两端完成发牌/加注/收池/取消与 Wails IPC 冒烟，实测 WASM 体积与帧率 | 1.5～2 |
| P1 | `internal/core`（规则、结算、边池、锦标赛、回放）与 `internal/characters` | 固定牌序逐动作差分一致，规则回归与守恒/属性测试全通过 | 2.5～3.5 |
| P2 | `internal/ai`（本地策略、胜率）与 `internal/protocol`（模型白名单视角） | 固定抽样可重放，模型输入不含他人底牌，WASM 耗时实测不掉帧 | 1～1.5 |
| P3 | `internal/config`、`transport`、`coordinator`、`logs`、`llm`、`httpapi` | 旧 React 前端直连新 Go 服务，13 个接口、防 SSRF、异常流与 `-race` 全部通过 | 3～4 |
| P4 | `internal/ui` 外壳、大厅、设置、双语、复用 CSS 与静态资源 | 两种模式可从大厅开局，连接表单、模型列表、角色提示词与日志面板可用 | 2～3 |
| P5 | `internal/session` 调度、完整牌桌、双端 `AiGateway` 接线 | 可完成快速局与锦标赛，流式思考、手动取消与重开无重复行动 | 1.5～2.5 |
| P6 | `internal/webbridge` 完整动画、6 种 Web Audio 音效与响应式验证 | 多人边池派奖、降动效、高 DPI 缩放、中断恢复与 `js.Func` 零泄露通过 | 1.5～2.5 |
| P7 | Web IndexedDB 桥接、Windows 原子存档、统计、回放、JSON v1 双向迁移 | 旧档双向往返、300 手截断、写失败重试与退出冲刷样例全部通过 | 1.5～2 |
| P8 | Web 预压缩单二进制、Windows NSIS/便携打包、新旧联调、回滚演练与文档 | 干净 Windows 环境离线验证、双访客隔离验收与中英文 README 更新完成 | 1～1.5 |

**Web 合计 12～19 人日，Web + Windows 合计 14～22 人日**（约 3～4.5 周）。P0 完成后根据 `syscall/js` 实测复估 P6；P1 与 P3 在契约样例固定后可并行；从 P0 起每阶段同时执行 `poker-wasm`、`poker-server` 与 `poker-desktop` 编译检查，防止平台标签串污染。

### 8.1 主要风险与处置

| 触发条件 | 影响 | 处理与放行条件 |
| --- | --- | --- |
| Go `app.wasm` 首屏过大或移动网络加载慢 | 首次打开白屏偏长 | 构建期预压 Brotli + 内容哈希强缓存 + 极轻 HTML 骨架屏；在 4G 限速下实测可交互时间 |
| `syscall/js` 注册回调未 `Release()` 或频繁跨界调用 | 长时间对局内存增长、九人桌动画掉帧 | 封装统一的回调生命周期管理器（组件卸载/动画结束必释放）；P0 实测若批量测量偏慢则启用极薄静态测量脚本 |
| 单线程 WASM 跑 110 次蒙特卡洛卡住界面 | 点击按钮或动画停顿 | P2 实测 P95 耗时；超 16 ms 时分批让出事件循环并检查取消信号 |
| Go `DialContext` 自定义直连 IP 后 TLS 失败或环境变量代理绕过 | HTTPS 握手报错或私网目标被放行 | 显式 `Proxy: nil`，保持原域名 SNI 校验；用本地 mock DNS + TLS + 代理环境变量测试锁死 |
| Go `encoding/json` 零值省略导致 v1 存档或 API 字段漂移 | 旧版无法回读或设置面板错乱 | 可空字段使用指针类型，禁止误用 `omitempty`；按旧版 JSON 样例逐字段比对 |
| 取消请求与流式终态同帧到达 | 单回合重复下注或状态卡死 | 会话层单一提交权 + 代次校验 + `go test -race` 交错压测必须全通过 |
| 旧档可加载但续玩行为不一致 | 下注权、牌序或统计漂移 | 从第一个差异动作定位 DTO 或规则，双向往返样例全通过前禁止切换生产 |

## 9. 验收、发布与回退

### 9.1 自动化检查

将现有 15 个前端测试文件与 8 个后端测试文件建立逐条映射清单（每条标注对应 Go 测试或跨端场景），纯 React DOM 结构断言转为 `go-app` / `session` 可见行为断言：

| 层级 | 数据与方法 | 通过条件 |
| --- | --- | --- |
| 规则差分 | 用旧 TS 引擎生成固定牌序、时间、玩家配置、命令与每步预期快照作为 fixtures | 每步合法动作、行动席、扣款、底池、发牌、结算与排名逐字段一致 |
| 属性测试 | Go `testing/quick` 或 `pgregory.net/rapid` 随机生成合法行动序列与边界筹码 | 无负筹码、重复发牌、越权操作、筹码增减或无法推进的非终态 |
| 模型契约 | 复用 [mockProvider](../server/mockProvider.js)（及 Go `httptest` 等价服务）覆盖全部异常流 | 核对上游请求次数、事件顺序、终态、回退、取消、防 SSRF 与日志脱敏 |
| 存档往返 | v1 双向样例、IndexedDB/文件写失败、连续写入与导入覆盖 | 历史与统计不重复，下一步合法动作与下一张公共牌完全一致 |
| 交叉集成 | 旧 UI + 新 Go API、新 `go-app` + 旧 Express、新前后端、Windows Wails 进程内服务 | 相同固定输入产生相同的最终动作、日志与错误展示 |

拟建工程 CI 命令示意：

```sh
gofmt -l ./cmd ./internal
go vet ./...
go test -race ./internal/core ./internal/ai ./internal/protocol ./internal/session ./internal/i18n ./internal/characters
go test -race ./internal/config ./internal/transport ./internal/coordinator ./internal/logs ./internal/llm ./internal/httpapi ./internal/storage
GOOS=js GOARCH=wasm go build -trimpath -ldflags="-s -w" -o build/app.wasm ./cmd/poker-wasm
go build -trimpath -ldflags="-s -w" -o dist-bin/poker-server ./cmd/poker-server
wails build -platform windows/amd64
```

### 9.2 手工验收与切换

- [ ] **Web 浏览器**：覆盖 Chromium、Firefox 与移动 Safari，检查 390×844、768×1024、1366×768、1920×1080 布局、4G 限速首次加载与二次强缓存秒开、经反向代理的 SSE 实时推送、双访客隔离与重启配置清空。
- [ ] **Windows 桌面**：在未安装 Node.js 与 Go 的干净 Windows 10/11 环境验证安装与便携运行、WebView2 提示、125%/150% DPI 缩放、断网打完锦标赛、关闭重开续玩、开启本机端点连接模拟服务与 Web 双向 JSON 导入导出。
- [ ] **牌桌与交互**：两人与九人桌分别验收座位遮挡、底牌朝向、滑块、双语长文本、6 种音效、动画跳过、多人全下边池与中途退出恢复。
- [ ] **文档与许可**：更新中英文 README（修正密钥仅驻留内存说明、补充 `PORT`、`DEBUG_AI`、`AI_LOG_DIR`、私有端点与数据恢复说明），保留 AGPL-3.0-only 许可与美术来源说明。

**切换与回退顺序**

1. 保留基线 Git 提交、旧构建产物与启动脚本。新 Go 服务先跑在独立端口与日志目录验证，不与旧 Express 共用日志目录。
2. Web 先切 Go 后端 API（旧 React 前端直接验收 13 个接口与访客隔离），稳定后再切换为内嵌 `app.wasm` 的纯 Go 单文件交付；切换前告知访客进程重启会清空内存中的 API Key。
3. 出现筹码差异、重复行动、无法续玩、WASM 异常或访客串用时立即回退：切回旧 Express 静态资源与服务进程即可秒级恢复，禁止用空档静默覆盖玩家原 IndexedDB 进度。
4. Windows 桌面版独立发布，升级前自动保留 `save.v1.json.bak`，兼容问题可通过 v1 JSON 导出恢复。
5. 新旧双向存档、回滚演练与人工验收全部通过后，再单独提交清理旧 `src/`、`server/`、`package.json` 及 Node.js 依赖，完成彻底的纯 Go 交付。

**首个可演示里程碑**　同一份固定牌局的 `app.wasm` 在 Go 单文件 Web 服务与 Wails Windows 窗口中各完成一次加注、收池、取消动画、Wails IPC 模拟流式调用及恢复；交付双端构建记录、WASM 预压缩体积数据、截图与 P0 复估结果，通过后再进入完整迁移。
