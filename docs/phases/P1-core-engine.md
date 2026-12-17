# Phase 1 — 规则基线 Fixtures 与纯 Rust 扑克核心引擎（`poker-core`）

- **前置阶段**：P0 已放行
- **目标**：先从旧版 TypeScript 引擎导出覆盖关键边界场景的静态 JSON fixtures 冻结行为基线，再在 `crates/poker-core` 中实现 100% 纯计算、零副作用、强类型、通过差分测试与 `proptest` 属性测试的无限注德州扑克引擎。

## 1. 本阶段交付内容（In Scope）

1. **静态规则 Fixtures（`tests/fixtures/core/`）**：
   - 使用旧版引擎（临时脚本运行在 scratch 目录，不修改 `src/`）生成确定性输入与每步预期快照，至少覆盖：
     - 完整 52 张牌洗牌/发牌与牌型比较（含皇家同花顺、A-5 顺子、踢脚比较、7 选 5 最优解、平局）。
     - 单挑（2 人）庄位小盲规则、多人（6/9 人）轮庄与跳过淘汰席。
     - 短大盲在单挑与多人局的跟注额与最小加注增量。
     - 不足额全下不立即重开已行动者加注权，以及累计加码达到完整加注后重开加注权。
     - 筹码恰好等于跟注额的 `all-in` 语义、无其他人可跟注时禁止加码。
     - 未跟注差额退回、多层边池切分（弃牌者投入计入池额但无领奖权）、平分余筹从庄位下一席顺时针分配。
     - 单桌锦标赛：盲注升级表（含超预设级别）、同手多人淘汰按手前筹码排名、相同筹码并列、玩家淘汰与冠军诞生。
     - 信息可见性：未摊牌获胜不公开对手底牌、摊牌仅亮合格手牌、`HandRecord` 与 `ReplayStep` 快照。
2. **`crates/poker-core` 核心实现**：
   - 领域类型：`Suit`、`Rank`、`Card`、`GameMode`、`GameSpeed`、`Phase`、`ActionType`、`PlayerAction`、`Player`、`SidePot`、`Award`、`HandResult`、`ReplayStep`、`HandRecord`、`TournamentState`、`GameConfig`、`GameState`。
   - 金额安全：统一采用 checked 整数（筹码非负、净收益有符号），严格校验 JS 安全整数范围 `±(2^53 - 1)`，显式区分 `RaiseTo` 目标额与本步增量扣款。
   - 模块拆分：`deck`、`evaluator`、`betting`、`pots`、`tournament`、`flow`、`replay`、`invariants`。
   - 内置阶段守恒断言：结算前 `sum(stacks) + pot == pre_hand_total`；结算后 `sum(stacks) == pre_hand_total` 且 `sum(net_deltas) == 0`（展示用 `pot_total` 不重复计入）；52 张唯一牌与发牌游标一致。
3. **测试矩阵**：
   - 映射原 `deck.test.ts`、`handEvaluator.test.ts`、`betting.test.ts`、`pots.test.ts`、`gameFlow.test.ts`、`tournament.test.ts`、`ruleRegressions.test.ts` 全部用例。
   - Fixtures 差分测试：逐动作比对合法动作集合、行动席、扣款、底池、公共牌、结算与名次。
   - `proptest` 属性测试：随机生成 2～9 人局合法动作序列与极端筹码分布，断言永无负筹码、重复发牌、越权动作、筹码增减或无法终结的卡死状态。

## 2. 禁止越界（Out of Scope）

- `poker-core` 禁止访问系统时间、全局随机源、环境变量、网络、文件或 UI。
- 不实现启发式 AI 或蒙特卡洛胜率（留待 P2）。
- 不实现 LLM、HTTP 路由、UI 界面或存档 IO（留待 P3～P6）。
- 若发现旧版行为与规则预期矛盾，**禁止擅自改弱断言**，必须记录差异交由 PM 裁决。

## 3. 旧版只读参考

- [src/types/poker.ts](../../src/types/poker.ts)
- [src/engine/deck.ts](../../src/engine/deck.ts)、[handEvaluator.ts](../../src/engine/handEvaluator.ts)、[betting.ts](../../src/engine/betting.ts)、[pots.ts](../../src/engine/pots.ts)、[gameFlow.ts](../../src/engine/gameFlow.ts)、[tournament.ts](../../src/engine/tournament.ts)
- [src/tests/ruleRegressions.test.ts](../../src/tests/ruleRegressions.test.ts) 及对应引擎测试文件

## 4. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked -p poker-core -p poker-ui --all-targets -- -D warnings
cargo clippy --locked -p poker-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p poker-core -p poker-ui
cargo check --locked -p poker-web --target wasm32-unknown-unknown
```

## 5. 项目经理（人工）放行清单

- [ ] 所有旧版规则测试均已在 `poker-core` 中找到对应 Rust 测试项（附映射清单）。
- [ ] Fixtures 差分测试与 `proptest` 全部通过；如有旧版规则差异已书面汇报并获 PM 裁决。
- [ ] `poker-core` 保持纯计算，原生测试与 Web（`wasm32-unknown-unknown`）目标均保持可编译。

## 6. 建议提交

- `test(fixtures): freeze legacy poker engine differential fixtures`
- `feat(core): implement pure Rust poker engine, evaluator, pots, and tournament rules`
- `test(core): add rule differential tests and proptest invariants`
