# 翻译模块的选中文本与 OCR 查词

日期：2026-12-15。系统取词与屏幕 OCR 已完成 Windows x64 基线检查，见 [#58](evidence/issue-58/README.md)与 [#59](evidence/issue-59/README.md)；多引擎 OCR 流水线与共享 LLM 提供商改造见 [#261 规格](ocr-llm-redesign-spec.md)、[ADR 0015](adr/0015-unified-ocr-pipeline-and-shared-llm-provider.md)与 [#271 验收证据](evidence/issue-271/README.md)。其他平台实机执行仍按平台清单分别验收，正式跟踪见[后续计划](lookup-notes-speech-plan.md)与[总规格 #1](https://github.com/zardonc/lexique/issues/1)。

## 选中文本查词

运行中的 Lexique 支持用户在应用内或其他应用中选中文字后主动取词。系统设置提供“取词快捷键”，默认 `Ctrl+Alt+Shift+D`，允许自定义。所有取词结果保留原始文字并进入翻译模块的可编辑原文框，不自动查询或打开词典模块；用户可明确选词查询离线词典，再选择打开完整结果。选中翻译结果中的法语文字也可使用同一路径。

- 首期桌面范围为 Windows 11／macOS 的 x64／ARM64；其他应用选词是必交付范围。支持矩阵至少覆盖浏览器网页、文本编辑器及可选文字 PDF，并逐平台列出实测应用与版本。
- 获取选择必须发生在切换焦点前。优先使用系统提供的选中文字能力；无法获取、未选中文字、权限被拒及来源应用不支持时分别显示真实状态，提供主动粘贴或 OCR 入口。
- 保留重音、大小写、撇号、连字及原始拼写；翻译输入和取词结果最多保留前 5,000 个 Unicode 字符，超过部分截断。词典查询仍沿用非空、无控制字符及 1–512 UTF-8 字节边界；可在原文中选取单词或短语查询。
- 系统取词默认 `Ctrl+Alt+Shift+D`，屏幕 OCR 默认 `Ctrl+Alt+Shift+O`，两者均可在设置中独立更改并跨重启保存。注册冲突显示错误并保留此前注册，不阻止其他查词入口。
- 查词只读取资源；保存生词继续经过既有明确收藏与保存流程。打开结果、切换页面及迟到响应均沿用未保存笔记保护和当前查询生命周期。

## 屏幕区域 OCR 查词

用户按截图快捷键或点击“截图查词”，在冻结的显示器上框选区域；选定后自动返回翻译模块、保留截图预览并启动本地 OCR。识别文字进入可编辑原文框，用户核对后再明确选择词语查询。2026-12-02 的 [UI 重构 Batch 2](ui-rebuild-plan.md) 已移除图片文件上传与粘贴图片入口；文本粘贴、截图预览、识别重试与纠正保留。

- 首期必须包含其他应用上方的屏幕区域框选，不能以图片导入替代。验证多显示器、不同缩放比例、区域坐标与取消框选。
- 默认识别法语与英语（`fra+eng`），保留法语重音、撇号与换行；识别文本可编辑，未识别到文字及明显不确定的结果可纠正。整段 OCR 结果不自动转换成生词记录。
- 默认离线、CPU 识别；已准入的运行库及 `fra`／`eng` 语言数据随完整版及 Lite 提供，备齐文件后首次禁网可用。默认 OCR 不依赖翻译／AI 服务账户；用户主动切换腾讯云 OCR、AI 视觉识别或发送文本进行在线翻译时遵守显式隐私声明与各自数据去向规则。
- 仅接收 PNG／JPEG；图片最多 16 MiB、4,096×4,096，原生入口先解码校验。各显示器快照最多 8,192×8,192、合计最多 64 百万像素；框选结果沿用图片上限。识别文字保留前 5,000 个 Unicode 字符，多余部分截断。损坏／超限图片、缺资源、识别失败、空文字及低置信度各有可见状态与重试／纠正入口。
- 可取消识别和重试；离开页面或开始新请求后，旧请求不得覆盖当前输入。截图及识别原文只用于本次操作，不自动写入日志、笔记或云同步。

## 平台与资源准入

系统选词跟踪于 [#58](https://github.com/zardonc/lexique/issues/58)，OCR 跟踪于 [#59](https://github.com/zardonc/lexique/issues/59)；#59 复用 #58 的原文、请求编号与明确查词链路，两票均为 #1 的子票。Windows 已验收网页／RichEdit 系统选区和双屏 OCR；WebView2 PDF 查看器不提供可读取的 TextPattern 选择，可改用主动粘贴或 OCR。

Windows 的选择获取、快捷键和区域截屏通过桌面平台边界接入；macOS 单独接入并验收辅助功能／屏幕录制权限的授权、拒绝、撤销与恢复。只在用户触发对应操作时请求所需权限。受保护内容和无法提供选择的应用须列明实际限制。

参考维护中的 [STranslate](https://github.com/STranslate/STranslate)（MIT；2026-11-06 有更新）和 [Easydict](https://github.com/tisfeng/Easydict)（GPL-3.0；2026-11-08 有更新）的系统选词、截图与焦点交互设计。参考日期为 2026-11-08；Easydict 的设计参考不改变本项目 MIT 许可，代码复用仍须单独核对许可。

固定 Tesseract.js／core 7.0.0、`tessdata_fast` 法语 `fra` 与英语 `eng`、XCap 0.9.9，来源、完整语言数据及法律原文见[资源目录](../resources/tesseract-fra/README.md)；可选按需下载或本地 ZIP 导入的 `onnxruntime` v1.23.2 与 RapidOCR／PaddleOCR `latin`／`ch` 模型包见[ONNX 准入记录](../resources/ocr-onnx/README.md)。六份 WASM 核心随程序提供，由上游能力探测选择；本地 worker、模型与解码边界已在实际 Windows WebView2 禁网检查。平台专属执行、真实 ONNX 权重实机推理与 M5 完整发行仍按[资源准入清单](development-readiness.md)与 [#271 证据](evidence/issue-271/README.md)分别验收。

## 验收边界

独立验收“其他应用选区 → 可编辑输入 → 真实离线查词”和“其他应用屏幕区域 → 本地 OCR → 核对／选词 → 真实离线查词”。两条链路均覆盖权限失败、空输入、重音与撇号、快捷键冲突、取消和迟到结果、无词条／资源错误，以及未保存笔记、原生重启后既有学习数据保持。浏览器预览与 mock 不能替代系统选词、截屏或平台权限的原生证据。

## Google 翻译

桌面设置的“服务与密钥”中可选择并保存 Google 翻译（`google`），无需登录或密钥。只读卡片显示固定官方主机 `translate.googleapis.com`、非官方公开网页接口的尽力而为说明，并提供独立测试连接；测试不改变当前服务。新安装仍默认未启用，翻译页明确显示数据去向，用户点击翻译后才发送原文，不自动切换到其他服务。

5,000 个 Unicode 字符以内的原文按段落／句子边界分片，每片最多 4,000 字符；首片锁定检测语言，自动检测与非法语目标同语时先回退译向法语，再显示逐片译文。中途失败保留已译内容并显示“不完整，请重试”；编辑、取消或离开页面使在途请求失效。每个 HTTP 请求最多 30 秒，全部分片共用 90 秒期限，测试连接最多 15 秒。系统代理随桌面 HTTP 客户端启用；服务拦截、频率限制及网络错误分别显示。

翻译偏好仅保存在本机，排除出学习快照与云同步，整库恢复保留当前设备偏好，不新增凭据槽或 SQLite schema。降级到不支持 `google` 的旧应用前，应先把当前翻译服务切回 `disabled`、`deepl` 或 `openai_compatible`；旧应用会拒绝未知枚举值并报告保存的设置损坏。设计见 [ADR 0014](adr/0014-keyless-public-web-translation-providers.md)，本片范围见 [#256](https://github.com/zardonc/lexique/issues/256)。

## 微软翻译

微软翻译（`microsoft`）沿用免凭据服务的设置、独立测试连接、语言选择、增量译文和失败重试入口。卡片显示固定官方主机 `edge.microsoft.com` 与非官方公开网页接口的尽力而为说明；测试不改变当前服务，也无需保存密钥。

微软通过 `/translate/translatetext` 直接提交 JSON 字符串数组，查询参数包含目标语言、显式源语言与 `isEnterpriseClient=false`；自动检测省略源语言。`zh-CN` 映射为 `zh-Hans`，请求无需登录、令牌、Cookie 或密钥，且拒绝重定向。遇到服务阻断或 CAPTCHA 显示服务被阻止或暂不可用。原文按应用策略每片最多 1,000 个 Unicode 字符，复用首片语言锁定、法语回退、部分译文和取消规则，以及 30／90／15 秒的请求、整次翻译和连接测试期限。

`microsoft` 偏好也排除出学习快照与云同步，整库恢复保留当前设备选择。降级前须切回旧应用支持的 `disabled`、`deepl` 或 `openai_compatible`。实现范围见 [#257](https://github.com/zardonc/lexique/issues/257)；快捷切换与完整原生验收分别由后续票处理。

## 多引擎 OCR 与共享 AI 提供商（#261）

屏幕区域 OCR 已在统一 Rust `OcrManager` 下扩展为 5 种可选引擎（设置页拆分为「取词与快捷键」「OCR」与「AI 与服务」共 9 组）：

- **优化版 Web Worker（`web_worker`，Windows 默认／macOS 离线兜底）**：Rust 预处理（小图 2× 放大、20 px 留白、暗色自动反色、灰度／可选二值化）+ 常驻懒加载 Tesseract.js 7.0.0 Worker + 随包 `fra`／`eng` + PSM 6／7，切换 30 秒后卸载、空闲默认 10 分钟释放。
- **Apple Vision（`apple_vision`，macOS 默认）**：纯 Rust `objc2-vision` 调用 `VNRecognizeTextRequest`（macOS 12 优先语种、macOS 13+ 自动语种检测），缺少屏幕录制权限时返回 `permission_denied` 并提供直达系统隐私设置引导（实机待 macOS 设备验收）。
- **本地 ONNX（`onnx_local`，可选离线）**：通过 `ort` 动态加载 `Lexique-data/resources/ocr/runtime/<ver>/` 中的 `onnxruntime` CPU 动态库，纯 Rust DBNet／可选 `cls`／CRNN CTC 支持 RapidOCR（轻量 `mobile`）与 PaddleOCR（高精度 `server`）的 `latin`（法语重音主力）与 `ch`（中英）模型包；零启动静默联网，仅在用户主动操作时拉取 `manifest.json`（ETag 缓存、HTTP `Range` 断点续传；`ocr-onnx-v1` 当前默认仅使用 GitHub Release 单一源，备用清单／压缩包镜像留空待后续补充，客户端已支持多源回退）或经原生选择器导入本地 ZIP，完整 SHA-256 与路径安全校验后原子切换版本。
- **腾讯云 OCR（`tencent_cloud`）**：纯 Rust TC3-HMAC-SHA256 v3 签名调用 `GeneralBasicOCR`／`GeneralAccurateOCR`，JPEG 有界压缩，凭据加密存 `tencent_ocr` 槽，设置页展示显式上传隐私声明与 64×32 `OK` 测试图校验。
- **AI 视觉识别（`ai_vision`）**：经共享 `LlmProvider` 绑定「AI 与服务」中的命名 AI Provider Profile（支持视觉模型覆写），提供 4 项预设（纯文本 OCR 默认、结构化 Markdown、公式转 LaTeX、表格转 Markdown — 仅输出源码且自动跳过合并断行）+ 自定义 Prompt、默认开启 SSE 流式推送（5,000 字截断、`<think>` 剥离、编辑／取消即中止）与 64×32 `OK` 视觉能力测试。

翻译页工具栏新增轻量 OCR 引擎／预设快捷下拉，利用 Rust 内存中最多保留 1 份的原始截图缓存一键重识别，**不改写全局默认 OCR 引擎**；失败自动降级默认关闭，主动开启后仅执行**单向离线降级**（仅允许联网或可选引擎回退至本机默认离线引擎，禁止离线自动外发云端／AI，并以可见徽章标注 `fallback_from`）。

共享 AI 提供商配置（`app_metadata['ai-providers']`）在首次读取时无损迁移旧 `translation-preferences.openai_compatible` 并兼容回读旧 `openai_compatible` 凭据槽，新 Profile 密钥隔离存 `ai_provider:<id>`。`ai-providers` 与 `ocr-preferences` 保持本机独立，不提升 schema 24、不进入 `LearningSnapshot` v6 或云同步，整包恢复与同步检查点替换均保留目标设备配置。自动化验证边界与剩余实机／实网待验项见 [#271 证据](evidence/issue-271/README.md)。
