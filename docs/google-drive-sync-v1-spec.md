# Google Drive 云端同步 v1 规格

日期：2026-12-01（2026-12-19 状态更新）。状态：v1 已在 `main` 完成实现（SQLite `schema 22–24`、学习快照 `v6` 及断开待清理恢复）并随 `v0.1.0-beta.4` 预发行；对应父规格票 [#231](https://github.com/zardonc/lexique/issues/231)、[ADR 0013](adr/0013-google-drive-v1-multi-device-sync.md) 与[分片实施计划](google-drive-sync-v1-plan.md)。后续多网盘单活动目标抽象（`Schema 25`、OneDrive `Files.ReadWrite.AppFolder`）、WASM 在线学习端及 v1.1 滚动 GC／副本退役规划见 [ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md)、[ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md) 与[多网盘同步与 WASM 在线学习端分片实施计划](multi-cloud-and-wasm-web-plan.md)。

本文冻结 Lexique 第一版云端同步（仅 Google Drive，多台桌面端双向同步）的协议、本地存储扩展、合并与冲突裁决、Google Drive 适配及桌面交互边界，并保持跨云与后续版本演进兼容。既有约束继续遵循 [ADR 0001](adr/0001-separate-bundled-resources-from-learning-data.md)、[ADR 0004](adr/0004-one-vocabulary-record-with-reference-digest-and-notes.md)、[ADR 0005](adr/0005-independent-progress-for-vocabulary-card-types.md)、[ADR 0006](adr/0006-learning-days-and-absolute-review-times.md)、[ADR 0010](adr/0010-grammar-record-identity-independent-of-title.md) 和 [ADR 0012](adr/0012-user-imported-cefr-grading-overlay.md)。

## 1. 范围与边界

### 1.1 v1 交付范围

- 多台桌面客户端（Windows / macOS）通过 Google Drive 进行后台批量双向同步。
- 涵盖协议冻结（M4-S0）、本地 SQLite 事务 outbox 与稳定跨端身份（M4-S1）、双副本同步引擎与显式冲突裁决（M4-S2）、Google Drive OAuth / API 适配与桌面 UI（M4-S3），以及新设备引导恢复所需的基础检查点（只增不删）。
- 协议设计保持云服务无关，便于后续复用至 OneDrive（M4-S4）和浏览器 WASM / IndexedDB（M6）。

### 1.2 不在 v1 范围

- 自动滚动 GC、云端历史文件清理与设备退役流程（排入 v1.1 / M4-S5）。
- OneDrive 或其他云存储适配器（M4-S4）。
- 移动浏览器端 IndexedDB 持久化与 BFF 同步（M6）。
- 端到端加密（E2EE）与数据集密钥签名（协议头预留扩展位）。
- 单词或例句音频文件云同步。
- Google Picker 网页选文件组件。

### 1.3 同步数据清单

在 `schema 21` 基础上，v1 通过 `schema 22–24` 严格区分同步数据与设备本地数据：

| 类别 | 包含项 | v1 处理 |
| --- | --- | --- |
| 学习记录 | 生词记录（标准词头、逻辑引用、微型兜底摘要、导入来源、独立笔记、有序例句及逐句出处）、语法记录（标题、正文、交换身份） | 同步 |
| 学习分类 | 共享分类（名称、归一化键）及记录分类归属 | 同步 |
| 复习与排程 | 识义卡、听音卡、语法问答卡、FSRS 进度、暂停状态、完整评分与撤销历史（含原始时间、时区、模型版本、`learning_day`、额度类型）、已删除语法保留的 `retained_review_usage` 与 `deleted_grammar_operations` | 同步 |
| 核心调度设置 | `review_settings`（目标保持率、每日新卡上限、每日复习上限）、`new-cards-ignore-review-limit`、`review-auto-enroll` | 同步（按字段 LWW） |
| 交互与视图偏好 | `interface-preferences`（语言、主题）、`speech-preferences`（声线、WPM）、`conjugation-preferences`、`conjugation-block-order`、`vocabulary-sort`、`grammar-sort`、`selection-shortcut`、`ocr-shortcut`、`review-scope`、`review_queue_state` / `review_queue_entries` / `review_queue_changes` | 仅设备本地 |
| 外部资源与凭据 | 内置/自定义词典及 `dictionary-settings` / `dictionary-files`、变位/词频/OCR 资源、自选 CEFR 叠层、单词音频与语音任务表、OAuth 与翻译服务凭据、日志、截图与 OCR 临时原文 | 仅设备本地，禁止入云 |

## 2. 本地存储扩展与事务 outbox

### 2.1 SQLite 持久性基线

所有打开用户库的业务与同步连接统一显式配置：

- `PRAGMA foreign_keys = ON`
- `PRAGMA busy_timeout = 5000`
- `PRAGMA synchronous = FULL`

业务状态变更、跨端身份映射维护、`sync_outbox` 记录写入与序号分配必须在**同一个 `IMMEDIATE` SQLite 事务**内原子提交。仅在事务提交成功后才向前端确认操作已保存；任何网络上传失败或应用强关均不得回滚已提交的本地学习数据。

### 2.2 跨端稳定身份与同步元数据表

不修改既有业务表的本地整数主键（`vocabulary.id`、`learning_categories.id`、`review_cards.id`），通过新增 schema 迁移引入同步表，保持已有查询、备份与恢复路径稳定：

| 表名 | 职责与关键字段 |
| --- | --- |
| `sync_state` | 单行配置：`dataset_id`、`replica_id`（持久 128-bit 随机十六进制）、`epoch`（初始 `1`）、`drive_folder_id`、`drive_folder_name`、`drive_changes_page_token`、`auto_sync_interval_min`（`0` 表示仅手动，默认 `5`）、`next_seq`、`last_checkpoint_id`、`ops_since_checkpoint`、`segments_since_checkpoint`、`last_sync_at`、`status` |
| `sync_entity_identities` | 绑定本地记录与跨端身份：`(entity_kind, local_id)` 唯一映射到 `(entity_kind, sync_id)`，并记录 `generation`（初始 `1`）与 `parent_op_id`。`entity_kind` 为 `vocabulary` / `grammar` / `category` / `card`；语法记录直接复用现有 `grammar_exchange_identities.exchange_id` 作为 `sync_id` |
| `sync_tombstones` | 持久记录已删除实体的 `(entity_kind, sync_id, generation)`、`deleted_by_op`、`deleted_at` 与必要上下文。v1 覆盖 `grammar` 与 `category` 删除，并原生支持 `vocabulary` 与 `card` 删除类型，供后续版本新增删除功能直接复用 |
| `sync_outbox` | 事务待发队列：`seq INTEGER PRIMARY KEY`（本副本严格单调递增）、`op_id TEXT UNIQUE`、`tx_group_id TEXT`、`op_type TEXT`、`entity_kind TEXT`、`entity_sync_id TEXT`、`payload_json TEXT`、`created_at TEXT`、`batch_id TEXT`（冻结后填入）、`published_at TEXT` |
| `sync_batches` | 冻结上传批次：`batch_id TEXT PRIMARY KEY`、`start_seq`、`end_seq`、`record_count`、`byte_len`、`sha256`、`drive_file_id`（预生成或确认后的对象 ID）、`commit_id`、`commit_drive_file_id`、`state`（`frozen` / `uploading_object` / `uploading_commit` / `published` / `quarantined`） |
| `sync_remote_frontiers` | 各远端 `replica_id` 的连续已应用最大序号 `max_contiguous_seq` 及最近已验证 `commit_id` |
| `sync_applied_ops` | 去重回执：`op_id TEXT PRIMARY KEY`、`replica_id`、`seq`、`content_sha256`、`applied_at`。收到同 `op_id` 且摘要一致时幂等跳过；同 `op_id` 但摘要不同立即判定为副本克隆/篡改并停止同步 |
| `sync_conflicts` | 显式未决冲突：`conflict_id TEXT PRIMARY KEY`、`conflict_kind`（`note_content` / `headword_merge` / `card_progress` / `category_rename`）、`entity_kind`、`entity_sync_id`、`base_json`、`branch_a_json`、`branch_b_json`、`status`（`open` / `resolved`）、`resolved_by_op` |
| `sync_settings_clock` | 5 项全局调度设置的逐字段逻辑时钟：`(setting_key PRIMARY KEY, hlc_ms, hlc_counter, replica_id)` |

接收端应用远端操作时，业务变更、`sync_applied_ops`、`sync_remote_frontiers` 与新增 `sync_conflicts` 也在同一 SQLite 事务内提交，且**绝不**将收到的远端操作重新写入本机 `sync_outbox`。

### 2.3 设备本地运行诊断

schema 24 的 `sync_cycle_history` 保存每次同步的开始／结束时间、状态、已应用／已发布／待发数量
及错误原因；`sync_upload_ids` 保存本机上传重试的 Drive 对象身份，`sync_media_anomalies` 保存介质异常。
这些表仅属于本机运行状态，不进入云端 JSON／JSONL 或学习快照 v6，不保存 OAuth 配置或令牌。

## 3. 跨云文件协议 v1

### 3.1 目录布局

```text
Lexique Sync/                             # 默认可见专用文件夹（支持多数据集并存）
├── dataset.json                          # 一次创建的不可变数据集标识与协议元数据
├── snapshots/
│   └── <checkpoint_id>.jsonl             # 不可变一致检查点
├── oplogs/
│   └── <replica_id>/
│       └── <start_seq>-<end_seq>-<sha256_prefix>.jsonl
├── commits/
│   └── <commit_id>.json                  # 所有引用对象上传完毕后最后发布的不可变清单
└── acks/                                 # 协议预留目录（v1.1 GC 与设备退役使用）
```

### 3.2 `dataset.json` 契约

```json
{
  "protocol_version": 1,
  "dataset_id": "<32-char hex>",
  "epoch": 1,
  "encryption": "none",
  "created_at": "2026-12-01T12:00:00Z",
  "created_by_replica": "<32-char hex>"
}
```

- 客户端遇到高于自身支持的 `protocol_version`，或遇到非 `"none"` 的 `encryption` 时，必须立即停止对该数据集的导入与发布，保留本地库与 outbox，并提示升级应用。
- `epoch` 初始为 `1`，为 v1.1 设备退役与压缩基线切换预留版本边界。

### 3.3 不可变 JSONL 操作分段与检查点

- 编码：UTF-8 无 BOM，固定 `\n` 换行，每行一个类型化 JSON 对象。
- 数值安全：所有超出或可能超出 JavaScript 安全整数范围的计数/序号或标识使用字符串编码；FSRS 浮点数要求无损往返并拒绝 `NaN` / `Infinity`。
- 分段阈值：以未压缩 **4 MiB** 或 **2,000 条操作**为冻结压测起点；同一 `tx_group_id`（例如建卡、删除语法及其附带额度保留）不得跨分段拆分。
- 操作类型集合（`op_type`）：
  - 生词：`vocab.upsert`（创建/更新笔记、例句及来源引用）、`vocab.set_paused`、`vocab.delete`（v1 协议预留，用于后续版本新增生词删除）
  - 语法：`grammar.upsert`、`grammar.upsert_card`、`grammar.set_paused`、`grammar.delete`
  - 分类：`category.create`、`category.rename`、`category.delete`、`category.set_membership`
  - 复习：`card.ensure`、`card.rate`、`card.undo`
  - 裁决：`conflict.resolve`
  - 设置：`settings.set_scheduling`（携带字段级逻辑时钟）

### 3.4 提交清单（`commits/<commit_id>.json`）

上传顺序严格为：**先上传所有被引用 JSONL 文件 → 核对大小与 SHA-256 → 最后上传不可变 commit 清单**。清单包含：

- `protocol_version`、`dataset_id`、`epoch`、`commit_id`、`commit_type`（`oplog_batch` / `checkpoint`）、`replica_id`、`created_at`
- `parent_commit_ids`、`covered_frontier`（`{ "<replica_id>": "<max_contiguous_seq>" }`）
- `objects`：`[{ "role": "oplog" | "snapshot", "path": "...", "sha256": "...", "bytes": 1234, "record_count": 42, "start_seq": "1", "end_seq": "42" }]`
- `superseded_by`：协议保留可选字段（v1 恒为 `null`，供 v1.1 GC 发布压缩替代关系）

接收端发现提交清单后，必须先下载并完整校验 `objects` 中每个文件的字节数、条数和 SHA-256，确认该副本自 `max_contiguous_seq + 1` 起无序号缺口，才进入本地应用事务。半文件、清单先到或存在缺口时仅记录“等待完整批次”，不得跳过缺口或部分应用。

### 3.5 v1 基础检查点策略（面向后续删除与 v1.1 GC）

- **生成时机**：
  1. 首次将本地数据初始化为云端数据集时，必须发布初始检查点；空库的初始检查点只包含协议头与 5 项调度设置，不创建空 oplog 批次；
  2. 复制便携目录并轮换副本身份后，尚未发布的旧来源操作由当前副本的检查点携带，保留原始操作身份与序号，不再以旧副本发布增量提交；已从远端确认的操作在应用事务中确认本地 outbox。
  3. 此后当自上一已知检查点起累计新增超过 **2,000 条操作**或 **50 个 oplog 分段**，且本机已追平全部已知远端提交、当前无 `open` 状态冲突时，由完成本次同步的客户端发布一份新的不可变检查点。
- **一致视图**：从单个只读 SQLite 快照事务读取全部业务表、调度设置、`retained_review_usage`、`deleted_grammar_operations`、未决冲突、以及**完整 `sync_tombstones`（含 `generation` 与实体类型）**，并与该视图精确对应的 `covered_frontier` 一起封存为 JSONL 快照及 `checkpoint` 提交清单。
- **多检查点锚点选择**：若两台设备并发发布了检查点，新设备按 `epoch` 最大 → `covered_frontier` 支配关系（覆盖操作集合最新）→ `checkpoint_id` 字典序确定性选取最新完整检查点作为引导基线，再重放其后的增量 oplog。
- **v1 只增不删**：v1 永不删除云端旧检查点或旧 oplog。由于每个检查点完整携带 `sync_tombstones`、`generation`、`covered_frontier` 与 `epoch`，后续版本新增生词删除功能以及 v1.1 引入 `acks/` 驱动的滚动 GC 与设备退役时，无需破坏现有数据集格式。

### 3.6 解析与边界校验

接收端在解析任何云端文件前强制执行上限保护：

- 单行 JSONL 不超过 1 MiB，单个分段不超过 16 MiB，单个检查点分块不超过 64 MiB；
- JSON 嵌套深度上限 32 层，拒绝重复关键字段；
- 清单内 `path` 必须规范化并严格落在当前数据集相对路径内，拒绝 `..`、绝对路径或符号链接语义。

## 4. 首次连接、合并、冲突裁决与额度规则

### 4.1 首次连接引导

| 本地状态 | 云端状态 | v1 行为 |
| --- | --- | --- |
| 空库 | 无数据集 | 创建 `Lexique Sync/` 与 `dataset.json`，发布仅含协议头及 5 项调度设置的初始检查点（不传空 oplog 批次） |
| 有数据 | 无数据集 | 引导以本机数据生成初始检查点并创建云端数据集 |
| 空库 | 有数据集 | 引导从最新完整检查点 + 增量 oplog 拉取初始化本机 |
| 有数据 | 有数据集 | 弹窗展示双端摘要（生词数、语法数、分类数、最近更新时间），由用户明确三选一：① **合并两端**（默认推荐）；② **用云端替换本机**（先自动保留一份本机完整备份至保留目录再切换）；③ **在云端新建独立数据集** |

### 4.2 合并与显式冲突矩阵

| 场景 | 规则 |
| --- | --- |
| 不同生词、不同语法或同词的两类卡（识义/听音）分别修改 | 自动合并 |
| 两端并发修改同一生词或语法的笔记/例句/标题/问答 | 保留共同基线与两端候选写入 `sync_conflicts`，锁定该条记录等待用户选留或手工合并，其余记录照常学习与同步 |
| 两端离线新建相同 NFC 标准词头 | 合并为同一逻辑生词（以字典序更小的 `sync_id` 为主身份并记录别名映射），两端内容与卡片分支进入 `headword_merge` 冲突裁决，保持每词每类型至多一张有效卡 |
| 同一卡片从同一父进度并发评分，或评分与撤销并发 | 保留两端完整评分/撤销历史，写入 `card_progress` 冲突并暂停该卡继续评分；裁决界面并排展示两端分支的评分记录、当前阶段与下次到期时间，由用户二选一保留分支 A 或 B 的当前排程状态（不重跑 FSRS，未选分支保留在只读历史中） |
| 两端新建同名分类（归一化 `name_key` 相同） | 自动合并为同一逻辑分类（确定性选主 `sync_id` 并保留别名） |
| 两端对同一记录增删不同分类归属 | 按 `(record_sync_id, category_sync_id)` 边集自动合并，互不冲突 |
| 两端对同一分类并发重命名为不同名称 | 写入 `category_rename` 冲突，由用户二选一 |
| 分类删除与并发重命名/归属 | 删除优先；删除分类仅移除归属关系，不删除记录本体或卡片进度 |
| 语法删除（及后续版本生词删除）与并发编辑/评分 | 写入 `sync_tombstones` 与 `generation` 屏障；迟到旧事件不得复活已删记录，若远端存在未见过的较新编辑则保留冲突提示供用户确认 |
| 5 项全局调度设置并发修改 | 按字段 LWW（逻辑时钟 + `replica_id` 确定性平局），不弹冲突框；仅影响后续评分 |

裁决操作本身写入一条 `conflict.resolve` 可同步操作（引用被解决的 `conflict_id`、两端分支操作 ID 与最终结果），经正常 outbox 同步到其他设备并解除对应实体/卡片的锁定。

### 4.3 跨设备每日额度规则

- 当日已用新卡额度与复习额度由本地所有已生效（未被撤销、且在冲突裁决中保留的）`review_ratings` 与 `retained_review_usage` 按各自记录的 `learning_day` 汇总计算。
- 每条评分永久沿用评分发生时记录的 `learning_day`（遵守 ADR 0006，不按接收端当前时区重算旧评分归属日）。
- 两台离线设备同一学习日合计超过当日上限时，保留全部真实评分历史，当日剩余额度归零（当日不再出新卡或新复习卡；日内学习重复仍按既有规则不受限）。

## 5. Google Drive 适配、OAuth 与凭据安全

### 5.1 OAuth 2.0 桌面授权与自定义凭据支持

- 采用 Google 官方桌面原生应用授权流：**OAuth 2.0 Authorization Code + PKCE（S256）+ 系统默认浏览器 + 本机随机端口 `127.0.0.1` loopback 回调**；生产构建要求 OAuth 端点使用 `https://`，本地回调响应显式附加 `Cache-Control: no-store`、`Referrer-Policy: no-referrer` 与 `X-Content-Type-Options: nosniff`。
- 凭据注入与解析顺序：
  - 默认内置官方 Google Desktop OAuth 配置（**内置默认凭据**，含 Client ID 与 OAuth Secret，仅在编译/打包期经 `LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG` 或开发期 `LEXIQUE_GOOGLE_OAUTH_CONFIG` 注入，**绝不入库源码或 `VITE_*`**）。
  - 设置页提供默认折叠的**「高级设置」**，允许填写自定义的 Google Desktop OAuth **Client ID 与 OAuth Secret**（**自定义凭据**），两项必须一并保存到系统保护的凭据存储，并明确注明“多台设备同步须使用相同的 Client ID”。用户可直接在应用内配置、重启和登录，无需设置环境变量；缺少密钥时在打开授权浏览器之前提示补全配置。
  - 状态视图通过非敏感布尔字段 `default_client_available` 告知界面默认凭据是否可用；在无内置默认凭据且尚未保存自定义凭据时，自动展开高级设置并引导填写。
  - **一步登录与持续覆盖规则**：用户直接点击“登录 Google Drive”时，若高级设置中未填写草稿，则优先沿用已保存的自定义凭据（直到用户显式“恢复默认凭据”），否则使用内置默认凭据；若高级设置已展开且填写了自定义凭据，主登录按钮或“使用自定义凭据登录”按钮一步完成“格式校验 → 加密写入系统凭据库 → 清空前端草稿 → 发起 OAuth 登录”。仅填写其中一项或格式无效时直接阻断并内联提示，绝不静默回退至默认凭据；已连接状态下切换或恢复默认凭据前弹出确认对话框。
- 权限范围：仅申请最小权限 `https://www.googleapis.com/auth/drive.file`。账号邮箱展示优先通过 Drive API `about.get?fields=user(emailAddress)` 读取，避免无谓扩大 OAuth scope（S3 实机核验）。

### 5.2 数据集发现、对象上传与幂等重试

- 目录发现：连接成功后通过 Drive API 按 `appProperties`（`lexique_role='dataset_root'`）查询当前 OAuth Client 在该账号下创建的同步目录：
  - 0 个 → 自动创建 `Lexique Sync/` 并写入 `dataset.json`；
  - 1 个 → 直接选中并进入 4.1 首次连接引导；
  - 多个 → 弹出列表展示各数据集名称、`dataset_id` 短前缀与最近更新时间供用户选择或新建。
- 幂等上传：优先使用 `files.generateIds` 预生成并持久化 `drive_file_id` 至 `sync_batches`；若创建请求超时或结果不明，重试前先按已保存 `drive_file_id`（或 `appProperties` 匹配 `batch_id` / `commit_id`）查询并核对文件大小与 SHA-256。返回 `409` 时核对远端对象一致即视为发布成功，内容不一致则报错并隔离。
- 远端发现：使用 Drive `changes.list` 增量游标辅助发现新文件，游标失效（如 `410`）或定期兜底时回退按目录分页重扫；游标仅作发现加速，完整性和顺序始终以协议 `covered_frontier` 为准。
- 限流与退避：遇到 HTTP `429` 或 `5xx` 严格遵守 `Retry-After` 并采用带抖动的指数退避；授权失效（`401` / `invalid_grant`）保留全部本地 outbox，状态置为“需要重新登录”。

### 5.3 凭据存储与 Windows Portable 目录复制防护

- 扩展现有 `CredentialStore`（`apps/desktop/src-tauri/src/translation_store.rs`），使用 `google_drive_oauth` 槽位保存 OAuth refresh/access token，使用 `google_drive_client` 槽位保存自定义 Client ID 与 OAuth Secret：
  - Windows：沿用 Win32 DPAPI 加密写入 `<Lexique-data>/config/service-credentials.json`（并在释放 DPAPI 明文缓冲前清零）；
  - macOS：沿用用户 Keychain。
  - 令牌、OAuth Secret、PKCE `code_verifier`、`state` 与授权码在内存中均由 `Zeroizing` 管理并在释放时清零，绝不写入 SQLite、浏览器存储、错误提示、日志或云端同步文件。
  - 前端在提交成功、折叠「高级设置」、切换设置子页（包括 `forceMount` 隐藏页签）、断开连接或组件卸载时立即清空未提交的敏感草稿并重置 Secret 掩码状态；OAuth Secret 仅支持临时显隐切换，并在失焦、折叠或提交后自动恢复隐藏。
- 便携目录搬移与复制防护：
  - 凭据存储读取失败（包括 Windows DPAPI 无法解密）时显示不可用并保留底层原因；已有账号或目录绑定时提供“重新登录 Google Drive”恢复入口，沿用已保存客户端配置发起授权。凭据缺失或令牌失效时提示重新登录。两者均保留全部本地学习数据与待发 outbox，不崩溃。
  - 在不随便携目录移动的本机位置（或结合 DPAPI 本机绑定令牌的独立安装标记）记录本机 `install_fingerprint`；启动时若发现 `sync_state` 存在已有 `replica_id` 但本机安装标记不匹配（说明用户直接复制了便携目录到新机器或同机克隆了目录），自动提示并为新副本分配新的 `replica_id` 与初始序号（保留原实体身份与未发操作的原始来源标记），避免两台设备共用同一 `replica_id` 引发序号碰撞。

### 5.4 同步介质异常处理

用户或外部程序在 Google Drive 中直接修改、删除文件，或发生文件损坏时：

- 本地数据库与 `sync_outbox` 始终保留，绝不因云端文件丢失而清空本地记录，也不自动整库上传覆盖云端。
- 异常对象被标记并隔离，界面明确展示错误原因与受影响文件/批次，并引导用户排查或显式选择恢复路径（如重新拉取验证、或在查看影响摘要后显式“以当前本地完整数据新建云端数据集”）。

## 6. 调度策略与桌面 UI 契约

### 6.1 后台批量同步与退出边界

- 自动同步周期默认 **5 分钟**，设置页提供 `仅手动 / 5 分钟 / 15 分钟 / 30 分钟` 选项，叠加随机抖动。
- 应用启动后延迟数秒自动执行一次拉取；本地有新业务写入后经防抖（如 30 秒，且遵守最小上传间隔）批量冻结并上传，绝不为单次评分即时访问网盘；无待发变更不上传空批次。
- 手动“立即同步”合并并发重复触发。
- **非阻塞退出**：关闭应用时不阻塞等待网络上传；在途请求安全中止，已确认的本地业务操作均已在 SQLite outbox 持久化，下次启动自动续传。

### 6.2 桌面界面入口

1. **设置页“云端同步（Google Drive）”面板**：顶部主账号卡片呈现清晰可见的“登录 Google Drive”／“重新登录 Google Drive”主按钮、同步状态与凭据来源徽标（内置默认凭据／自定义凭据）；未登录且无待处理数据时隐藏空元数据与自动同步频率选择；已登录时展示账号邮箱、云端文件夹与数据集短 ID、最近同步时间、自动同步间隔、立即同步、冲突入口及介质异常修复；底部默认折叠的“高级设置”承载自定义 Client ID／OAuth Secret 输入、多设备同 Client ID 提示与“恢复默认凭据”操作（适配 `neo_ink`、`e_ink`、`gray_eink` 三套主题）。
2. **左侧导航栏底部紧凑状态条**：显示当前状态（已同步 / 同步中 / 待上传 N 条 / 离线 / 授权失效 / 有 M 条冲突），点击可触发同步、打开设置或直达冲突列表。
3. **专用冲突裁决视图**：按条目列出所有未决冲突，提供笔记/例句双栏对比合并、卡片排程分支二选一、分类重命名二选一；解决单条即原子提交并解除该项锁定，不阻塞无冲突内容的学习。

断开 Google Drive 连接时，先持久保存本机 `app_metadata['sync-disconnect-pending']`，再尝试远端撤销与本地 OAuth 令牌清理。标记写入失败时直接报错，不开始凭据操作；标记存在期间，Rust 同时阻止自动／手动同步、授权、客户端凭据切换、远端数据集发现／预览／连接及介质修复。保留本地学习、待上传操作、本机状态与诊断读取、冲突裁决及同步间隔设置。

本地清理失败时保留账号、目录绑定、Drive 缓存和标记，显示“同步已暂停”及脱敏错误，错误链保留清理失败原因与可选的撤销失败，等待用户点击“重试清理”（复用 `disconnect` 动作）。重启或整包恢复后仍保持暂停；“重新加载”只刷新状态。重试不自动循环、不重新授权；凭据已不存在时清理可幂等成功，Windows 在正常或缺失的凭据文件中不为不存在的槽创建或重写文件，损坏文件仍按既有规则备份并重建。清理成功后，在同一 SQLite 事务中删除账号、绑定、缓存与标记；若提交失败，保留这些状态供再次重试。仅远端撤销失败而本地清理成功时完成本地断开，并显示撤销错误，无待清理标记。用户须重新登录后才恢复同步；全过程保留全部本地学习数据与云端已有文件。

`SyncView.cleanup_pending` 为严格 IPC 布尔字段，与既有状态枚举独立；设置页与侧栏优先显示暂停状态，隐藏登录／立即同步／数据集入口并禁用凭据切换与云端修复。待清理标记仅控制本机，不进入学习快照或云端载荷；整包恢复保留目标设备标记，同步检查点替换沿用本机元数据保留规则。此行为不提升 schema 24 或快照／协议版本。

本地主窗口的 `history` 诊断动作接受 `limit`（1–100），按最新优先返回本机 `sync_cycle_history`。
该受限 IPC 仅供运行诊断，当前设置界面没有历史列表入口；它不扩展云端协议或学习数据交换范围。

## 7. 已知限制与后续演进

- **v1 不含自动清理与设备退役**：长期运行后云端历史检查点与分段会累积，留待 v1.1（M4-S5）基于协议已预留的 `acks/`、`epoch` 与 `superseded_by` 实现安全滚动 GC 与设备退役。
- **v1 不含 E2EE**：同步文件以明文 JSON/JSONL 存于用户 Google Drive；后续如需端到端加密，可通过 `dataset.json` 的 `encryption` 版本位平滑引入。
- **BYO OAuth 约束**：使用自定义 Client ID 时，多台设备必须填写同一 Client ID 才能在 `drive.file` 权限下互相发现数据集。
- **Google 生产发布门槛**：面向公开用户的官方 OAuth 客户端需另行完成 Google Cloud 生产项目配置、品牌域名与隐私政策页及 Google 审核；开发与早期测试阶段可通过测试用户白名单或 BYO 验证。
- **v1 实机验收**：优先完成 Windows x64 实机与真实 Google Drive 测试账号验收；通过结论须对应实际测试的源码与交付包。当前验收状态及证据收尾见[实施计划](google-drive-sync-v1-plan.md#当前验收状态)。
- **macOS 平台验收**：macOS 属于 v1 桌面支持范围，已有 Keychain 凭据实现；实机运行与凭据存取保留独立验收门槛。
- **桌面正式发行门槛**：干净机器依赖、签名／公证与完整资源验收按[开发路线](roadmap.md)的发行门槛执行，与上述 Google 生产发布门槛分别收口。
- **后续开发范围**：OneDrive（M4-S4）、浏览器 WASM / IndexedDB（M6）与滚动 GC／副本退役（M4-S5）不纳入 v1 交付范围；三者的联合架构与分片推进路线已于 2026-12-19 锁定，详见 [WASM 在线端架构设计](wasm-web-learning-design.md)、[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md)、[ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md) 与[多网盘同步与 WASM 在线学习端分片实施计划](multi-cloud-and-wasm-web-plan.md)。
