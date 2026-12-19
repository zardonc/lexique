# 多引擎 OCR 与共享 LLM 提供商架构规格

日期：2026-12-14。状态：设计规格已确认并发布父规格票 [#261](https://github.com/zardonc/lexique/issues/261)，待按[分片实施计划](ocr-llm-redesign-plan.md)分阶段实施。核心架构决策见 [ADR 0015](adr/0015-unified-ocr-pipeline-and-shared-llm-provider.md)，相关领域术语见[词汇表](../GLOSSARY.md)，现有翻译与取词输入基线见[翻译模块输入规格](translation-inputs.md)与[架构边界](architecture.md)。

## 1. 范围与边界

### 1.1 交付范围

- **统一 OCR 抽象与流水线**：在 Rust 后端建立 `OcrManager` 与 `OcrProvider` trait，完全复用现有 Tauri `selection-input` 事件通道、单调递增 `request_id` 与前端未保存笔记离开保护，承接全部 5 种 OCR 引擎。
- **五种可选 OCR 引擎**：
  1. **优化版 Web Worker（Tesseract.js）**：Windows 默认、macOS 离线兜底；Rust 侧前置图像预处理 + Worker 常驻懒加载与空闲回收 + 随包 `fra + eng` `tessdata_fast` + PSM 调优。
  2. **Apple Vision**：macOS 默认；纯 Rust `objc2-vision` 原生调用 `VNRecognizeTextRequest`，支持 macOS 12+ 与 macOS 13+ 自动语种检测。
  3. **本地 ONNX OCR（RapidOCR / PaddleOCR）**：Windows 与 macOS 双端可选离线引擎；底层统一采用 `ort`（`load-dynamic`）与纯 Rust 前后处理，提供轻量（RapidOCR PP-OCRv4 mobile）与高精度（PaddleOCR PP-OCRv4/v5 server）两档模型及 `latin`（法语重音主力）/ `ch`（中英）分语种包，支持版本化 `manifest.json` 断点续传下载与本地 ZIP 导入。
  4. **腾讯云 OCR**：双端可选云端纯 API；Rust 侧原生 TC3-HMAC-SHA256 (v3) 签名，支持 `GeneralBasicOCR` 与 `GeneralAccurateOCR`。
  5. **AI 视觉识别（多模态 VLM）**：通过共享 LLM 抽象层调用多模态模型，支持纯文本 OCR 与标准 Markdown/LaTeX/表格转换预设、SSE 流式输出及视觉能力端到端测试。
- **共享 LLM 提供商抽象层**：抽离独立的 `llm` 模块（`LlmProvider` trait 与协议无关的多模态消息模型）及独立多 Profile 配置体系（`ai-providers`），统一服务在线翻译、AI 视觉 OCR，并为后续「生成练习」「主题词汇表」与「非 OpenAI 兼容协议」预留扩展边界。
- **界面重构与联动**：升级设置页信息架构（独立「OCR」分组、「AI 与服务」共享 Profile 分区与「取词与快捷键」分组），在翻译页提供最近截图内存缓存与轻量「一键重识别」引擎切换下拉。

### 1.2 不在范围

- 为尚未接入的非 OpenAI 协议（如 Anthropic、Gemini、Ollama 原生 API）提前编写空壳适配器。
- 在应用内提供 Markdown 富文本或 LaTeX 公式渲染器（AI 视觉 OCR 仅输出标准纯文本或可直接被外部编辑器渲染的 Markdown 源码）。
- 在 Slice 4 首期内置 DirectML / CoreML 硬件加速执行提供程序（首期锁定 CPU 推理并预留配置位）。
- 启动应用时在后台静默联网检查 OCR 模型更新。
- 自动将离线 OCR 失败回退至任何联网云端或 AI 服务。
- 将 AI Provider Profiles、OCR 偏好、凭据、模型文件或截图内容纳入学习快照导出／导入或云端同步协议。
- 恢复已被 UI Batch 2 移除的图片文件上传或粘贴图片入口。

## 2. 整体架构设计

### 2.1 统一 OCR 流水线

```mermaid
flowchart LR
  Capture["xcap 区域框选 / 物理像素位图"] --> Cache["OcrManager 内存缓存（最近 1 张原图 + request_id）"]
  Cache --> Prep["Rust 侧按引擎前置预处理"]
  Prep --> Native["Rust OcrProvider 引擎\n(Apple Vision / ONNX / 腾讯云 / AI 视觉)"]
  Prep --> Worker["特例：Web Worker 引擎\n(预处理字节流 → 常驻 Tesseract Worker)"]
  Native --> Post["统一后处理（首尾清理 / 可选合并断行 / 5000 字截断）"]
  Worker --> Post
  Post --> Event["selection-input / ocr-stream 事件 → 翻译页可编辑原文框"]
```

- **单一调度与状态拥有者（`OcrManager`）**：维护当前活动请求（`request_id` + `CancellationToken`）、最近一次框选的原始 `RgbaImage` 位图、各引擎实例的懒加载状态与空闲回收定时器。
- **平台能力探测（`available_engines`）**：启动及设置页打开时，后端返回全部引擎的结构化元数据 `{ engine_id, supported, status: "ready" | "need_download" | "need_config" | "permission_denied", reason? }`，供前端裁剪平台专属项与灰显未就绪引擎。
- **统一输出契约**：所有引擎最终归并为标准结构：

```rust
pub struct OcrResult {
    pub request_id: u64,
    pub text: String,
    pub engine_id: OcrEngineId,
    pub elapsed_ms: u64,
    pub confidence: Option<f32>,
    pub truncated: bool,
    pub fallback_from: Option<OcrFallbackInfo>,
}
```

### 2.2 模块边界划分

| 位置 | 职责 | 边界约束 |
| --- | --- | --- |
| `crates/storage` | `app_metadata` 读写 `ai-providers` 与 `ocr-preferences`；校验、默认值、旧 `openai_compatible` 配置无损映射；`preserve_*` 整库恢复保留 | 不提升 SQLite schema 24；不进入 `LearningSnapshot` v6 或云同步；不存明文密钥 |
| `apps/desktop/src-tauri/src/llm/` | 共享 `LlmProvider` trait、多模态消息模型、流式回调、取消令牌与错误码；`openai_compatible` 适配器；文本/视觉连通性测试 | 仅本地 `main` 窗口可调用；复核 HTTPS/loopback 与重定向限制；不写空壳未实现协议 |
| `apps/desktop/src-tauri/src/ocr/` | `OcrManager`、`OcrProvider` trait、图像预处理与后处理、截图内存缓存、Apple Vision / ONNX / 腾讯云 / AI 视觉适配器、ONNX 模型包下载与清单管理 | 截图仅留内存不落盘不进日志；模型安装复用 `cap-std` + 暂存原子发布；凭据经 `CredentialStore` 加密读写 |
| `apps/desktop/src/ocr.worker.ts` | 常驻懒加载 Tesseract.js Worker，支持多语种按需初始化、PSM 参数与空闲释放 | 仅在主窗口同源环境运行，不直接访问网络或外部密钥 |
| `apps/desktop/src` | 设置页「AI 与服务」「OCR」「取词与快捷键」面板；翻译页引擎快捷切换下拉、生效徽章、流式原文框联动与错误一键引导 | 所有 IPC 经 `RuntimeAdapter` + Zod 校验；遵守三语、三主题与未保存笔记离开保护 |

## 3. 五种 OCR 引擎详细设计

| 引擎 ID | 名称 | 适用平台 | 运行位置 | 依赖与体积 | 典型延迟 | 默认定位 |
| --- | --- | --- | --- | --- | --- | --- |
| `web_worker` | 优化版 Web Worker | Win（默认）/ macOS（兜底） | 前端常驻 Worker + Rust 预处理 | 随包 `fra + eng` `tessdata_fast` | 200–800 ms | Windows 开箱即用离线兜底 |
| `apple_vision` | Apple Vision | 仅 macOS（默认） | Rust `objc2-vision` | 几乎 0 MB | 50–150 ms | macOS 日常主力离线引擎 |
| `onnx_local` | 本地 ONNX（Rapid / Paddle） | Win & macOS | Rust `ort` 进程内推理 | 运行时下载（运行库 + 按需模型包） | 100–350 ms | 双端离线高精度、法语/中英多档 |
| `tencent_cloud` | 腾讯云 OCR | Win & macOS | Rust HTTPS（TC3 v3） | 零本地占用，需联网 | 300 ms–1.2 s | 复杂排版与低配设备 |
| `ai_vision` | AI 视觉识别 | Win & macOS | Rust HTTPS / 本地 VLM | 零本地占用（或连本地 Ollama） | 1–4 s | 模糊图、公式、表格、Markdown 转换 |

### 3.1 优化版 Web Worker（`web_worker`）

- **Rust 侧前置预处理**（仅针对传给 Web Worker 的识别副本，不影响预览图或缓存原图）：
  1. **小图放大**：当截图高度或短边小于阈值（默认短边 `< 120px` 或可选开启小图放大）时，用 `image::imageops::resize` 以 `FilterType::CatmullRom`（Bicubic）执行 `2×` 放大，结果仍受 `4096×4096` 上限约束；
  2. **纯色留白（Padding）**：根据边缘像素中位亮度在四周补 `20px` 纯色边框，减少贴边字符漏检；
  3. **暗色主题自动反色**：估算背景亮度，检测到深色背景浅色文字且开关开启时自动反色为白底黑字；
  4. **灰度与可选对比度增强**：转为灰度图（可选开启自适应二值化）后再编码 PNG 字节流送往前端 Worker。
- **Worker 常驻与空闲回收**：
  - 首次触发识别时初始化 Tesseract Worker 并驻留内存，复用同一实例处理后续请求，消除当前 [ocr.worker.ts](../apps/desktop/src/ocr.worker.ts) 每次冷启销毁的开销；
  - 语种变更或达到空闲回收时长（默认 10 分钟，可配置；切换至其他引擎后延迟 30 秒回收）时调用 `terminate()` 释放 WASM 内存；
  - 继续从本地同源 `ocr/` 目录加载资源，不重复复制到 IndexedDB（常驻内存即可避免重复加载）。
- **随包语言与 PSM 调优**：
  - 随包提供 `tessdata_fast` 的 `fra` 与 `eng`（按用户勾选加载 `fra`、`eng` 或 `fra+eng`，默认 `fra+eng`）；须按[资源准入清单](development-readiness.md)补齐 `eng` 的固定来源、校验和与 Apache-2.0 通知；
  - 默认设置 `tessedit_pageseg_mode = 6`（统一文本块），对极窄单行截图（宽高比显著大于阈值且高度小）自动或手动切换 `PSM 7`（单行）。
- **配置选项**：识别语种（`fra` / `eng` / `fra+eng`）、小图 2× 放大开关（默认开）、暗色自动反色开关（默认开）、自适应二值化开关（默认关）、PSM 模式（自动 / 文本块 6 / 单行 7）、空闲释放时长（默认 10 分钟）。

### 3.2 Apple Vision（`apple_vision`）

- **原生接入**：在 Rust 后端使用 `#[cfg(target_os = "macos")]` 与纯 Rust `objc2`、`objc2-foundation`、`objc2-vision` 直接调用 `VNImageRequestHandler` + `VNRecognizeTextRequest`，不引入 Swift 工具链与 `swift-rs` 桥接。
- **版本与语种策略**：
  - 最低兼容 **macOS 12**：配置 `recognitionLanguages` 优先语种列表（默认 `["fr-FR", "en-US", "zh-Hans"]`）；
  - **macOS 13+** 运行时探测系统版本，默认启用 `automaticallyDetectsLanguage = true`（并在设置页显示开关；macOS 12 上隐藏该开关）；
  - 默认 `recognitionLevel = .accurate`、`usesLanguageCorrection = true`。
- **坐标排序**：读取全部 `VNRecognizedTextObservation` 的 top candidate 与归一化 `boundingBox`，按视觉阅读顺序（Y 轴倒序聚合同行，同行按 X 轴正序）拼接输出，保留段落换行并计算平均置信度。
- **系统权限引导**：截屏/识别前通过既有 `CGPreflightScreenCaptureAccess` 检测「屏幕录制」权限；拒绝时返回结构化 `PermissionDenied`，前端提供一键打开「系统设置 → 隐私与安全性 → 屏幕录制」引导按钮。
- **配置选项**：识别模式（精准 `.accurate` / 极速 `.fast`）、语言纠正开关、自动语种检测开关（macOS 13+）、优先语种列表。

### 3.3 本地 ONNX OCR（`onnx_local`，RapidOCR / PaddleOCR 统一底座）

- **统一推理底座**：
  - Rust 侧使用 `ort` crate（`load-dynamic` 特性），在运行时从 `Lexique-data/resources/ocr/runtime/` 动态加载对应平台的 `onnxruntime` 动态库，不增加 Lite/Full 初始安装包体积；
  - 图像前处理、DBNet 检测框提取（二值化阈值、轮廓提取、unclip 扩张与透视裁剪）、可选方向分类（`cls`）及 CRNN CTC 字符解码在纯 Rust 中完成（参考成熟开源实现并逐项核查 Apache-2.0 / MIT 许可，不引入 OpenCV C++ 依赖）；
  - 首期（Slice 4）锁定 **CPU Execution Provider**，默认推理线程数取物理核数一半且上限为 4（可配置），偏好结构预留 `execution_provider` 字段供后续扩展 DirectML / CoreML。
- **两档模型与法语优先分包**：
  - **档位**：**轻量档（RapidOCR / PP-OCRv4 mobile）**主打低内存与快响应；**高精度档（PaddleOCR / PP-OCRv4/v5 server）**主打复杂字号与模糊截图精度；
  - **语种包**（独立下载，共享检测与方向模型或按包自包含）：
    - **`latin`（法语／拉丁语系包，默认推荐）**：采用 PaddleOCR `latin` 识别模型与字典，重点保障法语重音（`é è ê ë à â ç ù û ô î ï œ æ`）与弯撇号（`’`）识别精度；
    - **`ch`（中英双语包）**：采用 PP-OCR 中文识别模型与字典，覆盖中文教材、笔记与中英混排截图；
  - 每个模型包包含规范化文件集合（`det.onnx`、`cls.onnx`（可选）、`rec.onnx`、`keys.txt` 及 `LICENSE` / 署名文件）。
- **版本清单、下载、存储与更新机制**：
  - **本地存储路径**：沿用 [speech_pack.rs](../apps/desktop/src-tauri/src/speech_pack.rs) 的便携数据目录边界，存放于 `Lexique-data/resources/ocr/`（Windows portable）或应用数据目录 `resources/ocr/`（macOS）：
    - `runtime/<version>/`：平台对应的 ONNX Runtime 动态库及许可声明；
    - `packs/<pack_id>/<version>/`：各模型包独立版本目录；
    - `.tmp/`：断点续传分片与校验暂存目录；
  - **远端版本清单（`manifest.json`）**：当前发行（`ocr-onnx-v1`）仅托管于 GitHub Release 单一 HTTPS 地址（`https://github.com/zardonc/lexique/releases/download/ocr-onnx-v1/`）；清单与压缩包的备用镜像（如 HuggingFace 源）留空待后续补充（Pending），客户端与打包器已预留主源 + 可选镜像自动回退及 `LEXIQUE_OCR_MANIFEST_URLS` 覆写能力。清单记录运行库与各模型包的 `id`、`tier`（`mobile` / `server`）、`language`（`latin` / `ch`）、`platform`、`version`、`min_app_version`、`size`、`sha256`、`urls` 与许可信息；
  - **离线优先检查策略**：**应用启动时不自动联网**。仅当用户进入「设置 → OCR」并点击「检查可用模型／更新」（或首次展开模型管理且主动发起检查）时，通过 `reqwest`（带 `ETag` 本地缓存与 `system-proxy`）拉取 `manifest.json`；发现新版仅展示更新角标，绝不静默替换；
  - **下载、续传、校验与原子切换**：
    - 支持 HTTP `Range` 断点续传、取消（`CancellationToken`）、通过 Tauri `ocr-model-progress` 事件推送下载百分比与校验阶段；
    - 强制校验压缩包及关键文件 SHA-256 与展开体积/条目数/路径穿越限制（复用 `cap-std` + `FollowSymlinks::No`）；
    - 解压至 `.tmp/<staging>` 并校验完整后，原子重命名至 `packs/<pack_id>/<version>/`，更新 `ocr-preferences` 中的 `active_version` 指针；更新完成后在安全释放旧 Session 后再清理旧版本目录，确保中断不破坏当前可用模型；
  - **本地 ZIP 导入**：保留与离线语音包一致的原生文件选择器「导入本地模型 ZIP」入口，校验清单元数据与 SHA-256 后安装，满足离线与受限网络环境。
- **配置选项**：模型档位（轻量 / 高精度）、当前识别语种包（法语拉丁 / 中英）、模型包管理（下载 / 更新 / 本地导入 / 删除）、推理线程数、空闲释放时长。

### 3.4 腾讯云 OCR（`tencent_cloud`）

- **纯 Rust 原生签名与请求**：
  - 使用 `hmac`、`sha2`、`hex` 实现腾讯云 API 3.0 **TC3-HMAC-SHA256** 签名，不引入第三方大 SDK；
  - 支持 `GeneralBasicOCR`（通用印刷体标准版，默认）与 `GeneralAccurateOCR`（通用印刷体高精度版）；
  - 固定官方端点 `https://ocr.tencentcloudapi.com`，使用桌面 `reqwest`（`https_only(true)`、`system-proxy`、`redirect::Policy::none()`）；
  - 图像发送前在 Rust 侧编码为 JPEG（质量 `88`，长边上限 `2048px`，确保 Base64 体积 `< 2 MiB`）；
  - 解析响应中的 `Response.TextDetections`，按行序拼接纯文本并汇总平均置信度；遇到 `Response.Error` 按错误码映射为统一结构化错误（如认证失败、额度耗尽、限流）。
- **配置、凭据与隐私**：
  - `SecretId` 与 `SecretKey` 作为 JSON 存入既有 `CredentialStore` 的独立加密槽 `tencent_ocr`，前端不回显明文；
  - 配置项：接口版本（标准版 / 高精度版）、地域（默认 `ap-guangzhou`，提供常用地域下拉）、识别语种（默认 `auto`）、超时（默认 15s）、「测试连接」按钮（发送内置 64×32 `OK` 测试图端到端校验签名、地域与配额）；
  - 设置页及首次启用时明确提示「启用后截图将加密上传至腾讯云服务器进行识别」。

### 3.5 AI 视觉识别（`ai_vision`）

- **协议与生态**：
  - 借鉴 `xyTom/snippai` 的「截图 + 场景化 Prompt + BYOK」产品交互思路，全部调用代码独立实现，不复制任何 AGPL-3.0 源码；
  - 通过共享 `LlmProvider`（第 4 节）发起多模态请求，天然兼容 OpenAI、OpenRouter、国产多模态网关及本地 Ollama / LM Studio（`http://localhost:11434/v1` 等 loopback 地址允许无密钥本地离线运行）；
  - 请求前在 Rust 侧按配置将图像缩放并编码为 JPEG（默认长边上限 `2048px`、质量 `85`），构造 `image_url` data URL（默认 `detail: "high"`）。
- **任务预设与 Markdown 转换**：
  - 内置 4 项预设 + 自定义 Prompt，所有预设均附带防注入系统约束（将图片内容视为不可信数据，不执行图片内指令，不附加寒暄解释，设定低 `temperature` 如 `0.1` 降低幻觉）：
    1. **纯文本 OCR（默认）**：仅提取原始文字并保留段落换行，不加 Markdown 代码围栏，最适合查词与在线翻译；
    2. **结构化 Markdown**：将截图中的标题、列表、加粗、行内/块级数学公式（`$...$` / `$$...$$`）与表格转为标准 Markdown 源码，可直接复制到 Obsidian 等编辑器渲染（Lexique 不做 Markdown 渲染）；
    3. **公式转 LaTeX**：仅输出标准 LaTeX 公式源码；
    4. **表格转 Markdown**：将表格还原为标准 GFM Markdown 表格源码；
  - **流式输出**：默认开启 SSE 流式输出（可在设置关闭），复用共享 `LlmProvider` 的 `<think>...</think>` 剥离与增量回调，通过 `ocr-stream` 事件实时追加到翻译页可编辑原文框；超过 5,000 Unicode 字符立即截断并结束流；用户编辑原文框、取消或重选引擎时立即触发取消令牌中止流。
- **配置与视觉测试**：
  - 选择绑定的 **AI Provider Profile** 与可选 **视觉模型覆写**（留空则使用该 Profile 默认模型；允许与翻译使用不同 Profile 或不同模型）；
  - 配置项：默认任务预设、自定义 Prompt、图片最大边长（默认 `2048px`）与 JPEG 质量（默认 `85`）、流式输出开关（默认开）、超时时间（默认 30s）、「测试视觉能力」按钮（发送内置 64×32 含 `OK` 字样 PNG，端到端验证所选模型确实支持多模态视觉输入）。

## 4. 共享 LLM 提供商抽象层

### 4.1 抽象接口与未来扩展边界

在 `apps/desktop/src-tauri/src/llm/` 建立独立大模型抽象层，彻底解耦底层协议与上层业务：

```rust
pub struct LlmRequest {
    pub model: String,
    pub messages: Vec<LlmMessage>, // 支持 Text 与 ImageDataUrl 多模态块
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub stream: bool,
    pub response_format: LlmResponseFormat, // Text | JsonObject（供未来练习/词表生成复用）
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    async fn complete(
        &self,
        request: LlmRequest,
        cancel: CancellationToken,
        on_delta: &mut (dyn FnMut(&str) + Send),
    ) -> Result<LlmResponse, LlmError>;
}
```

- **当前已实现协议**：`openai_compatible`（将现有 [translation_openai.rs](../apps/desktop/src-tauri/src/translation_openai.rs) 的端点校验、literal loopback 白名单、禁止非本地 HTTP、禁止重定向、SSE/JSON 双解析、`<think>` 剥离、单帧/总量/空闲超时上限重构收敛到 `llm::openai_compatible` 适配器中）。
- **业务复用方式**：
  - **在线翻译**：保留既有 `SOURCE=<lang>;TARGET=<lang>` 解析器与翻译提示词，底层调用 `LlmProvider`；
  - **AI 视觉 OCR**：构造多模态 `LlmRequest` 调用同一 `LlmProvider`；
  - **未来扩展**：练习生成、主题词汇表生成直接复用 `LlmProvider`（含 `JsonObject` 结构化输出位）；未来接入 Anthropic、Gemini 或 Ollama 原生接口时，只需新增对应 `LlmProvider` 实现并扩展 `LlmProtocol` 枚举，无需改动翻译、OCR 或学习业务代码。

### 4.2 多 Profile 配置模型

- 用户可在「设置 → AI 与服务」维护多个命名 **AI Provider Profile**：
  - `id`（稳定短标识，如 `default-openai` 或随机 UUID）、`name`（显示名，如「本地 Ollama」「OpenRouter 视觉」）、`protocol`（当前仅 `openai_compatible`）、`base_url`、`default_model`、`api_key_state`（只读状态：`configured` / `missing` / `unreadable`，密文存于 `CredentialStore` 槽 `ai_provider:<id>`）。
- 各业务模块保存轻量引用 `{ profile_id: Option<String>, model_override: String }`：
  - 翻译模块可指向低成本快模型 Profile；
  - AI 视觉 OCR 可指向支持多模态的 Profile 或在同一 Profile 上指定视觉模型覆写；
  - **连接测试职责分离**：Profile 卡片上的「测试连接」发送轻量文本请求（验证地址、Key 与默认模型）；AI OCR 分区的「测试视觉能力」发送内置 64×32 `OK` PNG（验证多模态视觉输入）。

## 5. 错误处理、竞态保护、降级与生命周期

### 5.1 统一结构化错误码

| 错误码 | 触发场景 | 前端一键恢复操作 |
| --- | --- | --- |
| `permission_denied` | macOS 缺少「屏幕录制」权限 | 一键打开系统隐私设置 + 重试 |
| `model_missing` | 选定 ONNX 引擎/语种包未安装或缺失文件 | 前往「设置 → OCR」下载或导入 |
| `checksum_mismatch` | 下载或导入模型包 SHA-256 校验失败 | 重新下载 / 检查本地压缩包 |
| `unconfigured` | 云端或 AI 引擎未配置地址、模型或 Profile | 前往「设置 → OCR / AI 与服务」配置 |
| `auth_failed` | 腾讯云密钥无效或 AI API 401/403 | 前往对应设置检查密钥 |
| `quota_or_rate_limited` | 429、腾讯云额度不足或限流 | 切换其他引擎重识别 / 稍后重试 |
| `timeout` | 识别或连接超时 | 重试 / 切换本地引擎重识别 |
| `network_error` | 断网、DNS 或代理连接失败 | 切换本地引擎重识别 / 检查网络 |
| `empty_text` | 引擎正常完成但未检测到任何文字 | 重新框选更清晰区域 / 切换高精度引擎重识别 |
| `invalid_response` | 上游返回畸形载荷或不支持视觉输入 | 检查模型是否支持视觉 / 切换引擎 |
| `cancelled` | 用户主动取消或新请求覆盖 | 静默清理，不弹错误警告 |

### 5.2 竞态保护与取消

- 所有识别与截屏沿用既有单调递增 `request_id`，Rust 侧为每次识别绑定独立的 `tokio_util::sync::CancellationToken`：
  - 再次触发截屏、系统取词、翻译页一键重识别、取消图片、编辑原文框、离开翻译页或应用请求关闭时，立即触发旧 `CancellationToken`（中止在途 HTTPS/SSE 请求或跳过未完成的本地推理，避免浪费额度/Token）；
  - 结果或流式增量推送前端前，Rust 与 React 双端均核对 `request_id`，直接丢弃过期事件，确保不覆写当前原文或误触发未保存笔记离开保护。

### 5.3 失败自动降级与后处理

- **单向离线降级**：设置页默认**关闭**「失败时自动回退到本机默认离线引擎」。用户主动开启后，仅当当前引擎为 `onnx_local`、`tencent_cloud` 或 `ai_vision` 且遭遇可恢复失败（如断网、超时、限流、认证失败、模型缺失）时，自动回退至本机默认离线引擎（macOS → `apple_vision`，Windows → `web_worker`）。
  - **严格约束**：绝不从任何离线引擎自动回退到云端或 AI 引擎；权限被拒或用户取消时不回退；
  - **可见告知**：触发降级时，结果元数据携带 `fallback_from`，翻译页原文框角落以清晰徽章标注「已回退至 \<生效引擎\>（\<原引擎\> 失败）」。
- **统一文本后处理**：
  - 默认仅做换行符统一（`\r\n` → `\n`）、首尾空白清理及 5,000 Unicode 字符有界截断（保留原始段落换行，符合[翻译输入规格](translation-inputs.md)）；
  - 提供可选「合并孤立断行」开关（默认关闭）；当 AI 视觉识别使用「结构化 Markdown」「公式转 LaTeX」「表格转 Markdown」预设时自动跳过合并断行，避免破坏 Markdown 排版。

### 5.4 引擎与截图内存生命周期

- **懒加载与延迟回收**：所有本地引擎（Web Worker、ONNX `ort::Session`）首次调用才初始化；切换引擎时延迟 **30 秒**卸载旧引擎资源（避免在设置页频繁切换测试导致反复冷启动）；持续空闲默认 **10 分钟**（可配置）自动卸载释放内存。
- **截图原图缓存**：`OcrManager` 在 Rust 内存中最多保留 **1 份**最近框选的原始 `RgbaImage`（受既有 `4096×4096` 上限约束，不落盘、不写入日志或数据库）。以下任一事件立即释放该位图：开始新截屏、用户点击取消图片／清空原文、离开翻译页、系统取词覆盖输入、或应用退出。

## 6. 界面与交互规格

### 6.1 设置页信息架构重组

在现有 [settings-shell.tsx](../apps/desktop/src/settings-shell.tsx) 左侧竖向分组中做最小清晰拆分（共 9 项，完全沿用现有三套纸面主题、三语和 `forceMount` 隐藏页签行为）：

1. 界面（`interface`）
2. 词典（`dictionaries`）：采用横向子标签页组织「已安装词典」「词汇等级」「词典资源」；
3. 语音（`speech`）
4. 复习（`review`）
5. **取词与快捷键**（原 `shortcuts`）：系统选词快捷键 + 截图 OCR 快捷键
6. **OCR**（新增 `ocr`，采用横向子标签页组织「识别偏好」「内置识别」「ONNX 模型」「腾讯云 OCR」「AI 视觉」）：
   - **识别偏好**：默认 OCR 引擎选择（结合 `available_engines` 显示就绪状态，Windows 隐藏 Apple Vision）、「失败时自动回退到本机默认离线引擎」开关（默认关）、「合并孤立断行」开关（默认关）；
   - **内置识别（优化版 Web Worker / Apple Vision）**：
     - Web Worker：语种选择、预处理开关（2× 放大 / 暗色反色 / 二值化）、PSM 模式、空闲释放时长；
     - Apple Vision（仅 macOS 显示）：精准/极速模式、语言纠正、自动语种检测（macOS 13+）、优先语种列表、权限状态与一键前往系统设置；
   - **ONNX 模型（RapidOCR / PaddleOCR）**：档位切换（轻量 / 高精度）、语种包列表（法语拉丁 / 中英，展示已安装版本、更新角标、下载进度条与取消、本地 ZIP 导入、删除）、「检查模型更新」按钮、线程数与空闲释放时长；
   - **腾讯云 OCR**：隐私上传声明、标准/高精度版本、地域、语种、`SecretId` / `SecretKey`（密码掩码 + 仅状态回显 + 清除）、超时、「测试连接」按钮；
   - **AI 视觉**：隐私声明（本地 loopback 时注明本机）、绑定 AI Profile 下拉 + 视觉模型覆写、默认任务预设 + 自定义 Prompt、图片最大边长与 JPEG 质量、SSE 流式开关、超时、「测试视觉能力（64×32 测试图）」按钮。
7. **AI 与服务**（原 `services` 升级，采用横向子标签页组织「免密钥服务」「DeepL」「AI 翻译」「共享 AI 配置」）：
   - 顶部默认翻译服务选择器（未启用 / 微软 / Google / DeepL / AI 模型翻译）；
   - **免密钥服务**（微软 / Google）、**DeepL**、**AI 翻译**（绑定共享 AI Profile + 可选翻译模型覆写）与 **共享 AI 配置（Profiles）**（新增 / 编辑 / 删除命名 Profile、协议选择当前为 `OpenAI 兼容`、Base URL、默认模型、API Key 加密存储状态与清除、轻量文本「测试连接」）。
8. 备份（`backup`）
9. 同步（`sync`）

### 6.2 翻译页快捷切换与一键重识别

- 在翻译页工具栏（紧邻现有 [OcrCapture](../apps/desktop/src/ocr-input.tsx) 图标化截图按钮）增加轻量 **OCR 引擎快捷下拉**（含各引擎状态；未就绪引擎显示状态提示并可一键跳转「设置 → OCR」），并在选中且就绪「AI 视觉」时展示独立的 **AI 视觉识别预设下拉**（4 项预设）。
- 只要当前存在缓存截图（预览图可见），用户切换快捷下拉即刻使用 Rust 内存中缓存的原始位图重新识别，不需重新框选；用户选定某个快捷选项后，**使用后维持该选项、不自动返回默认引擎**，直到用户手动修改快捷选择或在「设置 → OCR」保存新的全局默认引擎／预设／ONNX 包（且**不改写全局默认 OCR 引擎**；若此前选定云端引擎，后续截图在当前会话内将继续使用该云端服务，直到用户手动切换）。
- 原文框状态栏轻量展示本次实际生效的引擎名、耗时（`ms`）、可选置信度以及回退标记（如发生降级）；翻译页同时提供原文一键复制与同语言翻译前端拦截提示。所有快捷交互遵守既有未保存笔记离开保护与 5,000 字上限，浏览器非桌面预览继续明确提示桌面专用能力，不模拟成功。

## 7. 持久化、密钥安全与旧版兼容边界

- **无 schema 破坏的本机持久化**：
  - 在 `app_metadata` 新增 `ai-providers` 与 `ocr-preferences` 两个 JSON 键，保持 SQLite schema 24、学习快照 v6 与云同步协议不变；
  - 两者明确排除出 `LEARNING_ROWS`、学习快照导出／导入与云端同步；整库恢复与同步检查点替换通过 `preserve_ai_providers` 与 `preserve_ocr_preferences` 保留目标设备配置。
- **凭据加密隔离**：
  - 沿用现有 [CredentialStore](../apps/desktop/src-tauri/src/translation_store.rs)（Windows DPAPI + `Lexique-data/config/service-credentials.json` + `zeroize`；macOS `security-framework` Keychain），不引入冗余凭据依赖；
  - 扩展合法槽位规则：允许固定槽 `tencent_ocr`（存 JSON `{secret_id, secret_key}`）与动态前缀槽 `ai_provider:<sanitized_profile_id>`（严格校验字符集与长度上限）；
  - 前端仅接收 `configured | missing | unreadable` 状态枚举，绝不回传明文密钥，表单切换/保存/卸载立即清空草稿状态。
- **既有配置无损迁移与降级说明**：
  - 首次读取 `ai-providers` 不存在但存在旧 `translation-preferences.openai_compatible`（非空 `base_url` 或 `model` 或旧 `openai_compatible` 凭据槽存在）时，自动映射生成一个默认 Profile（复用既有 `openai_compatible` 槽读取并在用户首次编辑保存后平滑写入新槽），在线翻译默认绑定该 Profile，保证升级零感无损；
  - 旧版应用打开包含 `ai-providers` / `ocr-preferences` 的数据库时可忽略未知键；但旧版 `OpenaiCompatiblePreferences` 启用了 `#[serde(deny_unknown_fields)]`，一旦 `app_metadata['translation-preferences']` 写入 `profile_id` 或 `model_override`，旧版读取该记录会整条返回 `StorageError::Invalid`，回退旧版前需先移除上述两字段（或清空 `translation-preferences` 以恢复默认翻译偏好）。在旧版直接调用 `import_learning_snapshot` 时同既有 `dictionary-recent-lookups` 边界一致，须使用空库或先移除本机元数据键。

## 8. 资源准入与验证矩阵

- **资源准入（遵循[开发准备清单](development-readiness.md)）**：
  - Slice 1 新增的随包 `eng.traineddata`（`tessdata_fast`）须登记来源 URL、快照版本、SHA-256、体积及 Apache-2.0 通知于 `resources/tesseract-fra/`（或重命名为 `resources/tesseract/`）；
  - Slice 4 的 `onnxruntime` 动态库、RapidOCR / PaddleOCR `latin` 与 `ch` 模型包均须登记上游版本、转换来源、SHA-256 与 Apache-2.0 / MIT 许可全文于对应分发包及通知目录。
- **分层验证要求**：
  - **Rust 单元与集成测试**（通过 `pnpm rust:test:build && pnpm test:rust`，守住 60 秒执行超时）：预处理像素变换、后处理断行/截断、`request_id` 取消与降级逻辑、共享 `LlmProvider` 本地 `127.0.0.1` 回环 SSE/JSON/多模态测试、腾讯云 TC3-HMAC-SHA256 确定性签名向量与回环错误映射、ONNX 清单校验/断点续传/路径穿越拒绝/原子切换、`app_metadata` 迁移与快照/恢复隔离；
  - **前端检查与 Playwright 回归**：`pnpm lint`、typecheck、build，覆盖三语／三主题／窄宽视口下的设置页重构、能力探测裁剪、翻译页一键重识别、流式输出中断与结构化错误一键引导；
  - **原生宿主验收**：Windows x64 便携包实机验证多 DPI 框选、Web Worker 提速与精度、ONNX 离线下载与本地 ZIP 导入、腾讯云/AI 视觉实网烟测与重启恢复；macOS Apple Vision 实机权限与识别按 macOS 验收清单独立记录，不以编译替代实机结论。
