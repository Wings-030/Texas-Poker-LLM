# Phase 4 — 会话调度状态机、统计与 `SaveData v1` 编解码（`poker-session`）

- **前置阶段**：P2 已放行（可与 P3 并行，但合并至 P5 前 P3 与 P4 须均已放行）
- **目标**：在无 UI、无具体存储/网络实现依赖的纯 Rust 库 `crates/poker-session` 中，统一管理牌局推进、运行时状态机、单一提交权与取消防竞争、累计统计与 300 手去重、`SaveData v1` 双向兼容编解码，并定型前端与平台层对接的所有 Trait。

## 1. 本阶段交付内容（In Scope）

1. **平台抽象 Trait（供 `apps/web` 与单元测试实现）**：
   - `AiGateway`（配置读写清、模型列表、测连、决策事件流、取消、stale、聊天、日志）。
   - `SaveStore`（读取快照、串行写入完整快照、导入/导出桥接）。
   - `TableEffects`（播放动画计划、取消、清理、完成通知、6 种音效）。
   - `Clock` & `DeckSource`（生产适配器与可注入固定测试输入）。
2. **`GameSession` 唯一状态写入口与运行时状态机**：
   - 分离持久牌局阶段（`preflop / flop / turn / river / showdown / finished`）与瞬时运行时状态（`Ready / WaitingForAI / Animating / WaitingForNextHand / Suspended`）。
   - `dispatch(command)` 返回新快照、结构化展示事件序列与待执行异步效果；单次动作跨多街结算时一次性算出终态、记录历史与统计、排队存档，再交展示层按前后快照顺序播放。
   - **单一提交权与代次守卫**：本地 `generation` + `gameId / handId / turnId / characterId / requestId`；离开牌桌、重开、导入或切换页面时递增 `generation` 自动作废所有旧任务、旧动画回调与下一手定时器。
   - 严格落实 6 类 AI 决策路径（未启用模型、正常 `final`、`fallback: true` 不二次调用本地 AI、传输失败回退、手动“取消并使用本地 AI”先夺提交权再发取消、过期上报 stale）。
3. **统计口径与 `SaveData v1` 编解码**：
   - 精确迁移 `App.tsx` 与 `localStorage.ts` 的累计统计更新逻辑（开局计模式场数、按 `{gameId}-hand-{handNumber}` 去重、最新 300 手截断且累计统计独立更新、VPIP / PFR / WTSD / W$SD / 盈亏 / 连胜连败 / 起手牌分类 / 锦标赛冠军与最佳名次）。
   - 独立的 `SaveDataV1` DTO：精确兼容 camelCase、`all-in`、字符串点数、毫秒时间戳、`null`/可选字段、旧玩家名与回放文案归一化，拒绝未知版本、非法牌序、越界金额或损坏 JSON。
   - 串行保存队列协调：加载完成前不启动自动保存；保存失败保留最新内存快照并标记重试与导出状态；读档失败禁止静默覆盖为空局。
4. **脱敏存档 Fixtures 与并发竞态测试（`tests/fixtures/saves/`）**：
   - 固化旧版生成的脱敏 v1 样例（空档、缺字段旧档、旧 `localStorage` 档、损坏 JSON、未知版本、短盲、不足额全下、多人边池未结算、摊牌/未摊牌、同手淘汰、已结算待下一手、第 301 手、英文界面、自定义角色），执行完整“旧版写 → Rust 读 → Rust 写 → 校验字段与下一步合法动作”往返测试。
   - 用可控时钟和假 `AiGateway` 强制覆盖“取消先到 / `final` 先到 / 同帧到达 / 取消时正退避 / 回大厅后迟到”，断言单回合行动数最多 +1。

## 2. 禁止越界（Out of Scope）

- `poker-session` 禁止直接依赖 `web-sys`、`rexie`、`axum`、`reqwest` 或 Dioxus 组件；必须能在原生 `cargo test` 与 `wasm32-unknown-unknown` 目标均编译通过。
- 不实现具体 IndexedDB IO（留待 P6）。
- 不实现完整 Dioxus 页面（留待 P5）。

## 3. 旧版只读参考

- [src/App.tsx](../../src/App.tsx)
- [src/pages/GamePage.tsx](../../src/pages/GamePage.tsx)（回合调度、取消与下一手计时逻辑）
- [src/storage/localStorage.ts](../../src/storage/localStorage.ts)
- [src/tests/storage.test.ts](../../src/tests/storage.test.ts)、[src/tests/aiBackend.test.ts](../../src/tests/aiBackend.test.ts)

## 4. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-llm -p poker-server -p poker-mock-provider -p poker-ui --all-targets -- -D warnings
cargo clippy --locked -p poker-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-llm -p poker-server -p poker-mock-provider -p poker-ui
cargo check --locked -p poker-web --target wasm32-unknown-unknown
```

## 5. 项目经理（人工）放行清单

- [ ] 所有 `SaveData v1` 往返样例与统计口径测试全部通过。
- [ ] 6 类 AI 决策与取消竞态测试全部通过，无重复落子或统计重复计数。
- [ ] 平台 Trait 设计清晰，无 `Signal` 跨 `await` 风险。

## 6. 建议提交

- `test(fixtures): add desensitized SaveData v1 legacy round-trip fixtures`
- `feat(session): implement GameSession state machine, single-commit guard, stats, and SaveData v1 codec`
- `test(session): add cancellation race tests and SaveData v1 round-trip verification`

## 7. 验证记录

- 使用旧版 createGame、startNextHand、performAction、createHandRecord 和 addHandToStatistics，从 P1 牌序产生 tests/fixtures/saves。legacy.json 表示早期缺字段存档。301 手边界在测试中展开，避免提交数百份重复数据。
- 通过 49 项原生测试、格式、双目标 Clippy、Web 与 poker-session WASM 检查。会话测试使用显式时间、固定随机源和直接注入 final/取消事件，覆盖相同时间戳的两种到达顺序。网络退避期间取消另由 P3 的 mock_matrix 验证。
