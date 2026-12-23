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
## 7. P1 自动化验收记录

旧版基线取自 `f92fa23` 的 TypeScript 引擎，在 Node 24 中直接调用旧版函数。基线提交 `c9d62e3`，核心实现 `f3b15fa`，测试与显式动作输入 `330d567`。本轮样本未发现规则差异。

- [静态样本](../../tests/fixtures/core/) 中的 `rules.json` 覆盖标准牌序、固定随机值 0.5 的 Fisher-Yates、19 组牌型、6 组分池和第 0～13 级盲注。其余 16 个文件共 97 次行动。每手输入包括手前筹码、上手按钮、完整牌序和动作三元组（玩家 ID、动作类型、下注或加注目标额）。时间固定为 1700000000000 毫秒，起始盲注 50/100，锦标赛样本每手升一级。
- [差分测试](../../crates/poker-core/tests/legacy.rs) 核对每手初始状态和每次行动后的状态，覆盖合法动作、实际扣款、行动席、投入额、牌序游标、公共牌、底池和锦标赛名次。终局按完整 JSON 比对 HandRecord，包含 ReplayStep、亮牌、最佳五张、分池份额和净收益。测试内部快照含底牌，仅供核对发牌顺序。对外历史由独立字段白名单生成。
- [回归与属性测试](../../crates/poker-core/tests/properties.rs) 每轮生成 1,024 个 2～9 人牌局，包含短筹码和接近安全整数上限的筹码分布。逐步验证行动权、发牌、筹码守恒、亮牌范围与终局。另测越界金额、错误行动和多手轮庄。
- 第 4 节全部通过，另通过 `cargo check --locked -p poker-core --target wasm32-unknown-unknown`。原生测试共 31 项，其中核心 26 项、UI 5 项。P1 不包含 UI 接线。

### 旧版用例映射

| 旧版测试文件 | 规则场景 | Rust 测试名 |
| --- | --- | --- |
| deck.test.ts | 52 张唯一牌、洗牌、连续发牌、牌堆不足 | deck_and_draw |
| handEvaluator.test.ts | 十类牌型、小顺、禁止跨 A、七选五、两对及踢脚、公共牌平手 | categories_and_kickers |
| betting.test.ts | 面对下注、自由弃牌、加注上下限、跟注扣款、短码全下、弃牌即结算 | bounds_and_turns、hidden、short_call |
| pots.test.ts | 单池、边池、弃牌贡献、均分、余筹、分池不同赢家 | pot_layers_and_remainders |
| gameFlow.test.ts | 按传入名单排座、拒绝重复 ID | selected_seats |
| tournament.test.ts | 五手升级、盲注扩展、淘汰与冠军、跳过空席 | level_and_rotation、blind_levels、rank0～2、six、nine |
| ruleRegressions.test.ts | 不足额全下关闭加注、未行动者与累计重开、关闭后全下跟注 | closed、reopen、short_call |
| ruleRegressions.test.ts | 小盲已覆盖短大盲、单挑实际跟注、多人名义盲注 | covered、short_bb、multi |
| ruleRegressions.test.ts | 摊牌退款且未赢池、弃牌退款、全下跟注与加注对 PFR 的影响 | refund、fold、exact、increase、all_in_pfr |
| ruleRegressions.test.ts | 同手淘汰三种手前筹码排列、并列、剩两人时排序与人类出局 | rank0、rank1、rank2、simultaneous_exits |

PFR 与摊牌胜场在此阶段核对单手记录中的行动、下注变化和赢家。跨手累计统计归 P4。允许的最小加注目标超过 JS 安全整数时，核心返回空目标并禁用普通加注。
