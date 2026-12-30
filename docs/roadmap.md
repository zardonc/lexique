# 开发路线

更新：2026-12-28。沿用用户确认的 M0–M6 阶段顺序；中间里程碑用于开发验收，桌面正式发行仍需满足默认词典、完整约定变位及四平台离线语音要求。每个平台同时提供内嵌模型的完整版和可由用户下载模型的 Lite 版，两版均使用 Supertonic 3，尚未正式发行。

2026-12-28，[#296](https://github.com/zardonc/lexique/issues/296) 确认工具链／公共缓存阶段
先行，资料核查可以并行。[#302 准入报告](resource-admission-302.md)允许已准入官方
FLELex 作为独立 NC-SA 来源，源码仍 MIT、项目自身非商用、第三方分别许可；原 NC
禁令和仅用户导入 CEFR 政策已由 [ADR 0002](adr/0002-source-and-resource-licensing.md)
及 [ADR 0012](adr/0012-user-imported-cefr-grading-overlay.md)替代。#303 可先采用现有
BY-SA 核心小批次、未知等级及有来源的改写例句贯通，再验证独立分级与实际混合构建。
现有本机导入叠层、已发布包和既有学习数据保持；本报告不实现新词库或下载流程。

## UI 重新设计与细化（2026-11-28 新增，2026-12-02 冻结规格）

用户要求重新设计并细化应用 UI，作为正式桌面发行前的独立交付批次，与 M4 同步设计并行规划。先审查现有查词、生词本、语法、复习、变位、翻译与设置流程，确认视觉方向和交互方案，再按页面分批实现。

范围包括导航与信息层级、版式与内容密度、字体与间距、共用组件、三语与主题一致性，以及窄窗口、键盘操作和可访问性。加载、空白、错误、未保存修改及恢复状态一并细化；保留已有功能、学习数据和明确保存／联网边界。每批以确认后的设计及适用的浏览器／Windows 原生流程验收，其他平台仍按原门槛执行。

2026-12-02：新 UI 重构规格与 4 批次实施计划已冻结，锁定 `lexique-md3e-polished.html` 蓝本（保留原生窗口框架）、Tailwind CSS + `shadcn/ui` 单一主组件底座、三套新主题（`neo_ink` 默认、`e_ink`、`gray_eink`，全面替换旧主题枚举）、运行时零外部 CDN（轻量拉丁子集字体 + 用户指定的宋代画风水墨山水 WebP）及 6 类 GPU 合成层动效边界，详见 [UI 重构规格](ui-rebuild-spec.md)与 [UI 重构分批实施计划](ui-rebuild-plan.md)。Batch 1–4 已完成开发；Batch 4 完成七组设置、单选卡片、WPM 滑块与公共弹窗，Windows release 构建和原生偏好保存／离开保护／重启保持检查通过，综合回归见[验证记录](verification.md)。断网验收按用户要求暂缓；其他平台、干净机器与发行验收仍待完成。

## 当前后续顺序

继续使用现有 Supertonic 3 CPU 语音，停止替代 TTS 模型测试，见 [ADR 0009](adr/0009-continue-with-supertonic-3.md)。#5 保留独立对照结果；#6 已测试且音质不满足要求；#7 未测试、取消计划。候选比较不再是后续开发的前置条件，现有音频版本／缓存规则及回归检查继续适用。

| 顺序 | 下一批交付 | 进入实施前的边界 |
| --- | --- | --- |
| 1：Windows x64 已验收 | 共用 [WPM 设置](speech-preferences.md)：80–240、步长 20、默认 180，试听／保存／所有已接入发音入口／重启恢复 | 两声线基准、端点人工试听与用户干净系统报告通过，见 [#56](evidence/issue-56/README.md)；学习与音频身份保留 |
| 2：Windows x64 已验收 | Lexique 3.83 `freqlemfilms2` 词性去重合计 → 生词列表及详情颜色／标签 | 完整来源／CC BY-SA 4.0 通知、原始样本、100／10 及未知状态、原生恢复与开发包通过，见 [#57](evidence/issue-57/README.md)；不代替 CEFR |
| 3：Windows x64 已验收，系统选词 | 应用内及其他应用选区 → 翻译模块核对 → 明确离线查词；前 5,000 字截断 | [#58 证据](evidence/issue-58/README.md)：真实全局键、网页／编辑器、焦点／保存保护及恢复；PDF API 不支持明确列出，其他平台执行暂缓 |
| 4：Windows x64 已验收，屏幕 OCR | 其他应用框选 → 自动本地 OCR／预览 → 可编辑原文／选词 → 同一查词链路；UI Batch 2 移除图片上传／粘贴图片入口 | [#59 证据](evidence/issue-59/README.md)：固定完整运行库／法语数据、125%／175% 双屏与负坐标、禁网、错误／取消、快捷键保存及学习数据保持；Batch 2 原生窗口待复验，其他平台暂缓 |
| 5：D1／D3 Windows x64 已验收，语法／分类已实现 | [#9 D1／D3](evidence/issue-9/README.md)：多 MDX 标签／按需正文、当前词典的显式动词原形选择；[语法与分类](grammar-notes-classification-design.md)已接入；D2 核心摘要／自选 CEFR 与 CSV／Markdown／ZIP 导入导出已接入 | D2 默认词典／CEFR 来源仍须准入；#9 保持 `needs-triage`，D4 已由 #21／#22 接入；C2 的语法／分类已批准，其余 C1–C4 范围未整体批准；例句朗读／摘录见 #64–#66 |
| 6：M4 | 免凭据微软／Google、DeepL 与共享多 Profile AI 翻译／OCR 已合入 `main`；Google Drive v1 同步（`schema 22–24`）已合入 `main` 并随 `v0.1.0-beta.4` 预发行 | 多网盘抽象（`Schema 25`）、OneDrive（M4-S4）与滚动 GC／副本退役（M4-S5）按 [四阶段分片实施计划](multi-cloud-and-wasm-web-plan.md) 推进 |
| 7：M5 | Windows／macOS × x64／ARM64 × 完整版／Lite 共八种发行物，统一使用 Supertonic 3 | 本次首期输入、词频与 WPM 各目标实际验收；模型许可、完整资源、干净机器首装禁网、Lite 下载后禁网、签名／公证及依赖门槛 |
| 8：M6 | 浏览器轻量学习端、纯 Rust WASM + IndexedDB 严格事务持久化 + 同源零数据库控制面 BFF + 浏览器 CORS 直连多网盘会合 | 架构已锁定于 [WASM 在线端设计](wasm-web-learning-design.md)、[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md) 与 [ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md)；按 [四阶段分片实施计划](multi-cloud-and-wasm-web-plan.md) 先完成多网盘解耦再交付 M6 |

新增范围及每片退出条件见[选词、OCR、词频与 WPM 交付计划](lookup-notes-speech-plan.md)。WPM、词频、系统选词、OCR 及 #9 D1／D3 已完成 Windows x64 检查；查词的当前边界见[有界切片](lookup-enhancement-slices.md)。2026-11-11，#64–#66 已接入学习例句朗读和逐句出处摘录，Windows x64 原生合成／缓存播放、旧库升级、真实保存与重启检查通过，见[#65](evidence/issue-65/README.md)及[#66](evidence/issue-66/README.md)。D2 继续保留资源准入门槛，#9 其他 C2 范围保持开放。其他平台测试按用户要求暂缓；此前 M1／M2／#24／变位 Windows 验收不变。

MDX 交付范围为 1–2 份法语相关词典随完整版和 Lite 提供，其他候选只内置来源／下载页链接。2026-11-11，一份 FreeDict 法英 0.4.1 补充 MDX 和八类、12 项自选链接完成 Windows x64 接入；原生随包查询、来源保存、目录升级、资源恢复及学习数据保持见[接入证据](evidence/d2-mdx/README.md)。原内容为 2018-08-11，WikDict 的原作授权仍未闭合；[候选准入](d2-resource-admission-research.md#法语随包范围与用户自选链接)、完整 D2／CEFR、MDD 与 M5 正式发行继续按各自门槛执行。

2026-11-19 UTC，Q1–Q29 确认的语法笔记与共享分类已接入现有学习链路，不依赖 D2 全量词库。语法记录具有独立身份及文字问答卡，生词与语法共用分类、复习队列和每日额度；schema 19 与学习快照 v3 保存新增数据，旧 v1／v2 备份仍可恢复。检查和交付边界见[验证记录](verification.md#语法笔记与共享分类)；按分类复习、分类层级、同步及通用导入导出仍在后续范围。

## 阶段范围

2026-11-29，D2 固定核心完成资源准入、用户反馈的语义验收及 Windows x64 查询／保存／
整机离线重启／目录搬移／故障恢复检查；原生选择器及官方 FLELex 本机导入通过。
收尾结果见[验收记录](evidence/d2-closeout/verification-2026-11-29.md)。592 个扩展组及默认
随包 CEFR 继续暂缓；旧版升级本次按用户要求跳过，历史证据保持原身份。#9 其他范围和 M5 继续开放。

1. 资源可行性与原生构建验证：落实项目 MIT 与默认资源的分别许可，核查内置词典 / 变位 / 词表 / TTS 的许可和覆盖；验证原生构建与关键资源组合的可行性，明确最低 macOS 和四架构依赖。包体计量及 Windows WebView2 离线依赖策略已确认，细节和准入门槛见 [开发准备清单](development-readiness.md)。内置词典与变位可在许可允许时转换为只读结构化资源，自定义 MDX/MDD 支持保留。
2. 第一条真实链路：离线查询 → 创建笔记 → SQLite 保存 → 关闭并重启后恢复。先确认笔记、分类、卡片模板与导入导出字段；以原型的交互为参考，以真实数据与失败状态为验收依据。
3. 复习核心：先验证固定 FSRS 候选、原生 / 实际 WASM 一致性及听音卡所需单词离线语音的可行性，再接完整持久化、评分 UI 与撤销；保留必要日志与完整状态快照。
4. 完整离线核心：已完成 Windows x64 约定变位反查、全部匹配及逐表达 Supertonic 3 发音；首期新增系统选词、屏幕 OCR、词频颜色及共用 WPM，按上述切片完成，继续补齐词典／分级和其他离线模块。
5. 外部能力与同步：安全保存用户凭据，接普通翻译 / OpenAI 兼容服务；先冻结跨云文件协议、事务 outbox、冲突 / 删除 / 恢复规则，再分阶段交付 Google Drive、OneDrive 后台批量同步与可验证清理，数据查看和修改均在应用内完成。
6. 桌面发行验收：Windows 按免安装 portable 交付并验证 `.exe` 同级数据目录、移动与重启；macOS 的分发方式单独确认。验证四架构首装禁网和完整默认资源包体积，以及签名、公证与发行资源声明。
7. 第二阶段：新增移动浏览器复习应用与必要 BFF，实际调用 WASM FSRS；先验证 IndexedDB 的业务状态 / outbox 原子提交与强关恢复，再接同一文件协议、授权、限流 / CSRF 与跨设备进度。听写 / 自定义文章 / 可选翻译模型按单独批次交付。

每条真实链路在实现前列出失败场景，开发中运行 lint / typecheck，结束时运行完整 E2E 并保留截图、导出或数据库回读证据。后端测试先编译，执行阶段硬性 60 秒超时。禁止用“没有测试可运行”当作通过。

M3 变位的逐项范围、23 区块矩阵和着色模式保持已确认的[变位范围](m3-conjugation-scope.md)。2026-11-07，[实施规格 #38](m3-conjugation-spec.md)的 #39–#49 已完成约定的 Windows x64 验收：匹配格式 6 的新鲜 TTS 包获用户断网通过，完整表达反查／发音、三种着色和持久排序、双向词典导航及学习数据保持有实际原生证据。全资源覆盖、紧凑存储等价性、CLI 预算及边界见 [#38 收尾](evidence/issue-38/README.md)。其他 M3 模块、其他平台实机和 M5 正式发行继续按各自门槛执行。

2026-10-25 M1 访谈补充：采用现有 FreeDict 小样验证“逻辑引用 + 微型兜底摘要 + 独立笔记”的同词一份记录，以及查词摘要置顶、原文 / 笔记分开、收藏状态联动与重启恢复。[保存规则](m1-note-saving.md)已逐项确认，包含搜索、三种字段排序与偏好恢复、重复收藏及编辑冲突处理；正式规格为 [#10](https://github.com/zardonc/lexique/issues/10)。资源测试后的多词典、完整摘要、词形反查与 M2 复习日期排序见[后续需求暂存](deferred-lookup-requirements.md)，明确不纳入 #10。

2026-10-25 M1 当前状态：Windows x64 的本地链路及 release portable 已验证，见[验证记录](verification.md#m1-windows-复盘修复与-macos-阻塞)。macOS 专属编译、退出保护与恢复验证仍为 **blocked — 等待 macOS 执行环境**，后续按[阻塞清单](macos-m1-blockers.md)集中执行；Windows ARM64 仅编译通过。下述 M2 规则来自独立访谈，不因 Windows M1 通过而宣称 M2 或完整发行就绪。

2026-10-25 M2：Q1–Q42 已逐项确认，完整规则与核对来源见[M2 确认稿](m2-review-core.md)，随后已发布[规格和工单](m2-ticket-plan.md)。同词的识义卡与听音卡分别保留进度，见 [ADR 0005](adr/0005-independent-progress-for-vocabulary-card-types.md)。支持生词本单个 / 批量加入、暂停与恢复；收藏自动加入默认关闭且不追溯。重复收藏、再次加入或音频重试不重置进度，也不解除主动暂停。卡面精简，共用可编辑例句；只有法语或中文也可保存并标“待补例句”，继续允许复习。

调度首选验证候选为 `fsrs-rs v6.6.2`，使用固定版本默认参数、不提供优化与额外间隔随机扰动；保持率 70%–99%、默认 90%，修改仅作用于后续评分。学习日以本地凌晨 4 点为界，旧到期时间保留为实际时间点；长期间隔取整为 1–36,500 天，在目标学习日凌晨 4 点到期，分钟步骤按完整实际间隔，见 [ADR 0006](adr/0006-learning-days-and-absolute-review-times.md)。时钟倒退至最近评分之前时暂阻评分并提示，保留历史。

每日额度按用户后续决定采用三项设置：新卡上限（现有默认 20）、复习上限（现有默认 50）及新卡是否忽略复习上限（默认关闭）。新卡首次成功评分计数；跨日学习和长期复习占复习额度，日内学习重复不占额度；跨日学习优先纳入。两项数值可设为 0，当天修改保留已用次数。到期分钟级学习优先，不提前学习；同词另一张卡不因评分而暂缓，仍遵守到期、音频和额度限制。队列及一级评分撤销须跨重启恢复，撤销返还原评分的额度影响；生词本按同词已学习卡最早的原始到期时间排序。

单词离线发音与播放提前到 M2，完整变位及例句朗读仍属 M3。#13 原生 / 实际 WASM 验证与 #14 Windows x64 单词语音准入已完成。#15–#21 已接入单个生词双卡、离线语音、独立评分与排程、完整队列、一级撤销、管理、共享例句及下次复习排序。2026-11-01，#22 的 Windows x64 / 实际 WASM 综合检查通过，用户确认全新 Windows 断网功能正常，并明确 macOS 验收留待后续、不阻塞继续开发；未发现其他阻塞问题，按用户授权完成 #22 验收。完整证据及限制见 [#22 收尾报告](evidence/issue-22/review-2026-11-01.md)。macOS 编译/实机与其他架构实机仍待验证，既有 macOS M1 blocked 清单和 M5 四目标正式发行门槛继续保留。

## #24 队列与音频优化验收（2026-11-05）

Q1–Q10、[正式规格](issue-24-spec.md)及[十子票依赖图](issue-24-ticket-plan.md)已确认发布，#24 及 #25–#34 的 Windows x64 本期验收完成。schema 17 已实现批量快照、选定／后继执行、共享内容保护、持久修订和有界窗口／delta；窗口及本日修复按实际额度需求规划，GC／容量／分块对账由独立 worker 执行。独立对账、综合原生、同期性能与用户干净系统离线结果见[实施记录](evidence/issue-24/continuation-2026-11-04.md)和[验收清单](evidence/issue-24/acceptance-matrix-2026-11-05.md)。M2 规则不变，其他平台与正式发行继续按各自门槛验收。

## S1 共用 WPM（2026-11-08）

[#56](https://github.com/zardonc/lexique/issues/56)已接入 80–240 WPM、20 WPM 步长、100／180／240 预设与短句试听；单词、听音卡和逐表达变位使用同一保存偏好与声线基准。Windows x64 原生重启、十项实播、旧格式读取、失败写入及学习／选定音频保持检查通过；用户确认两声线端点均清晰自然，并报告干净系统通过，见[#56 证据](evidence/issue-56/README.md)。例句朗读和正式发行沿用既有阶段，其他平台测试暂缓。

## S2 词频标记（2026-11-08）

[#57](https://github.com/zardonc/lexique/issues/57)已接入完整 Lexique 3.83 只读资源及生词列表／详情标记；三语／三主题、100／10 与未知、原始样本、原生资源故障／重启及学习数据保持通过。普通和含语音的 Windows x64 开发包都保留完整源、法律原文、署名和转换器，见 [#57 证据](evidence/issue-57/README.md)。词频不参与学习数据保存或同步；分级词表与其他平台／正式发行单独验收。

## M4 / M6 同步规划补充（2026-11-02）

此次方向替代早期可人工编辑 Sheets 的双向方案，保留既有阶段顺序。[同步设计](sync-design.md)给出 SQLite + JSONL 的综合评估、来源依据、冲突与故障矩阵；正式跟踪沿用[总规格 #1](https://github.com/zardonc/lexique/issues/1)。以下为后续拆票顺序建议，尚未实施或冻结全部默认值。

| 批次 | 可审查的交付结果 | 验收门槛 |
| --- | --- | --- |
| M4-S0 | 文件协议、共享范围及故障样例 | 稳定身份 / generation、因果与同词冲突、额度、来源认证、成员 / epoch；CSV / XLSX 作为查看导出 |
| M4-S1 | 所有本地业务写入的事务 outbox 与已有数据接入 | SQLite 实际持久配置；确认后禁网强关 / 重启仍有业务及待发操作，非破坏迁移 |
| M4-S2 | 双副本不可变分段、最后发布清单、去重与冲突裁决 | 缺口 / 乱序 / 半文件、上传中继续学习、结果不明重试、评分 / 撤销分支不丢失 |
| M4-S3 / S4 | Google Drive 首条真实批量链路，再复用协议接 OneDrive | 各自授权、对象身份、发现 / 分页、配额、条件 / 冲突写入及故障恢复；不得逐次评分请求网盘 |
| M4-S5 | 一致检查点、滚动 GC、设备退役及跨云恢复 | 持久 ack / rebase、上一基线及增量链、可信替代元数据、历史保留；离线设备与分叉阻止不安全清理 |
| M6-B1 | IndexedDB 宿主 + 实际 WASM 的持久评分 | 事务完成后确认、多标签页、配额 / 私密模式 / 升级 / 强关；无法持久化时保持真实能力限制 |
| M6-B2 | 浏览器与桌面使用同一协议会合 | OAuth / BFF / 会话 / CSRF、后台挂起、跨端冲突 / 额度及退役回归；不能依赖页面关闭时上传 |

自动间隔、分段大小和压缩阈值为待压测参数；五分钟限频与 4 MiB / 2,000 操作仅是设计起点。单设备快照可作为先行备份，但不能据此宣布多设备同步完成。可选音频共享另遵循 [#24 研究](evidence/issue-24/concurrency-batch-web-research.md)，不混入文本 outbox，也不提前宣称浏览器音频已可用。

2026-11-30：KittenTTS 2 Pico 替换已完成独立分支 Windows x64 开发集成与测试包；模型始终原速生成，仅播放器调整速度。八组合 Demo、自动检查和余下人工／发行门槛见 [Pico 交付记录](evidence/tts-generation/kitten-pico-integration-2026-11-30.md)。

2026-12-01：第一版云端同步（仅 Google Drive）设计规格与分片实施计划已确认，覆盖 M4-S0 至 M4-S3 及只增不删的基础检查点（含后续删除与 GC 演进预留），自动滚动 GC 与设备退役排入 v1.1（M4-S5）；核心实现、设置页登录／自定义凭据 UI 与自动化验收随后已合入 `main` 并包含于 `v0.1.0-beta.4` 预发行，真实 Google 登录与跨设备验收按各自门槛完成。详见 [ADR 0013](adr/0013-google-drive-v1-multi-device-sync.md)、[v1 规格](google-drive-sync-v1-spec.md)与[分片实施计划](google-drive-sync-v1-plan.md)。

2026-12-11：用户确认源码 `985a8b6` 的 Windows x64 Lite 包多设备测试通过，
M4-S3 的 Windows x64 Google Drive 多设备测试包验收已完成，见[验收记录](evidence/issue-238/multidevice-2026-12-11.md)。
完整音频、其他平台、干净机器与正式发行继续按各自门槛验收；本次反馈不改变已公开版本的功能范围。

2026-12-18：`main` 补齐 Google Drive 断开失败的持久暂停与显式重试清理（PR #272）。标记写入本机元数据，清理失败保留绑定并阻止自动／手动同步和新授权；重启与整包恢复保持暂停，清理成功后重新登录恢复。此修复属于现有 M4-S3 恢复流程，不新增里程碑、schema 或云端协议；验证及平台限制见[待清理回归](verification.md#google-drive-待清理暂停与显式重试2026-12-18)，不替代已有测试包的实机验收。

2026-12-19：完成多网盘同步与 WASM 在线学习端联合规划（Q1–Q17），锁定按 **阶段 1（纯 Rust 同步核心抽离 + 桌面 `Schema 25` 多网盘抽象）→ 阶段 2（WASM 在线学习端 + 同源零数据库控制面 BFF + Google Drive CORS 会合，M6）→ 阶段 3（桌面 + 在线双端接入 OneDrive `Files.ReadWrite.AppFolder`，M4-S4）→ 阶段 4（显式手动退役失效副本推进 `epoch + 1` + 双检查点保留链滚动 GC，M4-S5）** 顺序推进，共 9 个垂直切片。详见 [WASM 在线端架构设计](wasm-web-learning-design.md)、[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md)、[ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md) 与[四阶段分片实施计划](multi-cloud-and-wasm-web-plan.md)。

2026-12-01：Pico FP32 原始孤立词仍读错，Mini 读音正确但女声普遍存在语调上扬（Chloe 略轻、Camille／Manon 始终上扬且与句号无关）；用户决定暂不替换语音模型、暂不混用 KittenTTS 与 Supertonic 3，仅保留本分支验证结论与文档，见 [Mini 独立词试听记录](evidence/tts-generation/mini-shortword-demo-2026-12-01.md)。

2026-12-12：查词与变位近似匹配及查词页最近查询记录的五张垂直切片已在集成分支实现（[#248](https://github.com/zardonc/lexique/issues/248)、[#249](https://github.com/zardonc/lexique/issues/249)–[#253](https://github.com/zardonc/lexique/issues/253)）。Windows x64 当前源码便携包验证四类词典、格式 6 变位、最多 10 条历史及原生重启；真实 Larousse／Robert MDX 的冷／热 IPC 延迟满足 1,500／250 ms 预算，学习快照、整包恢复和同步检查点替换保持本机历史与标准词头身份。既有 M0–M6 范围与公开预发行内容保持；其他平台和正式发行门槛继续单独验收。详见[近似匹配与最近记录规格](approximate-lookup-recent-history-spec.md)、[分片实施计划](approximate-lookup-recent-history-plan.md)与[Windows 验收证据](evidence/issue-253/README.md)。

2026-12-13：M4 集成分支已实现免凭据微软／Google 翻译、系统代理、分片进度、五项快捷切换与独立连接测试（[#255](https://github.com/zardonc/lexique/issues/255)、[#256](https://github.com/zardonc/lexique/issues/256)–[#259](https://github.com/zardonc/lexique/issues/259)）；微软使用 Edge 匿名 JSON 接口。Windows 构建与原生、备份／恢复、旧 reader 和真实网络结果见 [#259 验收](evidence/issue-259/README.md)。保留默认未启用、零静默回退和本机偏好边界；macOS 实机、干净机器、签名及正式发行继续分别验收，既有 M0–M6 范围与公开预发行内容保持。

2026-12-15：集成分支已完成多引擎 OCR 流水线与共享 LLM 提供商改造的 10 张子票实现与自动化整体验收（[#261](https://github.com/zardonc/lexique/issues/261)、[#262](https://github.com/zardonc/lexique/issues/262)–[#271](https://github.com/zardonc/lexique/issues/271)）：包含统一 `OcrManager` 与前／后处理、常驻 `fra + eng` Web Worker、共享多 Profile `LlmProvider` 与旧翻译配置无损迁移、AI 视觉 SSE 流式与 Markdown／LaTeX／表格预设、腾讯云 TC3 v3 与 DPAPI／Keychain 凭据槽、macOS Apple Vision 代码接入与单向离线降级，以及 `onnxruntime`／RapidOCR／PaddleOCR 资源准入、断点续传／本地 ZIP 管理器和 `ort` 动态加载纯 Rust PP-OCR 推理引擎。Windows x64 自动化回归、DPAPI／回环／便携目录搬移、Playwright E2E 与二进制编译结果及剩余 Windows 实机交互／实网烟测／真实 ONNX 权重推理与 macOS 实机待验清单见 [#271 验收证据](evidence/issue-271/README.md)；规格与架构决策见[架构规格](ocr-llm-redesign-spec.md)、[实施计划](ocr-llm-redesign-plan.md)与 [ADR 0015](adr/0015-unified-ocr-pipeline-and-shared-llm-provider.md)。既有 M0–M6 范围与公开预发行内容保持，尚未发布。

## 暂缓 / 待开发模块（`pending`）

- **主题词汇（Topics，页面索引 `4`）**：`pending` — 尚未实现，左侧导航栏底部入口暂时隐藏；保留 `navigation.tsx` 索引与禁用保护、`icons` 及 `content.ts` 中的三语文案，以便后续继续开发。
- **练习（Practice，页面索引 `6`）**：`pending` — 尚未实现，左侧导航栏底部入口暂时隐藏；保留 `navigation.tsx` 索引与禁用保护、`icons` 及 `content.ts` 中的三语文案，以便后续继续开发。

## 预发行准备状态（v0.1.0-beta.1 至 v0.1.0-beta.4）

Windows x64 Lite／Full、macOS arm64／x64 Lite／Full 和三平台独立 `speech-assets-v1` 语音包已推进至 `v0.1.0-beta.4` 公开预发行（已包含 Google Drive 自定义凭据同步、查词／变位近似匹配与最近记录、免凭据微软／Google 翻译）；多引擎 OCR 与共享 LLM 提供商改造（PR #272、#273）、隐藏待开发侧栏入口（PR #274）及 `ocr-onnx-v1` 模型包工作流（PR #275）已合入 `main`。Windows 使用已人工验收的程序，语音下载与本地导入通过原生检查；macOS 两架构通过原生 CI 构建、Full 资源清单及法语 CPU 合成烟测，GUI 和设备验收仍待执行。发布工作流仅手动触发，人工验收输入控制发布操作；已有公开资产复用且不覆盖。主题词汇、练习、OneDrive 与在线学习端尚未发布。第三方资源许可、干净机器、签名与公证门槛继续保留。早期发布基线见[发布计划](release-prep-v0.1.0-beta.1.md)，验证汇总见[验证记录](verification.md)。
