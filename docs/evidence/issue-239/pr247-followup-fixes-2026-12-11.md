# PR #247 凭据与首次连接修复验证

Windows x64，2026-12-11。基线：`f1c0411fd5585f4a796f18f35be01f5eb4f37cfd`；
修复代码与本次真实提供商测试：`4eed38b0bee6b19e82aca7c694f5ebbcb7c02df3`。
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
新包没有注入编译期默认凭据。用户完成新 Google 授权后，原生状态为 `synced`，
当前令牌与自定义客户端已加密保存，数据集目录已绑定。
[新授权结果](../../../target/pr247-followup-fixes/new-authorization.json)仅记录布尔值和状态。

| 场景 | 结果 |
| --- | --- |
| 运行时外部注入 | 原生报告可用默认配置及 `external` 模式；真实已授权目录发现通过 |
| 未注入且未保存，输入空白 | 原生报告缺配置；显示缺 Client ID，未修改客户端模式 |
| 只填 Client ID／只填 Secret | 分别提示缺 Secret／缺 Client ID，未保存或静默回退 |
| 格式错误 ID／含空格 Secret | 显示精确格式错误，原生配置保持不变 |
| 完整填写真实 ID 与 Secret | 经原生界面保存到 DPAPI 加密槽；两项草稿清空；加密文件不含原值 |
| 保存后不注入并重启 | 自定义 `byo` 模式保持，外部默认配置仍不可用 |
| 自定义配置的真实 Google 刷新 | 将隔离副本的加密令牌到期时间设为零；不注入外部配置，原生使用已保存客户端成功刷新并加密持久化当前令牌 |
| 真实首次数据集发布 | A 本地非空学习库新建真实 Drive 数据集并发布初始检查点 |
| 空库连接与回拉 | B 校验远端预览后合并到 A 数据集，回拉完全一致的合成生词 |

[原生确认结果](../../../target/review-fixes/pr247-followup-native-20261211-2/sync-ui-results.json)、
[A 外部配置与发布结果](../../../target/review-fixes/pr247-real-A-20261211-reauthorized/real-results.json)和
[B 填写、刷新及回拉结果](../../../target/review-fixes/pr247-real-B-20261211-reauthorized/real-results.json)
保留于隔离目录。A 的首次发现使用当前令牌；真实外部配置刷新由下述自动在线恢复验证。

## 真实双便携目录离线与收敛

各场景使用同一新构建、真实 Google 测试账号和隔离便携目录，学习内容均为合成测试数据。

| 场景 | 结果 |
| --- | --- |
| 复制 A 便携目录 | 分配新副本身份，保留原数据集绑定 |
| 离线学习及正常重启 | 进程本地代理阻断 Google；生词编辑、识别卡创建及评分写入 outbox，关闭并离线重启后内容、完整排程、待上传操作及评分幂等性保持 |
| 自动在线恢复 | 正常重启后无需手动同步；原生自动刷新令牌，按既有 30 秒批处理窗口发布，清空待上传操作且不产生冲突 |
| B 接收学习状态并反向编辑 | 回拉精确的生词内容、法中例句、非空词典来源与摘要及完整识别卡排程；B 的后续笔记编辑发布到同一数据集 |
| A 回拉 B 编辑 | A、B 的共享内容与完整识别卡排程一致，待上传操作和冲突均为零 |

[离线与重启](../../../target/review-fixes/pr247-real-A-offline-20261211-2/real-resume-results.json)、
[自动恢复](../../../target/review-fixes/pr247-real-A-resume-20261211/real-resume-results.json)、
[B 回拉并发布](../../../target/review-fixes/pr247-real-B-converge-20261211/real-resume-results.json)和
[A 最终回拉](../../../target/review-fixes/pr247-real-A-converge-20261211/real-resume-results.json)
记录断言结果。自动化验收目录的 `cleanup.json` 均记录 host／worker／helper 为零；
用户手动登录的应用保持打开。旧 A/B 学习库、令牌、原云端数据集和旧交付保持完整。
每个原生执行场景保持 60 秒上限；离线保持和在线恢复分别验证，批处理排程未变。

实际客户端与旧 A/B、新授权及各隔离副本的令牌，对 4,720 个源码、前端、原生二进制、
日志、JSON 和数据库文件，以及一个新 ZIP 的解压内容执行内存匹配检查：
5,557,490,375 字节，零命中。
[审计结果](../../../target/pr247-followup-fixes/private-audit.json)不包含原值。

## 新便携包与剩余验收

新 Windows x64 Lite ZIP：57,115,549 字节，188 个文件及 ZIP 回读校验通过；
解压内容 293,506,887 字节。包位于
`target/review-fixes/pr247-followup-package-20261211/Lexique-0.1.0-beta.1-windows-x64-lite.zip`。
原生检查与配置场景使用相同新构建及该包资源。

上述真实 Google 验收覆盖同机双便携目录，未覆盖跨计算机、macOS、完整音频和干净机器发行验收。
测试账号已有数据集，真实零发现账号的自动创建未实测；该分支由本地运行时和浏览器回归覆盖，
真实新建数据集及非空学习库初始发布已通过。
`#231`／`#238` 的完整验收门槛保持开放。

命令和日志：[完整浏览器](../../../target/pr247-followup-fixes/e2e-sync.log)、
[独立后端](../../../target/pr247-followup-fixes/rust-tests-isolated.log)、
[桌面库](../../../target/pr247-followup-fixes/desktop-tests.log)、
[原生构建](../../../target/pr247-followup-fixes/native-build.log)、
[便携包](../../../target/pr247-followup-fixes/package.log)、
[A 已授权发布](../../../target/pr247-followup-fixes/real-A-authorized.log)、
[B 配置矩阵与回拉](../../../target/pr247-followup-fixes/real-B-authorized.log)、
[离线保持](../../../target/pr247-followup-fixes/real-offline-final.log)、
[自动在线恢复](../../../target/pr247-followup-fixes/real-resume.log)、
[B 收敛及编辑](../../../target/pr247-followup-fixes/real-B-converge.log)、
[A 最终收敛](../../../target/pr247-followup-fixes/real-A-converge.log)。
