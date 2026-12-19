# Lexique

[English](README.md) · **简体中文** · [Français](README.fr.md)

把法语词典、动词变位、笔记和间隔复习放在同一个桌面应用里。无需账户，学习数据保存在本机。

![新中式水墨主题的词典](docs/screenshots/dictionary-neo-ink.png)

## 用法语学习的方式组织工具

- **离线查词**：核心法英中义项、FreeDict 补充词典、自定义 MDX，保留释义和例句出处。Lexique 3.83 词频帮助选择学习重点；CEFR 可自行导入。
- **完整动词变位**：已收录词形反查、23 个语式／时态区块、普通与代词式表达、匹配高亮、三种着色和持久排序。
- **笔记与复习**：生词、例句和语法笔记，共享多分类，CSV／Markdown／ZIP 导入导出；FSRS 6 调度识义卡、听音卡和语法问答卡，支持评分撤销。
- **阅读与翻译**：系统选词、屏幕区域离线 OCR、可编辑原文；DeepL 与 OpenAI 兼容翻译由用户配置服务及凭据后使用。
- **离线发音**：Supertonic 3 CPU 法语男女声，单词、例句和变位共用播放偏好，80–240 WPM 近似速度。
- **自己的学习空间**：中文、英文、法文界面，内置多套纸面主题随心切换，明确保存保护与本地备份恢复。

### 主要功能界面（新中式水墨主题）

**动词变位**：23 个语式／时态区块、匹配高亮、着色模式与自定义排序：

![动词变位](docs/screenshots/conjugation.png)

**生词与语法笔记**：双栏列表与编辑器，支持多分类、词频标记和 CSV／Markdown／ZIP 导入导出：

![笔记](docs/screenshots/notebook.png)

**间隔复习**：专注单卡的 FSRS 6 复习舞台，支持识义、听音与语法问答卡：

![闪卡复习](docs/screenshots/flashcards.png)

**翻译与离线 OCR**：可编辑原文、屏幕区域离线法语 OCR 与 DeepL／OpenAI 兼容翻译：

![翻译与 OCR](docs/screenshots/translation-ocr.png)

## 多主题切换

Lexique 支持在**设置 → 界面**中随时切换三套内置纸面主题，并与**中文**、**English**、**Français** 界面语言独立组合：

| 主题 | 视觉风格与特性 |
| --- | --- |
| **新中式水墨（Neo-Ink，默认）** | 暖宣纸底色、淡雅宋代水墨山水底图，标题与导航带有书法手写点缀。 |
| **电子墨水（E-Ink）** | 高对比纯黑白纸面、清晰边框、无阴影，极简动效减少阅读干扰。 |
| **灰阶电子墨水（Grayscale E-Ink）** | 分层暖灰表面搭配克制的青黛、苔绿与赭红功能色。 |

### 电子墨水（E-Ink）

高对比度 **E-Ink** 主题下的词典与笔记界面：

![电子墨水主题的词典](docs/screenshots/themes-eink.png)

![电子墨水主题的笔记](docs/screenshots/themes-eink-notebook.png)

### 灰阶电子墨水（Grayscale E-Ink）

**Grayscale E-Ink** 主题下的词典界面，以及**设置 → 界面**中的多语言与多主题切换面板：

![灰阶电子墨水主题的词典](docs/screenshots/themes-gray-eink.png)

![灰阶电子墨水主题的设置与主题切换界面](docs/screenshots/themes-gray-eink-settings.png)

## 下载与安装

Windows 11 x64 与 macOS 的 Lite／Full 包下载：[Lexique v0.1.0](https://github.com/zardonc/lexique/releases/tag/v0.1.0)。各平台独立语音资源见 [speech-assets-v1](https://github.com/zardonc/lexique/releases/tag/speech-assets-v1)，可选本地 ONNX OCR 资源见 [ocr-onnx-v1](https://github.com/zardonc/lexique/releases/tag/ocr-onnx-v1)。

| 平台 | Lite | Full | 独立语音资源 |
| --- | --- | --- | --- |
| Windows 11 x64 | 便携 ZIP | 便携 ZIP，内置离线语音 | Windows x64 语音 ZIP |
| macOS Apple Silicon arm64 | 未签名 DMG | 未签名 DMG，内置离线语音 | macOS arm64 语音 ZIP |
| macOS Intel x64 | 未签名 DMG | 未签名 DMG，内置离线语音 | macOS x64 语音 ZIP |

Lite 和 Full 包含相同的词典、变位、词频和法语 OCR 资源；Lite 只省略离线语音包。每个下载附带 `.sha256` 校验文件。

- **Windows**：解压完整 ZIP 到可写目录，运行 `Lexique.exe`。需要 WebView2；更新或搬移时保留同级 `Lexique-data/`，退出应用后再操作。
- **macOS**：挂载 DMG，将 Lexique 拖入 Applications；若系统阻止未签名应用，先尝试打开，再到系统设置 → 隐私与安全性 → 仍要打开。原生 CI 构建与 CPU 语音合成已检查，GUI 和设备验收仍待执行。
- **为 Lite 版补充离线语音**：在**设置 → 语音**中下载对应平台 ZIP，或导入本地 ZIP；Windows 两条应用路径均已验证，macOS GUI 安装仍待设备验收。应用校验完整 ZIP 后解压到用户资源目录。固定 `speech-assets-v1` 资源可供多次应用升级复用；Full 已内置离线语音。

## 当前边界

主题词汇和练习标记为 `pending`（尚未实现），侧栏入口已暂时隐藏并保留相关索引与文案以便后续开发。云同步不包含在本版中。自定义 MDD 媒体、默认 CEFR 与未覆盖的英语变位释义各有明确边界。macOS 实机、干净机器、签名及公证仍需验收；详见 [验证记录](docs/verification.md)。

## 技术与开源

Tauri 2、React／TypeScript、Rust、SQLite，FSRS 共享核心可编译为 WASM；Tesseract OCR 与 Supertonic 3 语音在本机执行。网页开发预览不保存学习数据。

源码采用 [MIT](LICENSE)，第三方词典、字体、模型和运行库遵循各自随包许可；Supertonic 模型包含 OpenRAIL-M 用途限制。详见 [资源准入](docs/development-readiness.md)。

如果 Lexique 对你的法语学习有帮助，欢迎给项目一个 **Star**。问题与建议请提交到 [Issues](https://github.com/zardonc/lexique/issues)。开发与测试命令见 [Development](docs/development.md)。
