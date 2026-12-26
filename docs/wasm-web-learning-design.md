# WASM 在线学习端架构设计与一手资料评估

日期：2026-12-19。状态：已通过架构访谈（Q1–Q17）确认设计基线，架构决策记录见 [ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md) 与 [ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md)，四阶段执行切片见[多网盘同步与 WASM 在线学习端分片实施计划](multi-cloud-and-wasm-web-plan.md)；当前尚未修改运行时代码或数据库迁移。本文基于当前仓库源码（桌面 SQLite schema 24、学习快照 v6、`crates/core` 与 `crates/sync`）及官方一手规范核验，延续 [产品基线](product.md)、[架构与开发边界](architecture.md)、[开发路线](roadmap.md)、[本地持久化与跨云文件同步设计评估](sync-design.md) 与 [Google Drive 云端同步 v1 规格](google-drive-sync-v1-spec.md)，并遵守 [ADR 0001](adr/0001-separate-bundled-resources-from-learning-data.md)、[ADR 0004](adr/0004-one-vocabulary-record-with-reference-digest-and-notes.md)、[ADR 0005](adr/0005-independent-progress-for-vocabulary-card-types.md)、[ADR 0006](adr/0006-learning-days-and-absolute-review-times.md)、[ADR 0007](adr/0007-windowed-audio-availability.md)、[ADR 0008](adr/0008-selected-word-audio-content-versions.md)、[ADR 0010](adr/0010-grammar-record-identity-independent-of-title.md)、[ADR 0011](adr/0011-imported-vocabulary-can-exist-without-a-dictionary-link.md)、[ADR 0012](adr/0012-user-imported-cefr-grading-overlay.md) 及 [ADR 0013](adr/0013-google-drive-v1-multi-device-sync.md) 的既定边界。

## 1. 总体结论与轻量化架构选型

采用**“同源静态 PWA + 零数据库多提供商控制面 BFF + 浏览器直连网盘数据面 + IndexedDB 严格事务宿主 + 纯 Rust WASM 核心”**方案：

