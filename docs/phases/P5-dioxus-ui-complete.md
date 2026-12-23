# Phase 5 — 完整 Dioxus 界面与中英双语（`poker-ui`）

- **前置阶段**：P3 与 P4 均已放行
- **目标**：在 `crates/poker-ui` 中完整迁移全部页面、组件、设置弹窗与中英双语系统，复用现有 `src/styles.css` 与 `public/` 美术资源，通过 `poker-session` 驱动完整游戏流程（本阶段动画与存储可先接内存/无动画桩实现，完整演出与真实存储留待 P6）。

## 1. 本阶段交付内容（In Scope）

1. **双语国际化（`poker-ui::i18n`）**：
   - 完整迁移 `src/i18n.tsx` 的中英文词典与历史牌谱动态文本翻译，映射 `src/tests/i18n.test.ts`。
   - 同步 `<html lang>` 与页面标题更新。
2. **应用外壳、导航与错误边界**：
   - 顶栏导航（主页 / 牌桌 / 统计 / 历史复盘 / 中英切换 / 偏好设置）、加载中与读档失败恢复界面、保存失败持久告警条（重试保存 + 导出 JSON）、Toast 提示。
   - 细分 `Signal` 管理牌桌视图、设置状态、独立流式思考文本区域与弹窗开关（流式输出刷新不得触发整桌重新渲染）；严禁跨 `await` 持有 `Signal` 借用。
3. **全部页面与组件迁移**：
   - **大厅（`HomePage`）**：模式选择（快速游戏 / 单桌锦标赛）、1～8 位对手选择、初始筹码/盲注/难度/速度草稿校验、“继续游戏”入口、复用 `public/art/` 主视觉。
   - **完整牌桌（`GamePage`、`PokerTable`、`PlayerSeat`、`PlayerAvatar`、`CardView`、`CardArtwork`、`PotDisplay`、`ActionPanel`、`BeginnerHelp`）**：
     - 座位以稳定玩家 ID 为 key；经典与简约卡面、卡背与资源缺失兜底、8 枚角色头像。
     - 合法动作按钮、加注输入框与滑块（严格 `RaiseTo` 语义）、快捷下注比例、AI 思考气泡与桌边发言、“取消并使用本地 AI”按钮、自动下一手、新手胜率与起手牌提示。
   - **偏好设置弹窗（`SettingsModal` 4 个面板）**：
     - 常规设置、AI API 设置（先保存表单再拉模型列表/测连、遮罩字段回填）、角色 AI 设置、默认提示词编辑、AI 请求日志面板（查看、下载、`CLEAR` 二次确认清空）。
   - **统计与历史复盘（`StatisticsPage`、`StatsPanel`、`ReplayPage`、`ReplayViewer`）**：
     - 展示累计统计与起手牌表现、导入/导出/清空入口；按 `ReplayStep` 逐步/首尾步回放，未摊牌底牌严格隐藏。
4. **测试**：
   - 映射 `i18n.test.ts`、`settingsModal.test.ts`、`cardAssets.test.ts` 等界面相关逻辑测试。

## 2. 禁止越界（Out of Scope）

- `poker-ui` 禁止直接依赖 `apps/web`、`apps/server` 或 `web-sys`（全部通过 `poker-session` 平台 trait 交互）。
- 本阶段不强求落地复杂的多边池飞行动画、6 种真实 Web Audio 音效或 IndexedDB（留待 P6 专项打磨）。
- 不做视觉改版或额外主题，严格还原 [docs/ART_DIRECTION.md](../ART_DIRECTION.md) 与基准截图。

## 3. 旧版只读参考

- [src/App.tsx](../../src/App.tsx)、[src/i18n.tsx](../../src/i18n.tsx)、[src/styles.css](../../src/styles.css)
- [src/pages/](../../src/pages/) 与 [src/components/](../../src/components/) 全部文件
- [docs/ART_DIRECTION.md](../ART_DIRECTION.md)、[docs/previews/lobby.jpg](../previews/lobby.jpg)、[docs/previews/table.jpg](../previews/table.jpg)

## 4. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-llm -p poker-server -p poker-mock-provider -p poker-ui --all-targets -- -D warnings
cargo clippy --locked -p poker-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p poker-core -p poker-ai -p poker-protocol -p poker-session -p poker-ui -p poker-llm -p poker-server -p poker-mock-provider
cargo check --locked -p poker-web --target wasm32-unknown-unknown
```

## 5. 项目经理（人工）放行清单

- [ ] 对照 [lobby.jpg](../previews/lobby.jpg) 与 [table.jpg](../previews/table.jpg)，检查大厅、2 人桌、9 人桌、统计、回放、偏好设置 4 个标签页的视觉与布局还原度。
- [ ] 中英文切换正常，长文本无明显错位或溢出。
- [ ] 可在浏览器（Dioxus Web）完整打完一场快速游戏与一场单桌锦标赛（本地 AI）；点击加注滑块、新手提示、回放首尾步均正常。

## 6. 建议提交

- `feat(ui): implement bilingual i18n and application shell with navigation`
- `feat(ui): implement HomePage, GamePage, PokerTable, ActionPanel, and card/seat components`
- `feat(ui): implement SettingsModal panels, StatisticsPage, and ReplayPage`

## 验证记录

51 项原生测试、双目标 Clippy、格式和 WASM 构建通过。无头 Chromium 本地 AI 验证覆盖快速游戏和锦标赛双人局至结束、英文切换、五个设置页签、统计与回放首尾步。九人桌视口宽度 1440、768、390、320 px 均无座位相交或页面横向溢出。浏览器实测发现的筹码插值显示问题已修正。P5 使用内存平台适配器，真实网关和持久化由 P6 接入。
