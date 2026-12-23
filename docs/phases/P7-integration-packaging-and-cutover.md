# Phase 7 — Web 发布构建、联调验收、文档更新与旧版清理（Integration, Release & Cutover）

- **前置阶段**：P6 已放行
- **目标**：完成 Web 生产构建、全覆盖跨浏览器手工与新旧交叉联调验收、回滚演练、中英文文档修订，并在获得项目经理最终签字批准后，干净移除旧版 React/Express/Node 工程，达成 100% 纯 Rust Web 仓库交付。

## 1. 本阶段交付内容（In Scope）

1. **Web 生产构建与发布脚本**：
   - Web Release 构建（`dx build --package poker-web --platform web --release --locked`），由 `apps/server`（Axum）在 `127.0.0.1:3000`（支持 `PORT`、`DEBUG_AI`、`AI_LOG_DIR`、`AI_ALLOW_PRIVATE_ENDPOINTS`）托管前端静态产物与 13 个 `/api/*` 接口。
   - 固化一键构建与本地启动脚本（替代旧 `start.bat` / `start.sh`）。
2. **新旧交叉集成与回滚演练**：
   - 验证三组组合：① 旧 React + 新 Axum、② 新 Dioxus Web + 旧 Express、③ 新 Dioxus Web + 新 Axum。
   - 演练 Web 故障回切旧静态资源/旧服务进程，确认 IndexedDB 原址存档不损坏。
3. **文档与许可对齐**：
   - 修订 `README.md` 与 `README.zh-CN.md`：修正访客 API Key 仅驻留进程内存说明（解决原文档冲突），更新纯 Rust Web 构建、运行、环境变量、模拟服务（`poker-mock-provider`）与数据恢复说明。
   - 核对保留 `LICENSE`（`AGPL-3.0-only`）与 `docs/ART_DIRECTION.md` 版权与美术来源。
4. **最终清理旧工程（需 PM 明确签字后单独提交！）**：
   - 确认所有自动化测试、fixtures 与模拟服务均已脱离 Node.js 后，单独一次 commit 删除旧 `src/`（保留已迁移后的静态 CSS 路径）、`server/`、`package.json`、`package-lock.json`、`index.html`、`vite.config.ts`、`tsconfig*.json`。
   - 更新 `AGENTS.md` 与 `docs/phases/README.md` 标记重构完成。

## 2. 禁止越界（Out of Scope）

- **未经项目经理在本阶段明确书面放行，严禁执行“第 4 项：删除旧版 `src/`、`server/`、`package.json`”**。
- 不在本阶段新增未规划的玩法、主题、桌面/移动端打包或云同步功能。

## 3. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --exclude poker-web --all-targets -- -D warnings
cargo clippy --locked -p poker-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-ui -p poker-llm -p poker-server -p poker-mock-provider
cargo check --locked -p poker-web --target wasm32-unknown-unknown
```

## 4. 项目经理（人工）最终放行清单

- [ ] **多浏览器与响应式**：Chromium、Firefox、移动 Safari 实测 `390×844`、`768×1024`、`1366×768`、`1920×1080` 与 125%/150% 缩放；双访客完全隔离；经反向代理验证 SSE 流式及时送达；服务重启后配置清空且历史日志按访客隔离。
- [ ] **性能对比记录**：记录新 Web Release 与原 React+Vite 的首屏体积、冷启动时间与 9 人桌本地 AI 耗时。
- [ ] **回滚演练完成**，中英文 README 与许可证核对无误。
- [ ] **PM 明确批准清理旧 Node/TS 工程**。

## 5. 建议提交

- `build: add pure Rust Web release build and server launch scripts`
- `docs: update bilingual READMEs for pure Rust Dioxus Web and Axum server`
- `chore: remove legacy React, Express, and Node.js files after cutover sign-off`

## 发布与回滚记录

- 用户明确批准迁移 CSS 并删除旧工程。清理提交为 `89ba26d`，清理前的源代码见 `ffa2fe5`。需要旧版启动脚本时参照 `4500cf1`。
- Linux 上实际运行 `./start.sh`，构建 Dioxus Web 和 Axum Release 包。默认端口 3000 的健康检查、双人开局、刷新续玩及配置读取通过。清理前旧版 114 项测试和 Vite 构建通过。清理后格式、工作区 Clippy、WASM Clippy、WASM check 及 53 项原生测试通过，无跳过。
- 使用临时浏览器数据验证 React + Axum、Dioxus + Express 及 Dioxus + Axum。同源下旧版双人桌翻牌前保存，切换到 Rust 版继续行动并写入，再切回旧版恢复牌桌。反向代理按块转发模拟模型 SSE，取消、日志下载与清空通过。重建服务后访客配置清空，日志仍按访客隔离。
- Chromium 和 Firefox ESR 九人桌测试覆盖 390×844、768×1024、1366×768、1920×1080。Firefox 的 390 宽度使用同源 iframe。两浏览器另测 1.25 和 1.5 设备像素倍率，未发现页面横向溢出。Chromium Web Audio 事件确认振荡器和增益节点创建，静音后未新增节点，快速动画时长 135 ms，减少动效时无飞行项。
- 未实测移动 Safari、Windows 批处理、物理设备音质或浏览器菜单缩放。设备倍率测试仅覆盖像素缩放。

### 性能抽样

同一云机器、Chromium 新上下文、Axum 回环地址，每版交替运行三次取中位数。首屏字节数为开始按钮可见后 300 ms 内采集的导航和资源 encodedBodySize 合计。九人桌采用即时速度、无外部模型，从点击开始到首次可操作或结算，含浏览器交互与回退请求。随机发牌会影响耗时。

| 版本 | 首屏字节 | 开始按钮可见 | 九人桌首次可操作或结算 |
| --- | ---: | ---: | ---: |
| React + Vite | 2,604,687 | 380 ms | 1,073 ms |
| Dioxus Release | 5,196,485 | 437 ms | 633 ms |
