# Phase 7 — 双端发布构建、联调验收、文档更新与旧版清理（Integration, Packaging & Cutover）

- **前置阶段**：P6 已放行
- **目标**：完成 Web 生产构建与 Windows 安装包构建、全覆盖跨端手工与交叉联调验收、回滚演练、中英文文档修订，并在获得项目经理最终签字批准后，干净移除旧版 React/Express/Node 工程，达成 100% 纯 Rust 仓库交付。

## 1. 本阶段交付内容（In Scope）

1. **生产构建与发布脚本**：
   - Web Release 构建（`dx build --release`），由 `apps/server`（Axum）在 `127.0.0.1:3000`（支持 `PORT`、`DEBUG_AI`、`AI_LOG_DIR`、`AI_ALLOW_PRIVATE_ENDPOINTS`）托管前端静态产物与 13 个 `/api/*` 接口。
   - Windows x64 Release 打包（`dx bundle` / 安装包与绿色可执行文件），验证断网加载内嵌静态资源与 WebView2 运行时提示。
   - 固化一键构建与本地启动脚本（替代旧 `start.bat` / `start.sh`）。
2. **新旧交叉集成与回滚演练**：
   - 验证四组组合：① 旧 React + 新 Axum、② 新 Dioxus Web + 旧 Express、③ 新 Dioxus Web + 新 Axum、④ Windows 桌面进程内服务。
   - 演练 Web 故障回切旧静态资源/旧服务进程，确认 IndexedDB 原址存档不损坏；演练 Windows 升级覆盖安装保留 SQLite 存档。
3. **文档与许可对齐**：
   - 修订 `README.md` 与 `README.zh-CN.md`：修正访客 API Key 仅驻留进程内存说明（解决原文档冲突），更新纯 Rust 构建、运行、环境变量、模拟服务（`poker-mock-provider`）、Windows 安装包与数据恢复说明。
   - 核对保留 `LICENSE`（`AGPL-3.0-only`）与 `docs/ART_DIRECTION.md` 版权与美术来源。
4. **最终清理旧工程（需 PM 明确签字后单独提交！）**：
   - 确认所有自动化测试、fixtures 与模拟服务均已脱离 Node.js 后，单独一次 commit 删除旧 `src/`（保留已迁移后的静态 CSS 路径）、`server/`、`package.json`、`package-lock.json`、`index.html`、`vite.config.ts`、`tsconfig*.json`。
   - 更新 `AGENTS.md` 与 `docs/phases/README.md` 标记重构完成。

## 2. 禁止越界（Out of Scope）

- **未经项目经理在本阶段明确书面放行，严禁执行“第 4 项：删除旧版 `src/`、`server/`、`package.json`”**。
- 不在本阶段新增未规划的玩法、主题、移动端打包或云同步功能。

## 3. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --exclude poker-web --all-targets -- -D warnings
cargo test --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-ui -p poker-llm -p poker-server -p poker-mock-provider -p poker-desktop
cargo check --locked -p poker-web --target wasm32-unknown-unknown
cargo check --locked -p poker-desktop
```

## 4. 项目经理（人工）最终放行清单

- [ ] **多浏览器与响应式**：Chromium、Firefox、移动 Safari 实测 `390×844`、`768×1024`、`1366×768`、`1920×1080`；双访客完全隔离；经反向代理验证 SSE 流式及时送达；服务重启后配置清空且历史日志按访客隔离。
- [ ] **干净 Windows 环境**：未安装 Node / Rust / 开发工具的环境下验证安装包、WebView2 提示、125%/150% DPI 缩放、断网开局、重开续玩、导入 Web 存档、覆盖升级与卸载。
- [ ] **性能对比记录**：记录新 Web Release 与原 React+Vite 的首屏体积、冷启动时间与 9 人桌本地 AI 耗时。
- [ ] **回滚演练完成**，中英文 README 与许可证核对无误。
- [ ] **PM 明确批准清理旧 Node/TS 工程**。

## 5. 建议提交

- `build: add Web and Windows release build and packaging scripts`
- `docs: update bilingual READMEs for pure Rust web server and Windows desktop`
- `chore: remove legacy React, Express, and Node.js files after cutover sign-off`
