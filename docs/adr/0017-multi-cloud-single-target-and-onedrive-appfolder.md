# 多网盘同步采用单活动目标抽象与 OneDrive 应用专属目录模型

2026-12-19。在既有 Google Drive 云端同步 v1（[ADR 0013](0013-google-drive-v1-multi-device-sync.md)）基础上，为支撑后续接入 OneDrive（M4-S4）、其他潜在网盘提供商、跨云滚动 GC（M4-S5）及 [在线学习端](../../GLOSSARY.md)（M6，见 [ADR 0016](0016-wasm-web-client-indexeddb-and-stateless-bff.md)），决定将本地存储、凭据槽、桌面 IPC 与在线端 BFF 统一解耦为多提供商架构，同时保持每个[同步副本](../../GLOSSARY.md)在同一时刻仅绑定单一活动[云盘同步目标](../../GLOSSARY.md)，并为 OneDrive 选定最小权限 `Files.ReadWrite.AppFolder` 应用目录模型。详细实施切片见[多网盘同步与 WASM 在线学习端分片实施计划](../multi-cloud-and-wasm-web-plan.md)。

前三阶段（多提供商解耦、WASM 在线端、OneDrive 双端接入）保持云端不可变 JSON / JSONL 文件协议（`protocol_version: 1`）与便携学习快照逻辑版本（`v6`）不变；第四阶段在用户首次显式执行副本退役（`epoch > 1`）或启用滚动 GC 替代元数据时，通过新增不可变对象（不原地覆写 `dataset.json` 或历史提交清单）将数据集活跃协议升级至 `protocol_version: 2`，使未升级的 v1 客户端读取时通过既有 `UnsupportedVersion(2)` 干净进入 `upgrade_required` 提示态而非误报介质损坏隔离。桌面端通过非破坏 SQLite `schema 25` 迁移将 Google Drive 专属列（`drive_folder_id`、`drive_changes_page_token`、`drive_file_id` 与 `sync_upload_ids`）收敛为提供商中立的 `provider`、`remote_root_id`、`remote_root_name`、`remote_cursor` 及通用断点上传会话表 `sync_upload_sessions(provider, root_id, path, remote_handle_json)`，迁移时无损保留已连接 Google Drive 用户的绑定状态、增量游标与待发[事务发件箱（outbox）](../../GLOSSARY.md)；系统凭据槽统一按 `sync_oauth:<provider>` 与 `sync_client:<provider>` 命名并在首次读取时自动迁移旧槽位。

OneDrive 适配器基于 Microsoft Graph 与 Entra ID `/common` 端点（同时覆盖个人 Microsoft 账号与工作／学校账号，按 Entra 多租户规则校验 `id_token` 动态租户 `iss`），仅申请最小权限 `Files.ReadWrite.AppFolder`（访问 `/me/drive/special/approot`，对应用户网盘可见的 `/OneDrive/Apps/<应用名>/`）。桌面公开客户端（`Mobile and desktop applications` 平台、`http://localhost` 动态端口 + PKCE，不携带 `client_secret`）与在线端机密客户端 BFF（`Web` 平台回调 + `client_secret`）共用同一个 Entra `Application (client) ID` 以共享同一 `approot` 目录；以 `approot` 下的一级子目录承载并发现单／多[同步数据集](../../GLOSSARY.md)，小文件条件防覆盖上传与大文件 `createUploadSession`（`conflictBehavior=fail`，320 KiB 整数倍分块且向预签名 `uploadUrl` 续传时不附带 `Authorization` 头）配合统一回读实际字节计算 SHA-256 校验，浏览器端下载通过先取 `@microsoft.graph.downloadUrl` 元数据再无头直拉字节规避跨源 302 预检阻断。跨云滚动 GC 采用可读副本清单、用户显式手动退役失效副本（推进 `epoch + 1`）与“最新检查点 + 上一检查点 + 两者间增量链”保留策略。

## Considered Options

- **同一副本同时激活多个网盘双向双写与跨云中继**：若允许同时向 Google Drive 与 OneDrive 双写，单边限流（`429`）或断网会导致发件箱确认、远端进度边界与 `epoch` 在两朵云之间分叉；若不同设备只连其中一朵云，还迫使中间设备承担第三方操作分段跨云搬运职责，故障复杂度成倍上升。单活动目标配合显式断开与新目标初始检查点迁移更清晰稳健。
- **OneDrive 申请全盘 `Files.ReadWrite` 权限，或桌面端与在线端拆分两个 Entra 应用注册**：`Files.ReadWrite` 暴露用户整个私人 OneDrive 的读写权限，违背最小权限原则；而在 `Files.ReadWrite.AppFolder` 下，OneDrive 按 `Application (client) ID` 物理隔离应用目录，拆分两个应用注册会导致桌面端与在线端各自读写不同目录而无法会合。
- **不升级 SQLite Schema 24，借用旧 `drive_*` 字段塞入多网盘 JSON**：虽省去一次数据库迁移，但会使存储层列名、类型校验与多网盘真实语义长期错位，并阻碍通用 `uploadSession` 断点续传管理。
- **按离线时长（如 30 天未同步）自动退役副本以推进 GC**：虽可自动清理浏览器清缓存留下的“幽灵副本”，但会导致用户长假或出差未开机的合法备用电脑恢复联网时被迫触发退役隔离与重配流程。

## Consequences

- **提供商差异完全收敛于适配器与凭据边界**：核心同步引擎、`crates/sync` 协议模型、冲突裁决与跨端额度规则在 Google Drive、OneDrive 及未来潜在直连对象／WebDAV 存储间 100% 复用。桌面端「设置 → 云端同步 → 高级设置」按提供商动态校验[自定义凭据](../../GLOSSARY.md)（Google Drive 要求 `Client ID + Client Secret`；OneDrive 桌面端仅接收 UUID 格式的 `Application (client) ID`，不收集 `Client Secret`），在线端统一由 BFF 环境变量托管客户端凭据。
- **Schema 25 兼容与回退边界**：升级桌面应用后既有 Google Drive 连接与本地待上传队列直接延续可用；因云端文件协议仍为 `v1`，尚未升级 Schema 25 的其他桌面设备仍可继续与新版设备在同一 Google Drive 数据集同步。本机一旦迁移至 Schema 25，旧版二进制按既有高版本保护规则拒绝直接打开该本地 SQLite 文件，回退旧版须使用升级前备份与独立数据目录。
- **可控的浏览器幽灵副本回收与晚归对账重配**：各副本在 `acks/<replica_id>/` 中附带非敏感平台标识（`windows` / `macos` / `web`）与最近活跃时间；用户手动退役已废弃浏览器副本后以 `protocol_version: 2` 推进 `epoch + 1` 解除云端 GC 阻塞。偶尔晚归的被退役旧设备检测到 `epoch` 落后时立即暂停上传并引导先导出完整备份，随后可直接复用既有首次连接对账引擎（旋转新 `replica_id` 与远端最新 `epoch` 检查点执行 `Merge` 合并裁决，或执行 `ReplaceLocal` 替换本机），无需另建非空库备份文件合并导入器。
