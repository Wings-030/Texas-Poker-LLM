# Phase 3 — 纯 Rust 模拟服务、LLM 引擎与 Axum HTTP 服务（`poker-mock-provider`, `poker-llm`, `apps/server`）

- **前置阶段**：P2 已放行
- **目标**：用纯 Rust 完整复刻原 `server/` 的全部功能与安全边界，交付供 **Web Axum 服务** 链接的 `crates/poker-llm`，以及替代 `server/mockProvider.js` 的 `crates/poker-mock-provider`，并通过**旧版 React 前端直连新 Axum 服务**完成 13 个 `/api/*` 接口等价联调。

## 1. 本阶段交付内容（In Scope）

1. **`crates/poker-mock-provider`（纯 Rust Axum 模拟服务）**：
   - 完整复刻 `server/mockProvider.js` 的所有模型名与行为：正常 JSON、Markdown 围栏 JSON、SSE 流式、推理片段（`reasoning_content`）、401/404/429/500、超时、中途断流、缺 `[DONE]`、乱码、非法动作、非法下注金额。
   - 同时支持作为独立 CLI 二进制运行（本地开发调试）和作为库函数绑定随机端口供自动化集成测试使用。
2. **`crates/poker-llm`（原生服务端 LLM 核心库）**：
   - **配置管理**：进程内内存 Map 按 `scope` 隔离（绝不落盘 API Key）；参数范围裁剪、保留未替换密钥与 `[REDACTED]` 自定义字段、脱敏预览 `apiKeyPreview`。
   - **防 SSRF 传输层**：Reqwest + Rustls，默认仅允许公网单播 IP（IPv4 拒绝私网/回环/链路本地/CGNAT/保留段；IPv6 仅 `2000::/3` 全局单播）；解析目标域名**全部** IP，任一不合法即返回 400 `BLOCKED_API_ADDRESS`；通过 `resolve_to_addrs` / 受控解析器直连已验证 IP 并保留原域名 TLS 校验；显式禁用默认环境代理绕过；拒绝 3xx 重定向返回 400 `INVALID_BASE_URL`；仅在受控本地测试环境变量 `AI_ALLOW_PRIVATE_ENDPOINTS=true` 下允许私网端点。
   - **提示词与响应解析**：严格对齐 `promptBuilder.js` 与 `responseParser.js`（围栏提取、动作校验、金额取整/上下限修复、非下注金额归零、`safeFallback` 优先级 `check → call → fold → 首个合法项`）。
   - **流式协议与双层重试**：OpenAI Chat Completions 兼容；`bufio`/流字节解析处理分片 UTF-8、CRLF、增量与累积模式、reasoning、usage；严格区分内层网络重试（`429/500/502/503/504`/网络/断流）与外层解析/非法动作纠错重试，保留原超时 `120000 ms`、默认 `maxRetries = 2`、`retryDelayMs = 1500 * attempt`；取消信号穿透请求流与退避睡眠。
   - **并发协调器**：原子登记/释放 `(scope, gameId, characterId)` 与 `(scope, requestId)`，所有返回/错误/panic/取消路径必释放（RAII Drop Guard），冲突返回 409 `CONCURRENT_REQUEST`。
   - **日志系统**：按 `logs/visitors/<scope>/YYYY-MM-DD/` 输出分段文本日志，递归脱敏 13 个敏感键与 Header 正则擦除，8000 字符截断，路径穿越防护，`logRetentionDays` 过期清理与 `{"confirm":"CLEAR"}` 二次确认。
3. **`apps/server`（包名 `poker-server`，Axum）**：
   - 完整实现 13 个 `/api/*` 路由、2 MiB JSON 请求体限制、`X-Request-ID`、`Cache-Control: no-store`（SSE 加 `no-transform`）。
   - 访客隔离中间件：除 `/api/health` 外强制校验 64 位小写 hex `X-Poker-Client-Token`，SHA-256 派生 `scope`，禁止记录原令牌。
   - SSE 决策流写出（`status` / `final` / `error`）及客户端断开联动处理。
   - 静态资源托管与 SPA 回退（`/api/*` 优先级高于 SPA 回退）。
4. **测试矩阵**：
   - 映射全部 8 个原后端测试文件：`apiClient.test.js`、`configLogger.test.js`、`promptBuilder.test.js`、`providerDns.test.js`、`requestCoordinator.test.js`、`responseParser.test.js`、`transportRegressions.test.js`、`visitorIsolation.test.js`。
   - 全部使用 `poker-mock-provider` 与虚构令牌，**零真实外部 API 调用**。

## 2. 禁止越界（Out of Scope）

- 不修改 `poker-core`、`poker-ai` 或旧版 `src/`、`server/`。
- 不实现 Dioxus 前端界面或 IndexedDB（留待 P4～P6）。

## 3. 旧版只读参考

- [server/server.js](../../server/server.js) 及 [server/](../../server/) 下全部模块与 [server/tests/](../../server/tests/)

## 4. 自动化验收门禁

```sh
cargo fmt --all -- --check
cargo clippy --locked -p poker-core -p poker-ai -p poker-protocol -p poker-llm -p poker-server -p poker-mock-provider -p poker-ui --all-targets -- -D warnings
cargo clippy --locked -p poker-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p poker-core -p poker-ai -p poker-protocol -p poker-llm -p poker-server -p poker-mock-provider -p poker-ui
cargo check --locked -p poker-web --target wasm32-unknown-unknown
```

## 5. 项目经理（人工）放行清单

- [ ] 启动 `poker-mock-provider` + `poker-server`（配合 `AI_ALLOW_PRIVATE_ENDPOINTS=true`），用**现有 React 前端（`dist/`）**直连新 Axum 服务完成：配置保存、获取模型、测试连接、流式/非流决策、手动取消、查看/下载/清空日志。
- [ ] 用两个独立浏览器窗口/隐身窗口验证双访客配置、日志与取消完全隔离。
- [ ] 检查生成的日志文件确认无原始 `X-Poker-Client-Token` 与完整 API Key 泄露。

## 6. 建议提交

- `feat(mock-provider): implement pure Rust mock LLM provider for contract testing`
- `feat(llm): implement config store, SSRF-safe transport, coordinator, parser, and sanitized logger`
- `feat(server): implement Axum HTTP/SSE server covering all 13 /api/* endpoints`
- `test(server): add visitor isolation, SSRF, retry, and streaming contract tests`

## 7. 本地验证记录

- 纯 Rust 测试对应关系：apiClient、providerDns、transportRegressions 由 provider 模块覆盖，responseParser、requestCoordinator、configLogger 由 poker-llm 测试与 HTTP 契约测试覆盖，promptBuilder 和 visitorIsolation 由 apps/server/tests/http.rs 覆盖。
- 使用原 React dist、Axum 和本机 mock，在两个独立无头 Chromium 上下文中操作设置面板保存配置、列出模型、测试连接。通过浏览器同源请求提交旧版 buildPokerAIRequest 生成的请求，验证普通和 SSE 决策、跨访客取消拒绝、主动取消与日志隔离。日志下载、正文脱敏、二次确认由 HTTP 测试检查。未人工逐项点击游戏内操作。
- 初次集成测试发现嵌套路由已移除 /api 前缀，健康检查被要求携带访客凭据。修正路径后全部 44 项测试、Clippy、格式与 Web 编译通过。