1. **保留并收敛无状态 BFF（仅承载多网盘授权控制面，不中转同步文件）**：使用标准 Web Fetch API 与原生 Web Crypto（`AES-256-GCM` + `HKDF-SHA256`）实现单套轻量 TypeScript 控制面代码（约 250–350 行），同时兼容 **Cloudflare Workers Static Assets** 同源部署与**单容器 Docker**（Node 24 原生 HTTP 静态包装）自部署。BFF **不挂载任何数据库（无 KV、D1、Redis 或 SQLite）**，按 `/api/auth/:provider/{login,callback,token,logout}`（`:provider` 为 `google_drive` | `onedrive`）插件化处理机密客户端 OAuth 2.0 授权码换取、默认拒绝（Fail-Closed）的 OIDC `id_token` 白名单准入、以 AES-256-GCM 封存 `__Host-` `HttpOnly` 会话 Cookie 并按需签发短期内存 `access_token`。同步数据面由浏览器持短期 `access_token` 通过 CORS 直连 Google Drive REST API v3 或 Microsoft Graph OneDrive API [S7][S8][S9][S35]，避免 BFF 承担大文件带宽与 CPU 开销。
2. **复用现有纯 Rust 代码编译至 `wasm32-unknown-unknown`，以 IndexedDB 作为持久化宿主**：不将 C 语言 SQLite（`@sqlite.org/sqlite-wasm`）引入浏览器 [S25]。沿用已在 [#13](evidence/issue-13/README.md) 通过原生／WASM 一致性验证的 [`crates/core`](../crates/core/Cargo.toml)（固定 `fsrs-rs/6.6.2+libm-0.2.16` 与 `chrono-tz` 2025b），将零平台依赖的 [`crates/sync`](../crates/sync/Cargo.toml) 与从 [`crates/storage`](../crates/storage/src/lib.rs) 下沉的纯内存冲突检测、HLC 设置合并、学习日额度汇总及队列排序规则统一编译进同一 WASM 模块；不复制桌面 React 组件树，通过 `WebRuntimeAdapter` 与独立 Web Vite 构建入口产出静态 PWA 包，由浏览器原生 IndexedDB 单事务（`durability: "strict"`）原子持久化业务状态与[事务发件箱（outbox）](../GLOSSARY.md) [S17][S18]。
3. **单活动云盘同步目标与零独立账号体系**：每个[同步副本](../GLOSSARY.md)同一时刻仅绑定单一活动[云盘同步目标](../GLOSSARY.md)（不同时双写多个网盘）；桌面端维持无登录本地优先体验，[在线学习端](../GLOSSARY.md)将“身份认证、访问控制、网盘同步授权”收敛为同一次 Google 或 Microsoft OAuth 2.0 + OpenID Connect 授权流程 [S3][S29][S34]，通过环境变量配置的不可变 `sub`（或已验证邮箱）白名单阻断未授权访问。

```mermaid
flowchart LR
  subgraph Browser["浏览器端 (共享 React UI + WebRuntimeAdapter)"]
    UI["复习 / 笔记 / 冲突裁决 UI"] --> Adapter["WebRuntimeAdapter"]
    Adapter --> WASM["Rust WASM (lexique-core + lexique-sync + 共享合并核心)"]
    Adapter --> IDB[("IndexedDB (业务表 + sync_outbox)")]
  end
  subgraph Edge["同源无状态控制面 BFF (Cloudflare Workers / Docker)"]
    Static["静态外壳 (.html / .js / .wasm / SW)"]
    Auth["/api/auth/:provider/* (PKCE + Fail-Closed 白名单 + AEAD Cookie)"]
  end
  subgraph Clouds["云盘官方端点 (单一活动目标)"]
    OAuth["Google OAuth / Microsoft Entra v2.0"]
    Storage[("Google Drive (drive.file) / OneDrive (approot)")]
  end
  Browser -- "1. 同源加载静态包 & 换取短期 access_token (Cookie)" --> Edge
  Auth -- "2. code / refresh_token + client_secret" --> OAuth
  Adapter -- "3. Authorization: Bearer <access_token> (CORS 直连 JSON/JSONL)" --> Storage
```

### 存储宿主与 WASM 边界取舍：IndexedDB + 纯 Rust WASM vs. SQLite WASM (OPFS)

| 评估维度 | IndexedDB 宿主 + 纯 Rust WASM（已选定） | 官方 `@sqlite.org/sqlite-wasm` (OPFS) [S25] |
| --- | --- | --- |
| 跨源隔离响应头（COOP / COEP） | **无需配置** `COOP` / `COEP`，完全兼容 OAuth 弹窗与标准重定向 | 标准 `opfs` VFS 依赖 `SharedArrayBuffer`，强制要求 `Cross-Origin-Opener-Policy: same-origin` 与 `COEP: require-corp` [S26]，会切断 `window.opener` 并破坏 OAuth 弹窗流 [S2] |
| 多标签页并发 | IndexedDB 原生支持同源多标签页并发读写；配合 `navigator.locks` [S20] 串行化网盘同步与 `BroadcastChannel` [S21] 刷新视图 | `opfs-sahpool` VFS 虽免除 COOP/COEP，但在 Dedicated Worker 初始化时独占 `FileSystemSyncAccessHandle` 锁 [S25]，打开第二个标签页即报锁冲突失败 |
| Rust 工具链与包体开销 | 零 C 工具链依赖；[`crates/core`](../crates/core/src/wasm.rs) 已编译 `wasm32-unknown-unknown`（gzip 约 201 KiB [证据](evidence/issue-13/README.md)），合入 [`crates/sync`](../crates/sync/src/lib.rs) 与纯内存合并规则后整体仍保持百 KB 级 | `wasm32-unknown-unknown` 无 libc／POSIX ABI [S27]；引入 C SQLite WASM 需额外下发约 800 KB–1 MB 二进制及独立 Worker RPC 桥接层 |
| Safari 7 天回收限制 | 受 WebKit ITP 脚本可写存储 7 天未交互清理约束（安装至主屏幕 PWA 后豁免）[S22][S24] | OPFS 同样属于脚本可写存储，受**完全相同**的 7 天清理规则约束 [S22] |

## 2. 无状态 BFF 层评估：保留、收敛与多网盘统一契约

### 2.1 为什么继续保留无状态 BFF（而非退化为纯静态 SPA 或升级为有状态后端）

对照 Google Identity Services 官方规范 [S1][S2]、Microsoft Identity Platform 令牌生命周期规范 [S34] 与 IETF RFC 10017（BCP 212）[S13]：

1. **纯静态 SPA（无 BFF）在双网盘下的令牌硬伤**：
   - **Google 侧**：浏览器公开客户端（`initTokenClient`）**绝不下发 `refresh_token`**，`access_token` 每 **1 小时（3,599 秒）** 过期且续期依赖用户手势弹窗 [S1]；
   - **Microsoft / OneDrive 侧**：虽然 Entra v2.0 允许 SPA 公开客户端使用 PKCE 获取 `refresh_token`，但官方硬性将该 `refresh_token` 总寿命锁死在 **24 小时**（不可通过策略延长），而服务端机密客户端（Confidential Web App）享有 **90 天滚动续期** [S34]；
   - 纯静态站点完全缺乏服务端准入边界，无法执行访问者白名单拦截。
2. **有状态后端（BFF + KV / D1 / PostgreSQL / Redis）的不必要负担**：
   - 引入会话数据库迫使自部署者维护数据库容器与卷备份，也在云平台上引入供应商特定存储绑定，偏离轻量化设计。
3. **收敛后的“零数据库多提供商控制面 BFF”优势**：
   - **会话零落库**：将 `{ provider, sub, email, refresh_token, iat, exp, kid }` 使用服务端主密钥（`COOKIE_SEALING_KEY`）经 HKDF 派生的 **AES-256-GCM** 子密钥密封为 `__Host-lexique_session` Cookie（`HttpOnly; Secure; Path=/; SameSite=Lax`）[S15][S28]。Base64URL 编码后总长约 **450–600 字节**，远低于 RFC 6265 §6.1 规定的 4,096 字节上限 [S14]。
   - **带宽零中转**：Google Drive REST v3（`www.googleapis.com`）[S7][S8][S9] 与 Microsoft Graph OneDrive REST API（`graph.microsoft.com/v1.0`）[S35] 均官方支持浏览器 CORS `fetch` + `Authorization: Bearer <access_token>`。同步 JSON/JSONL 文件直接由浏览器与对应网盘传输，BFF 仅执行 `< 2 ms` CPU 的 Cookie 解封与令牌刷新。
   - **单套代码双运行时（Cloudflare Workers vs. Docker）**：采用标准 Fetch Handler + `crypto.subtle` TypeScript 实现，Cloudflare 直接作为 Worker 挂载 Static Assets 同源运行（免费层静态请求不限量、单文件上限 25 MiB，Worker 10 万次/天）[S10]；Docker 使用轻量 Node 24 原生 HTTP 容器包装同一 Handler 并托管静态产物，零代码分叉。

### 2.2 三种拓扑方案取舍对比

| 方案 | 架构组成 | 优势 | 劣势与决策结论 |
| --- | --- | --- | --- |
| **方案 A（已选定）：同源静态托管 + 零状态多网盘控制面 BFF + 浏览器直连网盘** | Cloudflare Workers Static Assets（或 Docker 单容器）托管静态包 + `/api/auth/:provider/*` AEAD Cookie BFF | Google 长期续期、OneDrive 90 天滚动续期均无弹窗；无任何服务端数据库；同步大文件不经 BFF；同源规避跨域 Cookie 与 Safari CNAME 7 天降级 [S23] | 无法在不轮换服务端主密钥或撤销网盘授权的前提下单独废止单枚未过期 Cookie（私有自部署完全可接受） |
| **方案 B：纯静态 SPA** | 仅前端 + WASM，直调 Google `initTokenClient` / Microsoft SPA PKCE | 零服务端代码 | Google 每 1 小时弹窗重登、OneDrive 每 24 小时重走重定向流；无服务端白名单拦截 |
| **方案 C：全代理有状态 BFF（含 KV / D1 / SQLite 会话与同步代理）** | 后端数据库存储令牌并代拉代推网盘文件 | 支持单会话即时踢出与关浏览器后台任务 | 引入数据库运维与云厂商绑定，放大文件传输延迟与带宽滥用攻击面 |

## 3. 四大核心设计问题与多网盘扩展方案

### 3.1 数据同步：同步范围、多网盘适配、时机、冲突与安全

#### （1）同步数据范围：100% 复用跨云文件协议 v1（`protocol_version: 1`）

云端 JSON / JSONL 载荷保持与 [`crates/sync/src/model.rs`](../crates/sync/src/model.rs) 及 [Google Drive 云端同步 v1 规格 §1.3](google-drive-sync-v1-spec.md#13-同步数据清单) 完全一致，不因新增在线端或 OneDrive 改动云端文件格式：

- **双向同步范围（用户学习数据 + 核心调度设置）**：
  - **生词记录**：NFC **标准词头**、**逻辑引用**、**微型兜底摘要**（含 `CoreSense` 法／英／中释义、音标与名词性别）、**导入来源**、**独立笔记**、有序**复习例句**及逐句出处。依托 [ADR 0004](adr/0004-one-vocabulary-record-with-reference-digest-and-notes.md) 的微型兜底摘要，在线端**无需下载数十 MB 词典文件**即可完整渲染卡片正背面与生词详情。
  - **语法记录与学习分类**：语法标题、正文、唯一交换身份 `exchange_id`（[ADR 0010](adr/0010-grammar-record-identity-independent-of-title.md)）、**语法问答卡**题面／答案、**学习分类**与多归属边集。
  - **复习与排程**：**识义卡**、**听音卡**、**语法问答卡**的稳定 `sync_id`、独立 FSRS `CardState`（[ADR 0005](adr/0005-independent-progress-for-vocabulary-card-types.md)）、**暂停复习**状态、完整评分与撤销历史（保留原始评分时刻、IANA 时区、`learning_day`、额度类型及固定模型参数，遵守 [ADR 0006](adr/0006-learning-days-and-absolute-review-times.md)）、`retained_review_usage`／`deleted_grammar_operations`、`sync_tombstones`（含 `generation` 屏障）、`identity_aliases` 及显式 `sync_conflicts`。
  - **5 项核心调度设置**：目标保持率、**新卡额度**、**复习额度**、新卡忽略复习上限开关、收藏自动加卡开关（按字段 HLC LWW 合并）。
- **明确不同步的数据（保持浏览器轻量与凭据隔离）**：
  - 界面语言、三套主题（`neo_ink` / `e_ink` / `gray_eink`）、WPM 语速、当前复习分类筛选范围（`review-scope`）、队列游标与最近查词记录。
  - 内置 SQLite 词典／变位／词频库、自定义 MDX/MDD、自选 FLELex CEFR 叠层（[ADR 0012](adr/0012-user-imported-cefr-grading-overlay.md)）、本地 OCR 模型、桌面端 Ogg Opus 语音缓存，以及 OAuth 令牌、BFF Cookie 与第三方 AI／翻译密钥。

#### （2）单活动云盘同步目标与 Google Drive / OneDrive 具体实现差异

每个同步副本同一时刻仅绑定单一活动**云盘同步目标**（不跨多云同时双写，换云须先断开原连接并在目标网盘走显式引导，见 [ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md)）。业务层共享同一套 `RemoteSyncStore`（`list` / `get` / `put_immutable`），底层网盘差异收敛于各自适配器：

| 差异维度 | Google Drive 适配器（已上线桌面 v1，扩展至 Web） | OneDrive / Microsoft Graph 适配器（M4-S4 双端接入） |
| --- | --- | --- |
| **最小 OAuth 权限** | `openid email https://www.googleapis.com/auth/drive.file`（仅限本应用创建的文件）[S5] | 桌面：`Files.ReadWrite.AppFolder offline_access`（仅限 `/me/drive/special/approot`，不请求 ID token 或 `User.Read`，以 `approot` `drive_id` 绑定账号）；Web BFF：`openid email profile offline_access Files.ReadWrite.AppFolder`（用于 OIDC 身份核验）[S35] |
| **桌面与在线端跨端共享条件** | 同一 **Google Cloud Project** 下分别创建 *Desktop app*（需 `Client ID + Secret`）与 *Web application*（需 `Client ID + Secret`）两个 Client ID [S6] | 同一 **Microsoft Entra 应用注册**（`/common` 端点支持个人与工作／学校账号）下同时登记桌面 `http://localhost` 公开流（**仅需 `Application ID`，无 `Client Secret`**）与 Web BFF 回调（需 `Client Secret`）[S36] |
| **数据集目录发现** | 按 `appProperties(lexique_role='dataset_root')` 查询可见专用文件夹（默认 `Lexique Sync`） | OneDrive 不支持自定义 `appProperties` 过滤；约定 **`approot`（用户网盘 `/OneDrive/Apps/<应用名>/`）下的每个一级子目录**为一个候选数据集目录（如 `approot:/default/dataset.json`），通过 `approot/children` 发现 |
| **不可变对象幂等上传** | 先调 `files.generateIds` 预生成并落盘 `file_id`，再 `multipart` 上传，遇 `409` 按 `file_id` 核对 [S8] | 无预分配 ID 接口；利用协议相对路径全局不可变的特性，$\le 4\text{ MiB}$ 使用带不覆盖条件头（如 `If-Match: "0"` / `If-None-Match`）的简单 `PUT` 或统一走 `createUploadSession`（`item: { "@microsoft.graph.conflictBehavior": "fail" }`），$> 4\text{ MiB}$ 持久化 `uploadUrl` 按 **320 KiB 整数倍**分块续传（向预签名 `uploadUrl` 发送 `PUT` 时严禁附带 `Authorization` 头）[S35] |
| **下载与完整性哈希** | `alt=media` + `Bearer` 头拉取字节，核对元数据 `sha256Checksum` 并计算 SHA-256 [S9] | 浏览器端禁止对带 `Bearer` 的 `/content` 跟随跨源 `302` 重定向，须先读 `@microsoft.graph.downloadUrl` 元数据再**无 `Authorization` 头**直拉字节 [S37]；遇 `409/412` 或下载时统一以**回读实际字节在 WASM/Rust 计算 SHA-256** 为权威依据（不依赖 `quickXorHash`） |
| **增量变更发现** | `changes.list`（`pageToken` 失效 `410/400` 时回退目录重扫） | `/me/drive/special/approot:/<dataset_dir>:/delta`（`deltaLink` 失效 `410` 时回退目录分页重扫）[S35] |

#### （3）在线端同步时机与无保留目录覆盖保护

1. **写入即刻严格落盘**：评分、撤销或保存笔记先在 WASM 完成排程与协议记录构造，再在单个 IndexedDB `readwrite` 事务（显式 `{ durability: "strict" }` [S18]）内原子提交业务状态与 `sync_outbox`。**仅在 `transaction.oncomplete` 后确认保存成功** [S17]，翻卡零网络阻塞。
2. **积极短防抖推送与前台节流拉取**：
   - **拉取**：冷启动、切回前台（`visibilitychange === "visible"`，60 秒节流）、`online` 网络恢复及手动“立即同步”时执行；
   - **推送**：本地新增 `sync_outbox` 后按 **15 秒空闲防抖**、**累计满 10 次评分**或**当日复习队列完成**立即冻结批次并按“先传全部 `oplogs/*.jsonl` → 校验 → 最后传 `commits/*.json`”发布；切后台（`visibilitychange === "hidden"`）尽力冲刷一次；当存在未上传操作关闭标签页时触发原生 `beforeunload` 离开提醒。
3. **多标签页单写者协调**：通过 `navigator.locks.request("lexique-sync-cycle", { ifAvailable: true }, ...)` [S20] 保证同源多标签页至多一个活动同步写者，完成后经 `BroadcastChannel("lexique-state")` [S21] 广播刷新其他标签页。
4. **双向快照互导与破坏性替换前的一键 JSON 快照兜底**：由共享纯 Rust WASM 统一负责 `LearningSnapshot v6` 的严格校验与空音频／目录元数据补全；网页端支持导出裸 `.json` 快照、导入裸 `.json` 及直接提取桌面 `.lexique-backup` Stored ZIP 内的 `learning-snapshot.json`（忽略音频字节），桌面端「备份与恢复」预览也同步支持直接导入网页导出的无内嵌音频裸 `.json` 快照。因浏览器无桌面 `retained-restores/` 本地磁盘保留目录，当 IndexedDB 非空（尤其 `pending > 0`）且用户执行“用云端替换本机”“切换账号清库”或“退役副本重新配对”时，弹窗明确列出本机记录数与未同步条数，主按钮提供**“先下载 JSON 学习快照备份并继续”**，次级入口须显式勾选确认才允许直接清空或覆盖。

#### （4）冲突处理、跨时区额度与同步安全

- **共享纯 Rust 合并状态机**：桌面端与在线端共用同一套 Rust 冲突检测与裁决规则（[v1 规格 §4.2](google-drive-sync-v1-spec.md#42-合并与显式冲突矩阵)），复用 [`sync-conflicts.tsx`](../apps/desktop/src/sync-conflicts.tsx) 界面支持 `card_progress`（二选一保留分支，不重跑 FSRS）、`note_content`、`headword_merge` 与 `category_rename` 在线裁决；跨端每日额度按各评分原始记录的 `learning_day`（[ADR 0006](adr/0006-learning-days-and-absolute-review-times.md)）汇总，离线超额保留历史并归零当日剩余额度。
- **完整性与隐私边界**：下载文件全部经 WASM `lexique_sync::verify_object` 校验路径、上限、行数与 SHA-256，外部篡改触发**同步介质异常**隔离；首期保持 `encryption: "none"` 与桌面端零迁移互通，且因文件流不经 BFF，操作者服务端本身无法接触同步明文，后续可按需启用 `dataset.json` 预留的 `encryption` 口令端到端加密扩展位。

### 3.2 功能边界：在线端与本地桌面端分工

定位分工为：**本地桌面端作为“重资源离线查询、采集、合成与全功能编辑中枢”，WASM 在线端作为“免安装、秒开、跨设备随身复习与轻量笔记伴侣”**。

| 功能模块 | 本地桌面端（Tauri / Rust / SQLite） | WASM 在线学习端（React / IndexedDB / WASM） | 边界与确认细则 |
| --- | --- | --- | --- |
| **闪卡复习（识义卡 / 语法问答卡）** | 完整支持 | **完整支持（核心必选）** | 复用 `lexique-core` WASM FSRS 6.6.2、每日额度、分类范围筛选、暂停／恢复与跨刷新一级**撤销评分**；直接展示冻结的**微型兜底摘要**（或无词典笔记提示，见 [`review-cards.tsx`](../apps/desktop/src/review-cards.tsx)） |
| **听音卡与单词发音** | Supertonic 3 离线 CPU 合成 + 200 MiB 本地 Ogg Opus 缓存（[ADR 0008](adr/0008-selected-word-audio-content-versions.md)） | **默认自动暂缓（保留进度）+ 设置页可选开启浏览器法语语音** | 遵守未实际播放禁评规则（[ADR 0007](adr/0007-windowed-audio-availability.md)）；开启 `Web Speech API`（匹配规范化法语前缀 `fr`，优先 `fr-FR` / `fr_FR`）时仅在当前卡触发 `onstart` 后解锁评分并提示非桌面原声；首期不接付费在线 TTS 也不做网盘音频同步 |
| **生词本、语法笔记与学习分类** | 完整创建、词典摘录、编辑、批量归类、CSV/MD/ZIP 导入导出 | **浏览、去重音搜索、分类管理、编辑既有记录及新建无词典关联生词／语法笔记** | 依托 [ADR 0011](adr/0011-imported-vocabulary-can-exist-without-a-dictionary-link.md) 允许 `reference: null, digest: []`；**在线端“加入复习”与桌面一致同时创建识义卡与听音卡**（听音卡同步回桌面后自动进入缺音频待生成／修复链路） |
| **云盘同步、冲突裁决与备份** | Google Drive / OneDrive 后台同步 + 自定义凭据高级设置 + 原生 `.lexique-backup` ZIP 与裸 `.json` 快照恢复 | **完整支持多网盘同步、首次连接引导、冲突裁决 + 纯前端 `.json` 导出及 `.json` / `.lexique-backup` 恢复** | 在线端不设前端填写 OAuth `Client Secret` 表单，仅展示 BFF `GET /api/auth/providers` 返回的可用网盘与脱敏客户端 ID 摘要供核对 |
| **PWA 离线静态外壳** | 原生离线桌面可执行程序 | **Service Worker 同源静态外壳预缓存 + 可控手动刷新提示** | 仅预缓存 HTML / JS / CSS / `.wasm` / 子集字体，支持断网打开页面对本地已缓存卡片离线评分；不静默强刷页面，不依赖 iOS Safari 不支持的 Background Sync API |
| **内置词典、23 区块变位、跨应用取词、多引擎 OCR 与 AI 配置** | 完整支持 | **仅桌面端（在线端明确裁剪）** | 省去 C `rusqlite`／`mdictlib`、数十 MB 词库／OCR 权重及前端长期第三方 AI 密钥暴露风险，保持首屏百 KB 级秒开 |

### 3.3 鉴权：私有自部署身份验证与 Fail-Closed 白名单

在线端定位为**个人／小范围私有自部署**，不引入任何用户数据库或独立 Passkeys 注册表（避免服务端有状态存储与二次登录 [S30]），直接将所选网盘（Google / Microsoft）的 OAuth 2.0 (PKCE) + OIDC 登录合一作为身份与同步授权入口：

```mermaid
sequenceDiagram
  participant U as 浏览器 (PWA / WASM)
  participant B as 无状态 BFF (/api/auth/:provider/*)
  participant IdP as Google OAuth / Microsoft Entra v2.0
  U->>B: 1. GET /api/auth/:provider/login (顶级导航)
  B-->>U: 2. Set-Cookie: __Host-lexique_oauth=AEAD(provider, state, verifier, exp)<br/>302 Redirect -> IdP 授权页
  U->>IdP: 3. 用户确认最小范围授权 (drive.file 或 Files.ReadWrite.AppFolder)
  IdP-->>U: 4. 302 Redirect -> /api/auth/:provider/callback?code=...&state=...
  U->>B: 5. 携带 __Host-lexique_oauth 访问 callback
  B->>IdP: 6. 校验 provider/state -> POST /token (code + verifier + client_secret)
  IdP-->>B: 7. 返回 access_token + refresh_token + id_token
  B->>B: 8. 校验 id_token 签名/声明及环境变量白名单 (Fail-Closed)<br/>未配置或未命中则销毁令牌并返回 403
  B-->>U: 9. 仅写入 __Host-lexique_refresh-<session_id>=AEAD(provider, sub, refresh_token, exp)<br/>不清理登录锚点与临时 __Host-lexique_oauth（由下次登录覆盖、显式退出清理或到期失效）<br/>302 Redirect -> /
  U->>B: 10. POST /api/auth/:provider/token (Header: X-Lexique-CSRF: 1)
  B->>IdP: 11. 解封 Cookie、复核白名单 -> grant_type=refresh_token
  B-->>U: 12. JSON 返回短期 access_token (仅存 JS 闭包内存，绝不落盘)
```

- **Fail-Closed 默认拒绝白名单与固定 `PUBLIC_ORIGIN`**：BFF 强制通过显式环境变量 `PUBLIC_ORIGIN` 构造 OAuth `redirect_uri` 与核验 `Origin`（防止反向代理 HTTP 降级或 `Host` 头投毒），并在 10 分钟临时密封 Cookie 中绑定 `{ provider, state, code_verifier, nonce, exp }`。按提供商支持 `ALLOWED_GOOGLE_SUBS` / `ALLOWED_GOOGLE_EMAILS`（要求 `email_verified === true`）与 `ALLOWED_MICROSOFT_SUBS` / `ALLOWED_MICROSOFT_EMAILS`（按 Entra `/common` 多租户规则校验动态租户 `iss` 签名与声明）。**若操作者未为某提供商配置任何白名单环境变量，BFF 默认拒绝该提供商一切登录并返回明确的配置缺失错误**。
- **可选边缘门禁叠加**：Cloudflare 部署可零代码在域名最前层开启免费的 **Cloudflare Zero Trust Access（$\le 50$ 用户）**[S12]，在边缘直接拦截未授权请求对静态 `.wasm`／`.js` 的访问。

### 3.4 安全与滥用防范（无本地账号前提下）

| 威胁场景 | 具体防护机制 | 关键工程边界 |
| --- | --- | --- |
| **陌生人盗刷认证接口或耗尽 OAuth 配额** | 1. 边缘／进程级限流（Cloudflare Workers `ratelimit` 绑定 + WAF，或 Docker 内存令牌桶）[S11]：`login/callback` 按 IP 限流（如 10 次/分钟），`token` 按 `(provider, sub)` + IP 限流（如 12 次/小时），超限返回 `429`；<br/>2. Fail-Closed 白名单未命中立即销毁令牌并返回 `403`。 | 同步文件数据流直连网盘官方端点不经 BFF，无法利用 BFF 发起大带宽放大攻击 |
| **同浏览器切换网盘或切换账号导致学习库串库** | IndexedDB `sync_state` 在首次连接时持久强绑定 `(provider, account_sub, dataset_id, remote_root_id)`；当会话返回的 `(provider, sub)` 与本地已绑定身份不一致时，**硬性阻断读写与同步**，强制要求先下载 JSON 快照或勾选确认清空本机缓存。 | Google `drive.file` 与 OneDrive `Files.ReadWrite.AppFolder` 在云端均按用户账号与应用身份物理隔离 |
| **跨站请求伪造（CSRF）盗用会话 Cookie** | 四层无状态防护：① `__Host-` Cookie 前缀（强制 `Secure`、`Path=/`、禁子域注入）[S16]；② `SameSite=Lax`；③ 校验 `Sec-Fetch-Site: same-origin` 与精确 `Origin`；④ 所有 `POST /api/*` 强制要求自定义头 `X-Lexique-CSRF: 1`。 | 前后端严格同源部署，BFF 不开放跨源 `Access-Control-Allow-Origin` |
| **前端 XSS 窃取令牌** | `refresh_token` 密封于 `HttpOnly` AEAD Cookie（每次全新 96-bit 随机 IV，绑定 `cookie_name \| version` 为 AAD [S28]）；短期 `access_token` 仅存模块私有闭包内存（严禁写入 `localStorage` / IndexedDB，登出／断开时同步清空持久化的预签名 `uploadUrl`）；启用严格 CSP（`script-src 'self' 'wasm-unsafe-eval'`，`connect-src 'self' https://www.googleapis.com https://graph.microsoft.com https://*.files.1drv.com https://*.1drv.com https://*.sharepoint.com` 并支持可选环境变量 `EXTRA_CONNECT_SRC` 追加企业自定义 SharePoint 域名）。 | 在线端首期不加载外部自定义 MDX HTML，消除第三方词典富文本注入面 |
| **公共设备遗留学习数据与副本克隆碰撞** | 登录页提供**“公共设备临时模式”**开关（绑定 `sessionStorage` 会话哨兵，登出清理并在异常关闭后下次启动挂载界面前立即检测隔离删库），设置页提供一键**“退出并清空本机学习缓存”**；每个新浏览器环境生成独立 128-bit `replica_id`，收到同 `op_id` 不同 SHA-256 立即熔断同步。 | 延续桌面端副本克隆检测边界 |

## 4. 设计阶段已锁定的关键工程陷阱与应对

1. **Safari / iOS ITP 7 天脚本存储清理与主屏幕 PWA 分区隔离** [S22][S23][S24]：
   - 普通 Safari 标签页连续 7 个活跃使用日未交互会清理 IndexedDB；在线端启动后调用 `navigator.storage.persist()` 并透明展示持久性状态 [S19]，配合 15 秒短防抖积极上传与标准 `manifest.webmanifest`（`display: "standalone"`，主屏幕 Web App 豁免 7 天清理）。
   - 因 iOS 主屏幕 PWA 与普通 Safari 标签页拥有**彼此隔离的独立 IndexedDB 分区**，首次引导在移动端 Safari 明确提示“如需添加到主屏幕长期使用，请先添加主屏幕再登录同步”；且前后端共享同一主机名，彻底规避跨子域 CNAME 被 Safari 降级为 7 天 Cookie [S23]。
2. **Google Cloud “Testing” 模式 7 天令牌过期与 Microsoft Entra 混合客户端配置** [S4][S36]：
   - Google `drive.file` 属非敏感权限，自部署文档明确指引将 Google OAuth 同意屏幕发布为 `In production` 以解除 `Testing` 模式下的 7 天 `refresh_token` 硬性过期（缺失 `refresh_token` 时自动追加 `prompt=consent` 重试）；
   - OneDrive 同一 Entra 应用注册须同时将 Web BFF 回调配在 `Web` 平台、将桌面 `http://localhost` 配在 `Mobile and desktop applications` 平台并开启 `Allow public client flows = Yes`，避免触发 `AADSTS7000218` 公开／机密客户端冲突 [S36]。
3. **移动端小分段检查点补建与浏览器“幽灵副本”退役（衔接阶段 4 / M4-S5）**：
   - 在线端同样实现满 **2,000 条操作或 50 个 oplog 分段**自动生成并发布一致**同步检查点**，确保新浏览器冷启动拉取文件数始终有界；
   - 各副本在 `acks/<replica_id>/` 元数据中附带非敏感平台标签（`windows` / `macos` / `web` 与最近同步时间）；**绝不按离线时长自动踢出设备**。用户在设置页显式手动退役已废弃浏览器副本时，通过新增不可变对象将数据集协议推进至 `protocol_version: 2` 与 `epoch + 1`（使未升级的 v1 客户端通过 `UnsupportedVersion(2)` 安全进入 `upgrade_required` 而非误报介质篡改隔离）；被退役旧设备晚归时暂停上传并先引导备份导出，再直接复用首次连接对账引擎执行“轮换新 `replica_id` 与最新 `epoch` `Merge` 合并裁决”或“`ReplaceLocal` 替换本机”；仅在当前 `epoch` 所有活跃副本均持久 `ack` 后执行滚动 GC，并始终保留“最新检查点 + 上一检查点 + 两者间增量链”。

## 5. 已知限制与前置门槛

- **本次仅交付设计、ADR 与实施规划**：当前尚未合入 Schema 25 迁移、WASM 合并引擎、IndexedDB 宿主、BFF 或 OneDrive 适配器代码，[验证记录](verification.md) 的现有运行结论保持不变。
- **普通浏览器标签页离线保留上限**：未安装为主屏幕 PWA 的 Safari 标签页仍受 7 天未交互清理限制，界面不得将其宣称为等同桌面本地 SQLite 文件的永久离线存储。
- **无状态会话吊销粒度**：零数据库 AEAD Cookie 不支持服务端单点即时吊销单枚未过期 Cookie，紧急吊销须轮换 `COOKIE_SEALING_KEY` 或在网盘账号安全设置中撤销应用授权。
- **跨项目／跨应用注册隔离**：自部署者若自行创建 Google Cloud Project 或 Microsoft Entra 应用注册，桌面端必须在「设置 → 云端同步 → 高级设置」填入同一 Google 项目下的 Desktop Client ID+Secret 或同一 Entra 应用的 `Application (client) ID`，否则双端无法共享网盘应用目录。

## 6. 一手来源

### 仓库内源码与架构记录

- 共享 FSRS WASM 入口与一致性报告：[`crates/core/src/wasm.rs`](../crates/core/src/wasm.rs)、[#13 验证记录](evidence/issue-13/README.md)
- 云无关同步协议与严格流式校验：[`crates/sync/Cargo.toml`](../crates/sync/Cargo.toml)、[`crates/sync/src/model.rs`](../crates/sync/src/model.rs)、[`crates/sync/src/codec.rs`](../crates/sync/src/codec.rs)、[`crates/sync/src/checkpoint.rs`](../crates/sync/src/checkpoint.rs)、[`crates/sync/src/remote.rs`](../crates/sync/src/remote.rs)
- 桌面端同步表迁移与冲突引擎：[`crates/storage/migrations/0022_sync.sql`](../crates/storage/migrations/0022_sync.sql)、[`crates/storage/migrations/0023_sync_engine.sql`](../crates/storage/migrations/0023_sync_engine.sql)、[`crates/storage/migrations/0024_sync_runtime.sql`](../crates/storage/migrations/0024_sync_runtime.sql)、[`crates/storage/src/sync_engine.rs`](../crates/storage/src/sync_engine.rs)
- 桌面端 Google Drive 适配与前端契约：[`apps/desktop/src-tauri/src/google_drive/store.rs`](../apps/desktop/src-tauri/src/google_drive/store.rs)、[`apps/desktop/src-tauri/src/google_drive/oauth.rs`](../apps/desktop/src-tauri/src/google_drive/oauth.rs)、[`apps/desktop/src/platform/runtime.ts`](../apps/desktop/src/platform/runtime.ts)、[`apps/desktop/src/platform/sync.ts`](../apps/desktop/src/platform/sync.ts)、[`apps/desktop/src/review-cards.tsx`](../apps/desktop/src/review-cards.tsx)

### 外部官方规范与文档

- S1：[Google Identity Services — Use the Token Model](https://developers.google.com/identity/oauth2/web/guides/use-token-model)、[Choose an Authorization Model](https://developers.google.com/identity/oauth2/web/guides/choose-authorization-model)
- S2：[Google Identity Services — Use the Code Model](https://developers.google.com/identity/oauth2/web/guides/use-code-model)
- S3：[Google OAuth 2.0 for Web Server Applications](https://developers.google.com/identity/protocols/oauth2/web-server)
- S4：[Using OAuth 2.0 to Access Google APIs — Refresh Token Expiration](https://developers.google.com/identity/protocols/oauth2#expiration)、[Google Cloud OAuth API Verification FAQs](https://support.google.com/cloud/answer/10311615)
- S5：[Google Drive API — Choose Scopes (`drive.file`)](https://developers.google.com/workspace/drive/api/guides/api-specific-auth)、[Files Resource (`isAppAuthorized`, `appProperties`)](https://developers.google.com/workspace/drive/api/reference/rest/v3/files)
- S6：[Google Cloud Console Help — Setting up OAuth 2.0](https://support.google.com/cloud/answer/6158849)、[Google Picker API Overview (`setAppId` Project Number)](https://developers.google.com/workspace/drive/picker/guides/overview)
- S7：[Google OAuth 2.0 for Client-Side Web Applications (CORS Support)](https://developers.google.com/identity/protocols/oauth2/javascript-implicit-flow)、[Google API JS Client CORS Guide](https://github.com/google/google-api-javascript-client/blob/master/docs/cors.md)
- S8：[Google Drive API — Upload File Data](https://developers.google.com/workspace/drive/api/guides/manage-uploads)
- S9：[Google Drive API — Download & Export Files (`alt=media` Bearer Header)](https://developers.google.com/workspace/drive/api/guides/manage-downloads)
- S10：[Cloudflare Workers Limits](https://developers.cloudflare.com/workers/platform/limits/)、[Cloudflare Workers Static Assets](https://developers.cloudflare.com/workers/static-assets/)、[Cloudflare Workers Secrets](https://developers.cloudflare.com/workers/configuration/secrets/)
- S11：[Cloudflare Workers Rate Limiting Binding](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/)、[Cloudflare WAF Rate Limiting Rules](https://developers.cloudflare.com/waf/rate-limiting-rules/)、[RFC 6585 §4 (`429 Too Many Requests`)](https://datatracker.ietf.org/doc/html/rfc6585#section-4)
- S12：[Cloudflare Zero Trust Account Limits (50-user Free Plan)](https://developers.cloudflare.com/cloudflare-one/account-limits/)、[Validate Access JWTs](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/validating-json/)
- S13：[IETF RFC 10017 (BCP 212) — OAuth 2.0 for Browser-Based Applications](https://datatracker.ietf.org/doc/html/rfc10017)、[IETF RFC 9700 (BCP 240) — OAuth 2.0 Security Best Current Practice](https://datatracker.ietf.org/doc/html/rfc9700)
- S14：[IETF RFC 6265 §6.1 — Cookie 4,096-Byte Implementation Limits](https://datatracker.ietf.org/doc/html/rfc6265#section-6.1)
- S15：[IETF RFC 7636 — Proof Key for Code Exchange (PKCE)](https://datatracker.ietf.org/doc/html/rfc7636)、[IETF RFC 7516 — JSON Web Encryption (JWE)](https://datatracker.ietf.org/doc/html/rfc7516)
- S16：[MDN `Set-Cookie` (`__Host-`, `HttpOnly`, `SameSite`)](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie)、[W3C Fetch Metadata Request Headers (`Sec-Fetch-Site`)](https://w3c.github.io/webappsec-fetch-metadata/)
- S17：[W3C Indexed Database API 3.0](https://w3c.github.io/IndexedDB/)、[MDN `IDBTransaction` `complete` Event](https://developer.mozilla.org/en-US/docs/Web/API/IDBTransaction/complete_event)
- S18：[MDN `IDBTransaction.durability` (`strict` vs `relaxed`)](https://developer.mozilla.org/en-US/docs/Web/API/IDBTransaction/durability)
- S19：[WHATWG Storage Standard](https://storage.spec.whatwg.org/)、[MDN `StorageManager.persist()`](https://developer.mozilla.org/en-US/docs/Web/API/StorageManager/persist)
- S20：[W3C Web Locks API](https://w3c.github.io/web-locks/)、[MDN Web Locks API](https://developer.mozilla.org/en-US/docs/Web/API/Web_Locks_API)
- S21：[WHATWG HTML Standard — `BroadcastChannel`](https://html.spec.whatwg.org/multipage/web-messaging.html#broadcasting-to-other-browsing-contexts)
- S22：[WebKit Tracking Prevention Policy](https://webkit.org/tracking-prevention/)、[WebKit — Full Third-Party Cookie Blocking and More (7-Day Script-Writable Storage Cap & Home Screen Exemption)](https://webkit.org/blog/10218/full-third-party-cookie-blocking-and-more/)
- S23：[WebKit — CNAME Cloaking and Bounce Tracking Defense](https://webkit.org/blog/11338/cname-cloaking-and-bounce-tracking-defense/)
- S24：[WebKit — Updates to Storage Policy (Safari 17 Quotas & `persist()`)](https://webkit.org/blog/14403/updates-to-storage-policy/)、[MDN Web App Manifest `display: standalone`](https://developer.mozilla.org/en-US/docs/Web/Manifest/display)
- S25：[Official SQLite WASM Persistent Storage Options (`opfs` vs `opfs-sahpool`)](https://sqlite.org/wasm/doc/trunk/persistence.md)、[WHATWG File System Standard (`FileSystemSyncAccessHandle`)](https://fs.spec.whatwg.org/)
- S26：[MDN `Cross-Origin-Opener-Policy`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Cross-Origin-Opener-Policy)、[MDN `Window.crossOriginIsolated`](https://developer.mozilla.org/en-US/docs/Web/API/Window/crossOriginIsolated)
- S27：[Rust `rustc` Platform Support — `wasm32-unknown-unknown`](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html)
- S28：[W3C Web Cryptography API](https://www.w3.org/TR/WebCryptoAPI/)、[MDN `SubtleCrypto.encrypt()` (AES-GCM)](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/encrypt#aes-gcm)、[NIST SP 800-38D (GCM IV & AAD Requirements)](https://csrc.nist.gov/pubs/sp/800/38/d/final)
- S29：[Google OpenID Connect Specification (`id_token`, `sub`, `jwks_uri`)](https://developers.google.com/identity/openid-connect/openid-connect)
- S30：[W3C Web Authentication (WebAuthn) Level 2](https://www.w3.org/TR/webauthn-2/)
- S31：[Web Speech API Specification](https://webaudio.github.io/web-speech-api/)
- S32：[MDN `HTMLMediaElement.play()` & Autoplay Rejections](https://developer.mozilla.org/en-US/docs/Web/API/HTMLMediaElement/play)
- S33：[WebKit — Features in Safari 18.4 (Ogg Opus Support)](https://webkit.org/blog/16574/webkit-features-in-safari-18-4)
- S34：[Microsoft Identity Platform — Refresh Tokens in the Microsoft Identity Platform (24-Hour SPA Limit vs. 90-Day Confidential Client)](https://learn.microsoft.com/en-us/entra/identity-platform/refresh-tokens)
- S35：[Microsoft Graph — Approot Special Folder (`Files.ReadWrite.AppFolder`)](https://learn.microsoft.com/en-us/graph/api/drive-get-specialfolder?view=graph-rest-1.0)、[Resumable File Upload (`createUploadSession`)](https://learn.microsoft.com/en-us/graph/api/driveitem-createuploadsession?view=graph-rest-1.0)、[DriveItem Delta](https://learn.microsoft.com/en-us/graph/api/driveitem-delta?view=graph-rest-1.0)
- S36：[Microsoft Identity Platform — Public and Confidential Client Apps](https://learn.microsoft.com/en-us/entra/identity-platform/msal-client-applications)、[Redirect URI (Reply URL) Restrictions (`http://localhost` Dynamic Port)](https://learn.microsoft.com/en-us/entra/identity-platform/reply-url)
- S37：[Microsoft Graph — Download DriveItem Contents (`@microsoft.graph.downloadUrl` vs. CORS `302` Redirect on `/content`)](https://learn.microsoft.com/en-us/graph/api/driveitem-get-content?view=graph-rest-1.0)
