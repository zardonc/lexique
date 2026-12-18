# 统一多引擎 OCR 流水线与共享 LLM 提供商抽象

2026-12-14。Lexique 桌面端现有的本地 OCR 仅通过前端 Web Worker 单次创建并立即销毁 Tesseract.js 实例且缺少图像预处理，在小字号、暗色界面与多语种场景下体验不佳；同时，既有 OpenAI 兼容配置直接耦合在翻译偏好中，难以复用到 AI 视觉 OCR 以及后续的练习生成、主题词汇表生成和非 OpenAI 协议扩展。本决策确立统一的 Rust `OcrManager` / `OcrProvider` 多引擎流水线与独立的共享 `LlmProvider` 多 Profile 抽象层，详细规格见[多引擎 OCR 与共享 LLM 提供商架构规格](../ocr-llm-redesign-spec.md)与父规格票 [#261](https://github.com/zardonc/lexique/issues/261)，分片交付见[分片实施计划](../ocr-llm-redesign-plan.md)。

整体架构保留既有 Tauri `selection-input` 事件通道、单调递增 `request_id` 与未保存笔记离开保护，并在 Rust 后端统一承载图像预处理、最近 1 次原始截图内存缓存、请求取消（`CancellationToken`）、统一后处理及 5 种 OCR 引擎调度：优化版 Web Worker（Windows 默认，随包 `fra + eng`）、Apple Vision（macOS 默认，纯 Rust `objc2-vision`）、本地 ONNX（`ort` 动态加载，统一支撑 RapidOCR 轻量档与 PaddleOCR 高精度档，首批提供 `latin` 法语拉丁包与 `ch` 中英包）、腾讯云 OCR（原生 TC3-HMAC-SHA256 v3 签名）与 AI 视觉识别（经共享 `LlmProvider` 调用，支持纯文本及标准 Markdown/LaTeX/表格转换预设与 SSE 流式输出）。

在线翻译原有的 OpenAI 兼容配置抽离升级为独立的共享[AI 模型提供商配置](../../GLOSSARY.md)（`ai-providers` 多 Profile 列表），由在线翻译、AI 视觉 OCR 及未来学习生成功能按 `{ profile_id, model_override }` 分别引用；`LlmProvider` trait 定义协议无关的多模态与流式/结构化输出契约，本次仅实现 `openai_compatible` 适配器。设置页拆分为「取词与快捷键」、独立「OCR」分组与升级后的「AI 与服务」分组。

## Considered Options

- **仅优化现有 Tesseract.js Web Worker**：虽可降低冷启动开销并改善基础对比度，但面对极小字号、暗色高分屏、中法混排及公式/表格场景存在天然精度上限，无法满足高质量取词与 Markdown 结构化提取需求。
- **采用 `RapidOCR-json` C++ Sidecar 或复用离线语音 Python 运行时**：Sidecar 需为 Windows 与 macOS 双架构维护静态 C++ 二进制、进程回收与安全软件误报；复用语音 Python 运行时会把 OCR 强耦合到可选下载的 Lite 语音包。选用 `ort`（`load-dynamic`）+ 纯 Rust DBNet/CTC 后处理，既避免膨胀安装包，又在进程内保持可控内存与清晰许可链。
- **为 Apple Vision 引入 `swift-rs` 桥接**：会给仓库与 CI 引入额外的 Swift 交叉编译及桥接维护成本。采用纯 Rust `objc2-vision` 可直接复用现有 macOS Cargo 构建并支持 macOS 12+ 与 macOS 13+ 运行时自动语种检测。
- **启动应用时在后台静默拉取 ONNX 模型 `manifest.json`**：违背 Lexique“离线优先、未经主动操作不静默联网”的产品边界。改为仅在用户打开 OCR 设置或主动点击检查更新时拉取清单（带 ETag 缓存），并保留原生本地 ZIP 导入入口。
- **翻译与 AI 视觉 OCR 共用单一全局 AI 配置，或各自维护孤立配置**：单一配置无法同时兼顾“纯文本便宜模型翻译 + 多模态模型视觉 OCR”；完全孤立配置则会让用户重复填写 URL 与密钥，也无法供未来练习/主题词表模块复用。独立多 Profile + 按能力绑定覆盖模型兼顾复用与隔离。
- **为 OCR 引入新 `keyring` crate 或自动向云端/AI 降级**：仓库已拥有基于 Windows DPAPI（含 `zeroize`）与 macOS `security-framework` 的 `CredentialStore`，直接扩展槽位可减少依赖并保持便携目录一致；此外，参照 [ADR 0014](0014-keyless-public-web-translation-providers.md) 的隐私边界，自动降级默认关闭且严格限定为[单向离线降级](../../GLOSSARY.md)（仅允许联网或可选引擎回退至本机默认离线引擎，禁止离线自动外发云端）。

## Consequences

- **零 schema 与协议破坏**：新增本机 `app_metadata` 键 `ai-providers` 与 `ocr-preferences`，不提升 SQLite schema 24、不改动学习快照 v6 与云同步协议；两者排除出快照与同步，并在整库恢复与同步检查点替换时通过 `preserve_*` 保留目标设备配置。首次读取自动将既有 `translation-preferences.openai_compatible` 与 `openai_compatible` 密钥槽无损映射为默认 Profile。
- **凭据与隐私边界清晰**：扩展现有 `CredentialStore` 支持 `tencent_ocr` 与 `ai_provider:<id>` 槽位，前端仅获知密钥状态枚举；AI Profile 卡片测文本连通性，AI 视觉 OCR 与腾讯云 OCR 均发送内置 64×32 `OK` 测试图做端到端视觉/签名校验；所有云端与非本地 AI 引擎在界面明确声明截图上传去向。
- **资源准入与验证前置**：随包新增 `eng.traineddata` 与后续按需下载的 `onnxruntime` / RapidOCR / PaddleOCR（`latin` 与 `ch`）模型包均须遵循 [ADR 0002](0002-source-and-resource-licensing.md) 与[开发准备清单](../development-readiness.md) 登记来源、SHA-256 与许可全文；`latin` 模型包作为法语重音识别主力，与 `ch` 中英模型包分包管理。
- **向后兼容与回退边界**：旧版二进制打开包含 `ai-providers` / `ocr-preferences` 的数据库可正常使用学习功能并忽略未知元数据键；但旧版 `OpenaiCompatiblePreferences` 启用了 `#[serde(deny_unknown_fields)]`，一旦 `app_metadata['translation-preferences']` 写入 `profile_id` 或 `model_override`，旧版读取该记录会整条返回 `StorageError::Invalid`，回退旧版前需先移除上述两字段（或清空 `translation-preferences` 以恢复默认翻译偏好）。若直接在旧版调用 `import_learning_snapshot`，遵循与 `dictionary-recent-lookups` 相同的空库或移除本机元数据键前提。
- **分期交付降低风险**：按 4 个端到端垂直切片实施，切片 1 即可直接交付 Windows 默认 OCR 体验升级与一键重识别，切片 2–4 依次叠加共享 LLM / AI 视觉、Apple Vision / 腾讯云 / 降级与 ONNX 本地模型，每片独立验证且受后端 60 秒测试超时约束。
