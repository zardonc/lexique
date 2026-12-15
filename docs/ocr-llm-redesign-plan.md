# 多引擎 OCR 与共享 LLM 提供商分片实施计划

日期：2026-12-14。对应完整架构与行为契约见[架构规格](ocr-llm-redesign-spec.md)与父规格票 [#261](https://github.com/zardonc/lexique/issues/261)，核心架构权衡与边界见 [ADR 0015](adr/0015-unified-ocr-pipeline-and-shared-llm-provider.md)，第三方资源准入门槛继续遵循[开发准备清单](development-readiness.md)。

本计划将整体改造拆分为 10 张粒度清晰、可独立编译、测试与验收的子工单（[#262](https://github.com/zardonc/lexique/issues/262)–[#271](https://github.com/zardonc/lexique/issues/271)，均已挂为 [#261](https://github.com/zardonc/lexique/issues/261) 的原生 GitHub sub-issue 并配置原生 `blocked-by` 依赖），按 4 个能力阶段与收尾验收并行/递进推进。

## 工单与依赖图

```mermaid
flowchart LR
  T1["#262 T1：OCR 偏好、OcrManager 管线与前/后处理"] --> T2["#263 T2：常驻 Web Worker（fra+eng）与基础设置／重识别"]
  T3["#264 T3：共享 LLM 抽象层、多 Profile 与翻译迁移"] --> T4["#265 T4：AI 视觉 OCR（Markdown 预设与 SSE 流式）"]
  T2 --> T4
  T2 --> T5["#266 T5：腾讯云 OCR（原生 TC3 v3 与凭据槽）"]
  T2 --> T6["#267 T6：macOS Apple Vision 与单向离线降级"]
  T7["#268 T7：ONNX 运行库与模型包资源准入及打包脚本"] --> T8["#269 T8：ONNX 模型包下载、断点续传与本地 ZIP 导入"]
  T2 --> T8
  T8 --> T9["#270 T9：ort 动态加载纯 Rust PP-OCR 推理引擎"]
  T4 --> T10["#271 T10：Windows 原生验收、macOS 清单与文档回填"]
  T5 --> T10
  T6 --> T10
  T9 --> T10
```

| 阶段 | 工单编号 | GitHub 工单 | 状态／标签 | Blocked by |
| --- | --- | --- | --- | --- |
| 父规格 | Spec | [#261](https://github.com/zardonc/lexique/issues/261) | open / `ready-for-agent` | 无 |
| 阶段 1：统一 OCR 管线与 Web Worker | T1 | [#262](https://github.com/zardonc/lexique/issues/262) | open / `ready-for-agent` | 无（可立即启动） |
| 阶段 1：统一 OCR 管线与 Web Worker | T2 | [#263](https://github.com/zardonc/lexique/issues/263) | open / `ready-for-agent` | `#262` |
| 阶段 2：共享 LLM 层与 AI 视觉 OCR | T3 | [#264](https://github.com/zardonc/lexique/issues/264) | open / `ready-for-agent` | 无（可与 T1 并行） |
| 阶段 2：共享 LLM 层与 AI 视觉 OCR | T4 | [#265](https://github.com/zardonc/lexique/issues/265) | open / `ready-for-agent` | `#263`、`#264` |
| 阶段 3：云端、原生引擎与单向降级 | T5 | [#266](https://github.com/zardonc/lexique/issues/266) | open / `ready-for-agent` | `#263` |
| 阶段 3：云端、原生引擎与单向降级 | T6 | [#267](https://github.com/zardonc/lexique/issues/267) | open / `ready-for-agent` | `#263` |
| 阶段 4：本地 ONNX 与模型包管理 | T7 | [#268](https://github.com/zardonc/lexique/issues/268) | open / `ready-for-agent` | 无（可与 T1／T3 并行） |
| 阶段 4：本地 ONNX 与模型包管理 | T8 | [#269](https://github.com/zardonc/lexique/issues/269) | open / `ready-for-agent` | `#263`、`#268` |
| 阶段 4：本地 ONNX 与模型包管理 | T9 | [#270](https://github.com/zardonc/lexique/issues/270) | open / `ready-for-agent` | `#269` |
| 阶段 5：原生整体验收与文档回填 | T10 | [#271](https://github.com/zardonc/lexique/issues/271) | open / `ready-for-agent` | `#265`、`#266`、`#267`、`#270` |

## 详细子工单说明

### 阶段 1：统一 OCR 管线与优化 Web Worker

- **T1（[#262](https://github.com/zardonc/lexique/issues/262)）：OCR 持久化偏好、`OcrManager` 核心管线、截图内存缓存与图像前/后处理**
  - 在 `crates/storage/src/ocr.rs` 接入 `app_metadata['ocr-preferences']`（不提升 schema 24，排除出学习快照与云同步，接入 `preserve_ocr_preferences`）。
  - 在 `apps/desktop/src-tauri/src/ocr/` 建立 `OcrManager`、`OcrProvider` trait、统一 `OcrResult` 与结构化错误码、`available_engines` 能力探测、`request_id` + `CancellationToken` 竞态保护、最近 1 次原始物理像素 `RgbaImage` 内存缓存及释放边界。
  - 实现 Rust 前置预处理（2× Bicubic 放大、20px 自适应纯色留白、暗色主题自动反色、灰度/可选自适应二值化）与统一后处理（换行归一、默认保留换行与可选合并孤立断行、5,000 字截断），并注册仅授本地 `main` 窗口的受限 IPC 命令。
- **T2（[#263](https://github.com/zardonc/lexique/issues/263)）：优化版常驻 Web Worker OCR、随包 `eng` 准入与基础 OCR 设置／一键重识别**
  - 完成 `eng.traineddata`（`tessdata_fast`）资源准入与 Apache-2.0 通知随包登记。
  - 改造 [ocr.worker.ts](../apps/desktop/src/ocr.worker.ts) 与 `use-ocr-input.ts` 为常驻懒加载 Worker（`fra` / `eng` / `fra+eng`、PSM 6/7、30s 切换卸载与 10min 空闲释放、消费 Rust 预处理字节流）。
  - 在 [settings-shell.tsx](../apps/desktop/src/settings-shell.tsx) 将原「快捷键」更名为「取词与快捷键」并新增独立「OCR」分组；在 [ocr-input.tsx](../apps/desktop/src/ocr-input.tsx) 与 [lookup-input.tsx](../apps/desktop/src/lookup-input.tsx) 接入轻量 OCR 引擎快捷下拉、一键重识别（不改全局默认）、生效引擎/耗时徽章及结构化错误一键恢复入口。

### 阶段 2：共享 LLM Provider 抽象层与 AI 视觉 OCR

- **T3（[#264](https://github.com/zardonc/lexique/issues/264)）：共享 LLM Provider 抽象层、多 Profile 持久化与在线翻译迁移**
  - 在 `crates/storage/src/ai_providers.rs` 接入 `app_metadata['ai-providers']`（排除出快照/同步并接入 `preserve_ai_providers`），首次读取自动无损迁移既有 `translation-preferences.openai_compatible` 与 `openai_compatible` 密钥槽。
  - 扩展 [CredentialStore](../apps/desktop/src-tauri/src/translation_store.rs) 支持按 Profile 隔离的 `ai_provider:<id>` 槽位（Windows DPAPI + `zeroize`、macOS Keychain）。
  - 在 `apps/desktop/src-tauri/src/llm/` 建立 `LlmProvider` trait（多模态消息、流式回调、`CancellationToken`、`response_format` 预留），将 [translation_openai.rs](../apps/desktop/src-tauri/src/translation_openai.rs) 安全与协议解析收敛至 `llm::openai_compatible` 并迁移在线翻译复用。
  - 重构 [translation-settings.tsx](../apps/desktop/src/translation-settings.tsx) 为「AI 与服务」：顶部共享 AI Provider Profile CRUD 与轻量文本「测试连接」，下方在线翻译按 `{ profile_id, model_override }` 引用。
- **T4（[#265](https://github.com/zardonc/lexique/issues/265)）：AI 视觉识别引擎（多模态 VLM、Markdown 预设、SSE 流式与视觉测试）**
  - 基于 `LlmProvider` 清洁室实现 `ocr/ai_vision.rs`（JPEG 默认 `2048px` / `q85`），内置 4 项**视觉识别预设**（纯文本 OCR 默认、结构化 Markdown、公式转 LaTeX、表格转 Markdown，仅输出源码不渲染且自动跳过合并断行）+ 自定义 Prompt。
  - 接入默认开启的 SSE 流式 `ocr-stream` 增量推送（5,000 字截断、`<think>` 剥离、编辑/取消/切换即中止）与内置 64×32 `OK` PNG 视觉测试命令 `ocr_test_ai_vision`。
  - 完善设置页「OCR → AI 视觉识别」隐私说明、配置项与翻译页预设快捷切换。

### 阶段 3：腾讯云 OCR、macOS Apple Vision 与单向离线自动降级

- **T5（[#266](https://github.com/zardonc/lexique/issues/266)）：腾讯云 OCR 原生 TC3 v3 适配器、加密凭据槽与隐私提示**
  - 锁定引入 `hmac`、`hex`，实现原生 TC3-HMAC-SHA256 (v3) 签名、`GeneralBasicOCR` / `GeneralAccurateOCR`、JPEG（`2048px` / `q88` / `< 2 MiB` Base64）压缩、错误映射及 64×32 `OK` 测试图校验。
  - 扩展 `CredentialStore` 固定槽 `tencent_ocr`（`{secret_id, secret_key}` JSON），在设置页提供显式上传隐私声明与连接测试，完成官方签名向量与回环集成测试。
- **T6（[#267](https://github.com/zardonc/lexique/issues/267)）：macOS Apple Vision 原生引擎（`objc2-vision`）与单向离线自动降级**
  - 在 `#[cfg(target_os = "macos")]` 下以纯 Rust `objc2` / `objc2-foundation` / `objc2-vision` 接入 `VNRecognizeTextRequest`（macOS 12 优先语种列表、macOS 13+ 运行时 `automaticallyDetectsLanguage`、坐标阅读排序与屏幕录制权限系统设置直达引导）。
  - 在 `OcrManager` 实现默认关闭的**单向离线降级**（仅允许 `onnx_local` / `tencent_cloud` / `ai_vision` 可恢复失败时回退至本机默认离线引擎，禁止离线→云端/AI，权限被拒或取消不回退）并在翻译页渲染可见降级徽章。

### 阶段 4：本地 ONNX Runtime（RapidOCR / PaddleOCR）与版本化模型包管理

- **T7（[#268](https://github.com/zardonc/lexique/issues/268)）：本地 ONNX 运行库与模型包资源准入及 `manifest.json` 打包脚本**
  - 固定 `onnxruntime` CPU 动态库（`windows-x64`、`macos-arm64`、`macos-x64`）与 RapidOCR（PP-OCRv4 mobile）/ PaddleOCR（PP-OCRv4/v5 server）的 `latin`（法语重音验证）及 `ch`（中英）模型来源、SHA-256 与 Apache-2.0 / MIT 许可全文。
  - 在 `scripts/` 编写可复现的模型打包与 `manifest.json` 生成校验脚本。
- **T8（[#269](https://github.com/zardonc/lexique/issues/269)）：ONNX 模型包下载、断点续传、SHA-256 原子切换与本地 ZIP 导入管理器**
  - 复用 `cap-std` + `speech_cache::lock` + `FollowSymlinks::No` 实现 `Lexique-data/resources/ocr/` 版本化目录、显式触发 `manifest.json`（ETag 缓存、零静默启动联网）、主源/镜像源回退、HTTP `Range` 断点续传、进度事件、取消、SHA-256 与路径穿越/符号链接校验、`active_version` 原子切换、旧版安全清理、原生本地 ZIP 导入与删除，及设置页模型管理界面。
- **T9（[#270](https://github.com/zardonc/lexique/issues/270)）：基于 `ort` 动态加载的纯 Rust PP-OCR 推理引擎（RapidOCR / PaddleOCR）**
  - 锁定引入 `ort`（`load-dynamic`），运行时动态加载平台 `onnxruntime`（首期 CPU Execution Provider，默认物理核数一半上限 4，预留 `execution_provider` 位）。
  - 实现纯 Rust DBNet 后处理、可选方向 `cls` 与 CRNN CTC 解码，支持 `latin` / `ch` 与 `mobile` / `server`，接入懒加载、切换 30 秒卸载、10 分钟空闲释放与翻译页一键切换。

### 阶段 5：原生整体验收与仓库文档回填

- **T10（[#271](https://github.com/zardonc/lexique/issues/271)）：Windows x64 原生端到端验收、macOS 待验清单登记与仓库文档回填**
  - 在 Windows x64 便携包真实 WebView2 环境中完成全部引擎、多 DPI 框选、Web Worker 提速与精度、ONNX 本地 ZIP 导入与整机断网重启/目录搬移、AI 视觉与腾讯云实网烟测、旧配置无损迁移及备份/恢复/降级隔离验收。
  - 在 `docs/evidence/` 归档测试记录与剩余 macOS 实机验收项，回填 `docs/architecture.md`、`docs/product.md`、`docs/roadmap.md`、`docs/development-readiness.md`、`docs/translation-inputs.md` 与 `docs/verification.md`，并通过 `pnpm test:docs`。

## 风险控制与实施前核查清单

- **Tauri 命令权限最小化**：全部新增 OCR / LLM / 模型管理命令须逐项登记在应用命令清单中并仅授予本地 `main` 窗口，绝不放开全局文件系统、shell 或通用 HTTP 插件权限。
- **凭据安全与零回显**：新增 `tencent_ocr` 与 `ai_provider:<id>` 槽位须同步覆盖 Windows DPAPI 与 macOS Keychain 的 `zeroize` 清零及损坏文件备份恢复单测。
- **第三方许可合规**：`eng.traineddata`、`onnxruntime`、RapidOCR/PaddleOCR 权重及 `ort` / `objc2` / `hmac` 等新增 Rust crate 须遵循 [ADR 0002](adr/0002-source-and-resource-licensing.md) 随包保留原始许可与署名；AI 视觉交互借鉴 `snippai` 时严禁复制任何 AGPL-3.0 代码。
- **60 秒后端测试预算**：遵循仓库要求，扩展 Rust 测试时使用本地回环与极小夹具图片，避免单测在 CI 中加载大体积真实模型导致突破 `pnpm test:rust` 的 60 秒硬超时（真实 ONNX 模型基准放入独立可选验证脚本）。
