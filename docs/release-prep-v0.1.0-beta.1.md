# Lexique `v0.1.0-beta.1` 发布准备规格与实施计划

日期：2026-12-05。基线提交：`main`（`1abe4b5`，已合入在线翻译 `#229` 与 MD3E UI 重构 `#242`，**不包含**未合并分支 `feat/google-drive-sync-v1`）。

本文件冻结本次 Pre-release 发布前准备的全部确认决策（Q1–Q12）、工程边界、清理清单、文档改版方案、手动发布工作流设计及分阶段实施计划。**未经人工验证本地包确认，不创建或发布任何 GitHub Release。**

## 执行状态（2026-12-06）

| 阶段 | 状态 | 交付 |
| --- | --- | --- |
| Phase 0 | 完成 | 从指定 `main` 基线创建 `release/v0.1.0-beta.1`，版本清单一致 |
| Phase 1 | 工程准备完成 | 禁用占位入口、语音包设置与安装、macOS 运行路径及固定资源构建／打包脚本；macOS 两架构 CPU 合成已通过 CI |
| Phase 2 | 完成 | 前后端检查及受影响用例复跑通过，历史音频、原型和指定缓存已清理 |
| Phase 3 | 完成 | 产品文档、三语 README、七张实际原生界面截图、CHANGELOG；文档链接检查通过 |
| Phase 4 | 完成 | 手动工作流已准备，Windows Lite／Full／独立语音包已生成并校验；Full／Lite 包的隔离原生检查通过 |
| Phase 5 | 三平台预发行已发布 | Windows x64 Lite／Full、macOS arm64／x64 Lite／Full 与三平台固定语音资源及校验文件；Windows 匿名下载与原生 ZIP 导入通过，macOS 实机验收待执行 |

