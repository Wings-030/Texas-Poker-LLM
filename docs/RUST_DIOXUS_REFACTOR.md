# Texas Hold’em LLM · Rust + Dioxus 重构方案

> 2026-12-17 修订 · 基线 `main@fc8af4b` · 设计提案，尚未实施
>
> 首发目标为 Web 和 Windows，**源码坚持 100% 纯 Rust（零手写 JS/TS 业务代码，最终彻底移除 Node.js 依赖）**。先证明两端能共用一张牌桌，再迁移规则和 LLM，最后替换旧版入口。现有 React + Express 版本仅在迁移对照期保留。

## 1. 决策与范围

**建议采用 Cargo workspace、Dioxus Web / Desktop、Axum、Tokio、Reqwest + Rustls 和 SQLite。** 牌局始终在玩家设备上推进。网页把模型请求交给同源 Axum 服务，Windows 进程直接调用同一个 Rust 模型服务库。用户关闭模型后，已安装的桌面版应能断网完成整场锦标赛。仓库内除复用既有 CSS 样式与静态美术外不手写任何 JS/TS（Web 端加载 `.wasm` 的底层引导文件由 `dx` / `wasm-bindgen` 构建期自动生成，无需人工维护）。

这项重写最有价值的交付是两端共用同一套规则、决策校验和牌桌界面。当前引擎只有 769 行，单靠计算提速很难抵消重写成本。排期应优先验证两端动画、旧局续玩和请求取消。胜率计算是否需要并行化由实测决定。

| 范围 | 首版交付 | 后续单独评估 |
| --- | --- | --- |
| 游戏 | 单人无限注、1～8 个电脑对手、快速游戏、单桌锦标赛、本地 AI、按角色启用模型 | 新策略、批量评测、提高模拟次数 |
| 体验 | 大厅、牌桌、统计、回放、设置、双语、音效、新手辅助、响应式布局 | 视觉改版、额外主题 |
| 数据 | Web 原址续玩、Windows 本地存档、双向 JSON v1 导入导出 | 云同步、账户体系、持久保存密钥 |
| 分发 | 浏览器版、Windows x64 安装包、原启动方式的替代说明 | Android、iOS、macOS、Linux 独立客户端 |

保留虚拟筹码单机玩法。Web API 仅处理模型与配置，不演变为多人权威牌局服务器。Web 首版不承诺离线冷启动。移动浏览器仍在首版验收范围内。

## 2. 基线与迁移对照

按 Git 跟踪的 `src/` 和 `server/` 文件统计物理行数，含空行、注释、CSS 和模拟服务，不含 public、美术、依赖和构建产物。当前共 6,175 行，其中测试与辅助文件 1,104 行。基线运行 `npm test` 通过 23 个测试文件、114 项测试。该数字不代表浏览器或桌面验收。

| 现有入口 | 行数 | 迁移责任和主要风险 |
| --- | ---: | --- |
| [engine](../src/engine/) | 769 | 规则与本地策略拆开，短码全下、边池、名次和随机输入逐项对照 |
| [server](../server/)（不含测试） | 1,181 | 拆分 HTTP、模型协议、传输、日志和访客隔离，保留模拟服务供对照 |
| [components](../src/components/) | 639 | RSX 复用 DOM 层级、类名、SVG 和交互语义 |
| [pages](../src/pages/)、[App](../src/App.tsx)、入口 | 522 | 把异步调度从页面抽出，避免重渲染重复发请求 |
| [utils](../src/utils/) | 465 | 牌面资源映射、DOM 测量、动画中止和音效 |
| [样式](../src/styles.css)、[语言](../src/i18n.tsx) | 889 | 保持原布局、两种语言与历史牌谱文字兼容 |
| [类型](../src/types/poker.ts)、[存储](../src/storage/localStorage.ts)、[API](../src/api/)、[角色](../src/data/)、环境声明 | 606 | v1 数据结构、浏览器凭据、模型视角与统计口径 |

迁移分支建议从记录过基线的提交创建 `codex/rust-dioxus`。每个阶段独立提交，保留旧入口、锁文件、测试与资源。先建立可对照的样例，再迁移实现。遇到旧行为与规则预期冲突时，记录复现场景和两套结果，单独裁决后更新样例，避免在重写中悄悄改变玩法。

## 3. 运行架构

```text
Web 浏览器                                     Windows 进程
Dioxus Web (WASM)                              Dioxus Desktop (WebView)
  ├─ poker-ui → poker-session → core / ai        ├─ 同一套 UI、会话和引擎
  ├─ WebStore → IndexedDB                        ├─ DesktopStore → SQLite
  └─ WebGateway → 同源 HTTP / SSE                └─ LocalGateway ─────┐
                       ↓                                             │
             Axum → 访客上下文 ────────────────┐                     │
                                             ↓                     ↓
                                 poker-llm（两端分别链接原生库）
                                             ↓
                                  Chat Completions 服务商
```

