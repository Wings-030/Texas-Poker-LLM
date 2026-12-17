# Phase 6 — 完整纯 Rust 动画、音效、双端持久化与网关接线（`apps/web` & `apps/desktop`）

- **前置阶段**：P5 已放行
- **目标**：把 P5 的完整界面与全部真实平台能力接通——落地完整纯 Rust 牌桌动画队列、双端 6 种合成音效、Web 纯 Rust IndexedDB 原址续玩与 Fetch SSE 网关、Windows SQLite 事务存储与进程内直连 `poker-llm` 网关，让双端达到功能完全体。

## 1. 本阶段交付内容（In Scope）

1. **完整纯 Rust 声明式动画（`poker-ui`）**：
   - 覆盖全部 6 类事件序列：发底牌、下注、弃牌、收筹码入池、翻公共牌、多边池逐池派奖（对照 `awards`）。
   - 挂载与窗口尺寸变化时通过 `MountedEvent::get_client_rect()` 刷新桌面/座位/底池局部坐标缓存；RSX 渲染 `Signal<Vec<FlyingItem>>` + CSS 自定义属性 / `@keyframes`（仅 `transform` 与 `opacity`）。
   - 速度倍率（正常 `1`、快速 `0.52`、即时/关闭动画 `0`）与 `prefers-reduced-motion`；窗口缩放、中途取消或离桌立即清空临时项并释放会话锁。
2. **双端 6 种纯 Rust 合成音效**：
   - `deal-card`（260Hz）、`chip-bet`（360Hz）、`chips-to-pot`（420Hz）、`card-flip`（300Hz）、`fold`（190Hz）、`win-pot`（520Hz 三角波），时长 ~95ms 指数衰减；尊重静音开关，失败静默降级不阻塞牌局。
   - **Web（`apps/web`）**：纯 Rust `web-sys` 调浏览器 `AudioContext` / `OscillatorNode` / `GainNode`（首次点击解锁）。
   - **Windows（`apps/desktop`）**：纯 Rust `rodio` 原生音频合成输出。
3. **Web 端真实存储与网关（`apps/web`）**：
   - **`WebSaveStore`**：纯 Rust WASM crate（`rexie` / `indexed_db_futures` + `serde-wasm-bindgen`）直接访问 IndexedDB `solo-texas-holdem`（v1、`saves`、`solo-texas-holdem-save`），写入原生 JS 对象；仅确认无记录时迁移旧 `localStorage` 并于回读确认后清理旧键；串行写队列与失败恢复；浏览器 JSON 文件导出/导入。
   - **`WebAiGateway`**：`localStorage` 复用 64 位小写 hex `poker-ai-client-token`；纯 Rust `fetch` / `ReadableStream` 接入全部 13 个 `/api/*` 与 SSE 决策流、请求取消与 stale 上报。
4. **Windows 桌面端真实存储与进程内网关（`apps/desktop`）**：
   - **`DesktopSaveStore`（SQLite）**：在用户应用数据目录建立 SQLite 数据库，独立管理内部 schema 版本；事务提交完整 `SaveData v1` JSON + 修订号 + 更新时间；写失败自动回滚保留原档；不跨 `await` 持有事务锁；应用退出前等待写队列清空；接入原生文件对话框完成 JSON v1 导入/导出。
   - **`LocalAiGateway`**：桌面进程内直接链接调用 `crates/poker-llm`（通过通道传递同义状态事件，无需监听本地 HTTP 端口）；配置与 API Key 仅驻进程内存；提供独立内存级显式开关控制是否允许连接本机模型地址（绝不随存档导入变更）。

## 2. 禁止越界（Out of Scope）

- 不编写任何手写 `.js`/`.ts` 桥接脚本。
- 不修改或删除旧版 `src/`、`server/`、`package.json`（留待 P7 最终签字后清理）。
- 不打包最终 Windows 安装器或改写 README（留待 P7）。

## 3. 旧版只读参考

- [src/utils/tableAnimations.ts](../../src/utils/tableAnimations.ts)、[src/utils/sound.ts](../../src/utils/sound.ts)
- [src/storage/localStorage.ts](../../src/storage/localStorage.ts)、[src/api/aiBackend.ts](../../src/api/aiBackend.ts)
- [src/tests/tableAnimations.test.ts](../../src/tests/tableAnimations.test.ts)

## 4. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-llm -p poker-server -p poker-mock-provider -p poker-ui -p poker-desktop --all-targets -- -D warnings
cargo test --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-ui -p poker-llm -p poker-server -p poker-mock-provider -p poker-desktop
cargo check --locked -p poker-web --target wasm32-unknown-unknown
cargo check --locked -p poker-desktop
```

## 5. 项目经理（人工）放行清单

- [ ] **Web 原址续玩验收**：先用旧版在同源浏览器打到半手牌（含边池或转牌）→ 切到新 Dioxus Web 刷新 → 牌局、历史与统计无缝续玩，下一步公共牌与合法动作一致。
- [ ] **Web ↔ Windows 双向迁档**：Web 导出 JSON v1 → Windows 桌面原生对话框导入续玩一手 → 导出回 Web 导入验证无损。
- [ ] **动画与音效**：2 人与 9 人桌多人边池派奖动画准确、正常/快速/即时/减少动效切换正常、缩放窗口不卡死、6 种音效在双端均清晰可听且静音生效。
- [ ] **桌面断网 & 模拟 LLM**：拔网/断网完整打完单桌锦标赛且重开保留进度；开启桌面本机端点开关后连接 `poker-mock-provider` 完成流式决策、取消切本地 AI 与日志查看。

## 6. 建议提交

- `feat(ui): implement full pure-Rust RSX table animation queue and multi-pot awards`
- `feat(web): implement pure-Rust IndexedDB store, Fetch/SSE gateway, and Web Audio`
- `feat(desktop): implement SQLite transactional store, in-process LLM gateway, and rodio audio`
