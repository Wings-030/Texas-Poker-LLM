# Phase 2 — 本地 AI、胜率模拟与前后端协议契约（`poker-ai` & `poker-protocol`）

- **前置阶段**：P1 已放行
- **目标**：实现本地启发式 AI 与蒙特卡洛胜率分析（`crates/poker-ai`），并建立前后端共享的协议契约、角色定义加载与信息防泄露模型视角（`crates/poker-protocol`）。

## 1. 本阶段交付内容（In Scope）

1. **`crates/poker-ai`（仅依赖 `poker-core`）**：
   - 迁移 `odds.ts`：蒙特卡洛权益计算（平局权益 `1 / 并列人数`）、听牌/牌力分析、新手提示（`70` 次模拟）。严格仅使用本方底牌与公共牌抽样，禁止读取对手隐藏牌或剩余牌堆。
   - 迁移 `ai.ts`：三档难度启发式策略，保留 `30 / 65 / 110` 次模拟口径；支持注入确定性 RNG 与采样牌序，便于测试复现。
   - 性能基准测试：在 Release 构建下分别测量 2 / 6 / 9 人局翻牌前与河牌耗时（为后续 WASM 帧预算留基线数据）。
2. **`crates/poker-protocol`（前后端跨进程 DTO 唯一来源）**：
   - 通过 `include_str!("../../../shared/ai-characters.json")` 加载并校验 8 名预设 AI 角色定义，作为角色 ID、默认性格与打法单一来源。
   - 配置与公开视图 DTO：`BackendConfigInput`、`PublicConfig`（含 `apiKeyConfigured`、`apiKeyPreview`，绝不包含完整 `apiKey`）。
   - 模型请求/响应/流式事件/结构化错误 DTO：`PokerAiRequest`、`DecisionResponse`、`AiStatusEvent`、`BackendError`、`LogSummary`、`ChatRequest`、`ChatResponse`、`HealthResponse`。
   - 迁移 `pokerAiState.ts` 白名单投影：`build_poker_ai_request(...)` 仅输出当前角色底牌、公开桌面、合法动作、筹码与近期对话，生成 `handId = {gameId}-hand-{handNumber}` 与 `turnId = {handId}-{phase}-{actions_len}-{characterId}`。
3. **测试矩阵**：
   - 映射 `pokerAiState.test.ts`、`aiCharacterSettings.test.ts`、`cardAssets.test.ts` 对应逻辑。
   - 固定抽样对照测试：比对旧版与 Rust `poker-ai` 的权益与决策输出。
   - 防泄露断言测试：遍历序列化后的 `PokerAiRequest` JSON，断言不包含其他未亮牌玩家的底牌或剩余牌堆任何信息；校验 `PublicConfig` 永不序列化完整密钥。

## 2. 禁止越界（Out of Scope）

- 不提升蒙特卡洛模拟次数或擅自改动 AI 难度曲线（保持与原版一致，优化留待后续单独评估）。
- 不实现 HTTP 请求、SSE 解析、Axum 路由或日志落盘（留待 P3）。
- 不把 `tokio`、`reqwest`、`axum` 等原生服务端依赖引入 `poker-ai` 或 `poker-protocol`（两者必须天然兼容 `wasm32-unknown-unknown`）。

## 3. 旧版只读参考

- [shared/ai-characters.json](../../shared/ai-characters.json)
- [src/engine/odds.ts](../../src/engine/odds.ts)、[src/engine/ai.ts](../../src/engine/ai.ts)
- [src/api/pokerAiState.ts](../../src/api/pokerAiState.ts)、[src/api/aiBackend.ts](../../src/api/aiBackend.ts)
- [src/data/aiPlayers.ts](../../src/data/aiPlayers.ts)、[src/data/aiCharacterSettings.ts](../../src/data/aiCharacterSettings.ts)

## 4. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked -p poker-core -p poker-ai -p poker-protocol -p poker-ui --all-targets -- -D warnings
cargo clippy --locked -p poker-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p poker-core -p poker-ai -p poker-protocol -p poker-ui
cargo check --locked -p poker-web --target wasm32-unknown-unknown
```

## 5. 项目经理（人工）放行清单

- [ ] `poker-ai` 固定抽样对照通过，且包含 2/6/9 人局耗时测量记录。
- [ ] `poker-protocol` 防底牌泄露测试、角色加载测试及 JSON 字段名（camelCase）契约核对全部通过。
- [ ] `poker-ai` 与 `poker-protocol` 无原生依赖污染，WASM 编译通过。

## 6. 建议提交

- `feat(ai): implement local heuristic AI and Monte Carlo odds in poker-ai`
- `feat(protocol): define shared DTOs, character registry, and allowlist AI state projection`

## 7. 验证记录

- 用 Node 24 调用旧版 odds.ts 和 ai.ts，以 123 为种子，按 `x = (1664525*x + 1013904223) mod 2^32` 生成采样，单挑按钮位 3S 5S 三档权益分别为 9.5/30、22.5/65、40/110，均跟注。AS AH 困难档为 96/110，加注至 200。对应 Rust 用例为 legacy_heads_up 和 legacy_raise_target。
- `cargo run --release --locked -p poker-ai --example measure` 在当前 Linux x86_64 云环境中每组执行 50 次，每次 110 轮。下表为单次均值，单位 ms。实际浏览器帧耗时仍需在 WASM 端测量。

| 人数 | 翻牌前 | 河牌 |
|---|---:|---:|
| 2 | 0.477 | 0.322 |
| 6 | 0.699 | 1.181 |
| 9 | 1.477 | 1.232 |

- pokerAiState 与 aiCharacterSettings 分别对应 poker-protocol 的 acting_seat_only 和 registry_and_overrides。secret_free_config 检查密钥预览与嵌套字段脱敏。cardAssets 对应 poker-ui 的 unique_artwork。
