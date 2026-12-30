# 产品基线

更新：2026-12-28。来源：原需求整合版、产品设计说明与用户确认。以下区别已确认需求、工程选择和实际实现；本文件不将历史演示当作技术验证。

## 已确认方向

- 面向 A1–C1 法语学习，默认词库目标 A1 / A2 / B1 / B2，界面支持中文、英语、法语。
- 使用应用无需账户；云存储连接和需凭据服务单独授权。AI 初版只接 OpenAI 兼容接口，用户自备凭据。
- 本次预发行准备覆盖 Windows 11 x64 和 macOS arm64／x64。Windows ARM64 延后，macOS 最低版本与实机运行验收尚未正式确认。
- Windows 交付采用免安装 portable：解压后直接运行 `.exe`，运行数据、WebView 缓存、临时文件、配置和日志全部放在 `.exe` 同级的 `Lexique-data/`；移动时携带整个目录，不自动迁移或删除既有 AppData 数据。
- 默认词典和完整约定变位仍须随分发包提供。桌面发行分完整版和 Lite 版，两版均使用 Supertonic 3：完整版内嵌模型，Lite 版不内嵌模型，由用户在应用的“额外资源”中主动下载后使用离线 TTS；未经下载时须明确提示语音不可用。
- MDX 词典仅选择 1–2 份法语相关资源随完整版和 Lite 分发；其余候选仅内置来源／下载页链接，供用户自行选择。当前 Windows x64 开发包已接入一份 FreeDict 法英 0.4.1 补充 MDX，原内容为 2018-08-11；设置提供八类、12 项自选链接，见[接入证据](evidence/d2-mdx/README.md)及[候选与格式核实](d2-resource-admission-research.md#法语随包范围与用户自选链接)。MDD 配套、完整默认词典／分级及完整版／Lite 正式发行仍分别验收；变位、词频、OCR 和 TTS 继续按各自范围交付。
- 生词与语法笔记支持分类、导入导出、FSRS；学习数据在应用内查看与修改，跨云文件同步面向 Google Drive、OneDrive 等存储，按阶段分别验收。
- 浏览器自部署为第二阶段（M6），实际调用纯 Rust WASM 排程与同步核心，聚焦闪卡复习、轻量生词／语法笔记与多网盘同步；2026-12-19 已确定采用 IndexedDB 严格事务宿主 + 同源零数据库控制面 BFF（Cloudflare Workers / Docker）+ 浏览器 CORS 直连网盘数据面及默认拒绝（Fail-Closed）OIDC 白名单方案，详见 [WASM 在线端架构设计](wasm-web-learning-design.md)、[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md) 与 [ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md)。

## 功能范围

2026-11-27，LMY 已复核 194 行名词性别：优先 Lexique，空值时采用 Candidate，两列均空则省略。
可选性别覆盖 2,133／2,134 个名词义项；`gens` 保持未知。复核结果见[名词复核表](evidence/noun-gender-residual-review.md)。
2026-11-29，用户反馈 D2 语义验收完成；Windows x64 核心查询、保存、整机离线重启、目录搬移、
资源故障恢复及自选 CEFR 已验收，见[验收记录](evidence/d2-closeout/verification-2026-11-29.md)。
本次无模型包跳过发音，语音前期已通过；其他平台与正式发行门槛继续保留。

2026-11-08，共用朗读语速为 80–240 WPM、步长 20，默认女声／180；提供 100／180／240 预设与短句试听。单词、听音卡及逐表达变位共用保存偏好，当前播放保持原速，下一次播放使用新 WPM。2026-11-11，例句朗读已接入同一规则，详情／草稿／双卡背面手动播放，规范化朗读副本限 200 个 Unicode 标量，保存原文不变；词典摘录明确保存逐句出处，旧例句保持未知。Windows x64 原生重启、合成／缓存播放及逐句出处保持通过，见[#65](evidence/issue-65/README.md)、[#66](evidence/issue-66/README.md)及[语音偏好](speech-preferences.md)。

| 模块 | 目标 | 当前实现 |
| --- | --- | --- |
| 词典 | 离线查询、联想、最近记录、释义、例句、发音、自定义 MDX/MDD | FreeDict 法中小样、法英补充 MDX 及用户 MDX 的多标签／按需正文、独立错误、来源保存；已有动词的显式原形选择；已验收的核心 FR–EN–ZH 义项、词频与自选 CEFR 已接入；默认 CEFR 和 MDD 媒体仍待准入 |
| 变位 | 任意已收录词形反查，完整表、全部匹配高亮、可重排 | Windows x64 已验收 23 区块、普通／代词式完整表达、三模式着色、持久排序、词典往返及逐表达离线发音；英语释义为明确标注缺项的部分覆盖 |
| 笔记 | 生词与语法、分类、导入导出、权威语料词频颜色标记 | M1 生词记录及 Lexique 3.83 词频保持；独立语法笔记、共享多分类、明确保存、批量归类、搜索排序及重启恢复已接入；CSV、Markdown 与 ZIP 导入导出已接入，预览与原子提交保留学习进度 |
| 闪卡 | FSRS 与跨端一致的进度快照 | 生词双卡与语法文字问答卡共用 Windows M2 队列、额度、评分、一级撤销、暂停及重启恢复；#24 有界队列／选定音频优化保持；独立 Web 识义／语法卡使用实际 WASM 与 IndexedDB 持久评分、撤销及分类额度；听力默认暂缓，本机可选浏览器系统法语语音，当前播放实际开始后可评分，移动实播另验 |
| 主题 | 分级、主题、自定义或 AI 生成词汇 | `pending`：尚未实现，侧栏入口暂时隐藏（保留页面索引、图标与文案以便后续开发） |
| 翻译 | 应用内／其他应用选词、屏幕区域 OCR（多引擎）后查词；中英法互译，普通服务与共享 AI 提供商分开接入 | Windows x64 系统选词与统一 `OcrManager` 多引擎屏幕 OCR 进入可编辑原文，保留前 5,000 字；默认常驻 Web Worker 随包 `fra + eng` + Rust 预处理（macOS 代码已接 Apple Vision），另支持可选本地 ONNX（RapidOCR／PaddleOCR `latin`／`ch` 按需包）、腾讯云 OCR 与共享 AI 视觉独立预设下拉／SSE 流式；翻译页支持会话内跨截图保持的快捷 OCR 引擎重识别（不改写全局默认，设置页变更默认时自动同步）、原文复制、同语言翻译提示与五项在线翻译切换（微软、Google、DeepL、AI，默认未启用） |
| 练习 | 动词变位听写、句子听写；建议后续交付 | `pending`：尚未实现，侧栏入口暂时隐藏（保留页面索引、图标与文案以便后续开发） |
| 设置 | 使用偏好、80–240 WPM 朗读速度、取词与快捷键、OCR、AI 与服务、额外资源与同步控制 | 9 组竖向设置（含独立「取词与快捷键」「OCR」与升级的「AI 与服务」共享多 Profile 管理）；三语、主题、共用 WPM、快捷键、MDX 导入／顺序／移出、离线语音包、ONNX 模型包按需下载／本地 ZIP 导入与在线翻译／AI 配置可本机保存 |

2026-11-07，M3 变位已完成约定的 Windows x64 验收：23 个语式／时态区块、七个独立重点标记、英文译义／传统组别／助动词、普通主动式与代词式、三种着色模式、完整表达反查和逐形式发音。用户已报告 #49 的新鲜完整语音包断网验收通过；匹配格式 6 的 reader、资源、学习数据保持及逐项证据见 [#38 收尾](evidence/issue-38/README.md)。[变位范围](m3-conjugation-scope.md)保持不变；其他 M3 模块和 M5 正式发行按各自门槛推进。

## 新增需求与首期范围（2026-11-08）

独立 Web 的设置支持下载完整学习 JSON v6，并导入旧 JSON 或桌面 Stored 备份；非空库显示记录
及待同步数，先提供备份下载，再由用户确认继续，直接覆盖须明确勾选。恢复失败保持学习与待同步操作，
成功保留记录／卡片及历史并生成新副本；本机界面和声音设置保持。桌面原生备份预览也接受无 Included
音频载荷的裸 JSON，沿用可恢复切换；物理 GUI、移动与真实云端验收边界见[验证记录](verification.md)。

用户确认首期就支持其他应用选中文本查词和屏幕区域框选 OCR，同时保留应用内选词、图片导入／粘贴截图。识别结果可编辑、核对后选词，复用真实离线词典；默认本地 CPU OCR，系统权限、支持应用、快捷键与多屏分别验收，详见[翻译输入](translation-inputs.md)。这些离线输入属于 M3，在线翻译／AI 服务仍按 M4 接入。

2026-12-02：按 [UI 重构规格](ui-rebuild-spec.md)，Batch 2 移除图片文件上传与粘贴图片入口；继续支持可编辑原文、文本粘贴、系统选词与屏幕区域 OCR。

生词本列表及详情的词头新增“高频／中频／低频／暂无词频”颜色与文字标记。来源选定 Lexique 3.83 字幕词元频率，按词性去重合计，每百万词 100／10 为产品分档边界；缺失或不可靠关联保持未知，词频不替代 CEFR。数据许可为 CC BY-SA 4.0，转换及随包材料仍须验收，详见[词频标准](word-frequency-colors.md)。

播放速度以 WPM 表示朗读语速，单词、例句与变位共用；最低 80、最高 240、步长 20、默认 180，并提供试听。优先直观易用与清晰播放，按声线基准近似换算，旧 normal／slow 分别读取为 180／100。继续使用 Supertonic 3，速度变化不重建音频或学习进度，详见[语音偏好](speech-preferences.md)。

词频只读资源及法语 OCR 运行库／数据按默认资源准入后随完整版和 Lite 提供，首次断网可用；Lite 仍只省去内嵌 TTS 模型。包体与通知在相应资源及 M5 逐项验收。

共用 WPM、词频标记、系统选词与屏幕 OCR 已完成 Windows x64 检查，见 [#56](evidence/issue-56/README.md)、[#57](evidence/issue-57/README.md)、[#58](evidence/issue-58/README.md)和 [#59](evidence/issue-59/README.md)。多 MDX 标签／按需正文与已有动词的显式原形选择已通过 [#9 D1／D3 验收](evidence/issue-9/README.md)。既有干净系统报告保留，其他平台测试按用户要求暂缓。后续为完整默认词典／分级与剩余离线核心 → M4 → M5 → M6，详见[纵向交付计划](lookup-notes-speech-plan.md)。

## 暂定工程选择

Tauri 2 / TypeScript / Rust / SQLite 为已接受的暂定方案 A。这里选择 React / Vite 延续现有原型开发工具，但不将其描述为用户已经单独批准的最终前端框架。工作名为 Lexique；首个开发壳暂用原型 A 的左侧导航，不表示最终布局已经定稿。

界面使用 Neo-Ink（默认新中式水墨）、E-Ink 与 Grayscale E-Ink 三套纸面主题。侧栏可收起为图标，主题在设置中选择；所有主题共享布局、功能与保存保护。

设置保留九组主导航，并在选项较多的页面采用横向标签页：词典分为已安装词典、词汇等级和词典资源；OCR 分为识别偏好、内置识别、ONNX 模型、腾讯云 OCR 和 AI 视觉；AI 与服务分为免密钥服务、DeepL、AI 翻译和共享 AI 配置。普通设置草稿在子标签间保留，未保存的密钥在切换后清除。标签页与滚动条的默认、悬停和按下状态随主题变化，窄窗口内标签可换行。AI 翻译按绑定的共享配置读取服务地址、模型与密钥状态，支持模型覆写；翻译页快捷切换立即保存，非 AI 服务不依赖闲置 AI 配置的读取。

## 必须保持的边界

多设备应用各自持有本地副本，不能把“应用是单一数据源”解释为当前客户端覆盖其他设备。同步设计建议保留记录 / 卡片分歧并在应用内裁决，云文件被直接修改走校验、隔离及显式导入 / 修复；冲突、删除、来源认证与恢复的具体协议仍是 M4 前置门槛，见[同步设计](sync-design.md)。

完整默认词典和分级词表仍需核实来源、质量与再分发许可；当前变位资源和 Windows x64 Supertonic 3 包的准入与分发材料见 #38 收尾。来源网页可供评估，不能证明有再分发权；其他平台、干净机器与正式发行义务继续逐项验收。

语法与分类的 Q1–Q29 已全部确认并实现：笔记内分生词／语法页签，分类首期一层且允许多归属；每条语法最多一张独立编辑的问答卡，编辑不重置进度，删除不返还已用额度。学习快照 v3 覆盖新增数据并继续读取 v1／v2。完整行为见[确认设计](grammar-notes-classification-design.md)，实际检查及平台限制见[验证记录](verification.md#语法笔记与共享分类)。

默认在线翻译状态（默认未启用，已接入五项提供商，见 [ADR 0014](adr/0014-keyless-public-web-translation-providers.md)）、固定 FSRS 核心（`fsrs-rs/6.6.2+libm-0.2.16`）以及在线端 OAuth 回调／零数据库控制面 BFF 与多网盘单活动目标架构（[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md)、[ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md)）均已确认；最低 macOS 实机版本确认与 M5 正式发行义务仍待收口。具体候选资源和分阶段准入门槛见 [开发准备清单](development-readiness.md)。

2026-11-08 语音选择：继续使用已接入的 Supertonic 3，不再测试其他 TTS 模型。Kokoro #6 已测试但音质不满足要求；Pocket TTS #7 未测试、取消计划。现有 CPU 执行、法语女声／男声、正常合成及音频版本规则保持；共用播放偏好已改为 WPM，详见[语音偏好](speech-preferences.md)和 [ADR 0009](adr/0009-continue-with-supertonic-3.md)。许可、其他平台实机与 M5 正式发行仍按各自门槛验收。

2026-12-28 资源政策确认：项目自有源码继续采用 MIT，项目自身的非商用承诺约束项目运作；新核心可以采用已获目标转换／再分发权利的 NC-SA 内容。第三方资源逐来源／字段许可，既有 BY-SA 核心不直接改标 NC-SA；例句可以改写已准入资料并保留来源及改写属性。此决定替代 2026-10-24 的默认 NC 禁令及仅用户导入 CEFR 的政策，见 [ADR 0002](adr/0002-source-and-resource-licensing.md)与[#302 准入报告](resource-admission-302.md)。官方 FLELex 可作为独立 NC-SA 分级来源，Anki 汇编字段仍按上游权利选择；具体混合构建和内置等级由后续内容任务验收，当前本机 CEFR 导入／展示行为保持。内置词典和变位可按许可转换为只读结构化资源；自定义 MDX/MDD、资源与学习数据分离继续保留。

2026-10-26 发行方式调整：Windows / macOS 各提供 x64 和 ARM64，每种组合均提供完整版及 Lite 版，共八种发行物。完整版不受 200 MB 安装包上限限制，但应减少重复资源和磁盘占用；Lite 保留既有包体目标，另列模型下载及安装占用。两版的词典、变位和其他内置资源不因本次调整改变。包体、安装占用和系统运行依赖分别计量；Windows 11 主便携包优先使用已有 WebView2，缺少时提供官方独立离线依赖包与检测提示。本次预发行采用三平台 Lite／Full 与独立语音包矩阵；Lite 校验下载和本地导入已接入，正式发布与平台验收见当前发布计划。

2026-10-27 用户确认新生成语音默认采用 Ogg Opus 48 kbit/s；24 kbit/s 对照样本存在同一句内音量忽大忽小的听感，48 kbit/s 未出现该问题。Windows x64 的编码、存储与播放已在 [#15](evidence/issue-15/README.md)接入，其他平台按各自门槛验收。

2026-11-30 用户确认：模型始终以 1.0 倍速生成，快慢仅在播放时调整，不要求精确 WPM。独立分支内置法语模型改为 KittenTTS 2 Pico，Amelie 女声／Theo 男声；现有音频和学习数据保留，48 kbit/s Ogg Opus 不变。英语 Eleanor／Otis 用于试听 Demo。Windows x64 测试包及验证范围见 [Pico 交付记录](evidence/tts-generation/kitten-pico-integration-2026-11-30.md)。

2026-12-01 补充结论：Pico 的 INT8 与 FP32 原始波形孤立词发音均未通过人工验收；暂不采用 KittenTTS 与 Supertonic 3 混用方案。KittenTTS 2 Mini 孤立词读音正确、男声基本通过，但女声（Camille／Manon 始终上扬、Chloe 略有上扬，加句号无改善）听感仍不理想。用户决定暂时不替换语音模型，继续保留现有方案并归档本轮验证记录，见 [Mini 独立词试听记录](evidence/tts-generation/mini-shortword-demo-2026-12-01.md)。

语音文件保存在 portable 应用目录内，清理不得删除模型、词典或用户学习数据，也不得重置卡片进度。选定内容永久保留、旧版和临时内容限期保留的现行规则由下述 #24 与 ADR 0008 确定，并已接入 Windows x64。

2026-10-29 #15 交付：单个生词加入双卡、卡面、失败重试与 Windows x64 原生重启恢复已接入。语音开发包使用 Supertonic 3 及 48 kbit/s Ogg Opus，慢速对同一音频使用 0.6 倍速；机器合成标识、缓存、安全清理和持久错误日志已实现，实播与缓存回归通过，见 [#15 证据](evidence/issue-15/README.md)。后续评分、队列及音频保留已分别完成 #22／#24 的 Windows 验收；其他目标及正式完整版 / Lite 发行仍待后续。

2026-11-02 用户确认：生成语音只使用 CPU，不使用 GPU；例句音频缓存七天；仍在生词本中的单词，其单词音频持久保留，临时查询七天删除。2026-11-03 Q1–Q10 已细化为每词一个选定当前内容永久、上一版自成功切换十四天、最后归属解除七天、临时自生成完成七天，读取不续期；200 MiB 软容量优先保护这些关系。此规则覆盖早期“所有语音均为临时缓存”和访问续期，见 [ADR 0008](adr/0008-selected-word-audio-content-versions.md)及 [#24 规格](issue-24-spec.md)。语音在 schema 17 中已接 CPU 主管、共享内容归属、绝对期限、统一 GC／容量／分块对账、有界四卡窗口及增量更新；窗口和本日实际需求可自动修复，远期保留已提交批量需求。已有识义／听音独立进度和当前作答继续保留，综合验收及性能按[继续实现记录](evidence/issue-24/continuation-2026-11-04.md)逐项完成。批量与未来网页研究见 [补充研究](evidence/issue-24/concurrency-batch-web-research.md)，不代表网页／例句引擎已接入。

2026-11-02 同步方向更新：应用统一负责查看、编辑和裁决；后台限频批量同步，已确认操作在下一次上传前也须本地持久保存。此要求替代允许人工编辑 Sheets 及在表格 / SQLite 两端维护数据的旧目标。推荐桌面 SQLite + 事务 outbox，JSON 清单 + 不可变 JSONL 交换；M6 由 IndexedDB 宿主提交业务状态及 outbox，WASM 继续执行共享调度。CSV / XLSX / PDF 可作按需查看导出，不参与自动回写。见[格式评估](sync-format-evaluation.md)、[同步设计](sync-design.md)和[总规格 #1](https://github.com/zardonc/lexique/issues/1)。

2026-12-01 第一版云端同步规格确认，随后已合入 `main` 并随 `v0.1.0-beta.4` 预发行（公开预发行包要求用户在高级设置配置自定义 OAuth 客户端）：v1 仅接入 Google Drive，面向多台桌面端双向批量同步（S0–S3 + 只增不删的基础检查点）；使用 `drive.file` 与可见专用文件夹、内置默认凭据（支持在默认折叠的「高级设置」中填写自定义凭据）、明文 JSON/JSONL + SHA-256 校验、显式冲突裁决与跨端额度合并；自动滚动 GC 与设备退役排入 v1.1，协议预留后续删除与加密演进位。2026-12-11，用户确认内置指定 OAuth 配置的 Windows x64 Lite 包（源码 `985a8b6`）多设备测试通过；完整音频、macOS 实机、干净机器与正式发行仍按各自门槛验收，见[多设备验收记录](evidence/issue-238/multidevice-2026-12-11.md)、[ADR 0013](adr/0013-google-drive-v1-multi-device-sync.md)、[v1 规格](google-drive-sync-v1-spec.md)与[分片实施计划](google-drive-sync-v1-plan.md)。

2026-12-12 查词与变位近似匹配及查词页最近查询记录已合入 `main`（含于 `v0.1.0-beta.4`），并通过 Windows x64 当前源码便携包的原生验收：交互式查词（四类词典来源）与动词变位采用精确优先、忽略大小写与变音符号（并归一法语直／弯撇号）回退的近似匹配，并在共享查询框下方显示近似提示及提供多词头候选切换；查词页右侧辅助侧栏常驻显示最多 10 条本机持久化最近查词记录。历史不进入学习备份或云同步，学习快照导入、整包恢复及同步检查点替换保留目标库本机历史；生词收藏与标准词头身份维持严格精确。详见[近似匹配与最近记录规格](approximate-lookup-recent-history-spec.md)、[分片实施计划](approximate-lookup-recent-history-plan.md)、[Windows 验收证据](evidence/issue-253/README.md)及[#248](https://github.com/zardonc/lexique/issues/248)。

2026-12-13 免凭据微软与 Google 翻译服务已合入 `main`（含于 `v0.1.0-beta.4`）：微软使用固定 Edge HTTPS JSON 接口，Google 使用固定 HTTPS 公开网页接口，提供尽力而为的翻译，支持系统代理、5,000 字符分片与增量译文；新安装默认未启用，失败不静默切换服务。翻译页五项快捷切换立即保存并取消在途请求；未配置 DeepL／OpenAI 时保留选择并提供前往设置的指引。设置页分别测试两项免凭据服务，翻译偏好保持本机独立，不进入学习快照或云同步，整包恢复保留目标偏好。实际 Windows 构建、原生结果、真实网络观察与其余平台／发行门槛见 [#259 证据](evidence/issue-259/README.md)；设计见 [ADR 0014](adr/0014-keyless-public-web-translation-providers.md)与[规格](keyless-translation-providers-spec.md)。

2026-12-15 多引擎 OCR 流水线与共享 LLM 提供商改造（[#261](https://github.com/zardonc/lexique/issues/261)、#262–#271）及 `ocr-onnx-v1` 资源打包工作流已在 `v0.1.0-beta.4` 之后合入 `main`（PR #272、#273、#275，待随下一预发行版本发布）：在统一 Rust `OcrManager` 下接入优化版常驻 Web Worker（Windows 默认，Rust 预处理 + 随包 `fra + eng`）、macOS Apple Vision（代码已接入纯 Rust `objc2-vision`）、本地 ONNX（`ort` 动态加载 + RapidOCR／PaddleOCR `latin`／`ch` 按需下载或本地 ZIP 导入）、腾讯云 OCR（原生 TC3 v3）与 AI 视觉识别（4 项纯文本／Markdown／LaTeX／表格独立预设下拉 + SSE 流式 + 64×32 视觉测试），并在翻译页提供会话内跨截图保持、但不改写全局默认（且在设置页修改默认时自动同步）的快捷引擎一键重识别与默认关闭的单向离线降级；同时将 OpenAI 兼容配置抽离为独立的多 Profile 共享 `ai-providers` 并在首次读取时无损迁移旧翻译配置。`ai-providers` 与 `ocr-preferences` 保持本机隔离（不进入学习快照与云同步，整库恢复与检查点替换保留目标设备配置，schema 24 不变；回退旧版二进制前需从 `translation-preferences` 剥离 `profile_id`/`model_override` 或清空该键）。自动化单元／回环／DPAPI／Playwright E2E 与 Windows x64 编译已通过，Windows 交互式便携包实机、云端／AI 实网烟测、真实 ONNX 权重推理与 macOS 实机验收仍按 [#271 证据](evidence/issue-271/README.md) 保留为独立门槛。设计见 [ADR 0015](adr/0015-unified-ocr-pipeline-and-shared-llm-provider.md) 与[规格](ocr-llm-redesign-spec.md)。

2026-12-18 Google Drive 断开恢复（已合入 `main`）：本地凭据清理失败时保留绑定并持久暂停同步，重启或整包恢复后仍等待用户点击“重试清理”。成功后完成断开，重新登录才恢复同步；仅远端撤销失败时完成本地断开并提示错误。本地学习与已有云端文件保持，暂停期间关闭登录、凭据切换和云端数据集操作入口。实现与验证见[待清理回归](verification.md#google-drive-待清理暂停与显式重试2026-12-18)及[v1 规格](google-drive-sync-v1-spec.md#62-桌面界面入口)。

2026-12-19 多网盘同步与 WASM 在线学习端规划确认（Q1–Q17）：确立单活动云盘同步目标语义（不同时双写多云），通过非破坏桌面 SQLite `Schema 25` 解耦提供商元数据并保持云端 `v1` 文件协议与学习快照 `v6` 不变；先下沉纯 Rust 同步合并状态机并交付基于 IndexedDB 严格事务、同源零数据库控制面 BFF（Cloudflare Workers / Docker）及浏览器 CORS 直连的 WASM 在线学习端（M6），再在桌面端与在线端同步接入基于 `Files.ReadWrite.AppFolder` 的 OneDrive 适配器（M4-S4），最后落地显式手动退役失效副本（推进 `epoch + 1`）与双检查点保留链滚动 GC（M4-S5）。详见 [WASM 在线端架构设计](wasm-web-learning-design.md)、[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md)、[ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md) 与[分片实施计划](multi-cloud-and-wasm-web-plan.md)。

## 预发行状态（v0.1.0-beta.1 至 v0.1.0-beta.4）

Windows x64 便携 Lite／Full、macOS arm64／x64 未签名 Lite／Full DMG 和各平台独立 `speech-assets-v1` 语音 ZIP 已推进至 `v0.1.0-beta.4` 公开预发行（含 Google Drive 自定义凭据同步、近似匹配与最近查词记录、免凭据翻译）；多引擎 OCR／共享 LLM（#261–#271）、待开发侧栏入口隐藏（PR #274）与 `ocr-onnx-v1` 资源打包工作流（PR #275）已合入 `main`，待随后续预发行版本交付。Windows 程序已人工验收，macOS 原生构建与法语 CPU 合成通过 CI，仍需 Mac GUI 和设备验收。Lite 只省略离线语音资源，词典、变位、词频和内置法英 OCR 与 Full 相同。固定 `speech-assets-v1` 的 ZIP 保持不可变；应用安装前验证构建固定的 SHA-256，不改写只读应用包。早期首版发布基线见[发布计划](release-prep-v0.1.0-beta.1.md)。
