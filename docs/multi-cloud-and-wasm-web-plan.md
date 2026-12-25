# 多网盘同步与 WASM 在线学习端分片实施计划

日期：2026-12-19。状态：已通过设计树访谈（Q1–Q17）锁定全部范围，拆分为父规格 [#276](https://github.com/zardonc/lexique/issues/276) 与 18 张子工单（[#277](https://github.com/zardonc/lexique/issues/277)–[#294](https://github.com/zardonc/lexique/issues/294)），并完成跨层协议、依赖与底层接口审查对齐。对应设计基线见 [WASM 在线学习端架构设计与一手资料评估](wasm-web-learning-design.md)、[Google Drive 云端同步 v1 规格](google-drive-sync-v1-spec.md) 与 [跨云同步设计总评估](sync-design.md)，架构决策见 [ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md) 与 [ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md)，阶段映射对应 [开发路线](roadmap.md) 的 M4-S4、M4-S5 与 M6。

## 1. 已确认决策总表（Q1–Q17）

| 编号 | 决策主题 | 已锁定方案 |
| --- | --- | --- |
| **Q1** | 阶段推进顺序 | **阶段 1（多网盘同步抽象与纯 Rust 同步核心抽离）→ 阶段 2（WASM 在线学习端 + 零数据库 BFF + Google Drive 会合）→ 阶段 3（桌面 + 在线双端接入 OneDrive）→ 阶段 4（跨云滚动 GC 与失效副本退役）** |
| **Q2 / Q7** | 多网盘绑定语义 | 每个[同步副本](../GLOSSARY.md)同一时刻仅连接**单一活动[云盘同步目标](../GLOSSARY.md)**，绝不后台同时双写多朵云；换云须先断开原连接并在目标网盘走显式首次连接引导 |
| **Q3 / Q12** | OneDrive 权限与 API 适配 | 最小权限 `Files.ReadWrite.AppFolder`（`/me/drive/special/approot`，以 `approot` 一级子目录承载并发现多数据集）；$\le 4\text{ MiB}$ 直调 `PUT`、$> 4\text{ MiB}$ 持久化 `createUploadSession`（均设 `@microsoft.graph.conflictBehavior=fail`）；统一回读实际字节校验 SHA-256；使用 Entra `/common` 端点兼容个人与工作／学校账号 |
| **Q4 / Q11** | 在线端拓扑与 BFF 技术栈 | 前后端同源静态托管 + 单套基于 Web Fetch / Web Crypto（`AES-256-GCM` + `HKDF-SHA256`）的轻量 TypeScript 零数据库控制面 BFF（同时兼容 Cloudflare Workers Static Assets 与单容器 Docker）；统一路由 `/api/auth/:provider/*`，白名单采用 **Fail-Closed 默认拒绝**；同步文件由浏览器 CORS 直连网盘 |
| **Q5 / Q9** | 在线端功能、存储与代码组织 | 首期聚焦**闪卡复习 + 轻量生词／语法笔记与分类 + 多网盘同步与冲突裁决 + 纯前端 JSON 学习快照导出**（裁剪离线词典／变位／取词／本地 OCR／Supertonic 3／本地 AI 密钥）；纯 Rust 合并状态机下沉编译至单一 `wasm32-unknown-unknown` 模块，原生 IndexedDB（`durability: "strict"`）持久化，单套 React UI 经 `RuntimeAdapter` 双目标构建 |
| **Q6** | 服务定位与鉴权 | 定位为个人／小范围私有自部署；所选网盘 OAuth 2.0 (PKCE) + OIDC 登录合一完成身份验证，BFF 按环境变量校验不可变 `sub` 或已验证邮箱白名单，未命中立即销毁令牌并返回 `403` |
| **Q8** | 桌面存储与凭据解耦 | 新增非破坏 SQLite **Schema 25** 迁移（`provider`、`remote_root_id`、`remote_root_name`、`remote_cursor`、`sync_upload_sessions`），无损保留现有 Google Drive 连接与待发 `sync_outbox`；凭据槽按 `sync_oauth:<provider>` / `sync_client:<provider>` 命名并自动迁移旧槽；云端协议 `v1` 与快照 `v6` 不变 |
| **Q10** | 在线端同步时机、防串库与听音卡 | IndexedDB 严格事务 `oncomplete` 即刻确认 + **15 秒防抖／满 10 次评分／完成今日队列**自动上传 + 切后台冲刷 + 未同步离开提醒；持久强绑定 `(provider, account_sub, dataset_id)` 并提供公共设备临时模式与一键清库；听音卡默认暂缓（保留进度），可选开启 `Web Speech API (fr-FR)`（触发 `onstart` 解锁评分），首期不接付费在线 TTS 与网盘音频包 |
| **Q13** | 滚动 GC 与幽灵副本退役 | `acks/<replica_id>/` 携带非敏感平台标签（`windows` / `macos` / `web` 与最近活跃时间）；**不按离线时长自动踢出设备**，支持设置页一键手动退役失效副本推进 `epoch + 1`；当前 `epoch` 全员 `ack` 后清理并保留“最新检查点 + 上一检查点 + 中间增量链” |
| **Q14** | 跨端双向快照互导与覆盖保护 | 共享纯 Rust WASM 承载 `LearningSnapshot v6` 补全与校验；网页支持导出裸 `.json` 并导入裸 `.json` 或桌面 `.lexique-backup` Stored ZIP（忽略音频），桌面「备份与恢复」同步支持直接导入网页裸 `.json` 快照；浏览器非空库覆盖／清库／重配前强制优先提供一键下载 JSON 快照备份并继续及显式勾选确认 |
| **Q15** | 跨端自定义凭据（BYO）分工 | 桌面高级设置按提供商动态校验（Google Drive 必填 `Client ID + Secret`；OneDrive 仅收 UUID `Application (client) ID`，不收 `Client Secret`）；在线端不在浏览器表单收集密钥，仅消费 BFF `GET /api/auth/providers` 脱敏摘要供双端核对 |
| **Q16** | 在线端建卡对称性与 PWA 外壳 | 在线端“加入复习”与桌面一致**同时创建识义卡与听音卡**（听音卡同步回桌面后进入缺音频生成／修复）；Service Worker 仅预缓存同源静态外壳并提供手动点击更新提示，不依赖 Background Sync API |
| **Q17** | 领域词汇与架构决策归档 | 已更新 [`GLOSSARY.md`](../GLOSSARY.md)，并建立 [ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md) 与 [ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md) |

## 2. 总体切片依赖图

```mermaid
flowchart LR
  P1S1["P1-S1 纯 Rust 同步合并核心抽离与 WASM ABI"] --> P2S1["P2-S1 IndexedDB 严格事务宿主与 WebRuntimeAdapter 离线闭环"]
  P1S2["P1-S2 桌面 Schema 25 多网盘抽象与 Google 无损迁移"] --> P2S3["P2-S3 在线端 Google Drive CORS 会合与 PWA 外壳"]
  P2S1 --> P2S3
  P2S2["P2-S2 零数据库多网盘控制面 BFF (Workers + Docker)"] --> P2S3
  P1S2 --> P3S1["P3-S1 桌面端 OneDrive (approot) 适配器与动态凭据 UI"]
  P2S3 --> P3S2["P3-S2 在线端 + BFF OneDrive 接入与双端跨云验收"]
  P3S1 --> P3S2
  P3S2 --> P4S1["P4-S1 副本活跃清单、手动退役 (epoch+1) 与隔离重配"]
  P4S1 --> P4S2["P4-S2 双检查点保留链滚动 GC 与跨云压测验收"]
```

> 并行度说明：`P1-S1`（纯 Rust 状态机抽离）、`P1-S2`（桌面 Schema 25 解耦）与 `P2-S2`（独立无状态 BFF 控制面）互不阻塞，可并行开发；`P3-S1`（桌面 OneDrive）也可在 `P1-S2` 完成后与阶段 2 在线端并行推进。

## 3. 模块放置与依赖边界

| 模块位置 | 职责范围 | 严禁混入 |
| --- | --- | --- |
| [`crates/core`](../crates/core/Cargo.toml) | 固定 FSRS 6.6.2 标量数学与 `chrono-tz` 学习日排程 | 文件系统、SQLite、IndexedDB、网络或 OAuth |
| [`crates/sync`](../crates/sync/Cargo.toml) | 跨云协议 `v1` 编解码、SHA-256 校验、检查点选主、**下沉的纯内存冲突检测／HLC 设置合并／学习日额度累计／队列候选排序**及 WASM JSON 导出入口 | `rusqlite`、Tauri、平台凭据库、具体网盘 HTTP 客户端 |
| [`crates/storage`](../crates/storage/Cargo.toml) | 桌面 SQLite Schema 25 迁移、事务发件箱、调用 `crates/sync` 纯合并规则落盘 SQLite、学习快照 `v6` 导出／恢复 | 具体网盘 OAuth 协议与 HTTP 传输 |
| [`apps/desktop/src-tauri`](../apps/desktop/src-tauri/Cargo.toml) | 多提供商 `CredentialStore`（`sync_oauth:<provider>` / `sync_client:<provider>`）、桌面 Google Drive 与 OneDrive OAuth PKCE + `reqwest` 适配器、后台同步工作线程 | 前端视图状态、跨云同时双写逻辑 |
| [`apps/desktop/src`](../apps/desktop/src/App.tsx) | 共享三语／三主题 React 学习界面、冲突裁决界面；经拆分后的桌面原生适配器与 `WebRuntimeAdapter`（IndexedDB + WASM + 浏览器 CORS 网盘客户端）及独立 Vite Web 构建配置 | 在 Web 构建产物中静态打包 `@tauri-apps/api` 调用或任何 OAuth `client_secret` |
| `apps/web-bff`（新增轻量包） | 单套标准 Web Fetch + `crypto.subtle` TypeScript 控制面（`/api/auth/:provider/*`、`/api/auth/providers`），含 Cloudflare Worker 入口与 Docker Node 24 静态服务入口 | 任何服务端数据库（KV/D1/SQLite/Redis）、网盘 JSONL 文件中转端点 |

---

## 4. 四阶段垂直分片详细规格与验收门槛

### 阶段 1：多网盘同步抽象与纯 Rust 同步核心抽离

#### 切片 P1-S1：纯 Rust 同步合并／额度／队列核心下沉与统一 WASM 产物

- **目标**：将 [`crates/storage`](../crates/storage/src/lib.rs) 中不依赖 SQLite 的同步合并规则与复习资格判定抽离为可编译至 `wasm32-unknown-unknown` 的纯 Rust 函数，使桌面端与在线端共享唯一状态机实现。
- **交付项**：
  1. 在 `crates/sync`（或 workspace 内纯内存子模块）提炼纯函数接口：
     - 操作应用与四类冲突判定（`note_content`、`headword_merge`、`card_progress`、`category_rename`）及 `sync_tombstones`／`generation` 删除屏障比较；
     - 5 项全局调度设置的字段级 HLC 逻辑时钟比较与确定性平局裁决；
     - 基于有效评分记录与 `retained_review_usage` 按原始 `learning_day` 汇总当日已用新卡／复习额度，以及候选卡片到期、暂停、分类范围（`ReviewScope`）与额度准入排序。
  2. `crates/storage` 改为调用上述纯函数完成 SQLite 事务内冲突检测与额度计算，消除重复逻辑。
  3. 扩展 WASM 同步有界缓冲区 ABI（沿用 [`crates/core/src/wasm.rs`](../crates/core/src/wasm.rs) 无外部宿主导入的确定性 JSON 调用模式，按入口分级设定输入字节上限：排程 `16 KiB`、提交清单 `1 MiB`、oplog 分段 `16 MiB`、快照／检查点分块 `64 MiB`，并在大对象调用读取完成后显式收缩／释放临时线性内存缓冲；纯校验／排程不取随机数，副本／操作随机 ID 由宿主 `crypto.getRandomValues` 注入并由 Rust 严格校验 32 位小写十六进制格式）。
- **验收门槛**：
  - `cargo test --locked -p lexique-core -p lexique-sync -p lexique-storage`（预编译后执行 $< 60\text{ s}$）全部通过，既有桌面同步回归零退化；
  - `wasm32-unknown-unknown` 产物在 Node 原生 `WebAssembly.instantiate` 对照测试中，对同一批并发编辑、同词双卡评分、删除复活拦截、跨时区额度超额与检查点选主夹具产出与原生 Rust 逐字段一致的 JSON 结果；记录压缩后 `.wasm` 体积（目标 gzip $< 350\text{ KiB}$）。

#### 切片 P1-S2：桌面端 SQLite Schema 25 多提供商解耦与 Google Drive 无损迁移

- **目标**：在不改变云端文件协议 `v1` 与学习快照 `v6` 的前提下，解除桌面 SQLite、凭据槽与 IPC 对单提供商 Google Drive 的硬编码耦合。
- **交付项**：
  1. **SQLite `0025_sync_providers.sql` 迁移**：
     - `sync_state` 新增 `provider TEXT CHECK(provider IS NULL OR provider IN ('google_drive','onedrive'))`，将 `drive_folder_id`、`drive_folder_name`、`drive_changes_page_token` 迁移为通用 `remote_root_id`、`remote_root_name`、`remote_cursor`（若原 `drive_folder_id IS NOT NULL` 或存在 Google 绑定记录，自动回填 `provider = 'google_drive'`）；
     - 新建 `sync_upload_sessions(provider TEXT NOT NULL, root_id TEXT NOT NULL, path TEXT NOT NULL, remote_handle_json TEXT NOT NULL, updated_at TEXT NOT NULL, PRIMARY KEY(provider, root_id, path))`，将原 `sync_upload_ids` 与 `sync_batches` 中的预分配 Google `file_id` 无损迁入，清理 Google 专属列；
     - 将 `app_metadata` 中的 `sync-drive-inventory:<folder>` 升级为 `sync-remote-inventory:<provider>:<root_id>`，`sync-disconnect-pending` 扩展记录待清理的目标提供商以便精确重试清理。
  2. **系统凭据槽命名空间化**：`CredentialStore` 支持 `sync_oauth:<provider>` 与 `sync_client:<provider>`，首次读取 `sync_oauth:google_drive` / `sync_client:google_drive` 未命中时自动无损迁移旧 `google_drive_oauth` / `google_drive_client` 槽并安全清零内存缓冲。
  3. **多提供商 IPC 契约升级**：更新 [`sync.ts`](../apps/desktop/src/platform/sync.ts) 与 [`sync_runtime.rs`](../apps/desktop/src-tauri/src/sync_runtime.rs)，`SyncView` 新增 `provider: 'google_drive' | 'onedrive' | null` 与 `available_providers`，`SyncAction` 的 `oauth_start` / `client` / `select_provider` 显式携带 `provider`（切换提供商前强制要求当前处于已断开且 `cleanup_pending == false` 状态）。
- **验收门槛**：
  - Schema 24 已连接 Google Drive（含未发 `sync_outbox`、冻结批次、缓存清单与待清理暂停态）的老库升级至 Schema 25 后，连接状态、增量游标与待发操作 100% 保留，无需重新登录即可继续同步；
  - 学习快照 `v6` 导出／导入、整包备份恢复与旧桌面端跨云协议互通测试全部通过；前端 `pnpm lint && pnpm typecheck && pnpm build` 通过。

---

### 阶段 2：WASM 在线学习端 + 零数据库 BFF + Google Drive 会合（M6）

#### 切片 P2-S1（对应工单 #280–#283）：IndexedDB 严格事务宿主、`WebRuntimeAdapter` 与离线学习闭环

- **目标**：在不连接任何后端或网盘的情况下，实现浏览器端完整可持久化的闪卡复习、生词／语法笔记、分类管理、双向快照导入导出与多标签页协调。
- **交付项**：
  1. **前端双构建拆分（#280）**：将 [`runtime.ts`](../apps/desktop/src/platform/runtime.ts) 拆为桌面 Tauri 适配器与 `WebRuntimeAdapter`；新增 Vite Web 构建入口，确保 Web 产物零 `@tauri-apps/api` 运行时调用，并在导航与设置壳中按能力隐藏自绘标题栏、跨应用取词、屏幕 OCR、离线语音包、词典／变位页及 AI 密钥页。
  2. **IndexedDB 存储层（库名 `lexique_learning_v1`，#280–#281）**：
     - 建立对象仓库：`metadata`、`vocabulary`、`grammar`、`categories`、`memberships`、`cards`、`ratings`、`retained_usage`、`sync_state`、`sync_identities`、`sync_tombstones`、`sync_outbox`、`sync_batches`、`sync_applied_ops`、`sync_remote_frontiers`、`sync_conflicts`、`sync_settings_clock`、`sync_upload_sessions`；
     - 所有业务写入（含修改 5 项全局调度设置推进 `sync_settings_clock` HLC 并追加 `settings.set_scheduling`）与 `sync_outbox` 追加在**同一个 `readwrite` 事务（`{ durability: "strict" }`）**内执行，仅在 `transaction.oncomplete` 后 resolve；事务中止、配额耗尽（`QuotaExceededError`）或隐私模式不可写时返回真实可见错误，严禁退化为内存假成功；
     - 启动调用 `navigator.storage.persist()` 并在设置／状态面板透明显示当前存储持久性（`persistent` vs `best-effort` 及 Safari 主屏幕安装指引）。
  3. **跨端对称学习与双向快照互导（#281–#283）**：
     - 识义卡（含 `digest: []` 无词典随手笔记）与语法问答卡完整 FSRS 6.6.2 评分、分类筛选、暂停与跨刷新一级撤销（#281）；
     - 生词“加入复习”与桌面对称**同时创建识义卡与听音卡**；听音卡默认显示“语音仅桌面端可用（已保留进度）”并自动暂缓出卡，设置页开启“使用浏览器系统法语语音”后匹配规范化 BCP-47 法语前缀 `fr`（优先 `fr-FR` / `fr_FR`），在当前卡片触发 `onstart` 后解锁评分并显著标注非桌面原声（#283）；
     - 由共享纯 Rust WASM 承载 `LearningSnapshot v6` 的补全构造与严格校验：网页支持一键下载裸 `.json` 快照，支持导入裸 `.json` 及直接提取桌面 `.lexique-backup` Stored ZIP 内的 `learning-snapshot.json`（忽略音频字节，含非空库一键备份下载引导 + 勾选确认覆盖保护），同时扩展桌面「备份与恢复」预览直接支持导入网页导出的无内嵌音频裸 `.json` 快照（#282）。
  4. **多标签页协调**：同源多标签页并发评分经 IndexedDB 事务原子校验卡片修订号（并发冲突返回 `RatingRejected('conflict')` 并刷新队列），每次提交后经 `BroadcastChannel("lexique-state")` 同步所有打开标签页。
- **验收门槛**：
  - Playwright 浏览器 E2E 完整覆盖：新建无词典生词与语法笔记 → 归类 → 双卡建立 → 识义／语法评分与一级撤销 → **强制关闭页面重启后状态与 `sync_outbox` 完整恢复** → 双标签页同时打开同卡评分的冲突保护与自动刷新 → JSON 快照导出与非空库覆盖保护拦截。

#### 切片 P2-S2（对应工单 #284）：零数据库多网盘控制面 BFF（Cloudflare Workers + Docker 双形态）

- **目标**：交付约 250–350 行的标准 Web Fetch / Web Crypto 无状态控制面服务，统一承载 OAuth PKCE、Fail-Closed 白名单、AEAD 会话 Cookie 与限流。
- **交付项**：
  1. **核心端点契约**：
     - 强制通过显式环境变量 `PUBLIC_ORIGIN` 构造回调地址与校验 `Origin`（绝不依赖未校验的 `Host` / `X-Forwarded-Host` 头）；
     - `GET /api/auth/providers`：返回已配置提供商列表（阶段 2 先开 `google_drive`，阶段 3 扩展 `onedrive`）及脱敏客户端 ID 摘要；
     - `GET /api/auth/:provider/login`：校验提供商白名单已配置（未配置直接 `503/403` Fail-Closed），生成 128-bit `state`、PKCE `code_verifier`（`S256`）与 OIDC `nonce`，密封于 10 分钟 `__Host-lexique_oauth` Cookie（`HttpOnly; Secure; Path=/; SameSite=Lax`），重定向至官方授权页（Google 携带 `access_type=offline`）；
     - `GET /api/auth/:provider/callback`：解封并常量时间比对 `state` 与 `provider`，用 `code + code_verifier + client_secret` 换取令牌（Google 若缺失 `refresh_token` 且无既有会话自动追加 `prompt=consent` 重试一次）；校验 OIDC `id_token` 签名与 `iss`、`aud`、`exp`、`nonce` 声明及环境变量白名单（`ALLOWED_GOOGLE_SUBS` / `ALLOWED_GOOGLE_EMAILS`），**未命中立即调远端吊销接口销毁令牌并返回 `403`**；命中则以 HKDF 派生子密钥 + 随机 96-bit IV + `cookie_name|v1` AAD 将 `{ provider, sub, email, refresh_token, iat, exp, kid }` 密封为 `__Host-lexique_session` Cookie；
     - `POST /api/auth/:provider/token`：强制校验四层 CSRF（`__Host-` Cookie、`SameSite`、`Sec-Fetch-Site: same-origin` + `PUBLIC_ORIGIN`、`X-Lexique-CSRF: 1` 请求头），复核环境变量白名单与限流，刷新并仅在 JSON 响应体返回短期 `{ access_token, expires_in, sub, email }`（若上游轮换了 `refresh_token` 则同步重封写回 Cookie）；
     - `POST /api/auth/:provider/logout`：校验 CSRF，尽力吊销远端令牌并清除 `__Host-lexique_session`。
  2. **双部署包装与安全头**：
     - 提供 Cloudflare Worker `wrangler.toml`（可配置静态资产目录 + `ratelimit` 绑定，独立开发阶段以最小 HTML/WASM 夹具验证，在 `#286` 接入正式 `pnpm web:build` 产物）与极简 `Dockerfile`（Node 24 原生 HTTP 静态与内存令牌桶限流包装同一 Fetch Handler）；
     - 静态响应统一注入严格 CSP（`default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self' https://www.googleapis.com https://graph.microsoft.com https://*.files.1drv.com https://*.1drv.com https://*.sharepoint.com` + 可选 `EXTRA_CONNECT_SRC` 追加企业自定义 SharePoint 域名；`style-src 'self'; img-src 'self' data: blob:; font-src 'self'; frame-ancestors 'none'; base-uri 'none'`）与 `Content-Type: application/wasm`。
- **验收门槛**：
  - 单元与本地回环集成测试覆盖：正常 PKCE 授权与静默续期、漏配白名单 Fail-Closed 拒绝、非白名单账号 `403` + 自动 revoke、篡改 Cookie／跨 Cookie 移植 AAD 解密拒绝、缺失 `Sec-Fetch-Site` 或 `X-Lexique-CSRF` 的跨站 POST `403` 拒绝、超频请求 `429` 限流，以及 `COOKIE_SEALING_KEY` 轮换失效验证。

#### 切片 P2-S3：在线端 Google Drive CORS 会合、积极同步调度与 PWA 离线外壳

- **目标**：打通浏览器直连 Google Drive REST v3 同步闭环，完成桌面端与在线端跨设备学习会合验收。
- **交付项**：
  1. **浏览器 `GoogleDriveWebStore`**：使用仅存于模块私有闭包内存的短期 `access_token`（提前 2 分钟经 `/api/auth/google_drive/token` 静默续期，绝不写入 `localStorage` / IndexedDB），通过 CORS 调用 `www.googleapis.com/drive/v3` 与 `upload/drive/v3` 实现与桌面 [`store.rs`](../apps/desktop/src-tauri/src/google_drive/store.rs) 对等的目录发现、`files.generateIds` 预留 ID 幂等上传、`changes.list` 增量拉取与满 2,000 操作／50 分段一致检查点发布。
  2. **浏览器生命周期调度与账号隔离**：
     - `navigator.locks` 单写者同步锁；15 秒空闲防抖／满 10 次评分／完成今日队列自动上传；`visibilitychange` 切后台冲刷与切前台 60 秒节流拉取；`pending > 0` 时 `beforeunload` 离开提醒；
     - IndexedDB 强绑定 `(provider, account_sub, dataset_id)`，检测账号变化硬性阻断并引导下载 JSON 快照后清库；支持登录页“公共设备临时模式”（绑定 `sessionStorage` 哨兵，异常关闭后下次启动挂载界面前立即隔离清库）与设置页一键“退出并清空本机学习缓存”（同步清除持久化的预签名上传句柄）。
  3. **PWA 清单、可控 Service Worker 与正式构建装配（#286）**：提供 `manifest.webmanifest`（`display: "standalone"`，移动端 Safari 首次连接展示“先添加到主屏幕再登录”隔离分区提示）、仅缓存同源静态外壳的 Service Worker（新版本提示手动点击刷新，不打断未保存编辑），并将正式 `pnpm web:build` 产物接入 Workers Static Assets 与 Docker 多阶段镜像构建流水线。
- **验收门槛**：
  - 模拟 Drive CORS 服务与 Playwright E2E 覆盖：首次连接三选一（合并／下载备份后云端替换／新建数据集）、断网打开已缓存 PWA 离线刷卡后恢复联网自动续传、同卡双端并发评分在网页端二选一裁决、在线端新建双卡同步回桌面后（在桌面具备当日可用新卡额度且离线语音资源已就绪前提下）自动触发离线语音准备、切号阻断与公共设备一键清库；
  - 真实同一 Google Cloud Project（Desktop Client ID + Web Client ID）下的 Windows 桌面端与浏览器端实网双向会合烟测通过，并编写自部署操作指南（含 Google `In production` 发布解除 7 天令牌过期说明）。

---

### 阶段 3：桌面端与在线端双端接入 OneDrive（M4-S4）

#### 切片 P3-S1：桌面端 OneDrive（`Files.ReadWrite.AppFolder`）适配器与动态高级凭据 UI

- **目标**：在桌面端复用 Schema 25 与共享同步引擎接入 OneDrive，验证跨网盘提供商抽象完备性。
- **交付项**：
  1. **桌面 Microsoft Entra OAuth 2.0 公开客户端**：基于 `/common` 端点、`http://localhost:<dynamic_port>` 回环监听 + PKCE（S256），请求 `Files.ReadWrite.AppFolder offline_access`（不请求 ID token 或 `User.Read`，从 `approot` `drive_id` 绑定账号，见 [架构说明](architecture.md#桌面-onedrive-同步与持久续传288289)），**不发送也不存储桌面端 `client_secret`**；令牌存入 `sync_oauth:onedrive`，自定义 UUID `Application (client) ID` 存入 `sync_client:onedrive`。
  2. **Rust `OneDriveStore` 实现 `RemoteSyncStore`**：
     - 访问 `/v1.0/me/drive/special/approot`，列举一级子目录并读取 `<subdir>/dataset.json` 完成单／多数据集发现与创建（默认目录名 `default` 或 `Lexique Sync`）；
     - $\le 4\text{ MiB}$ 对象使用带防覆盖条件头（或统一走 `createUploadSession` `item: { "@microsoft.graph.conflictBehavior": "fail" }`）的不可变上传，$> 4\text{ MiB}$ 对象调用 `createUploadSession`（`conflictBehavior=fail`）并将 `uploadUrl` 持久写入 `sync_upload_sessions`，按 **320 KiB 整数倍**分块断点续传（向预签名 `uploadUrl` 发送 `PUT` 时不附带 `Authorization` 头）；
     - 遇到 `409/412` 冲突或执行 `get` 下载时，统一回读实际字节计算 SHA-256 校验（不依赖 `quickXorHash`）；增量发现使用数据集子目录 `/delta` 游标（`410` 失效回退目录分页重扫），遵守 `429/5xx` `Retry-After` 指数退避。
  3. **设置页多提供商切换与动态凭据表单**：支持在未连接态选择 `Google Drive` 或 `OneDrive`；高级设置在选择 Google Drive 时校验 `Client ID + Client Secret` 双必填，选择 OneDrive 时仅展示并校验 UUID `Application (client) ID`（并对组织租户 `admin_consent_required` 给出清晰三语提示）。
- **验收门槛**：
  - 本地回环 Mock Graph API 完整覆盖：目录发现、4 MiB 分流／320 KiB 分块与 `uploadSession` 中断续传、`409/412` 相同字节幂等放行与异内容隔离报错、`delta` `410` 重扫、Google Drive 断开后迁移至 OneDrive 发布初始检查点完整流程；
  - Windows 桌面端真实 Microsoft 账号双便携目录同步烟测（无可用真实测试账号环境时允许先通过完整回环故障注入解除对下游代码开发的阻塞，实网验收统一在 `#294` 收口）。

#### 切片 P3-S2（对应工单 #290）：在线端 + BFF OneDrive 接入与双端跨平台会合验收

- **目标**：在 BFF 与在线端启用 OneDrive 提供商，实现桌面端与浏览器通过同一 Entra 应用 ID 的 `approot` 无缝双向同步。
- **交付项**：
  1. **BFF `onedrive` 提供商插件**：在 `/api/auth/onedrive/*` 接入 Entra v2.0 机密客户端授权码与 90 天滚动 `refresh_token` 换取（携带 `MICROSOFT_CLIENT_ID` + `MICROSOFT_CLIENT_SECRET`），按 Entra `/common` 多租户规则校验动态租户 `iss` 签名／声明并执行 Fail-Closed 白名单（`ALLOWED_MICROSOFT_SUBS` / `ALLOWED_MICROSOFT_EMAILS`）。
  2. **浏览器 `OneDriveWebStore`**：持内存短期 `access_token` 通过 CORS 直连 `https://graph.microsoft.com/v1.0/me/drive/special/approot`；下载采用“先带 `Bearer` 读取 `@microsoft.graph.downloadUrl` 元数据 → 再无 `Authorization` 头直拉字节”规避跨源 302 预检阻断；上传采用与桌面对称的 320 KiB 分块无头 `uploadUrl` 续传（登出／断开时清空 IndexedDB 中缓存的 `uploadUrl`）、字节级 SHA-256 校验与 `/delta` 增量发现。
  3. **自部署文档补充 Entra 混合平台配置清单**：明确指引在同一 Entra 应用注册中同时配置 `Web` 回调（供 BFF 用 `client_secret`）与 `Mobile and desktop applications` 的 `http://localhost`（开启 `Allow public client flows = Yes` 供桌面无密钥 PKCE 使用），确保双端共享同一 `approot`。
- **验收门槛**：
  - 模拟 Graph CORS E2E 完整覆盖双端往返、同卡并发裁决、刷新令牌轮换、大对象浏览器重启续传与跨云迁移（通过后即可解除对阶段 4 代码开发的阻塞）；真实 Microsoft 账号“桌面端 ↔ WASM 在线端”与换云实网验收在具备账号环境时执行并由 `#294` 最终收口。

---

### 阶段 4：跨云滚动 GC 与失效副本退役（v1.1 / M4-S5，对应工单 #291–#294）

#### 切片 P4-S1（对应工单 #291–#292）：副本活跃清单、显式手动退役（`protocol_version: 2` / `epoch + 1`）与晚归设备对账重配

- **目标**：解决清理浏览器缓存／无痕会话留下的“幽灵副本”永久阻塞云端清理问题，同时保护长期离线的合法备用电脑，并确保未升级的 v1 客户端安全停在 `upgrade_required` 而非误报介质篡改隔离。
- **交付项**：
  1. **可读 `acks/` 契约落地（#291）**：各活跃副本在持久应用检查点后向 `acks/<replica_id>/<checkpoint_id>-<ack_id>.json` 写入 `covered_frontier`、`epoch` 以及非敏感副本摘要（`platform: "windows" | "macos" | "web"`、首次／最近同步 UTC 时间，不含本机路径或主机名）。
  2. **设置页“已关联同步副本”与手动退役升级 `protocol_version: 2`（#291）**：桌面端与在线端同步设置页展示当前数据集已知副本列表及最近确认时间；**绝不按离线时长自动退役任何副本**；用户点击“退役失效副本”并二次确认（明确提示旧版 v1 客户端需升级后方可继续同步）后，在已追平全部可见远端提交且无未决冲突的前提下，**不原地覆写不可变 `dataset.json`**，而是发布 `protocol_version: 2`、`epoch + 1` 的不可变成员变更与检查点清单并剔除已退役 `replica_id`（未升级的 v1 客户端读取到 `protocol_version: 2` 清单即触发 `UnsupportedVersion(2)` 安全进入 `upgrade_required`）。
  3. **晚归已退役副本保护与直接对账重配（#292）**：若被手动退役的旧设备日后携未上传修改重新联网，检测到远端 `epoch` 高于自身且自身已非活动时，立即停止自动／手动上传并进入可见需重配隔离态：先强制提供完整备份导出兜底（桌面备份／网页一键下载 JSON 快照），随后直接复用首次连接对账引擎提供两项显式重配动作——**① 保留本机数据、轮换新 `replica_id` 并与远端最新 `epoch` 检查点及增量执行 `Merge` 对账／冲突裁决**（保留标准词头、双卡／语法身份、原评分历史与删除屏障，不重跑 FSRS）；**② 放弃本机未发修改，以远端最新 `epoch` 检查点 `ReplaceLocal` 替换本机**。
- **验收门槛**：
  - 多副本集成测试覆盖：模拟浏览器清库产生幽灵副本 → 另一端手动退役该副本推进 `epoch + 1` → 活跃副本继续正常同步；模拟被退役旧副本携未上传操作晚归联网，验证自动阻断上传、零静默丢数据与重新配对恢复。

#### 切片 P4-S2：双检查点保留链与跨云安全滚动 GC

- **目标**：在 Google Drive 与 OneDrive 双适配器上实现可验证、幂等且抗分叉的云端历史分段清理（当前实现保留其他检查点对象，仅回收上一检查点覆盖边界之前的 oplog、对应提交清单和过期 acks，见 [架构说明](architecture.md#双检查点恢复链与受控历史清理293)）。
- **交付项**：
  1. **`RemoteSyncStore` 扩展受控删除接口**：仅允许删除本数据集相对路径下已验证受管的对象，遇 `404` 视为幂等已清理。
  2. **五重安全清理门控（严格对齐 [同步设计](sync-design.md#检查点滚动与清理)）**：
     - 仅当当前 `epoch` 所有未退役副本均已持久 `ack` 最新检查点、且不存在检查点分叉或 `open` 冲突时才允许规划 GC；
     - 始终至少完整保留**最新已确认检查点 $C_{\text{latest}}$ + 上一份已确认检查点 $C_{\text{prev}}$ + 从 $C_{\text{prev}}$ 到 $C_{\text{latest}}$ 之间的全部增量 oplog 与清单**（确保最新快照意外损坏时仍能由上一快照重放恢复到完全相同状态）；
     - 先发布声明旧提交已被 $C_{\text{prev}}$ 替代的不可变元数据（利用清单 `superseded_by`），再分批删除严格早于 $C_{\text{prev}}$ 覆盖边界的旧分段、旧提交清单与过期 `acks/`；
     - 新副本从 $C_{\text{latest}}$（或回退 $C_{\text{prev}}$）启动时识别合法替代边界，不将已回收的历史早期分段误判为序号缺口。
- **验收门槛**：
  - 故障注入测试覆盖：两个副本并发发布检查点分叉时自动暂停 GC、存在未 `ack` 活跃桌面副本时禁止越界清理、删除中途断网中断后幂等重试、人为损坏最新检查点后从保留的上一检查点＋增量链无损恢复全部学习记录与复习历史；
  - Google Drive 与 OneDrive 双适配器往返 GC 回归全部通过，并同步更新 [验证记录](verification.md)。
