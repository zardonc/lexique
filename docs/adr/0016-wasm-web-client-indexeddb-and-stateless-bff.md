# 在线学习端采用 IndexedDB 宿主、纯 Rust WASM 同步核心与同源零数据库控制面 BFF

2026-12-19。为交付 M6 [在线学习端](../../GLOSSARY.md)并与多网盘同步演进（见 [ADR 0017](0017-multi-cloud-single-target-and-onedrive-appfolder.md)）衔接，确立“同源静态 PWA + 零数据库无状态控制面 BFF + 浏览器 CORS 直连网盘数据面 + IndexedDB 严格事务宿主 + 纯 Rust WASM 核心”架构。完整规范核验见 [WASM 在线学习端架构设计](../wasm-web-learning-design.md)，四阶段实施切片见[多网盘同步与 WASM 在线学习端分片实施计划](../multi-cloud-and-wasm-web-plan.md)。

前端不复制桌面 React 组件树，而是将 `RuntimeAdapter` 拆分为桌面原生适配器与 `WebRuntimeAdapter`，以双 Vite 构建入口产出桌面端与纯静态 Web 包（在线端裁剪自绘窗口标题栏、跨应用取词、多屏本地 OCR、离线语音模型包、内置 SQLite／自定义 MDX 词典与本机 AI 密钥管理，首期专注识义卡与语法问答卡复习、听音卡默认暂缓与可选浏览器法语语音、轻量生词／语法笔记与分类、多网盘同步／冲突裁决及纯前端 JSON 学习快照导出与双向恢复）。Rust 侧将冲突检测、字段级 HLC 设置合并、学习日额度汇总、队列候选排序及 `LearningSnapshot` 严格构造／校验从 `crates/storage` 下沉为纯内存 Rust 模块，与 `crates/core`（固定 `fsrs-rs/6.6.2+libm-0.2.16` 及 `chrono-tz` 2025b）和 `crates/sync`（协议校验与检查点选主）编译为单一 `wasm32-unknown-unknown` 模块（按排程 16 KiB、清单 1 MiB、分段 16 MiB、快照／检查点块 64 MiB 分级限流并在大对象调用后收缩临时线性内存）；浏览器持久化采用原生 IndexedDB 单 `readwrite` 事务（`{ durability: "strict" }`，以 `transaction.oncomplete` 为唯一确认边界），配合 `navigator.locks` 单写者互斥与 `BroadcastChannel` 跨标签页刷新。

控制面采用基于标准 Web Fetch API 与原生 Web Crypto（`AES-256-GCM` + `HKDF-SHA256`）的单套轻量 TypeScript 无状态 BFF（统一路由 `/api/auth/:provider/{login,callback,token,logout}` 与 `/api/auth/providers`，强制通过 `PUBLIC_ORIGIN` 构造回调并在临时密封 Cookie 中绑定 `state`、PKCE `code_verifier` 与 OIDC `nonce`），同时兼容 Cloudflare Workers Static Assets 同源部署与单容器 Docker 自部署。BFF 不挂载任何数据库，通过环境变量执行默认拒绝（Fail-Closed）的 OIDC `id_token` `sub`／适用已验证邮箱白名单准入，将网盘 `refresh_token` 密封于 `__Host-` `HttpOnly; Secure; SameSite=Lax` AEAD Cookie 中并按需换发短期内存 `access_token`；JSON/JSONL 同步文件由浏览器持短期令牌通过 CORS 直连 Google Drive API 或 Microsoft Graph／OneDrive 预签名存储端点（CSP `connect-src` 同步放行 OneDrive Personal 与 SharePoint 存储域名并支持 `EXTRA_CONNECT_SRC` 追加企业自定义域名），不经 BFF 中转。

## Considered Options

