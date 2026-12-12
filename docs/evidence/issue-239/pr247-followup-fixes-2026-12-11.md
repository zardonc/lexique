# PR #247 凭据与首次连接修复验证

Windows x64，2026-12-11。基线：`f1c0411fd5585f4a796f18f35be01f5eb4f37cfd`。
本次提交代码的证据保留于当前工作区 `target/pr247-followup-fixes/`；
原生便携目录和新 ZIP 保留于 `target/review-fixes/pr247-*`。

## 修复行为

- Windows DPAPI 明文直接移交 UTF-8 解码；失败时清零错误字节，不复制未保护的明文。
- 账号或目录仍绑定时，授权失效也须确认凭据切换。主登录、高级保存和恢复默认共用判断；取消保留绑定，沿用已保存凭据重新登录不重置连接。
- 首次授权且没有旧账号／目录绑定时，本地有数据也可自动创建零发现数据集并发布初始检查点。丢失旧绑定的恢复仍要求显式选择。
- 无远端数据集的普通连接预览默认选择新建数据集；修复流程仍须显式选择。
- 冻结批次的 Drive 文件编号及清单读取由 storage 维护；worker 协调句柄合并传入；协议、Drive 和安装标记复用纯 ID 校验入口。

没有新增依赖、schema 或云端协议版本。快照 v6 与双字段自定义凭据保留
[已确认的范围修订](../../google-drive-sync-v1-plan.md#已确认的范围修订)。
schema 22–24、快照 v6 和 `google_drive_client` 的回退要求见[架构](../../architecture.md)。

## 代码验证

| 命令／边界 | 结果 |
| --- | --- |
| 聚焦浏览器回归 | 修复前四项失败；修复后设置与恢复 42 项通过 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过 |
| `pnpm test:e2e -- sync- --workers=3 --reporter=list` | 实际匹配完整套件，731 项通过，11.2 分钟 |
| `cargo fmt --all --check`、CI 范围严格后端 Clippy、`cargo check --locked --workspace` | 通过；桌面既有警告保持可见 |
| `pnpm rust:test:build` 后执行 `pnpm test:rust` | 独立预编译通过；单独执行 391 项通过，保持硬 60 秒总执行上限和独立 `preflight_24` 竞争运行 |
| `pnpm test:desktop:lib` | 280 项通过，4 项按既有规则忽略；各执行分组保持硬 60 秒上限 |
| `pnpm desktop:build --no-bundle` | 新 Windows x64 release 构建通过 |
| `native-sync-ui-check.mjs` | 真实原生 IPC／SQLite、凭据加密、三主题、正常重启、过期会话恢复默认的确认及取消保留绑定通过；清理后 host／worker／helper 为零 |
| `pnpm test:docs`、`git diff --cached --check` | 646 份文档、4,892 个本地链接及差异检查通过 |

后端首次执行与完整浏览器套件并行时触及 60 秒硬超时；随后单独执行通过。
超时日志与成功日志均保留，未提高计时阈值。

## 外部真实配置场景

使用用户提供的外部 Desktop OAuth 文件，客户端值和令牌只在内存及原生加密槽中使用。
新包没有注入编译期默认凭据。

| 场景 | 结果 |
| --- | --- |
| 运行时外部注入 | 原生正确报告可用默认配置及 `external` 模式 |
| 未注入且未保存，输入空白 | 原生报告缺配置；显示缺 Client ID，未修改客户端模式 |
| 只填 Client ID／只填 Secret | 分别提示缺 Secret／缺 Client ID，未保存或静默回退 |
| 格式错误 ID／含空格 Secret | 显示精确格式错误，原生配置保持不变 |
| 完整填写真实 ID 与 Secret | 经原生界面保存到 DPAPI 加密槽；两项草稿清空；加密文件不含原值 |
| 保存后不注入并重启 | 自定义 `byo` 模式保持，外部默认配置仍不可用 |
| 旧 A/B 令牌和配置兼容性 | 加密令牌结构及客户端绑定匹配当前版本 |
| 真实 Google 刷新／目录发现 | 返回需要重新登录；原生进入 `reauthorization_needed`，真实发现和双目录同步尚未完成 |

[原生确认结果](../../../target/review-fixes/pr247-followup-native-20261211-2/sync-ui-results.json)、
[填写结果](../../../target/review-fixes/pr247-real-fields-20261211/real-results.json)和
[真实请求结果](../../../target/review-fixes/pr247-real-injected-20261211-2/real-results.json)
保留于隔离目录，各 `cleanup.json` 记录测试进程已清理。
旧 A/B 学习库、令牌、原云端数据集和旧交付保持完整。

实际客户端与旧 A/B 令牌对 4,288 个源码、前端、原生二进制、日志、JSON 和数据库文件，
以及新 ZIP 解压内容执行内存匹配检查：3,587,210,747 字节，零命中。
[审计结果](../../../target/pr247-followup-fixes/private-audit.json)不包含原值。

## 新便携包与剩余验收

新 Windows x64 Lite ZIP：57,115,549 字节，188 个文件及 ZIP 回读校验通过；
解压内容 293,506,887 字节。包位于
`target/review-fixes/pr247-followup-package-20261211/Lexique-0.1.0-beta.1-windows-x64-lite.zip`。
原生检查与配置场景使用相同新构建及该包资源。

真实 Google 新授权、授权后双便携目录发布／拉取／离线恢复与收敛、跨计算机、
macOS、完整音频和干净机器发行验收尚未完成。真实零发现账号的自动创建仍须重新授权后实测。
`#231`／`#238` 的完整验收门槛保持开放。

命令和日志：[完整浏览器](../../../target/pr247-followup-fixes/e2e-sync.log)、
[独立后端](../../../target/pr247-followup-fixes/rust-tests-isolated.log)、
[桌面库](../../../target/pr247-followup-fixes/desktop-tests.log)、
[原生构建](../../../target/pr247-followup-fixes/native-build.log)、
[便携包](../../../target/pr247-followup-fixes/package.log)。
