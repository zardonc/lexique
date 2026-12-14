# 免凭据微软与 Google 翻译服务分片实施计划

日期：2026-12-13。对应规格见[免凭据微软与 Google 翻译服务规格](keyless-translation-providers-spec.md)与父规格票 [#255](https://github.com/zardonc/lexique/issues/255)，领域词汇与架构权衡分别见[词汇表](../GLOSSARY.md)及 [ADR 0014](adr/0014-keyless-public-web-translation-providers.md)。

本计划将功能拆分为四张端到端垂直切片子票（[#256](https://github.com/zardonc/lexique/issues/256)–[#259](https://github.com/zardonc/lexique/issues/259)，均挂在 [#255](https://github.com/zardonc/lexique/issues/255) 下并配置原生 `blocked-by` 依赖），每张子票均可独立编译、测试与验收。

## 工单与依赖图

```mermaid
flowchart LR
  T1["#256 切片1：免凭据基础能力与 Google 翻译端到端接入"] --> T2["#257 切片2：微软翻译（Edge 匿名 JSON 接口）端到端接入"]
  T2 --> T3["#258 切片3：翻译页五项快捷服务商切换器与状态联动"]
  T3 --> T4["#259 切片4：Windows 原生实机验收、系统代理核验与文档回填"]
```

| 切片 | GitHub 工单 | 状态／标签 | Blocked by |
| --- | --- | --- | --- |
| 父规格 | [#255](https://github.com/zardonc/lexique/issues/255) | open / `ready-for-agent` | 无 |
| 切片 1 | [#256](https://github.com/zardonc/lexique/issues/256) | open / `ready-for-agent` | 无（可立即启动） |
| 切片 2 | [#257](https://github.com/zardonc/lexique/issues/257) | open / `ready-for-agent` | `#256` |
| 切片 3 | [#258](https://github.com/zardonc/lexique/issues/258) | open / `ready-for-agent` | `#257` |
| 切片 4 | [#259](https://github.com/zardonc/lexique/issues/259) | open / `ready-for-agent` | `#258` |

## 模块放置与边界约束

| 位置 | 职责 | 边界约束 |
| --- | --- | --- |
| `crates/storage` | 扩展 `TranslationProvider` 枚举支持 `microsoft` 与 `google`；保持默认 `disabled`、损坏报错与 `preserve_translation_preferences` | 不新增顶层 JSON 字段，不提升 SQLite schema 版本，不进入学习快照与云端同步 |
| `apps/desktop/src-tauri` | 启用 `reqwest` `system-proxy`（更新 `Cargo.lock`）；实现共享免凭据段落／句子分片、`auto → fr` 首片锁定与 `delta` 推送；接入 Google 适配器与 Edge JSON 适配器（拒绝重定向，无需网页会话）；扩展 `translation_settings`／`translation_execute`／`translation_test_connection` 与本地回环测试端点 | 仅内置固定官方 HTTPS 域名；零凭据槽访问；零 CAPTCHA 绕过；无需令牌、Cookie 或登录 |
| `apps/desktop/src` | 扩展 Zod 偏好 schema 与 `service_blocked_or_unavailable` 三语错误映射；设置页接入两项免凭据选项、只读说明区块与独立「测试连接」；翻译页接入五项快捷切换器与状态联动 | 遵循 [UI 重构规格](ui-rebuild-spec.md) 与三语／三主题／窄宽视口约束；零静默回退；浏览器保持桌面专用预览提示 |

## 垂直切片说明

### 切片 1：免凭据翻译基础能力与 Google 翻译端到端接入（[#256](https://github.com/zardonc/lexique/issues/256)）

为桌面端 `reqwest` 开启 `system-proxy` 并更新锁文件；在存储、IPC 与前端错误映射接入 `google` 与 `service_blocked_or_unavailable`；构建共享的免凭据段落／句子顺序分片、首片锁定与 `auto → fr` 重译、`delta` 增量推送、半截保留与超时取消骨架；完成 Google 翻译适配器（POST `translate.googleapis.com/translate_a/single`，拒绝重定向）及设置页／翻译页接入，并通过 Rust 与 Playwright 回归测试。

### 切片 2：微软翻译（Edge 匿名 JSON 接口）端到端接入（[#257](https://github.com/zardonc/lexique/issues/257)）

扩展存储与前后端契约支持 `microsoft`；复用切片 1 的共享分片、`delta` 与错误分类骨架，实现 Edge 匿名翻译适配器（固定 `edge.microsoft.com/translate/translatetext` POST JSON 字符串数组、通过查询参数传递语言、自动检测省略 `from`、应用策略每片最多 1,000 字、拒绝重定向且无需 Cookie 或令牌）；接入设置页微软只读区块与测试连接，并通过 Rust 与 Playwright 回归测试。

### 切片 3：翻译页五项快捷服务商切换器与状态联动（[#258](https://github.com/zardonc/lexique/issues/258)）

在翻译页服务栏接入包含全部五项服务状态的快捷切换下拉框，实现选择即持久化并取消在途请求；免凭据服务切入即可翻译，未配置凭据服务保持选中并在旁展示缺失提示与「前往设置」按钮、绝不静默回退；补齐三语、三主题与 `360px`／`1366px` 视口的 Playwright 端到端布局回归。

### 切片 4：Windows 原生实机验收、系统代理核验与文档回填（[#259](https://github.com/zardonc/lexique/issues/259)）

在 Windows 桌面原生 WebView2 环境完成回环端到端翻译、快捷切换、测试连接、重启持久化、备份／快照隔离与旧版降级边界验证；单独执行并记录实网与系统代理连通性烟测；回填 `docs/architecture.md`、`docs/product.md`、`docs/roadmap.md` 与 `docs/verification.md` 并通过 `pnpm test:docs`。

## 风险控制与实施前核查清单

- **Cargo 锁文件一致性**：在切片 1 修改 `reqwest` 的 `system-proxy` 特性时，务必同步更新 `Cargo.lock` 并保证 `--locked` 构建与测试通过。
- **Edge 请求边界**：固定官方 HTTPS 主机，JSON 正文只包含原文，查询参数包含语言与 `isEnterpriseClient=false`；不发送 Cookie、登录令牌或密钥，拒绝所有重定向，不跨接口静默回退。
- **错误文案与提示边界**：确认 `service_blocked_or_unavailable` 覆盖 401/403 与 CAPTCHA HTML 响应，不向免凭据服务输出“请检查 API 密钥”的误导提示。
- **实网与回环证据分离**：自动化 CI 与常规回归全部依赖本地回环模拟服务保持确定性；真实网络与操作系统代理连通性作为独立烟测结果单独记录。
