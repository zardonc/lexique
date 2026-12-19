# 第一版云端同步采用 Google Drive 多设备双向批量同步协议

2026-12-01。用户确认 Lexique 第一版云端同步面向多台桌面端，仅接入 Google Drive，完整覆盖跨云文件协议（M4-S0）、本地 SQLite 事务 outbox 与跨端身份（M4-S1）、双副本同步引擎与显式冲突裁决（M4-S2）、Google Drive OAuth / API 适配与桌面交互（M4-S3），以及新设备引导恢复所需的基础检查点。自动滚动 GC 与设备退役排入 v1.1（M4-S5），OneDrive（M4-S4）与浏览器 WASM / IndexedDB（M6）复用同一文件协议按各自里程碑推进。

同步协议采用明文 UTF-8 JSON 清单与不可变 JSONL 操作分段／检查点，配合清单 SHA-256 完整性校验，并在 `dataset.json` 预留 `encryption` 与 `epoch` 字段、在目录与清单中预留 `acks/` 与 `superseded_by` 元数据。v1 检查点采用“首次初始化必建 + 达阈值自动补建 + 只增不删”策略，并完整携带 `sync_tombstones` 与 `generation` 屏障，既避免 v1 误删历史，又为后续版本新增生词删除与 v1.1 滚动 GC 保留兼容路径。

Google Drive 侧仅申请最小权限 `drive.file`，使用用户可见的专用文件夹（默认 `Lexique Sync`）并按 `appProperties` 自动发现同一 OAuth Client 创建的数据集，v1 不引入 Google Picker。桌面授权采用官方 OAuth 2.0 PKCE + 本机 loopback 回调，默认使用编译／打包期注入的内置默认凭据（Client ID 与 OAuth Secret，不入库源码），同时在设置页默认折叠的「高级设置」中提供自定义凭据（Client ID 与 OAuth Secret）覆盖项与一步登录入口；已保存的自定义凭据在后续登录与重登时持续生效，直至显式恢复默认凭据。OAuth 令牌与自定义凭据复用现有 `CredentialStore`（Windows DPAPI / macOS Keychain），结合本机安装标记检测便携目录复制并自动分配新副本身份。

数据范围覆盖生词、语法、共享分类、复习卡片、FSRS 进度、评分与撤销历史、已删除语法保留额度以及五项核心调度设置；交互偏好、队列游标、词典列表、单词音频与本地资源不同步。业务内容与卡片分歧采用实体／卡片级显式保留与应用内裁决（卡片二选一保留分支排程，不重跑 FSRS），全局调度设置采用字段级 LWW；跨端每日额度沿用各评分原始学习日合并累计，离线超额保留历史并将当日剩余额度归零。完整契约与实施切片见 [Google Drive 云端同步 v1 规格](../google-drive-sync-v1-spec.md)与[分片实施计划](../google-drive-sync-v1-plan.md)。

2026-12-18 补充决定：断开操作先在现有本机 `app_metadata` 持久登记待清理意图，再清理 OAuth 凭据；失败保留绑定，暂停自动／手动同步及新授权／凭据切换，等待用户显式重试。重启与整包恢复保留暂停；成功后事务删除连接状态及标记，仅远端撤销失败时仍完成本地断开并保留错误。通过独立 `cleanup_pending` 布尔字段呈现状态，不增加同步状态枚举、数据库迁移或协议字段；标记不进入学习备份和云端载荷。恢复同步须先完成清理再重新登录，详细恢复边界见规格 §6.2。
