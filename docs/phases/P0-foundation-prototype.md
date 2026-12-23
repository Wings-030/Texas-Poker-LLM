# Phase 0 — Workspace 骨架与 Web 牌桌原型（Foundation & Web Prototype）

- **前置阶段**：无（工具链 `rustc`、`cargo`、`wasm32-unknown-unknown`、`dx` 已就绪）
- **目标**：建立纯 Rust Cargo workspace 与版本锁定，用**固定牌局快照的 RSX** 跑通 **Web（Dioxus WASM）**，实证浏览器内布局坐标测量、RSX/CSS 飞筹码动画、动画取消、中文输入与纯 Rust Web Audio 均可行，规避最大架构风险。

## 1. 本阶段交付内容（In Scope）

1. **Workspace 与构建配置**：
   - 根 `Cargo.toml`（workspace 成员、`[profile.dev]` 设 `debug = "line-tables-only"`、`[profile.dev.package."*"]` 设 `opt-level = 1`）。
   - `rust-toolchain.toml`（锁定当前稳定 Rust 版本、组件 `rustfmt`/`clippy` 与 `wasm32-unknown-unknown` 目标）。
   - 更新 `.gitignore` 忽略 `target/`、Dioxus 临时构建产物与本地测试临时文件，确保不提交构建垃圾。
2. **最小 Crate 与 Web 入口**：
   - `crates/poker-ui`：接收平台 trait（如最小 `SoundSink` / `PlatformServices`），用硬编码固定快照渲染 **2 人 / 9 人可切换牌桌**、复用 `src/styles.css` 与 `public/cards/` 静态牌面、一个最小操作区（触发“加注 + 收池”演示与“立即取消动画”按钮，并附中文输入验证框）。
   - 纯 Rust 坐标缓存与动画原型：通过 Dioxus `onmounted` → `MountedEvent::get_client_rect()` 读取桌面、座位、底池矩形并换算局部坐标；在动画层用 `Signal<Vec<FlyingChip>>` + CSS 自定义属性 / `@keyframes`（仅 `transform` 与 `opacity`）完成加注筹码飞行与中途取消清理。
   - `apps/web`（包名 `poker-web`）：启用 Dioxus `web` 特性；用纯 Rust `web-sys`（`AudioContext` / `OscillatorNode` / `GainNode`）实现原型提示音；正确配置 `public_dir` 加载静态卡面资源。
3. **验证与记录**：
   - 锁定 `Cargo.lock`。
   - 记录 Web 首次冷编译时间、增量编译时间、WASM 体积与 `target/` 占用，供 PM 评估是否需要复估后续排期。

## 2. 禁止越界（Out of Scope）

- 不开发 Windows / 桌面端客户端（不引入 `dioxus/desktop`、`rodio`、`rusqlite` 等桌面依赖）。
- 不实现完整德州扑克规则（留待 P1）。
- 不实现本地 AI、HTTP/Axum 后端或 IndexedDB（留待 P2～P6）。
- 不修改现有 `src/`、`server/` 或 `package.json`。
- 不引入任何手写 `.js`/`.ts` 桥接脚本。

## 3. 旧版只读参考

- [src/styles.css](../../src/styles.css)
- [src/components/PokerTable/PokerTable.tsx](../../src/components/PokerTable/PokerTable.tsx)
- [src/utils/tableAnimations.ts](../../src/utils/tableAnimations.ts)
- [src/utils/sound.ts](../../src/utils/sound.ts)
- [docs/previews/table.jpg](../previews/table.jpg)

## 4. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked -p poker-ui --all-targets -- -D warnings
cargo clippy --locked -p poker-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p poker-ui
cargo check --locked -p poker-web --target wasm32-unknown-unknown
```

## 5. 项目经理（人工）放行清单

- [ ] 浏览器（`dx serve --package poker-web --platform web --locked`）打开 2 人/9 人原型牌桌，墨绿绒面样式与 SVG/PNG 卡面正常显示。
- [ ] 点击“演示加注收池”时筹码起止落点准确（含浏览器 125%/150% 缩放检查），点击“立即取消动画”立刻清空飞行节点并恢复终态。
- [ ] 点击提示音可发声（无报错，不阻塞界面）；输入框支持正常中文输入。
- [ ] 编译速度、WASM 体积与磁盘占用在可接受范围内，PM 同意继续推进 P1。

## 6. 建议提交

- `chore: initialize pure Rust Cargo workspace and toolchain lock`
- `feat(ui): add P0 Web poker table prototype with pure Rust animations and Web Audio`