- **引入官方 `@sqlite.org/sqlite-wasm`（OPFS / `opfs-sahpool`）**：标准 `opfs` VFS 依赖 `SharedArrayBuffer`，要求主文档开启 `Cross-Origin-Opener-Policy: same-origin` 与 `COEP: require-corp`，会切断 `window.opener` 破坏 OAuth 授权交互；`opfs-sahpool` VFS 虽无需跨源隔离头，但在 Dedicated Worker 中独占 `FileSystemSyncAccessHandle` 锁，打开第二个浏览器标签页即报锁冲突失败，且需额外下发约 1 MB 的 C SQLite WASM 运行时。
- **纯静态 SPA（无 BFF，依赖 Google GIS `initTokenClient` 或 Microsoft SPA 流）**：Google 纯前端公开客户端不下发 `refresh_token`，`access_token` 每 1 小时过期且依赖用户手势弹窗重登；Microsoft SPA 的 `refresh_token` 亦被硬性限制为 24 小时过期（而机密客户端 BFF 享有 90 天滚动有效期），且纯静态站点无法执行服务端白名单准入。
- **有状态全代理 BFF（挂载 KV / D1 / Redis / SQLite 会话库并代转网盘文件）**：增加自部署数据库运维成本、云厂商存储锁定以及 4–64 MiB 检查点中转带宽／CPU 消耗，还放大了公网带宽滥用攻击面。
- **独立 Passkeys / WebAuthn 账号系统或在线表单收集 OAuth `Client Secret`**：WebAuthn 迫使服务端持久化存储公钥凭据，且验证通过后仍需二次执行网盘 OAuth 才能获得网盘访问令牌；在网页表单收集 `Client Secret` 则违背机密客户端密钥不出服务端的边界。
- **在线端首期仅创建单张识义卡，或首期强制同步桌面 Ogg Opus 单词音频／接入付费在线 TTS**：仅建单卡会破坏与桌面端对称的双卡模型（导致同步回桌面后仍需手工补建听音卡）；首期同步音频包或代理付费 TTS 则增加云盘容量管理与账单防刷复杂度，留作后续独立增强更稳妥。

## Consequences

- **跨端状态机零分叉**：桌面端 SQLite 与在线端 IndexedDB 共享同一套 Rust FSRS 排程、协议校验与冲突合并核心；在线端对生词执行“加入复习”同样建立识义卡与听音卡（听音卡在在线端默认暂缓，同步回桌面后自动进入桌面缺音频生成／修复路径）。
- **适配浏览器短暂生命周期与双向快照兜底边界**：在线端采用 15 秒空闲防抖、累计 10 次评分或完成当日队列即冻结上传的积极推送策略，并在存在未上传[事务发件箱（outbox）](../../GLOSSARY.md)操作时启用关闭页面原生提醒；Service Worker 仅预缓存同源静态外壳（支持断网打开页面离线评分与可控版本刷新，不依赖 Background Sync API）。因浏览器无受保护磁盘保留目录，非空库执行“用云端替换本机”“切换账号清库”或“退役副本重新配对”前，强制优先提供一键下载 JSON 学习快照备份与显式勾选确认；网页恢复同时兼容裸 `.json` 快照与提取桌面 `.lexique-backup` Stored ZIP 内的 `learning-snapshot.json`（忽略音频字节），桌面「备份与恢复」预览也同步支持直接导入网页导出的无内嵌音频裸 `.json` 学习快照。IndexedDB 持久强绑定 `(provider, account_sub, dataset_id)` 并提供基于 `sessionStorage` 哨兵启动前隔离清库的“公共设备临时模式”与一键退出清库。
- **平台固有限制透明化**：未安装为主屏幕独立 PWA（`display: "standalone"`）的普通 Safari 标签页仍受 WebKit ITP 连续 7 个活跃使用日未交互清理脚本存储的限制，界面与文档如实提示而不承诺等同桌面本地文件的永久留存；零数据库 AEAD Cookie 不支持单枚未过期 Cookie 的服务端独立即时吊销，紧急废止通过轮换 `COOKIE_SEALING_KEY` 或撤销网盘账号授权完成。
