# 多引擎 OCR 与共享 LLM 提供商验收记录（#271）

日期：2026-12-15，环境：Windows 11 Home x64 `10.0.26300`。本记录对应父规格
[#261](../../ocr-llm-redesign-spec.md)、[分片实施计划](../../ocr-llm-redesign-plan.md)与
[ADR 0015](../../adr/0015-unified-ocr-pipeline-and-shared-llm-provider.md)，涵盖
#262–#270 在集成基线上的自动化整体验收、#271 补充的同步检查点／降级／便携目录搬移回归，
以及剩余 Windows 实机交互／实网烟测与 macOS 实机待验清单。本分支尚未发布正式或预发行版本。

## 源码、构建与环境身份

- 集成分支基线：`feat/multi-engine-ocr-and-shared-llm`（`0c2b6c643448e6898c43554ff1ae14aaa249050d`，已整合 #262–#270）
- 验收工作分支：`feat/ocr-271`（在基线上补充 `ai_providers`／`ocr_preferences` 同步检查点隔离、旧版降级兼容边界及 ONNX 便携目录搬移回归，并归档验收证据与文档回填）
- 工具链：PowerShell `7.6.11`、Rust／Cargo `1.99.1`（`rustup which cargo` 锁定）、Node `v26.13.1`、pnpm `11.25.0`、uv `0.13.6`（CPython 3.14）、Microsoft Edge（`msedge.exe`）
- 证据日志目录：工作树忽略路径 `target/issue-271/`；精确命令、退出码、用例数与耗时见 [检查记录](checks.json)

| 构建产物 | 体积（字节） | SHA-256 | 说明 |
| --- | ---: | --- | --- |
| `target/debug/lexique-desktop.exe` | 46,713,856 | `574108088dd01fc0ff860cf835a6da2ef827cec29b51c2d703da53f0bebf2a32` | `cargo build --locked --manifest-path apps/desktop/src-tauri/Cargo.toml`（Windows x64 可执行文件） |
| `apps/desktop/public/ocr/fra.traineddata` | 1,130,365 | `ced037562e8c80c13122dece28dd477d399af80911a28791a66a63ac1e3445ca` | `tessdata_fast` 随包法语模型 |
| `apps/desktop/public/ocr/eng.traineddata` | 4,113,088 | `7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2` | `tessdata_fast` 随包英语模型 |

## 自动化验证矩阵（本机已执行通过）

| 检查项 | 实际结果 | 耗时 | 备注 |
| --- | --- | ---: | --- |
| `cargo fmt --all -- --check` | 通过（exit 0） | — | 全部 workspace crate 格式化校验通过 |
| `cargo check --locked --workspace` | 通过（exit 0） | 101.635 s | 全 workspace 锁定编译检查通过 |
| `pnpm rust:test:build` | 通过（exit 0） | 20.151 s | 独立预编译四共享 crate 与准备只读资源 |
| `pnpm test:rust`（首次／复跑） | 首次触及 60 s 硬限；复跑通过（**427 通过、0 失败、0 忽略**） | 50.675 s | 46 个测试程序 + 4 包 doctest；保留硬 60 秒执行上限；首次冷缓存 `speech_work` 耗时 42.68 s 致超时，复跑 20.58 s 后整套通过，原冷启动波动原因未单独归因 |
| `cargo test --locked -p lexique-desktop --lib` | 通过（**378 通过、0 失败、9 按用途忽略**） | 57.59 s（含编译 318.831 s） | 其中 `ocr::`／`llm::`／`translation_store::`／`translation_credentials::` 共 70 通过、1 忽略（`offline_model_benchmark`） |
| `cargo build --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` | 通过（exit 0） | 101.556 s | Windows x64 桌面二进制编译链接通过 |
| `uv run --no-project python -B -X utf8 -m unittest discover -s scripts -p test_package_ocr_onnx.py -v` 与 `pnpm test:ocr:onnx` | 通过（**5 通过、0 失败**） | 0.319 s | 需使用 `uv` 托管 Python（本机默认 PATH 的 `python` 为 Windows Store 占位符） |
| `uv run --no-project python -B -X utf8 -m unittest discover -s scripts -p test_bench_onnx_ocr.py -v` | 通过（**2 通过、0 失败**） | 0.001 s | ONNX 基准字符准确率（含法语重音／CJK）与报告汇总通过 |
| `pnpm lint`／`pnpm typecheck`／`pnpm build` | 全部通过（0/0/0） | 约 77 s | 前端 ESLint、TypeScript 与 Vite 生产构建通过 |
| Playwright E2E（14 份 OCR／翻译／设置／截屏／快捷键／取词用例） | 通过（**187 通过、0 失败、0 跳过**） | 138.771 s | Edge 浏览器、`--workers=4`，先通过 `e2e/ocr.spec.ts` 5 项冒烟（42.8 s）再跑全组 |
| `pnpm test:docs` | 通过（0 问题） | — | 全仓库 Markdown 格式与本地链接检查通过 |

桌面库测试 9 项按用途忽略明细：

1. `google_drive::oauth::compiled_default_resolves_without_runtime_configuration`（需私有编译期 OAuth 配置）
2. `ocr::onnx_local::tests::offline_model_benchmark`（需本机真实 ONNX Runtime 与模型包并通过 `LEXIQUE_BENCH_*` 注入）
3. `recovery_tests::recovery_interruption_child`（中断恢复父用例拉起的子进程入口）
4. `restore_tests::restore_interruption_child`（整包恢复父用例拉起的子进程入口）
5. `translation_deepl::tests::native_translation_host`（WebView2 DeepL 原生宿主驱动入口）
6. `translation_google::tests::native_translation_host`（WebView2 Google 原生宿主驱动入口）
7. `translation_google::tests::live_google_system_proxy_smoke`（Google 实网系统代理烟测）
8. `translation_google::tests::system_proxy::configured_os_proxy_route`（进程级 Windows OS 代理路由测试）
9. `translation_microsoft::tests::live_microsoft_system_proxy_smoke`（Microsoft 实网系统代理烟测）

## 自动化已覆盖的核心契约与回归

- **统一 OCR 管线与前／后处理**：Rust 预处理（小图 2× 放大、20 px 留白、暗色自动反色、可选二值化、边长上限）、统一后处理（CRLF 归一、默认保留换行、可选合并孤立断行且 Markdown 预设自动跳过、5,000 Unicode 字符截断）、最多 1 份原始截图内存缓存与即时释放、单调 `request_id` 与 `CancellationToken` 竞态取消、默认关闭的单向离线降级（禁止离线→云端／AI，取消或权限被拒不降级）。
- **共享 LLM 与 AI 视觉 OCR**：`LlmProvider` 协议无关抽象与 `openai_compatible` 适配器（loopback HTTP 白名单、远端强制 HTTPS、禁止重定向、自定义超时、SSE 流式、`<think>` 剥离、多模态与 `JsonObject` 位）、AI 视觉 4 项预设（纯文本／Markdown／LaTeX／表格）提示词注入防护、SSE 5,000 字截断与即时取消、内置 64×32 `OK` PNG 视觉测试（均经本地 `127.0.0.1` 回环验证）。
- **腾讯云 OCR 与凭据安全**：TC3-HMAC-SHA256 v3 签名对照官方测试向量、标准／高精度档位回环识别与错误映射、JPEG 有界压缩（`< 2 MiB` Base64）、64×32 `OK` PNG 测试图；Windows DPAPI 加密隔离 `tencent_ocr` 与 `ai_provider:<id>` 槽位（含旧 `openai_compatible` 槽回读兼容、损坏文件备份保留及 `zeroize` 清零），前端仅见状态枚举。
- **本地 ONNX 管理与纯 Rust 推理管线**：离线零联网 `local_status`、显式触发 `manifest.json`（主／镜像源回退与 ETag 304 缓存）、HTTP `Range` 断点续传与取消保留 `.part`、SHA-256 与路径穿越／符号链接／重复条目拒绝、原子版本切换与旧版清理、**便携 `Lexique-data/` 整体目录搬移后重开库与磁盘状态／路径解析保持**（#271 新增回归）；纯 Rust DBNet 后处理、透视裁剪、可选方向分类 `cls` 180° 翻转、CRNN CTC 解码（法语重音与 CJK 排序）、默认 CPU 线程策略及 30 秒切换卸载／10 分钟空闲释放钩子。
- **存储隔离、旧配置迁移与降级边界**：`app_metadata['ai-providers']` 与 `app_metadata['ocr-preferences']` 保持 SQLite schema 24 与 `LearningSnapshot` v6 不变；旧 `translation-preferences.openai_compatible` 首次读取自动无损迁移；两者排除出学习快照与云同步检查点／outbox，并在整包恢复（`preserve_ai_providers`／`preserve_ocr_preferences`）与同步检查点替换（`replace_sync_checkpoint`，#271 新增回归）中保留目标设备配置；已验证旧版 `TranslationPreferences`（带 `#[serde(deny_unknown_fields)]`）会拒绝含 `profile_id`／`model_override` 的记录，回退旧版前移除这两个字段（或清空 `translation-preferences`）后可被旧 reader 正常读取，且学习快照导出维持 v6。
- **前端交互与回归（Playwright E2E）**：设置页 9 分组（含「取词与快捷键」「OCR」「AI 与服务」及词典／OCR／AI 与服务横向子标签）、能力探测裁剪（非 macOS 隐藏 Apple Vision）、AI Provider Profile CRUD 与轻量文本测试、OCR 全引擎配置与 64×32 测试交互、翻译页轻量引擎下拉与独立 AI 视觉预设下拉（连续截图间保持会话选择而不改写全局默认，设置页修改全局默认时自动同步）、Web Worker 超时映射为 `timeout`、流式中止、结构化错误一键恢复入口、未保存笔记离开保护、三语（`zh`/`en`/`fr`）、三套纸面主题及 `360px`/`1366px` 视口。

## 剩余待人工／实机验收项（本轮未声称通过）

以下验收项依赖交互式桌面窗口、真实外部云端凭据或大体积真实 ONNX 二进制权重，本自动化轮次未执行，须在实机人工验收阶段逐项补齐并登记结果：

### Windows x64 便携包实机与实网待验项

1. **便携 Release 包打包与交互式 WebView2 验收**：执行 `pnpm desktop:portable` 生成 release 便携包，在真实 Windows 11 WebView2 窗口中验收多显示器／多 DPI 框选截屏、常驻 Web Worker（`fra+eng`）热识别耗时及暗色／小字号截图精度提升、翻译页一键重识别与未保存笔记离开保护。
2. **第三方云端与多模态 AI 实网烟测**：使用用户自有密钥在真实网络下验证腾讯云 OCR（`GeneralBasicOCR`／`GeneralAccurateOCR`、64×32 `OK` 测试与主动开启单向离线降级后的可见回退徽章）及 AI 视觉 OCR（云端多模态 API 或本机 Ollama 视觉模型）的 SSE 流式、Markdown／LaTeX／表格预设与 64×32 视觉测试，同时复验在线翻译回归。
3. **真实 ONNX Runtime 与模型包离线推理验收**：使用按 [ocr-onnx-lock.json](../../../resources/ocr-onnx/ocr-onnx-lock.json) 打包的真实 `onnxruntime` `v1.23.2`（`windows-x64`）与 RapidOCR／PaddleOCR `latin` 及 `ch` ZIP，在真实便携程序中验证本地 ZIP 导入（及联网环境下的断点续传下载）、整机断网重启后对法语重音与中英截图的实际识别（可配合 `scripts/bench_onnx_ocr.py` 与 `LEXIQUE_BENCH_*` 执行 `offline_model_benchmark`）、物理搬移 `Lexique-data/` 后的实机重启识别，以及 30 秒切换卸载／10 分钟空闲释放后的真实进程内存回落。
4. **原生 WebView2 整包恢复与旧版二进制降级抽检**：在真实便携 `Lexique.exe` 中经系统文件选择器完成备份导出／预览／恢复并确认重启后本机 AI Profile 与 OCR 偏好保持；用历史未升级 `Lexique.exe` 打开含新键的测试库验证学习功能读取及降级说明。

### macOS 实机待验清单（未在本机 Windows 环境执行）

1. **双架构原生编译与打包**：在 macOS CI／实机验证 `arm64` 与 `x64` 的 `objc2`／`objc2-foundation`／`objc2-vision` 及 `ort`（`load-dynamic`）锁定编译与 DMG 打包。
2. **Apple Vision（`apple_vision`）实机识别**：验证 macOS 默认引擎为 `apple_vision`，核验法语重音／中英混排识别准确率、延迟、阅读顺序排序、Accurate／Fast 档位与语言纠正开关。
3. **macOS 12 与 macOS 13+ 自动语种检测边界**：核验 macOS 13+ 运行时启用 `automaticallyDetectsLanguage`，以及 macOS 12 回退优先语种列表时的行为与能力状态显示。
4. **屏幕录制权限与系统设置直达**：验证未授权时返回 `permission_denied`、点击一键跳转系统隐私设置（`ocr_open_screen_recording_settings`）、授权／撤销后恢复，以及权限被拒时不触发单向离线降级。
5. **macOS Keychain 凭据槽**：验证 `security-framework` 对 `ai_provider:<id>`、`tencent_ocr` 槽位的读写／清除、旧 `openai_compatible` 槽无损回读兼容及内存清零边界。
6. **macOS 本地 ONNX 动态加载**：验证 `macos-arm64`／`macos-x64` 的 `libonnxruntime.dylib` 本地 ZIP 导入、动态加载与断网重启推理。
