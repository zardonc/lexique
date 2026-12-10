# Google OAuth 配置审查修复

基线：`4955bb7c7fc7fb41f135378a2d7583d4d0257f05`，Windows x64，2026-12-10。
验证对象为本工作区在该提交上的未提交修改，日志保留于本工作区 `target/oauth-*`。

## 规范核对

审查引用的双字段配置、安全边界、失败保留草稿和旧版仅 ID 兼容要求仍有效。
这些问题属于实现缺陷；[操作说明](oauth-settings-2026-12-10.md)和
[架构](../../architecture.md)已补充失败回退、状态分类与内存缓冲区清理边界。

原实现的 token 401 被通用 HTTP 层提前归为 `ReauthorizationNeeded`；审查中
“401 → Offline”的描述不符合当前代码。非 401 的 `invalid_client` 原先才会落到
通用 HTTP 错误。现在两者都按 token 响应中的错误代码归为 `ConfigurationNeeded`，
普通已授权 Drive 请求的 401 仍要求重新登录。

## 修复行为

- 双字段 JSON 必须通过完整校验；仅原始 Client ID 字符串走旧格式兼容。
- 写客户端失败保留旧令牌；后续清除令牌失败时恢复旧客户端，回退失败同时报告原因。
- 保存成功进入未连接态，清除旧账号、错误、数据集列表、创建结果及同步报告。
- 客户端配置动作中断正在等待的授权，避免等待 loopback 超时。
- IPC 和保存复用成对配置校验，HTML 和 Zod 复用格式及长度常量；输入先去首尾空白。
- 客户端配置、排队动作和显式持有的密钥／配置缓冲区在释放时清零。
  `zeroize 1.9.1` 已在依赖树中，本次增加直接引用及 serde 支持，没有升级其他包。

## 验证

| 检查 | 结果与日志 |
| --- | --- |
| 修复前原生回归 | 损坏 JSON、写入失败丢令牌及 token 错误分类断言失败；`target/oauth-credentials-red.log`、`target/oauth-token-red.log` |
| 修复前浏览器回归 | 带首尾空白的输入无法提交；`target/oauth-form-red.log` |
| 同步设置浏览器回归 | 9 项通过；`target/oauth-form-green.log` |
| 浏览器完整回归，`pnpm test:e2e sync- --workers=3` | 705 项通过；`target/oauth-fixes-sync-e2e.log` |
| `pnpm lint` / `pnpm typecheck` / `pnpm build` | 通过；`target/oauth-fixes-{lint,typecheck,frontend-build}.log`；保留既有大 chunk 提示 |
| 原生 release 测试预编译 | 通过；`target/oauth-fixes-native-build.log` |
| 原生同步运行时 | 23 项通过；`target/oauth-fixes-runtime-tests.log`，含保存失败回退、损坏配置、清除旧 UI 状态及授权中断 |
| 原生 Google Drive | 40 项通过、1 项需私有编译期配置的测试跳过；`target/oauth-fixes-google-tests.log`，各组执行使用既有硬 60 秒 runner |
| `pnpm rust:test:build` | 通过；`target/oauth-fixes-rust-precompile.log` |
| `pnpm test:rust` | 未完成：复习测试阶段触发累计硬 60 秒上限，超时前未见失败断言；`target/oauth-fixes-rust-tests.log`。未放宽阈值，超时原因未确定 |
| `cargo fmt --all --check` / `git diff --check` | 通过；格式日志 `target/oauth-fixes-rust-fmt.log` |
| `pnpm test:docs` | 临时索引纳入新增文档后通过，643 篇／4,882 个本地链接；`target/oauth-fixes-docs-complete.log`，真实暂存区未改动 |

原生预编译命令为 `cargo test --locked --release -p lexique-desktop --lib --no-run`，
执行命令为 `node scripts/test-rust.mjs --desktop-lib sync_runtime::` 和
`node scripts/test-rust.mjs --desktop-lib google_drive::`。设置页单独使用
`pnpm test:e2e sync-settings.spec.ts --workers=1`。

未执行真实 Google 登录、Drive 读写、跨电脑同步或 macOS 实机检查；合成凭据和本地
HTTP 夹具不能代替这些验收。此前分发包不包含本轮修复，本轮没有重新制包。
