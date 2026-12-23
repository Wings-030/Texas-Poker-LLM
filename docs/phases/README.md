# Rust + Dioxus Web 重构阶段计划（Phase Roadmap）

本目录将 [RUST_DIOXUS_REFACTOR.md](../RUST_DIOXUS_REFACTOR.md) 拆分为 **8 个高内聚、可独立验收、严格按依赖排序的实施阶段（P0 ～ P7）**，聚焦 **100% 纯 Rust Web 端（Dioxus Web WASM + Axum HTTP/SSE 后端）**（不含桌面端）。

> **阶段开发铁律**：每次只推进一个 Phase；开始前必读对应 `P*.md` 的范围与禁止越界项；本阶段自动化门禁全部通过并经项目经理（用户）确认放行后，方可进入下一阶段并更新下表状态。

## 阶段总览与进度表

| Phase | 规格文档 | 核心交付 | 主要产物 | 状态 | 完成提交 |
| :---: | --- | --- | --- | :---: | --- |
| **P0** | [P0-foundation-prototype.md](P0-foundation-prototype.md) | Workspace 骨架、工具链锁定、Web 最小牌桌原型 | `Cargo.toml`、`apps/web`、`poker-ui`（原型） | `DONE` | `a6af97f` |
| **P1** | [P1-core-engine.md](P1-core-engine.md) | 旧版规则 fixtures 冻结 + 纯 Rust 扑克核心引擎 | `tests/fixtures/core/`、`crates/poker-core` | `DONE` | `330d567` |
| **P2** | [P2-local-ai-and-protocol.md](P2-local-ai-and-protocol.md) | 本地启发式 AI、蒙特卡洛胜率、前后端 DTO 与白名单视角 | `crates/poker-ai`、`crates/poker-protocol` | `DONE` | `df90baa` |
| **P3** | [P3-llm-and-http-server.md](P3-llm-and-http-server.md) | 纯 Rust 模拟服务、LLM 引擎、防 SSRF 传输与 Axum 13 接口 | `crates/poker-mock-provider`、`crates/poker-llm`、`apps/server` | `DONE` | `8ac8192` |
| **P4** | [P4-session-and-save-v1.md](P4-session-and-save-v1.md) | 会话调度状态机、单一提交权、统计与 `SaveData v1` 编解码 | `crates/poker-session`、`tests/fixtures/saves/` | `DONE` | `eb18ed0` |
| **P5** | [P5-dioxus-ui-complete.md](P5-dioxus-ui-complete.md) | 完整 Dioxus Web 界面（大厅/牌桌/设置/统计/回放）与双语 | `crates/poker-ui`（完整版） | `DONE` | `1ff086d` |
| **P6** | [P6-animations-audio-and-storage.md](P6-animations-audio-and-storage.md) | 完整 RSX 动画、6 种纯 Rust Web Audio、IndexedDB 与 Fetch/SSE 网关 | `apps/web`、`poker-ui`（完整演出） | `DONE` | `ded5c23` |
| **P7** | [P7-integration-packaging-and-cutover.md](P7-integration-packaging-and-cutover.md) | Web 发布构建、新旧交叉联调、回滚演练、文档修订与旧版清理 | Release 产物、文档更新、纯 Rust 仓库收官 | `DONE` | `89ba26d` |

## 依赖拓扑

```text
P0 (Web 原型与编译基线)
 └─▶ P1 (poker-core 规则引擎)
      └─▶ P2 (poker-ai + poker-protocol)
           ├─▶ P3 (poker-mock-provider + poker-llm + apps/server)  [可与 P4 部分并行]
           └─▶ P4 (poker-session + SaveData v1 + 平台 Trait)
                └─▶ P5 (poker-ui 完整界面 + i18n)
                     └─▶ P6 (完整动画 + Web Audio + IndexedDB + Fetch/SSE 网关)
                          └─▶ P7 (Web 发布构建 + 联调回滚 + 验收 + 清理旧工程)
```

## 阶段放行标准（通用）

每个 Phase 完成前必须同时满足：
1. **自动化门禁全绿**：格式化（`cargo fmt --check`）、零警告 Lint（`cargo clippy -- -D warnings`，含 `poker-web` `wasm32-unknown-unknown`）、单元测试/契约测试通过，且 Web（`wasm32-unknown-unknown`）目标可编译。
2. **不越界**：未提前引入后续阶段的未验证代码，未引入桌面端依赖，未擅自修改旧版 `src/` 或 `server/`。
3. **诚实汇报**：区分“已自动化验证”与“需项目经理实机确认”项，更新本表状态后按 Conventional Commits 提交。
