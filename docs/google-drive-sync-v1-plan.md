# Google Drive 云端同步 v1 分片实施计划

日期：2026-12-01。对应规格见 [Google Drive 云端同步 v1 规格](google-drive-sync-v1-spec.md)与父规格票 [#231](https://github.com/zardonc/lexique/issues/231)，架构决策见 [ADR 0013](adr/0013-google-drive-v1-multi-device-sync.md)。

本计划将 v1 拆分为七张原生子票（[#232](https://github.com/zardonc/lexique/issues/232)–[#238](https://github.com/zardonc/lexique/issues/238)，均挂在 [#231](https://github.com/zardonc/lexique/issues/231) 下并配置原生 blocked-by 依赖），对应[开发路线](roadmap.md)中的 M4-S0 至 M4-S3；每个切片独立编译、测试与验收，不提前引入 OneDrive、浏览器端或自动 GC 代码。

## 已确认的范围修订

在原始分片基础上保留以下产品扩展，并单独记录验证工具维护：

- 学习快照导出 v6，保全冲突备选、稳定身份和复习历史；继续支持 v1–v5 历史备份恢复，并在备份界面显示对应计数。
- 设置页支持自定义 OAuth Client ID 与 Client Secret，在应用内完成配置；客户端配置保存在系统保护的 `google_drive_client` 槽，令牌保存在 `google_drive_oauth` 槽。
- 断开前持久登记本机待清理标记；清理失败保留绑定并暂停自动／手动同步，重启或整包恢复后等待用户显式重试。清理成功才事务删除绑定及标记；仅远端撤销失败时完成本地断开并显示错误。契约见[规格 §6.2](google-drive-sync-v1-spec.md#62-桌面界面入口)，验证见[待清理回归](verification.md#google-drive-待清理暂停与显式重试2026-12-18)。
- `scripts/test-rust.mjs` 的并行后端执行属于验证基础设施维护；预编译与执行分开，60 秒硬限保持，不增加同步协议或产品功能。

本机运行诊断使用 schema 24 的 `sync_cycle_history` 与受限 `history` IPC（每次最多 100 项，最新优先）；
上传重试身份和介质异常分别保存在 `sync_upload_ids`／`sync_media_anomalies`。
这些运行数据不进入云端协议或学习快照；设置界面仍只展示当前状态、冲突和介质异常。

## 当前验收状态

2026-12-11，用户确认源码 `985a8b6` 的 Windows x64 Lite 包多设备测试通过。
内置指定 OAuth 配置的交付包已通过本机原生与打包检查；多设备通过结论记录为用户实测，
见[验收记录](evidence/issue-238/multidevice-2026-12-11.md)。源码 `2b3a848` 的本地回归结果
见[验证记录](verification.md#同步凭据读取与本机诊断2026-12-11)。剩余工作按以下边界管理：

| 分类 | 当前结论与剩余工作 |
| --- | --- |
| 当前 S3 验收收尾：Windows x64 真实账号／多设备 | `985a8b6` 测试包已有用户验收通过记录；`2b3a848` 未重新执行真实账号／多设备验收。既有记录未附逐场景结果、日志及请求次数／字节数／耗时，完整验收证据仍待收口。 |
| 独立平台验收：macOS／Keychain | macOS 属于 v1 桌面支持范围，已有 Keychain 凭据实现；实机运行与凭据存取仍需在 macOS 环境单独验收。 |
| 正式发行门槛：干净机器与生产 OAuth | 干净机器依赖、签名／公证及公开用户所需的官方 OAuth 生产配置与 Google 审核仍待完成；开发与早期测试可使用测试用户白名单或 BYO。 |
| 后续开发：OneDrive、浏览器同步、GC／设备退役 | 分别属于 M4-S4、M6、v1.1／M4-S5，不纳入 v1 交付范围；联合架构与四阶段实施切片已锁定于 [多网盘同步与 WASM 在线学习端分片实施计划](multi-cloud-and-wasm-web-plan.md)。 |

上述待验项与后续里程碑分别记录，不作为同步功能漏实现的结论。
完整音频继续按独立资源与发行门槛推进；工单状态不由本文自动更改。
以下工单表保留原发布时的状态快照。

## 已发布工单与依赖图

```mermaid
flowchart LR
  S0["#232 S0 协议与校验"] --> S1["#233 S1 Schema 22 与 outbox"]
  S1 --> S2["#234 S2 双副本同步引擎与冲突裁决"]
  S0 --> S3a["#235 S3a OAuth 凭据与 Drive 适配器"]
  S2 --> S3b["#236 S3b 后台调度、复制防护与 IPC"]
  S3a --> S3b
  S3b --> S3c["#237 S3c 桌面 UI 与冲突裁决视图"]
  S3c --> S3d["#238 S3d Windows 实机验收"]
```

| 切片 | GitHub 工单 | 状态／标签 | Blocked by |
| --- | --- | --- | --- |
| 父规格 | [#231](https://github.com/zardonc/lexique/issues/231) | open / `ready-for-agent` | 无 |
| S0 | [#232](https://github.com/zardonc/lexique/issues/232) | open / `ready-for-agent` | 无（初始可启动） |
| S1 | [#233](https://github.com/zardonc/lexique/issues/233) | open / `ready-for-agent` | `#232` |
| S2 | [#234](https://github.com/zardonc/lexique/issues/234) | open / `ready-for-agent` | `#233` |
| S3a | [#235](https://github.com/zardonc/lexique/issues/235) | open / `ready-for-agent` | `#232`（可与 S1/S2 并行） |
| S3b | [#236](https://github.com/zardonc/lexique/issues/236) | open / `ready-for-agent` | `#234`、`#235` |
| S3c | [#237](https://github.com/zardonc/lexique/issues/237) | open / `ready-for-agent` | `#236` |
| S3d | [#238](https://github.com/zardonc/lexique/issues/238) | open / `ready-for-agent` | `#237` |

## 模块放置与依赖边界

| 位置 | v1 同步职责 | 边界约束 |
| --- | --- | --- |
| `crates/sync`（新建纯 Rust crate，或先作为 `crates/storage` 内独立协议子模块按需拆出） | 跨云文件协议模型（`dataset.json`、JSONL 分段/检查点、commit 清单）、严格流式编解码与上限校验、SHA-256 校验、合并/冲突裁决与字段级 LWW 逻辑、抽象 `RemoteSyncStore` trait | 不依赖 Tauri、HTTP 客户端、OAuth 令牌或平台文件系统 |
| `crates/storage` | schema 22 迁移（同步表、身份映射、tombstones、outbox、冲突与时钟表）；现有业务写入接入同一 `IMMEDIATE` 事务 outbox；一致只读检查点导出与暂存导入；显式 `busy_timeout`/`synchronous=FULL` | 保留既有本地整数主键与 v1–v5 恢复兼容；导出 v6，保存冲突备选、稳定身份和保留的复习历史，并显示对应备份计数 |
| `apps/desktop/src-tauri` | `CredentialStore` 扩展 `google_drive_oauth` 槽位；桌面 OAuth PKCE + loopback 回调；基于 `reqwest` 的 `GoogleDriveStore` 适配；后台同步调度器、便携目录复制检测、非阻塞退出取消、受限 Tauri IPC 命令 | 仅授权本地 main 窗口；官方 Client 配置仅编译/打包期注入，不入库源码或 `VITE_*` |
| `apps/desktop/src` | Zod 同步 IPC 契约；设置页“云端同步”面板；侧栏底部紧凑状态条；首次连接三选一引导弹窗；专用冲突裁决视图 | 不在前端持有令牌、Drive URL 或原始路径 |

> 工程取舍：优先在 `crates/storage` 与 `apps/desktop/src-tauri` 间抽取轻量 `crates/sync`（仅依赖 `serde`/`serde_json`/`sha2` 等已有 workspace 依赖），既避免 `crates/core`（WASM 调度核心）混入同步状态，也让协议与合并引擎可在纯单元测试中高速运行，并为后续 M4-S4 / M6 复用做好物理隔离。

## 分片实施路线

### 切片 S0：协议数据结构、严格解析器与故障样例

**目标**：冻结 v1 跨云文件协议的 Rust 类型、确定性 JSONL 编解码、上限保护与校验逻辑。

**交付项**：
- 定义 `DatasetMetadata`、`OplogRecord`（涵盖生词、语法、分类、卡片、评分、撤销、裁决、调度设置及预留 `vocab.delete`）、`SnapshotRecord`（含 `sync_tombstones` 与 `generation`）、`CommitManifest`（含 `covered_frontier`、`epoch`、`superseded_by`）。
- 实现 UTF-8 无 BOM / `\n` 确定性序列化、SHA-256 计算、单行 1 MiB / 分段 16 MiB / 检查点 64 MiB / 嵌套 32 层上限、重复关键字段拒绝、相对路径防逃逸、大整数字符串编码及非法浮点数拒绝。
- 实现多检查点锚点确定性选择与 `covered_frontier` 连续性检查。
- 提供非私人标准合法夹具与故障样例（半文件、哈希不符、未知高版本、`encryption != "none"`、路径逃逸、跨分段拆开的 `tx_group_id`）。

**验收门槛**：
- `cargo test --locked -p lexique-sync` 全部通过（全内存、秒级完成），覆盖全部协议边界与负面输入。

---

### 切片 S1：本地 Schema 22 迁移、跨端身份与事务 outbox

**目标**：所有本地同步范围内写入均在同一 SQLite `IMMEDIATE` 事务内落盘业务变更与 `sync_outbox`，并支持已有老库的非破坏升级与一致检查点快照导出。

**交付项**：
- 统一所有用户库打开路径显式设置 `foreign_keys = ON`、`busy_timeout = 5000`、`synchronous = FULL`。
- 新增 schema 22 迁移，创建 `sync_state`、`sync_entity_identities`、`sync_tombstones`、`sync_outbox`、`sync_batches`、`sync_remote_frontiers`、`sync_applied_ops`、`sync_conflicts`、`sync_settings_clock`，并为既有生词、语法（复用 `grammar_exchange_identities`）、分类和卡片生成稳定 `sync_id`（不修改现有本地主键）。
- 接入所有业务写入入口：生词保存/例句/暂停、语法保存/问答/暂停/删除、分类增删改与归属、加卡/评分/撤销、5 项调度设置更新，确保在同一事务写入 `sync_outbox` 与更新 `sync_tombstones`/`sync_settings_clock`。
- 实现单只读事务一致检查点导出（附精确 `covered_frontier`）与隔离暂存导入（保留同步期间新写入的 outbox，不先清空活动库）。
- 学习快照导出 v6 并接受 v1–v6 恢复，保存冲突备选、稳定身份与保留的复习历史，备份界面显示冲突／历史计数；本地完整恢复后自动分配新 `replica_id`，保留 v1–v5 历史备份恢复兼容性。

**验收门槛**：
- `pnpm rust:test:build && pnpm test:rust` 在 60 秒执行上限内通过。
- 回归覆盖：事务提交前注入失败不留半状态；提交后模拟进程强关重启，业务记录与 `sync_outbox` 同时完整存在；老库（schema 21）非破坏升级且不改变既有卡片进度、额度或音频归属。

---

### 切片 S2：双副本同步引擎、冲突裁决与内存故障注入测试

**目标**：在不依赖真实 Google 网络的前提下，用内存/本地目录模拟 `RemoteSyncStore` 完整跑通多副本双向同步、首次连接三选一、冲突裁决、跨端额度合并、检查点补建与介质异常隔离。

**交付项**：
- 实现同步状态机：拉取远端清单 → 校验文件与连续性 → 事务内应用与去重 → 冻结本地 outbox 批次（4 MiB / 2,000 条，不拆 `tx_group_id`）→ 上传对象并最后发布清单 → 达阈值（2,000 条或 50 分段且无冲突）时补建不可变检查点。
- 实现全部合并与冲突规则（规格第 4 节）：
  - 独立修改自动合并；
  - 笔记/例句并发编辑 → `note_content` 冲突锁定；
  - 同标准词头并发新建 → `headword_merge` 合并并裁决；
  - 同卡并发评分或评分/撤销并发 → `card_progress` 暂停与分支二选一（保留未选历史、不重跑 FSRS）；
  - 分类同名合并、归属边集自动合并、异名重命名冲突、删除优先；
  - 5 项调度设置字段级 LWW；
  - 跨端每日额度合并与离线超额处理；
  - `sync_tombstones` 与 `generation` 防迟到旧事件复活。
- 实现首次连接双端非空三选一引擎逻辑（合并 / 备份后云端替换 / 新建独立数据集）。
- 实现故障注入测试矩阵：半文件、清单先到、序号缺口、上传中继续学习、结果不明重复提交（模拟 409/超时）、外部改写文件与删除文件隔离、副本克隆碰撞检测。

**验收门槛**：
- 双副本与三副本离线并发、乱序交付、断网重连、冲突裁决再同步、以及删除/复活防护集成测试全部通过。

---

### 切片 S3：Google Drive 适配器、OAuth 凭据与桌面 UI 交付

**目标**：接入真实 Google Drive API 与桌面 OAuth，交付设置页、侧栏状态条与冲突裁决界面，并完成 Windows x64 真实端到端验收。

**交付项**：
- **凭据与复制防护**：扩展 `CredentialStore` 新增 `google_drive_oauth` 槽位（Windows DPAPI / macOS Keychain）；处理便携目录搬移后 DPAPI 不可解密的优雅重登；实现本机安装指纹检测，目录被复制时自动提示并分配新 `replica_id`。
- **OAuth 2.0 桌面流**：PKCE（S256）+ 系统浏览器 + `127.0.0.1` 随机端口回调；支持编译/打包期注入官方 Client 配置及设置页高级 BYO Client ID 覆盖。
- **Google Drive 适配器**：基于 `reqwest` 实现 `RemoteSyncStore`：`drive.file` 权限、`appProperties` 数据集自动发现、`files.generateIds` 预生成 ID 幂等上传与 409 核对、`changes.list` 增量游标 + 分页兜底重扫、429/5xx `Retry-After` 指数退避、`about.get` 读取账号邮箱。
- **后台调度与退出**：默认 5 分钟自动同步（支持仅手动 / 5 / 15 / 30 分钟）、启动延迟拉取、本地变更防抖批量上传、立即同步合并去重、关闭窗口非阻塞取消在途网络任务。
- **桌面前端与受限 IPC**：新增 Zod 校验的同步命令集合；设置页“云端同步”面板、首次连接弹窗、侧栏底部紧凑状态与冲突徽标、专用冲突裁决视图（中/英/法三语与三主题一致）。

**验收门槛**：
- 模拟 HTTP 服务自动化测试：覆盖 OAuth 回调/刷新/失效、409 幂等核对、429 退避、`changes` 游标失效重扫、半文件与介质异常。
- 前端检查：`pnpm lint`、`pnpm typecheck`、`pnpm build` 与对应界面测试通过。
- Windows x64 真实 Google Drive 测试账号端到端验收（两份独立便携目录模拟双设备）：
  1. 首次授权、目录发现与初始检查点发布；
  2. 双设备离线分别学习/评分/改笔记/删语法/改分类后联网汇合，验证无冲突自动合并、有冲突显式裁决、每日额度准确累计；
  3. 断网强关后重启，本地已确认学习与 outbox 不丢失，恢复联网自动续传；
  4. 模拟复制便携目录与手工篡改 Drive 文件，验证副本隔离提示与介质异常保护；
  5. 确认关闭应用不阻塞、日志与前端包不含任何 OAuth 令牌或客户端秘密。
- 更新 `docs/verification.md` 记录实测数据（请求次数、字节数、耗时、通过项与未验平台限制）。

## 后续演进衔接（v1.1 与 M4-S4 / M6）

2026-12-19 已完成下一阶段联合规划（见 [WASM 在线端架构设计](wasm-web-learning-design.md)、[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md)、[ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md) 与[多网盘同步与 WASM 在线学习端分片实施计划](multi-cloud-and-wasm-web-plan.md)）：

- **多网盘抽象（Schema 25）与 OneDrive（M4-S4）**：先解耦桌面 SQLite 中的 Google Drive 专属列与凭据槽，保持单活动云盘同步目标语义与云端 v1 文件协议不变；再基于 `Files.ReadWrite.AppFolder`（`/me/drive/special/approot` 一级子目录发现、4 MiB 阈值分流上传与回读字节 SHA-256 校验）在桌面端与在线端双端接入 OneDrive。
- **WASM 在线学习端（M6）**：下沉纯 Rust 冲突合并与额度状态机编译至 `wasm32-unknown-unknown`，以 IndexedDB（`durability: "strict"`）为持久化宿主，配合同源零数据库控制面 BFF（`/api/auth/:provider/*`）与浏览器 CORS 直连网盘完成跨端会合。
- **v1.1（M4-S5）**：基于 v1 已预留的 `acks/`、`epoch`、`superseded_by` 与检查点内 `sync_tombstones`，落地可读副本列表、显式手动退役失效浏览器／设备副本（推进 `epoch + 1`）与双检查点保留链安全滚动 GC。
- **后续版本新增生词删除**：直接复用 v1 的 `vocab.delete` 操作类型与 `sync_tombstones` / `generation` 屏障，无需修改协议主版本。