当前完整测试包位于 `target/release-v0.1.0-beta.1-test-full/Lexique-0.1.0-beta.1-windows-x64-full.zip`，215,197,177 字节，附带 `.sha256`；程序与四类资源的校验值一致，包含离线语音。
Full 包通过三份词典的 9 次查询、变位、离线语音合成播放、笔记复习与快捷键保存检查；Notepad++ 的 Alt+D、Ctrl+Alt+Shift+D 复制取词通过。用户确认 PromptOptimizer 也已正常；Chrome 按用户要求跳过。
旧 Full／Lite、翻译测试包及关联测试数据已按要求清理。完整发布矩阵位于 `target/publish-v0.1.0-beta.1/matrix/`；用户已验收的 Full ZIP 和原解压目录继续保留。固定独立语音资源用于 Full 打包，发布工作流与资源版本保持一致。
命令、检查结果与限制见 [验证记录](verification.md)。
Windows 候选已获人工确认，发布分支完整合入 main（`21f4069`）。macOS 两架构原生构建、Full 资源清单及法语 CPU 合成烟测通过[手动 CI](https://github.com/zardonc/lexique/actions/runs/47684903846)。本次工程准备和预发行交付完成；第 8.2 节的 Mac GUI、设备、干净机器及签名／公证验收继续保留，不能据 CI 构建认定全部设备验收完成。

## 1. 确认决策总表（Q1–Q12）

| 编号 | 决策项 | 确认结论 |
| --- | --- | --- |
| Q1 | 工作分支、版本与基线 | 从 `main` 创建 `release/v0.1.0-beta.1`；不含 `feat/google-drive-sync-v1`；应用清单版本与 tag 统一为 `0.1.0-beta.1` / `v0.1.0-beta.1` |
| Q2 | 交付形态与平台架构 | Windows 11 保持免安装便携 `.zip`（数据位于同级 `Lexique-data/`）；macOS 通过手动 GitHub Actions 交付未签名 `.dmg`（`arm64` + `x64`），并在文档中附 Gatekeeper 打开说明 |
| Q3 | Lite / Full / 额外资源边界 | 额外资源 = 离线语音包（`speech/`，Supertonic 3 + 独立 Python/sherpa-onnx + Opus 编码库）；采纳**方案 B**：同步补齐 macOS 离线语音后端与打包，以便安排 Mac 设备实机测试，并在发布说明中写清测试状态 |
| Q4 | 清理边界 | 清理废弃/冗余代码、已完成使命的 UI 原型残留（根目录原型页、`.stitch/` 等）与过期设计草稿；更新核心文档使其与当前实现一致；清理本地可再生缓存，保留 ADR、许可材料、`.tooling/` 与 `archives/` |
| Q5 | README 改版 | 改为面向用户的产品级三语 README：根目录 `README.md` 默认英文，提供 `README.zh-CN.md` 与 `README.fr.md` 切换，图文并茂嵌入当前 MD3E 真实界面截图，包含简要技术栈与 Star 引导；开发构建命令迁入 `docs/development.md` |
| Q6 | 未实现占位入口 | 侧边栏保留「主题词汇（Topics）」与「练习（Practice）」入口，改为灰色不可点击（disabled），并在文档中说明尚未实现 |
| Q7 | 手动发布工作流 | 新增仅 `workflow_dispatch` 手动触发的 `.github/workflows/release.yml`（禁止 push/tag 自动发布），默认产出 Draft Pre-release；严格等待人工验证通过后再触发/发布 |
| Q8 | 独立语音包托管与安装 | 在本仓库使用独立固定 tag `speech-assets-v1` 托管各平台独立语音 `.zip`；应用在「设置 → 语音」同时支持“一键在线下载校验解压”与“本地 `.zip` 离线导入”，语音目录同时兼容只读内置包与可写用户数据目录 |
| Q9 | 发布产物矩阵 | Windows 11 `x64`（Lite `.zip` + Full `.zip` + 独立语音 `.zip`）；macOS `arm64` 与 `x64`（各自 Lite `.dmg` + Full `.dmg` + 独立语音 `.zip`）；全部产物附带 `.sha256` |
| Q10 | macOS 离线语音与 CI 烟测 | 开放 Rust 端 macOS `Worker::start`、`speech_cache` 与跨平台 `audio_maintenance`；在 macOS CI runner 可复现构建 `libopusenc.dylib` + 独立 Python/`sherpa-onnx` + Supertonic 3 模型，并运行真实法语离线合成冒烟测试 |
| Q11 | 证据音频清理 | 删除 `docs/evidence/` 下 400 个未被测试引用的历史试听/测试音频，仅保留被 Rust/E2E 引用的 6 个小体积测试夹具，并在对应证据文档中注明移除情况以保持 `pnpm test:docs` 全绿 |
| Q12 | 文档与版本说明 | 落盘本规划文档与根目录 `CHANGELOG.md`（作为发布说明与 GitHub Release 正文的单一事实源） |

## 2. 发布产物矩阵与命名规范

### 2.1 应用安装包（Tag：`v0.1.0-beta.1`，Pre-release）

| 平台 | 架构 | Lite 版（不含离线语音） | Full 版（内置离线语音） | 校验文件 | 构建渠道 |
| --- | --- | --- | --- | --- | --- |
| Windows 11 | `x64` | `Lexique-0.1.0-beta.1-windows-x64-lite.zip` | `Lexique-0.1.0-beta.1-windows-x64-full.zip` | 各自 `.sha256` | 本地先构建供人工验收；CI 可复现 |
| macOS | `arm64`（Apple Silicon） | `Lexique-0.1.0-beta.1-macos-arm64-lite.dmg` | `Lexique-0.1.0-beta.1-macos-arm64-full.dmg` | 各自 `.sha256` | 手动 GitHub Actions（`macos-latest`） |
| macOS | `x64`（Intel） | `Lexique-0.1.0-beta.1-macos-x64-lite.dmg` | `Lexique-0.1.0-beta.1-macos-x64-full.dmg` | 各自 `.sha256` | 手动 GitHub Actions（`macos-15-intel`） |

> 注：Windows 11 ARM64 暂不纳入本次发布矩阵（`sherpa-onnx` 官方 PyPI wheel 尚无稳定 Windows ARM64 构建，且当前无实机验收环境）。Lite 与 Full 均默认包含内置核心词典（Lexique FR–EN–ZH）、FreeDict 法中小样、FreeDict 法英补充 MDX、完整动词变位库、Lexique 3.83 词频库及 Tesseract 法语离线 OCR。

### 2.2 独立语音资源包（独立稳定 Tag：`speech-assets-v1`）

| 平台与架构 | 资源包文件名 | 内含结构 | 校验文件 |
| --- | --- | --- | --- |
| Windows 11 `x64` | `Lexique-speech-windows-x64-v1.zip` | 顶层 `speech/`（`runtime/`、`assets/`、`opusenc.dll`、`inventory.json` 及全部许可通知） | `.sha256` |
| macOS `arm64` | `Lexique-speech-macos-arm64-v1.zip` | 顶层 `speech/`（`runtime/`、`assets/`、`libopusenc.dylib`、`inventory.json` 及全部许可通知） | `.sha256` |
| macOS `x64` | `Lexique-speech-macos-x64-v1.zip` | 顶层 `speech/`（`runtime/`、`assets/`、`libopusenc.dylib`、`inventory.json` 及全部许可通知） | `.sha256` |

固定下载地址格式（供应用内一键下载与文档手动下载复用）：

```text
https://github.com/zardonc/lexique/releases/download/speech-assets-v1/Lexique-speech-<os>-<arch>-v1.zip
```

同时在 `speech-assets-v1` 附带 `speech-assets-manifest.json`（记录各平台文件字节数、ZIP SHA-256 及版本信息），且应用端固定校验 `speech_worker.py` 中的 7 份 Supertonic 3 模型资产 SHA-256 与运行库完整性；若后续升级语音模型或运行库，新建 `speech-assets-v2`，不覆盖 `v1` 资产。

## 3. 工程变更规格

### 3.1 版本号统一

更新以下清单版本为 `0.1.0-beta.1`（并同步 `Cargo.lock` 中 workspace 自身包版本号）：

- [package.json](../package.json) 与 `apps/desktop/package.json`
- [Cargo.toml](../Cargo.toml)（workspace package version）
- [apps/desktop/src-tauri/tauri.conf.json](../apps/desktop/src-tauri/tauri.conf.json)

### 3.2 侧边栏未接入模块禁用态（Q6）

- 修改 [apps/desktop/src/navigation.tsx](../apps/desktop/src/navigation.tsx) 与样式文件，将「待接入（Coming later）」分组中的「主题词汇（index 4）」与「练习（index 6）」渲染为固定禁用态（`disabled` + `aria-disabled="true"` + 灰显样式与不可点击指针），不触发页面切换。
- 同步核查 [apps/desktop/src/content.ts](../apps/desktop/src/content.ts) 的三语文案与相关 Playwright 导航测试（`shell.spec.ts` 等），确保键盘导航、折叠侧栏图标 `title`/`aria-label` 与回归用例一致通过。

### 3.3 跨平台离线语音目录与 macOS 后端支持（Q3 / Q8 / Q10）

1. **双路径解析（兼容 Full 内置与 Lite 用户安装）**：
   - 将语音目录解析抽为独立函数，按顺序查找：
     1. 只读内置目录：`resource_dir/speech`（Full 版随包位置；Windows 位于 `Lexique.exe` 同级 `speech/`，macOS 位于 `.app/Contents/Resources/speech/`）；
     2. 可写用户资源目录：Windows 位于 `Lexique-data/resources/speech/`，macOS 位于应用数据目录 `<app_data_dir>/resources/speech/`。
   - 不改写只读 `.app` 包体，避免破坏 macOS 签名或权限受限目录。
   - 安装或导入完成后，通知 `SpeechTasks` 刷新解析路径并唤醒待处理语音任务，无需强行重启应用即可生效。

2. **Rust 端 macOS 语音执行与缓存维护**：
   - [apps/desktop/src-tauri/src/speech_tasks.rs](../apps/desktop/src-tauri/src/speech_tasks.rs)：
     - 放开 `#[cfg(any(windows, target_os = "macos"))]` 的 `Worker::start`。
     - Windows 启动 `runtime/python.exe` + `opusenc.dll`（继续挂载 Win32 Job Object 与 `CREATE_NO_WINDOW`）；macOS 启动 `runtime/bin/python3` + `libopusenc.dylib`，设置 `PYTHONHOME`/`DYLD_LIBRARY_PATH`（仅限当前隔离运行库），在 `Drop` 与关闭流程中可靠终止并回收子进程。
     - 将 `Worker` 与 `SpeechTasks` 中原先写死 `#[cfg(windows)]` 的后台维护钩子按需开放至 macOS。
   - [apps/desktop/src-tauri/src/speech_cache.rs](../apps/desktop/src-tauri/src/speech_cache.rs) 与 [apps/desktop/src-tauri/src/audio_maintenance.rs](../apps/desktop/src-tauri/src/audio_maintenance.rs)：
     - 放开 macOS 的 `worker_configuration` 写入、`speech-cache.log` 诊断日志、安全锁与缓存对账清理（保留 `cap-std` / `FollowSymlinks::No` 防符号链接穿越边界；Windows 专属重解析点属性检查与 `GetCompressedFileSizeW` 保留 `#[cfg(windows)]`，macOS 使用 POSIX 元数据与 `st_blocks * 512` 估算磁盘分配）。
   - [apps/desktop/src-tauri/src/lib.rs](../apps/desktop/src-tauri/src/lib.rs)：
     - 放开 macOS 的 `audio_maintenance` 模块与 `runtime_status.audio_cache` 上报。

3. **macOS 语音资源构建与冒烟校验脚本**：
   - 新增跨平台语音打包/验证脚本（如 `scripts/build_macos_speech.py` 与 `scripts/package_speech_pack.py`），在 macOS runner 上执行：
     - 下载并校验固定版本 `python-build-standalone`（对应 `aarch64-apple-darwin` / `x86_64-apple-darwin`），使用 `pip` 安装固定版本的 `sherpa-onnx==2.0.1` 与 `numpy`；
     - 下载并按固定 SHA-256 校验 `opus-1.6.1.tar.gz` 与 `libopusenc-0.3.tar.gz`，编译静态链接 `libopus` 的自包含 `libopusenc.dylib`（用 `otool -L` 验证仅依赖系统 `/usr/lib` 动态库，无 Homebrew 外部路径依赖）；
     - 下载并按固定 SHA-256 校验 [supertonic3-model.json](evidence/issue-14/supertonic3-model.json) 中的 `sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2`；
     - 复制 `docs/evidence/issue-14/supertonic-licenses/` 与 Opus 许可原文，生成 `inventory.json` 与独立资源包 `Lexique-speech-macos-<arch>-v1.zip`（附 `.sha256`）；
     - 运行真实离线合成冒烟测试：调用该独立 `python3` + `speech_worker.py` 合成法语示例词，校验输出以 `OggS` 开头且体积有效。

### 3.4 应用内“离线语音包”下载与本地导入（Q8）

**零新增 Rust 第三方依赖**：完全复用 [apps/desktop/src-tauri/Cargo.toml](../apps/desktop/src-tauri/Cargo.toml) 中已有的 `reqwest`（`stream`）、`zip`、`tauri-plugin-dialog`、`tokio` 及 `lexique-storage::content_hash`。

1. **后端新增模块与命令**（如 `apps/desktop/src-tauri/src/speech_pack.rs`）：
   - `speech_pack_status`：返回当前平台标识、默认下载地址、语音包状态（`bundled` 内置 / `installed` 用户已安装 / `missing` 未安装 / `downloading` / `extracting`）、安装路径、已占用字节数及正在进行的操作进度。
   - `speech_pack_download_start` / `speech_pack_download_cancel`：
     - 流式下载固定地址 `Lexique-speech-<os>-<arch>-v1.zip` 到隔离临时目录（带下载进度事件、取消支持与大小上限保护）；
     - 若编译期注入了 `LEXIQUE_SPEECH_PACK_SHA256` 或下载到配套 `.sha256`，先校验整包哈希；
     - 严格校验 ZIP 条目路径（禁止绝对路径、`..`、反斜杠、符号链接）后解压至临时暂存目录；
     - 校验 `speech/assets/` 下全部 7 个 Supertonic 3 模型文件的固定 SHA-256（与 `speech_worker.py` 一致）、平台可执行文件（`runtime/python.exe` + `opusenc.dll` 或 `runtime/bin/python3` + `libopusenc.dylib`）以及许可目录存在；
     - 通过后原子切入目标 `resources/speech/` 目录（macOS 恢复 `python3` 可执行权限），清理临时文件，唤醒 `SpeechTasks`。
   - `speech_pack_import_local`：通过原生文件选择器挑选本地 `.zip`，走与在线下载完全相同的 ZIP 安全检查、7 模型 SHA-256 校验与原子安装流程（支持完全离线升级 Lite → Full，且可在发布前直接本地验收）。
   - `speech_pack_remove`：仅允许删除用户自行安装到 `resources/speech/` 的语音包（禁止删除 Full 版内置只读目录），删除前停止常驻 worker。

2. **前端 UI 集成**（[apps/desktop/src/speech-settings.tsx](../apps/desktop/src/speech-settings.tsx) 与 `apps/desktop/src/platform/speech.ts`）：
   - 在「设置 → 语音」中增加“离线语音包”卡片（三语支持：中文 / English / Français）：
     - Full 版：清晰标注“已随应用内置离线语音包（Supertonic 3）”；
     - Lite 未安装态：展示提示、预计大小、**“在线下载语音包”**按钮、**“从本地 ZIP 导入”**按钮，以及可复制/查看的手动下载链接说明；
     - 下载/解压中：显示实时进度条、阶段文字与“取消”按钮；
     - 用户已安装态：显示状态、目录占用，提供“重新导入”与“移除语音包”（带确认）；
     - 失败时保留清晰错误原因与重试入口，不模拟成功。

### 3.5 Windows 与 macOS 打包脚本升级

- **Windows 11 `x64`**（升级 [scripts/package_portable.py](../scripts/package_portable.py)）：
  - 支持明确输出模式：`--variant lite`（产出 `Lexique-<ver>-windows-x64-lite.zip`）、`--variant full`（产出 `Lexique-<ver>-windows-x64-full.zip`，兼容传入已校验 `speech-stage` 目录或三参数），以及 `--speech-pack-only`（产出独立资源包 `Lexique-speech-windows-x64-v1.zip` 及 `.sha256`）；
  - 更新包内 `README.txt` 文案，去掉过时的“development sample / A full dictionary is not included”措辞，改为准确的 `v0.1.0-beta.1` 说明（含 Lite 导入独立语音包指引）。
- **macOS `arm64` / `x64`**（新增 `scripts/package_macos.py` + 配置 `tauri.conf.macos.json` 覆盖配置）：
  - 在构建时开启 Tauri `.app` 打包（主 `tauri.conf.json` 保持 `bundle.active: false` 不影响 Windows 便携流程），将 `dictionary/`、`conjugation/`、`frequency/`、`ocr-notices/`、`mdx-notices/`、`backup-notices/`、`LICENSE` 打包入 `Lexique.app/Contents/Resources/`；
  - Full 变体额外将验证通过的 `speech/` 放入 `Lexique.app/Contents/Resources/speech/`；
  - 使用 `hdiutil` 生成整洁的 `.dmg`（含 `Lexique.app` 与 `/Applications` 软链）并输出 `.sha256`。

## 4. 功能检查、代码清理与文档同步清单

### 4.1 逐项界面功能与交互检查

在清理和打包前，逐模块检查界面按钮、表单、弹窗、快捷键与异常态（覆盖浏览器 E2E 与 Windows 原生实测）：

1. **共享壳层**：自定义标题栏（最小化/最大化/还原/关闭与未保存离开保护）、侧栏折叠/展开、全局命令栏（词典/变位切换与 Enter 行为）、三语切换（中/英/法）、三主题切换（`neo_ink` / `e_ink` / `gray_eink`）与禁用占位项（主题词汇/练习不可点击）。
2. **词典**：核心 FR–EN–ZH / FreeDict 法中 / 法英 MDX / 自定义 MDX 多标签切换、来源弹窗、动词原形跳转、点击变位往返、词频与 CEFR 标记、单词朗读、收藏到生词本、例句朗读与摘录例句。
3. **动词变位**：词形反查与歧义原形选择、法语语式筛选、三种着色分段切换、23 区块折叠排序与重置、逐表达离线发音、返回词典。
4. **笔记**：生词/语法页签切换、搜索与排序、共享多分类增删改与批量归类、显式保存/取消/离开保护、CSV/Markdown/ZIP 导入预览与导出、加入/暂停复习。
5. **闪卡复习**：按范围筛选复习、识义卡/听音卡/语法问答卡作答、听音卡正面隐词、答案揭示、1–4 键与按钮评分、一级撤销、每日额度与完成/空队列状态。
6. **翻译与 OCR**：可编辑文本与粘贴、应用内选词、全局系统取词快捷键、屏幕框选离线 OCR、DeepL 与 OpenAI 兼容在线翻译与取消、翻译结果双语朗读、选中词跳转词典。
7. **设置（7 组）**：界面偏好、词典排序/MDX 导入与移出/FLELex CEFR 导入与移除/自选资源链接、语音声线与 80–240 WPM 滑块/试听/离线语音包下载与导入、FSRS 保持率与每日额度、取词与 OCR 快捷键录制、翻译服务与密钥保存/清除、`.lexique-backup` 手动备份与完整恢复。

### 4.2 废弃代码、测试数据与缓存清理

| 类别 | 目标路径 / 范围 | 处置动作 |
| --- | --- | --- |
| UI 原型与设计残留（Git 跟踪） | `lexique-md3e-polished.html`（1.3 MB）、`design-review.md`、`.stitch/`、`docs/ui-prototype-browser-check.js`、`docs/ui-prototype-coverage.md`、`docs/ui-prototype-verification.md`、`docs/new-design-draft.md` | 移除并同步清理对其的失效文档链接 |
| 废弃/冗余业务代码与样式 | 全面排查 `apps/desktop/src/`（含 `styles/legacy.css`、未引用导出/组件/死分支）、`apps/desktop/src-tauri/src/`、`crates/` 与 `scripts/` | 删除确认无引用的死代码与重复逻辑；保留所有现役测试与构建脚本 |
| 历史测试音频（Git 跟踪） | `docs/evidence/` 下 406 个 `.wav/.mp3/.m4a/.flac/.opus/.ogg` 文件 | 删除 400 个未被测试引用的音频；**保留** 6 个测试夹具（`issue-14/supertonic-opus/female-normal-01-48k.opus`、`female-normal-02-48k.opus`、`issue-15/audio/native-ecole-female.opus`、`issue-56/female-1.ogg`、`female-2.ogg`、`male-1.ogg`）；在涉及的 `docs/evidence/` 文档与 `listen.html` 中注明音频已于 `v0.1.0-beta.1` 发布清理中移除 |
| 本地未跟踪可再生缓存 | 根目录 `playwright-report/`、`test-results/`、`.uv-cache/`、`scripts/__pycache__/` | 清理（不提交） |
| **明确保留** | `docs/adr/`、`resources/`（所有许可/出处/源码材料）、`.tooling/`（Windows 语音打包源）、`archives/`、上述 6 个音频测试夹具 | 原样保留 |

### 4.3 过时文档更新清单

- [docs/product.md](product.md)：更新功能表与界面说明（同步已实现的在线翻译、笔记 CSV/MD/ZIP 导入导出、MD3E 三主题 `neo_ink`/`e_ink`/`gray_eink`、macOS 离线语音与独立语音包方案、侧边栏未接入项禁用态）。
- [docs/roadmap.md](roadmap.md)：更新当前里程碑状态（同步 UI 重构完成、在线翻译与导入导出落地、Pre-release `v0.1.0-beta.1` 进展）。
- [docs/verification.md](verification.md)：补充 `v0.1.0-beta.1` 实测命令、结果、Windows 实机与 macOS CI 烟测边界。
- [docs/development-readiness.md](development-readiness.md) 与 [docs/architecture.md](architecture.md)：同步语音包双路径解析、macOS 语音执行与最新 UI/翻译状态，消除与现状冲突的描述。
- [docs/ui-rebuild-spec.md](ui-rebuild-spec.md) / [docs/ui-rebuild-plan.md](ui-rebuild-plan.md)：修正因移除 `lexique-md3e-polished.html` / `.stitch/` 产生的相对路径引用，避免 `pnpm test:docs` 报断链。

## 5. 产品级三语 README 与截图方案（Q5）

### 5.1 文件组织

- `README.md`（**默认英文**）：顶部提供醒目的语言切换链接（`English` | `简体中文` | `Français`），面向终端用户。
- `README.zh-CN.md`（简体中文）：结构、配图与信息密度与英文版一致。
- `README.fr.md`（Français）：地道自然的法语产品介绍，结构与配图一致。
- `docs/development.md`：承接原 `README.md` 中的开发环境、仓库结构、全部构建与测试命令（并在三语 README 底部提供链接）。

### 5.2 README 核心内容结构

1. **标题区与语言切换**：应用 Logo/标题、一句话定位、Badge（License MIT / Pre-release / Platforms）、语言切换条。
2. **核心功能与特色（图文并茂）**：
   - 多源离线法语词典（内置核心 FR–EN–ZH + FreeDict + 自定义 MDX 沙箱 + 词频与自选 CEFR）
   - 完整动词变位反查（23 时态区块、三模式着色、自定义排序、逐表达离线发音）
   - 生词与语法双笔记 + FSRS 6 间隔复习（识义卡 / 听音卡 / 语法问答卡 + CSV/MD/ZIP 导入导出）
   - 全局取词、屏幕离线 OCR 与在线翻译（DeepL / OpenAI 兼容接口）
   - 离线神经语音（Supertonic 3 CPU，80–240 WPM，Lite / Full 灵活选择）
   - 三套纸面美学主题（新中式水墨 `Neo-Ink`、电子墨水 `E-Ink`、灰阶电子墨水 `Grayscale E-Ink`）与数据便携/备份
3. **下载与安装（Lite vs Full vs 独立语音包）**：清晰表格说明各包区别、Windows 11 便携解压步骤（含 WebView2 提示）、macOS 未签名 `.dmg` Gatekeeper 打开指引、以及 Lite 版通过「设置 → 语音」下载或离线导入语音包的步骤。
4. **未实现路线提示**：简明标注「主题词汇」「练习」「云端同步」尚未接入，将在后续版本提供。
5. **技术架构简介**：简明列出 Tauri 2、React + TypeScript + Tailwind CSS / shadcn/ui、Rust、SQLite、FSRS (`fsrs-rs` + WASM)、Tesseract.js OCR、Supertonic 3 (`sherpa-onnx` + Opus)。
6. **开源许可、致谢与支持项目**：说明源码 MIT 与第三方词典/变位/模型独立许可边界，加入友好且自然的 **Star 引导**与 Issue 反馈入口。

### 5.3 真实界面截图计划（`docs/screenshots/`）

从当前实际运行的 MD3E 界面（`1180×800` 桌面尺寸，使用真实词条与无个人隐私演示数据）截取高清晰度 PNG/WebP 截图并纳入仓库：

1. `docs/screenshots/dictionary-neo-ink.png` — 词典主界面（新中式水墨主题，展示多源标签、词性/性别/释义/例句）
2. `docs/screenshots/conjugation.png` — 动词变位视图（着色与 23 时态卡片网格）
3. `docs/screenshots/notes-and-review.png` 或拆分为 `notebook.png` + `flashcards.png` — 笔记双栏与 FSRS 闪卡复习舞台
4. `docs/screenshots/translation-ocr.png` — 翻译与离线 OCR 双栏视图
5. `docs/screenshots/themes-eink.png` — 电子墨水主题对比展示

## 6. 手动触发 GitHub Actions 发布工作流设计（Q7 / Q9 / Q10）

新增 `.github/workflows/release.yml`：

- **触发条件**：**仅 `workflow_dispatch`**（绝不配置 `push`、`tags` 或 `schedule` 自动触发）。
- **手动输入参数**：
  - `release_tag`（必填，例如 `v0.1.0-beta.1`）
  - `speech_assets_tag`（默认 `speech-assets-v1`）
  - `publish_speech_assets`（布尔，默认 `false`；仅在需要新建/更新独立语音包 Release 时开启）
  - `build_windows` / `build_macos`（布尔，默认 `true`，便于分平台验证或重跑）
  - `create_draft_release`（布尔，默认 `true`；仅创建 **Draft + Pre-release**，需仓库维护者检查产物后手动点击发布，或在确认后执行）
- **Job 编排**：
  1. `macos-speech-and-bundles`（矩阵：`macos-latest` / `aarch64-apple-darwin` 与 `macos-15-intel` / `x86_64-apple-darwin`）：
     - 构建并烟测 macOS 独立语音包 `Lexique-speech-macos-<arch>-v1.zip`（含真实法语离线合成检查）；
     - 注入 `LEXIQUE_SPEECH_PACK_SHA256` 构建 macOS Lite `.dmg` 与 Full `.dmg` 及全部 `.sha256`；
     - 上传为 workflow artifacts。
  2. `windows-bundles`（`windows-latest` / `x86_64-pc-windows-msvc`）：
     - 校验并构建 Windows `x64` Lite `.zip`（附 `.sha256`）；
     - 若 `speech_assets_tag` 对应 Release 已有 `Lexique-speech-windows-x64-v1.zip`（或通过可选 URL 输入指定且通过哈希校验），同时组装 Windows `x64` Full `.zip`；否则仅产出 Lite，Full 与本地已验证的语音包可直接附加到 Draft Release。
  3. `draft-release`（依赖上述构建完成且 `create_draft_release == true`）：
     - 从根目录 `CHANGELOG.md` 提取对应 `release_tag` 章节作为 Release Body；
     - 复用已有公开资产并校验完整矩阵；新 Release 创建为 Draft + Pre-release，已有 Release 只补充缺少的产物与 `.sha256` 并更新说明，不覆盖已发布包；
     - 若 `publish_speech_assets == true`，先发布 `speech-assets-v1` 的独立资源包，再处理应用 Release；已有 ZIP 保持不可变，`speech-assets-manifest.json` 可扩展新平台且保留全部原条目。两个构建输入均关闭时，从公开资产重建矩阵以复核发布。

## 7. 分阶段实施路线与人工验证门禁

```mermaid
flowchart LR
  P0["Phase 0: 切分支与版本号"] --> P1["Phase 1: 侧栏禁用、macOS 语音与语音包安装"]
  P1 --> P2["Phase 2: 功能逐项检查与代码/音频清理"]
  P2 --> P3["Phase 3: 核心文档、三语 README 与截图"]
  P3 --> P4["Phase 4: 发布工作流与本地 Windows 打包"]
  P4 --> Gate{"人工验证确认"}
  Gate -->|通过| P5["Phase 5: 触发 CI 与创建 Pre-release"]
```

- **Phase 0（分支与基线）**：从 `main` 创建 `release/v0.1.0-beta.1`，更新各清单版本至 `0.1.0-beta.1`。
- **Phase 1（发布前置功能）**：
  - 侧边栏「主题词汇」「练习」改为灰色不可点击；
  - 完成跨平台语音路径解析、Rust 端 macOS 语音与缓存维护支持；
  - 实现「设置 → 语音」离线语音包状态检测、一键下载校验解压与本地 `.zip` 离线导入；
  - 新增 macOS 语音构建/烟测脚本与打包脚本，升级 Windows `package_portable.py` 支持 Lite / Full / 独立语音包。
- **Phase 2（全面检查与清理）**：
  - 逐模块验证界面交互与全量自动化校验（`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm test:e2e`、`pnpm rust:fmt`、`pnpm rust:test:build`、`pnpm test:rust`、`pnpm test:desktop:lib`、`pnpm test:tooling`）；
  - 清理废弃/冗余代码、UI 原型残留、400 个历史测试音频（更新引用文档说明）及本地可再生缓存。
- **Phase 3（产品文档与三语 README）**：
  - 同步更新 `docs/product.md`、`docs/roadmap.md`、`docs/verification.md`、`docs/architecture.md`、`docs/development-readiness.md`；
  - 迁移开发说明至 `docs/development.md`，编写英文默认 `README.md` + `README.zh-CN.md` + `README.fr.md`，截取并嵌入真实界面截图；
  - 核定 `CHANGELOG.md`，运行 `pnpm test:docs` 与 `pnpm test:docs:validator` 确认零错误。
- **Phase 4（手动发布工作流与本地打包交付）**：
  - 编写 `.github/workflows/release.yml`（仅手动触发）；
  - 在本机产出供人工验收的 3 份 Windows 11 `x64` 交付物（位于独立 `target/release-v0.1.0-beta.1/` 目录，不污染源码）：
    1. `Lexique-0.1.0-beta.1-windows-x64-lite.zip` + `.sha256`
    2. `Lexique-0.1.0-beta.1-windows-x64-full.zip` + `.sha256`
    3. `Lexique-speech-windows-x64-v1.zip` + `.sha256`
  - **停止并交由人工验收**，绝不提前创建或发布 GitHub Release。
- **Phase 5（人工验收确认后执行）**：
  - 推送分支 / 合并准备后，按你的明确指令手动触发 `.github/workflows/release.yml` 产出 macOS `arm64`/`x64` 包并汇总产物；
  - 发布 `speech-assets-v1` 独立语音包与 `v0.1.0-beta.1` GitHub **Pre-release**（并安排 Mac 设备实机验收）。

## 8. 人工验收清单（Phase 4 交付后使用）

### 8.1 Windows 11 `x64` 本地验证项

- [ ] 解压 **Lite 版**到干净可写目录，启动 `Lexique.exe`，确认同级生成 `Lexique-data/`；
- [ ] 验证 Lite 版无语音包时：查词、变位、笔记、闪卡、OCR、在线翻译正常，尝试发音时给出明确“未安装语音包”提示且不崩溃；
- [ ] 在 Lite 版「设置 → 语音」中使用**“从本地 ZIP 导入”**选择 `Lexique-speech-windows-x64-v1.zip`，验证校验解压成功且无需重启即可离线朗读单词、例句与变位；
- [ ] 解压 **Full 版**到另一干净可写目录，验证首次断网启动即可直接离线朗读与听音卡复习；
- [ ] 逐一抽检三语切换、三主题切换（`Neo-Ink` / `E-Ink` / `Grayscale E-Ink`）、侧栏「主题词汇」「练习」呈灰色不可点击、MDX 导入、CSV/MD/ZIP 导入导出、`.lexique-backup` 备份与恢复；
- [ ] 确认退出后整个目录搬移到新路径再打开，学习数据与偏好完整保留。

### 8.2 macOS（`arm64` / `x64`，CI 产出后在 Mac 设备验收）

- [ ] 挂载 `.dmg` 拖入 `/Applications`，按 Gatekeeper 说明首次打开；
- [ ] 验证 **Full `.dmg`** 断网离线查词、变位与离线发音正常；
- [ ] 验证 **Lite `.dmg`** 导入 `Lexique-speech-macos-<arch>-v1.zip`（及在线下载）后离线发音正常，且不修改只读 `.app` 目录；
- [ ] 验证系统选词、屏幕 OCR 辅助功能/录屏权限提示、退出保存保护与备份恢复。