图中两个进程分别管理配置和请求。桌面版无需本地 HTTP 监听端口。Web 继续使用可独立部署的 HTTP 接口，方便旧前端直连新服务逐步切换。采用客户端渲染，首版无需 SSR、Hydration 或远程驱动牌桌。

[Dioxus](https://github.com/DioxusLabs/dioxus) 提供 Web 和桌面渲染目标。[Desktop 渲染器](https://docs.rs/dioxus-desktop/latest/dioxus_desktop/) 使用系统 WebView。当前牌桌依赖 CSS 布局与元素坐标，因此选择 WebView。布局测量通过 Dioxus 原生 `MountedEvent::get_client_rect()` 完成，动画与音频分别以纯 Rust 声明式 RSX + CSS 关键帧及平台原生音频库实现，不引入手写 JS 桥接脚本。首个原型必须跑通双端渲染、测量与音频路径。

### 3.1 建议目录与依赖方向

```text
Cargo.toml / Cargo.lock / rust-toolchain.toml
crates/
  poker-core/        Card、GameState、合法动作、结算、锦标赛、回放快照
  poker-ai/          本地策略、胜率和听牌分析 → core
  poker-protocol/    配置公开视图、模型请求、响应事件与错误 DTO
  poker-session/     回合调度、统计、存档 v1、平台接口 → core、ai、protocol
  poker-llm/         提示词、解析、重试、协调器、原生传输 → protocol
  poker-ui/          RSX、页面、语言、声明式动画层与布局坐标缓存 → session、protocol
  poker-mock-provider/  纯 Rust（Axum）本地模拟 LLM 服务，替代原 mockProvider.js
apps/
  web/               Dioxus Web、纯 Rust IndexedDB（web-sys/rexie）、Fetch 流读取、Web Audio（web-sys）
  server/            Axum 路由、访客隔离、日志目录、静态资源 → llm
  desktop/           Dioxus Desktop、SQLite、文件对话框、原生音频合成（rodio）→ llm
tests/fixtures/       跨语言牌局、存档、模型和接口样例
shared/               保留 ai-characters.json 单一来源
public/               复用 art/ 和 cards/
```

- 依赖从应用指向库。共享 UI 只接收平台接口，避免反向依赖入口。Web 与 Desktop 在各自入口启用 Dioxus 的对应渲染特性，分开构建，防止工作区特性合并把桌面依赖带入 WASM。
- `poker-core` 不读系统时间、不碰网络、文件或 UI。牌序、时钟、ID 由上层注入。测试直接提供完整牌序，防止两种语言的随机算法不同导致误报。
- `poker-protocol` 只含跨进程契约。完整密钥、底牌全集、牌堆和连接对象不能成为公开响应字段。角色 ID 由共享 JSON 校验，角色修改无需同步两份常量。
- 存档编解码先放在 session，IndexedDB 和 SQLite 分别放在入口。增加第三种平台后再考虑提取独立存储库。新平台必须实现相同的读写、失败恢复和导入导出测试。
- Web 的异步接口允许本地非 Send 任务，原生端通过消息通道交付结果。不要跨 await 持有 Dioxus Signal 的读写借用或数据库事务。Tokio、Rustls、SQLite 均限原生目标。
- 首次双端原型通过后锁定 Rust 工具链、Dioxus 库与 dx CLI 配套版本，提交 Cargo.lock。将各入口的构建参数写入脚本，CI 使用锁定版本复现。
- **开发期编译提速与磁盘控制**：在根 `Cargo.toml` 为 `[profile.dev]` 配置 `debug = "line-tables-only"`（或 `debug = 0`）并为 `[profile.dev.package."*"]` 设置 `opt-level = 1`，显著减小 `target/` 体积并加速增量链接；Windows 本地开发建议启用 `rust-lld` 链接器并按需通过 `CARGO_TARGET_DIR` 将构建缓存移至空间充裕磁盘，平时按单目标增量检查，阶段验收时再全目标构建。

### 3.2 会话层对外接口

| 接口 | 约定 | 两端实现 |
| --- | --- | --- |
| `GameSession.dispatch(command)` | 唯一状态写入口，返回新快照、展示事件和待执行任务 | 纯 Rust，UI、计时器和模型都提交命令 |
| `AiGateway` | 配置、模型列表、测试、决策事件流、取消、过期标记、聊天、日志 | Web 用 HTTP，Windows 进程内服务与通道 |
| `SaveStore` | 加载、按顺序提交完整快照、报告失败、重试 | IndexedDB 事务或 SQLite 事务 |
| `TableEffects` | 驱动 RSX 动画队列、取消、清理、完成通知与 6 种音效 | 纯 Rust 声明式 RSX + CSS 动画；Web 用 `web-sys` 音频，Windows 用 `rodio` 原生音频，测试用即时完成实现 |
| `Clock / DeckSource` | 毫秒时间、牌序、可控延迟 | 生产适配器与固定测试输入 |

## 4. 游戏规则、策略与异步调度

### 4.1 保留现有金额语义

[下注规则](../src/engine/betting.ts)、[牌局推进](../src/engine/gameFlow.ts) 与 [分池](../src/engine/pots.ts) 必须一起迁移。引擎内部用非负整数表示筹码、有符号整数表示净收益，所有加减乘都检查溢出。v1 与 HTTP 的整数须落在 JS 安全整数范围内，拒绝无效存档，模型回答按兼容解析规则先修复再送引擎。

**示例**　某玩家本轮已投 50，当前最高 100，最小加注增量 100。若玩家有足够筹码且可加注，最低加到 200。模型决策 `raise.amount = 200` 对应引擎的 `RaiseTo(200)`，历史动作 `amount = 150`，动画移动 150。恢复存档时不可再扣 200。

| 场景 | 需要保持的结果 |
| --- | --- |
| 单挑与多人 | 单挑庄位下小盲，跳过淘汰席。短大盲在单挑与多人局的跟注金额分别按现有回归样例验证 |
| 加注权 | 已行动者遇不足额全下不会立即重开加注权。累计增加达到上次完整加注量时重开。未行动者单独判断 |
| 全下与跟注 | 筹码恰好等于跟注额时保留 all-in 语义。关闭加注权后仍可能允许全下跟注。无其他人能跟注时禁止加码 |
| 结算 | 进入下一街前按原逻辑退回未跟注差额。按投入档位切边池，弃牌者贡献计入池额但无领奖权。平分余筹从庄位下一席顺时针分 |
| 锦标赛 | 对照[盲注表和排名](../src/engine/tournament.ts)，覆盖超出预设级别、轮庄、同手出局按手前筹码排名、相同筹码并列、玩家出局与冠军产生 |
| 信息可见性 | 未摊牌获胜不公开对手手牌。摊牌仅记录允许亮牌者。回放和模型请求分别使用白名单投影 |

守恒断言分阶段执行。结算前检查剩余筹码之和加底池等于手前总筹码，结算后只累加玩家筹码，同时核对每池份额和、净收益总和为零。旧版结算后仍可保留展示用 `potTotal`，不能再次计入。牌堆为 52 张唯一牌，已发牌与已消费前缀对应，不能把完整牌堆和手牌拼起来判重。

### 4.2 分开持久牌局与瞬时任务

保持 v1 的 `preflop / flop / turn / river / showdown / finished`。另设运行时状态 `Ready / WaitingForAI / Animating / WaitingForNextHand / Suspended`。这让存档只记录可恢复的牌局，重启后不必恢复半截动画、HTTP 连接或已过期计时器。

1. UI 从当前快照派生合法动作。提交命令时携带会话代次和回合标识，引擎再次校验。非法输入原样返回旧状态。
2. 一次动作可能连续触发多街发牌和结算。引擎先完整算出结果与事件序列，会话层一次更新牌局、历史及统计，排队存档。展示层使用前后快照按顺序播放，防止提前亮出河牌。
3. 播放期间锁住下一次下注和 AI 调度。动画完成、被跳过或失败都必须释放锁。仅接受当前代次的回调，下一手计时器最多一个。
4. 返回大厅、重开、导入或卸载时递增代次，取消旧请求、计时器和动画。恢复时根据最终快照重新派生可执行任务。已结算手按 `{gameId}-hand-{handNumber}` 去重，避免重复增加统计。
5. 存档失败保留最新内存快照，持续显示重试和导出。磁盘恢复后只提交最新有效快照。读档失败时禁止用默认空局自动覆盖。

### 4.3 本地 AI 与性能

迁移 [ai.ts](../src/engine/ai.ts) 和 [odds.ts](../src/engine/odds.ts) 时先保留三档 30 / 65 / 110 次模拟与新手提示 70 次。平局权益沿用 `1 / 并列人数`。只使用本方底牌和公共牌抽样，不能读取对手隐藏牌或未来牌序。

固定采样牌序和策略随机输入对照权益与决策。再在同一设备、Release 构建、2 / 6 / 9 人、翻牌前及河牌分别测量 TS、WASM 和原生的 P50/P95 耗时，记录浏览器长任务、首次加载传输量与交互延迟。若计算阻塞交互，Web 先试按批让出事件循环，再评估 Worker，Windows 用有并发上限的后台任务。异步计算也要丢弃过期结果。模拟次数提升单独评测，避免同时改变难度和性能基线。

## 5. 模型服务与 13 个 HTTP 接口

以 [Express 路由](../server/server.js)、[前端客户端](../src/api/aiBackend.ts) 和 [模型视角](../src/api/pokerAiState.ts) 为契约。第一轮联调用旧 React 调新 Axum，再用 Dioxus Web 调旧 Express，最后组合新前后端。这样可以区分协议问题与 UI 问题。

| 方法 | 路径 | 兼容要求 |
| --- | --- | --- |
| GET | `/api/health` | 无需访客凭据，保留健康状态、版本、时间及调试字段 |
| GET | `/api/config` | 仅返回公开视图和已配置标志，敏感字段脱敏 |
| POST | `/api/config` | 保留未替换的密钥和已脱敏自定义字段，校验参数范围并清理过期日志 |
| DELETE | `/api/config` | 仅清除当前访客配置并返回默认值 |
| POST | `/api/test` | 使用刚保存的配置测试连接，返回结果或结构化错误 |
| GET | `/api/models` | 允许未选模型时拉列表，不支持列表的服务商仍可手填 |
| POST | `/api/ai/decision` | 支持 JSON 和 SSE 两种返回方式，保留决策、回退与调试字段 |
| POST | `/api/ai/chat` | 保持独立聊天请求与响应格式，使用同一访客配置 |
| DELETE | `/api/ai/requests/:requestId` | 按访客取消请求，返回 ok 和 requestId |
| POST | `/api/ai/stale` | 记录过期响应，不推进游戏 |
| GET | `/api/logs` | 当前访客的请求日志列表 |
| GET | `/api/logs/:filename` | 默认返回 JSON，支持 `?download=1` 文本附件 |
| DELETE | `/api/logs` | 请求体须含 `{"confirm":"CLEAR"}`，保留缺失确认时的错误 |

### 5.1 两段流式协议

- **服务商到模型库**　保持 OpenAI Chat Completions 兼容。处理普通 JSON、增量内容、推理片段、usage、终止标记、分片 UTF-8、CRLF 跨块、异常断流。网络重试与纠正模型输出是两层循环，分开计数。原默认超时 120000 ms、最大重试 2、重试延迟基数 1500 ms。在每层最多 3 次尝试的组合路径中，单次决策理论上可发起 9 次上游请求。测试记录真实请求数，避免 HTTP 库隐式重试叠加。若改成共享总预算，作为单独行为变更处理。
- **Axum 到浏览器**　决策使用 POST Fetch 读取响应体，按事件边界解析。流模式在成功打开后以 `status` 报告进度，最终发送一次 `final` 或 `error`。HTTP 200 后的业务错误走流内事件。结束时缺少终态按失败处理。非流模式保持 JSON 和对应 HTTP 状态。Windows 进程内传递同义事件，避免序列化为 SSE 再解析。
- **模型输出**　沿用[提示词构造](../server/promptBuilder.js)与[响应解析](../server/responseParser.js)。场景中只提供当前角色底牌、公开桌面、下注记录、合法动作、筹码与近期对话。保留角色性格、打法、附加提示词和 `table_talk`。测试围栏 JSON、非法动作、金额取整与上下限修复、非下注金额归零。候选动作最终仍由本地规则引擎确认。

### 5.2 取消和一次性提交

[协调器](../server/requestCoordinator.js)结合[决策服务](../server/pokerAiService.js)使用两套索引。以 `(scope, gameId, characterId)` 防止同桌同角色并发，以 `(scope, requestId)` 定位取消。原子登记与释放两套索引，重复请求保留 `CONCURRENT_REQUEST` 语义。所有返回、异常、取消与断开路径都释放资源。取消信号须覆盖读取流和重试等待。

前端同时比较 `gameId / handId / turnId / characterId / requestId` 与实时牌局。保留 `handId = {gameId}-hand-{handNumber}` 和 `turnId = {handId}-{phase}-{actions.length}-{characterId}`。导入同一份存档可能复用所有牌局 ID，仍需核对本地会话代次。

| 事件 | 当前回合唯一允许的处理 |
| --- | --- |
| 未启用模型 | 按本地难度行动一次 |
| 正常 final | 验证标识和合法性后提交一次 |
| 服务返回 `fallback: true` | 使用已返回的合法保底动作，优先 check、call、fold，再取其余合法项。展示错误，不再触发第二次本地 AI |
| 传输失败或流无 final | 若回合仍匹配，运行本地策略一次 |
| 点击“取消并使用本地 AI” | 先取得本回合提交权，再终止连接并通知服务，当前回合由本地策略接手 |
| 离桌、重开、导入、新回合或迟到响应 | 作废旧任务，不替旧局行动。收到过期结果可上报 stale，失败不影响新局 |

用可控时钟和假服务强制覆盖“取消先到”“final 先到”“同一帧到达”“取消时正在退避”“返回大厅后结果到达”。断言行动数最多增加一、日志可追踪、协调器无残留。不要用网络取消是否成功判断是否允许落子。

### 5.3 访客与凭据边界

**已发现文档冲突。** [中文 README](../README.zh-CN.md) 的密钥说明提到服务器文件，部署段又写明仅驻留内存。[ConfigManager](../server/configManager.js) 实际使用进程内 Map。迁移以源码为准，发布时同步修订中英文说明。

- Web 复用 localStorage 的 `poker-ai-client-token`，值为 32 随机字节的小写十六进制编码。除健康检查外，API 要求 `X-Poker-Client-Token`，缺失或格式错误返回 401。沿用对令牌字符串求 SHA-256 得到 scope 的方式，保持 `logs/visitors/<scope>/` 可读。禁止记录原令牌。
- 保持 `X-Request-ID`、2 MiB JSON 请求体上限与访客响应 `no-store`。流式响应保留 `no-transform`。测试不同访客使用相同请求 ID 和角色 ID 时互不干扰。配置首次切换、进程重启或回滚后可能需要重新输入。首版按单实例部署，避免多进程间配置和取消索引不一致。
- Web 只在服务进程内保存模型密钥，Windows 默认也只存进程内存。SQLite、JSON、前端调试状态和日志不得包含完整密钥或访问令牌。若日后提供“记住密钥”，另接系统凭据存储。日志保留目录、下载和清理行为，验证自定义头、嵌套字段和错误内容脱敏。详细日志可能包含牌局和提示词，设置页需明确说明。
- 对照[现有传输层](../server/providerTransport.js)，默认仅允许公网目标，禁止跟随重定向。域名的全部解析结果须符合策略，实际连接只使用已验证的地址，保留原域名的 TLS 校验。可用 [Reqwest ClientBuilder](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html#method.resolve_to_addrs) 的地址覆盖或受控解析器，显式处理代理，禁止默认环境代理绕开目标策略。直写 IP 同样校验。用模拟解析器和本地测试覆盖混合地址、地址变更及重定向。
- `AI_ALLOW_PRIVATE_ENDPOINTS=true` 仅用于可信本地环境，不能随生产配置开启。桌面若需本机模型，提供独立显式选项，禁止随存档导入改变网络策略。测试使用虚构令牌与纯 Rust `poker-mock-provider`（迁移对照期可交叉核对原 [mockProvider](../server/mockProvider.js)），不访问真实付费模型。

## 6. 存档、回放与统计

### 6.1 数据契约与迁移顺序

首版继续使用 [SaveData v1](../src/types/poker.ts)，顶层为 `version: 1`、`settings`、`statistics`、`history`、`activeGame`。独立的 v1 DTO 负责 camelCase、`all-in`、字符串点数、毫秒时间戳、可选字段、null 和历史文案。引擎内部类型演进不直接改变存档。保留历史 ID、座位、玩家 ID、盲注、完整牌序、发牌游标、已行动标志和最小加注量。

| 平台 | 读取与写入方案 | 失败行为 |
| --- | --- | --- |
| Web | 使用纯 Rust WASM crate（`rexie` / `indexed_db_futures` + `serde-wasm-bindgen`，零手写 JS）复用 [原有存储](../src/storage/localStorage.ts) 的 IndexedDB 数据库 `solo-texas-holdem`、版本 1、对象仓库 `saves`、键 `solo-texas-holdem-save`。直接序列化为原生 JS 对象入库，不写 JSON 字符串、Map 或 BigInt | 打开失败或事务终止时保留原数据，提示重试。仅在确认无记录时检查同名 localStorage 旧档 |
| Windows | 建议在用户应用数据目录创建 SQLite。单行保存 v1 JSON、修订号、更新时间，事务中替换快照。SQLite schema 版本与对外 JSON 版本分开 | 写入失败回滚，保留内存局和上次成功快照。退出时等待队列清空，失败提供导出 |
| 跨端 | 显式导出 JSON 文件再在另一端导入。完整校验与预览后替换，保留上一份可恢复快照 | 版本未知、牌序非法、座位引用错误或金额越界时显示具体问题，原局保持不变 |

1. Web 必须保持原协议、域名和端口。开发端口不同、域名切换和 Windows 独立进程都不能直接继承原浏览器存档，用 JSON 交接。
2. 按原逻辑补齐默认设置、统计与角色信息，归一化旧玩家名和回放文字。旧 localStorage 数据仅在 IndexedDB 事务完成且回读成功后移除。加载未完成前不启动自动保存。
3. 写入使用串行队列，快照带本地修订号。导入前停止旧任务，阻止迟到的自动保存覆盖新局。多标签页并发写入建议在同一事务中比对上次读取的快照，存在冲突则暂停自动写入并允许导出。迁移验收时关闭同步写入的旧版本标签页。
4. 导出只序列化 v1 游戏数据，排除凭据和服务配置。续玩档保留隐藏手牌和剩余牌序，仅用于本地恢复。对外展示回放使用 `HandRecord`，不能把完整存档直接传给模型或回放组件。

### 6.2 统计口径与往返样例

以 [App 完成手牌逻辑](../src/App.tsx) 和 [统计函数](../src/storage/localStorage.ts) 为准。开局计模式场数，手牌结算以记录 ID 去重。最新 300 手牌按新到旧保留，累计统计独立更新，不能用截断的历史重建。逐项对照 VPIP、PFR、WTSD、W$SD、盈亏、连胜连败、起手牌分类、冠军次数和最佳名次。

必须提供以下脱敏固定样例。每份执行“旧版写 → Rust 读 → Rust 写 → 旧版读”，比较结构化数据与下一步可执行动作。Windows 另测导出后 Web 能继续同一手。

- 空档、缺少新增设置的旧档、旧 localStorage 档、损坏 JSON、未知版本。
- 翻牌前短盲、转牌圈面对不足额全下、多人边池尚未结算。继续同一组动作后对比逐街公共牌和最终筹码。
- 摊牌、未摊牌、锦标赛同手淘汰、已结算待下一手。反复打开时历史和统计只记一次。
- 第 301 手牌、英文界面、自定义角色、写入失败后重试、存档队列未完成时导入。

## 7. Dioxus 界面与动画

### 7.1 从一张牌桌验证跨端可行性

首个原型使用同一组固定快照，渲染 2 人与 9 人牌桌、一个操作区和一次加注收池。在 Web 与 Windows 同时验证 `MountedEvent::get_client_rect()` 坐标缓存、RSX + CSS 变量飞行动画、页面缩放、中途取消、中文输入、原生/Web 音频与静态资源打包。确认纯 Rust 声明式动画在 WebView2 下坐标准确且无明显掉帧后，再迁移其他页面。

| React 入口 | Dioxus 设计 | 人工验收重点 |
| --- | --- | --- |
| [首页](../src/pages/HomePage.tsx) | 配置草稿独立于已开始的游戏，保留继续游戏和对手选择 | 1～8 个对手、模式切换、盲注校验、中英文长文本 |
| [牌桌页](../src/pages/GamePage.tsx) | 会话提供只读视图，座位用稳定玩家 ID 做 key，下注输入保留局部状态 | 合法按钮、加注输入与滑块、手动取消、桌边发言、自动下一手 |
| [设置](../src/components/SettingsModal/) | 连接配置与角色配置分开，先保存当前表单再获取模型或测试 | 遮罩字段回填、错误提示、日志查看下载、清空确认 |
| [统计](../src/pages/StatisticsPage.tsx)与[回放](../src/pages/ReplayPage.tsx) | 统计从累计数据读取，回放按 ReplayStep 只读展示 | 首尾步、跨街、隐藏牌、刷新后继续当前局 |
| [牌面](../src/components/Card/)和[座位](../src/components/PlayerSeat/) | 保留原 CSS 类、资源映射及内联图形，使用稳定资源路径 | 正反牌、经典与简约牌面、8 个头像、资源缺失处理 |

根级 context 提供会话入口和平台适配器。用细分 signal 管理牌桌、设置、流式文本和弹窗状态，用派生值计算合法动作。流式文本分批刷新独立区域，不能触发整桌重新发牌。页面切换统一走会话退出逻辑，禁止页面挂载自动发起第二个模型请求。沿用[美术说明](ART_DIRECTION.md)、[大厅参考](previews/lobby.jpg)和[牌桌参考](previews/table.jpg)，迁移前另留一份固定窗口尺寸的基线截图。

### 7.2 纯 Rust 动画与音效执行约定

[原动画](../src/utils/tableAnimations.ts)依赖命令式 DOM 节点与 Web Animations API，[音效](../src/utils/sound.ts)使用 Web Audio 合成 6 种短音。重构后**彻底移除手写 JS 模块**，全部改由纯 Rust 实现：

1. **事件与坐标缓存**：会话层生成结构化事件序列（发底牌、下注、弃牌、收筹码、翻公共牌、分池派奖，每项附局内序号、座位 ID、金额与允许展示的牌面；多边池逐池对照 `awards`）。牌桌、各座位与底池节点在 `onmounted` 与窗口尺寸变化时调用 Dioxus 纯 Rust `MountedEvent::get_client_rect()`，统一换算为动画层局部坐标并缓存在 Rust 状态中。
2. **纯 RSX 声明式飞行层**：不再命令式插入 DOM 节点。动画层直接在 RSX 中渲染 `Signal<Vec<FlyingItem>>`（飞牌与筹码叠），将起止局部坐标与耗时写入内联 CSS 自定义属性（`--from-x / --from-y / --to-x / --to-y / --duration`），由纯 CSS `@keyframes`（仅动画 `transform` 与 `opacity`）平滑执行。窗口变化、取消或页面退出时直接清空 `Signal` 并取消 Rust 异步等待任务，确保无残留节点且立即同步到终态。
3. **速度与无障碍**：沿用正常速度 `1`、快速 `0.52`、即时或关闭动画为 `0`，尊重 `prefers-reduced-motion`。关闭动画或跳过时仍触发同样的完成通知，保证会话锁必然释放。
4. **纯 Rust 音频合成**：实现相同的 6 种短促提示音（`deal-card` 260Hz、`chip-bet` 360Hz、`chips-to-pot` 420Hz、`card-flip` 300Hz、`fold` 190Hz、`win-pot` 520Hz 三角波，时长 ~95ms 指数衰减）。Web 端通过纯 Rust `web-sys` 调 `AudioContext` / `OscillatorNode` / `GainNode`（首次点击解锁）；Windows 桌面端通过纯 Rust 原生音频库（如 `rodio`）直接合成输出，绕开 WebView 自动播放限制。音频初始化或播放失败均静默降级，不阻塞牌局。Windows 打包后断网检查所有静态资源与音效可用。

## 8. 交付顺序和投入

> **可执行阶段拆分**：本节下方为最初按工作量估算的宏观切分；实际实施与 AI 阶段化开发严格以 **[docs/phases/README.md](phases/README.md)（P0 ～ P7 独立阶段规格书与进度表）** 为准。

估算单位为一名熟悉 Rust、Dioxus 和现有玩法的开发者的人日。阶段内含单元测试，最后另留跨端回归。首版延用现有 UI 和固定样例，不含视觉重做、商店审核、签名证书申请或新玩法。以下阶段是实施建议，尚未创建分支或生成 Rust 工程。

| 阶段 | 交付内容 | 完成条件 | 人日 |
| --- | --- | --- | ---: |
| P0 | 固定旧版契约、建立 workspace、双端牌桌原型 | 同一份 RSX 可在两端发牌、下注、收池和取消，确定工具链 | 1～2 |
| P1 | core、结算、锦标赛、回放快照 | 固定牌序逐动作一致，规则回归与守恒测试通过 | 3～4 |
| P2 | 本地 AI、胜率、模型视角 | 固定抽样可重放，模型输入不含其他人的底牌 | 1～2 |
| P3 | llm、Axum、配置、日志、取消、`poker-mock-provider` | 旧前端可接新 API，13 个接口与纯 Rust 模拟服务异常流契约通过 | 4～6 |
| P4 | Dioxus 外壳、大厅、设置、双语和资源 | 两种模式能从大厅开局，配置表单与日志可用 | 3～4 |
| P5 | 会话调度、完整牌桌、模型接入 | 能完成快速局和锦标赛，取消和重开无重复行动 | 2～3 |
| P6 | 完整动画、音效、响应式布局 | 多人边池派奖、降动效、窗口缩放和中断恢复通过 | 2～4 |
| P7 | IndexedDB、统计、回放、JSON 迁移 | 旧档两向往返、历史截断、恢复和写失败样例通过 | 2～3 |
| P8 | Web 构建、联调、回滚演练、文档 | 新旧组合通过，原址续玩和回切验证完成 | 2～3 |
| P9 | Windows 本地服务接线、SQLite、安装包 | 干净环境安装、断网游玩、模型模拟、升级保档通过 | 2～4 |

**Web 合计 20～31 人日，Web + Windows 合计 22～35 人日。** 按每周五个工作日，双端约 4.5～7 周。移动端暂估另加 6～12 人日，须在真机验证输入、生命周期、目录权限和打包后重估。该区间不含移动端上架时间。

P0 完成后先按桥接难度复估 P6 和 P9。P1 与 P3 在固定请求样例后可并行。P5 依赖核心、AI 和界面外壳，P7 的编解码测试可提前至 P1。P9 虽然最后交付，但从 P0 起每阶段都编译 Windows 入口，防止共享 UI 引入仅限浏览器的依赖。

### 8.1 主要风险与处置

| 触发条件 | 影响 | 处理与放行条件 |
| --- | --- | --- |
| 双端 `get_client_rect()` 坐标缓存滞后或缩放偏移 | 筹码落点错误、提前翻牌 | 在 P0 固定窗口与 125%/150% 缩放重现，挂载与 resize 刷新缓存，同一快照核对。基本过渡未通过前不扩展动画 |
| 旧档可加载但续玩不同 | 下注权、牌序和统计漂移 | 从第一个差异动作定位 DTO 或规则，保留原档，双向往返通过后再切换 |
| 模型取消与返回竞争 | 重复下注或挂起 | 强制调度交错，单一提交权、资源释放和超时测试必须通过 |
| WASM 加载或胜率模拟拖慢交互 | 首屏变慢、操作延迟 | 与同机旧构建比较，分别分析资源下载、启动与计算，按瓶颈优化 |
| 新服务更改访客边界 | 配置、日志或取消串访客 | 用双访客契约测试阻止发布，保留旧服务回切入口 |
| 迁移期仍依赖旧版 Node 模拟服务或测试 | 无法彻底清空 Node/JS 工具链 | 在 P3 落地纯 Rust `poker-mock-provider` 并在 P1 固化静态 JSON fixtures，验收完成后一次性移除所有 JS/TS 与 `package.json` |

## 9. 验收、发布与回退

### 9.1 自动化检查

为现有 [前端测试](../src/tests/) 与 [后端测试](../server/tests/) 建立对应表。每条旧用例标注 Rust 测试、跨端场景或明确废弃理由。纯 React 结构断言改为用户可见行为断言。按行为覆盖验收，避免仅以测试数量判断是否完成。

| 层级 | 数据和方法 | 通过条件 |
| --- | --- | --- |
| 规则差分 | 用旧引擎生成固定牌序、时间、玩家配置、命令和每步预期快照，提交为 fixtures | 每步合法动作、行动席、扣款、底池、发牌、结算和排名一致 |
| 属性测试 | Proptest 生成合法行动序列和边界筹码，失败保留最小反例及种子 | 无负筹码、重复发牌、越权操作、筹码增减或无法推进的非终态 |
| 模型契约 | 使用纯 Rust `poker-mock-provider`（对照原 `mockProvider.js`）覆盖正常、Markdown、流、推理、401、404、429、500、超时、断流、乱码、非法动作和金额场景 | 核对请求次数、事件顺序、终态、回退、取消与日志脱敏 |
| 存档 | v1 双向样例、事务失败、连续写入和导入覆盖 | 历史与统计不重复，下一动作和下一张公共牌一致 |
| 集成 | 旧 UI + 新 API、新 UI + 旧 API、新 UI + 新 API、桌面进程内服务 | 同样的固定输入得到同样的最终动作及错误展示 |

当前可运行 `npm test` 与 `npm run build`。以下是拟建工程的 CI 命令示意，包名按上文约定，落地时再写入脚本。WASM 构建应单独检查，原生测试不能替代浏览器验证。

```sh
cargo fmt --all -- --check
cargo test --locked -p poker-core -p poker-ai -p poker-session -p poker-protocol
cargo test --locked -p poker-llm -p poker-server -p poker-mock-provider
cargo check --locked -p poker-web --target wasm32-unknown-unknown
cargo check --locked -p poker-desktop
```

另对各目标执行 Clippy、Dioxus Web 发布构建与 Windows 实际打包。存档、日志和访问凭据只用临时目录及虚构值。对比 HTTP 结果时归一化时间、耗时和生成的 ID，仍需验证同一请求内 ID 一致性。

### 9.2 手工验收与切换

- [ ] 浏览器至少覆盖 Chromium、Firefox、移动 Safari，Windows 覆盖 WebView2。记录实际版本、分辨率和缩放。检查 390×844、768×1024、1366×768、1920×1080 与 Windows 125% / 150% 缩放。
- [ ] 两人和九人桌分别检查座位遮挡、底牌朝向、操作区、双语长文本、滑块、音效和动画跳过。完成一次多人全下、一次中途退出恢复和一次锦标赛结束。
- [ ] 用独立浏览器配置测试两名访客，验证不能读取对方配置、日志或取消对方请求。经实际反向代理检查状态事件及时到达。重启后配置清空，旧日志仍按访客隔离。
- [ ] Windows 在未安装 Node、Rust 或开发工具的环境下验证安装与 WebView2 依赖提示。断网开局、关闭重开、导入 Web 存档、更新安装和卸载流程分别记录结果。
- [ ] 对照保留的静态资源、启动脚本、配置示例、英文和中文 README。更新 `PORT`、`DEBUG_AI`、`AI_LOG_DIR`、私有端点选项、密钥生命周期和数据恢复说明，保留项目许可证及美术来源。

**切换顺序**

1. 保留基线 Git 提交、旧构建产物、启动配置和可恢复存档样例。新服务先跑在隔离测试环境，避免新旧服务同时写同一日志目录或发起重复模型请求。
2. Web 先切 API，旧 UI 验证配置、模型调用和日志后再切静态资源。保持同源和 `/api` 路由优先级，SPA 回退只用于页面。反向代理关闭决策流缓冲，超时覆盖实际重试路径。切换前明确告知访客需要重新配置密钥。
3. 出现筹码差异、重复行动、无法续玩、访客串用或持续流异常时停止发布。UI 故障先回切旧静态资源，服务故障切回旧进程。暂停写入并导出当前快照，优先用通过往返验证的最新 v1 存档恢复，禁止用空档或备份静默覆盖新进度。
4. Windows 单独发布。首次从浏览器迁入通过 JSON 完成。后续升级前保存可恢复快照，遇到 SQLite 版本不兼容时恢复兼容副本或导入 v1，保留原数据库。
5. 新旧双向存档、回滚演练和人工验收全部完成后，再单独提交旧工程清理，移除 `src/`、`server/`、`package.json`、`package-lock.json`、Vite/TS 配置与全部 Node.js 依赖，仓库最终保持 100% 纯 Rust 源码（配静态 CSS 与美术资源）。

**首个可演示里程碑**　同一份固定牌局在浏览器和 Windows 各完成一次加注、收池、取消动画及恢复。交付两端构建记录、截图、同一份牌局快照和 P0 复估结果。通过后再投入完整界面迁移。
