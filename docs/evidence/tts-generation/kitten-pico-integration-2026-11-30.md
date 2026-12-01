# KittenTTS 2 Pico Windows 测试交付

当前修复版测试包见[法语并发串扰修复](pico-concurrency-fix-2026-11-30.md)。下列初版包保留用于对照。

分支：`feat/kittentts-pico-builtin`，基于 `c8905bc`，工作区改动未提交。

## 行为

应用内法语合成使用 Pico ONNX int8 CPU，女声 Amelie、男声 Theo，输出 24 kHz 单声道并编码为 48 kbit/s Ogg Opus。固定模型快照为 `a5632deac7d92f6178db814d933eba746a97f2dc`。

用户已确认原速音质正常，金属质感来自生成后的变速处理。模型始终使用 `speed=1.0`；应用复用播放器的 `playbackRate` 和 `preservesPitch`。男女声均按约 200 WPM 基准换算，实际 WPM 不承诺精确。旧 Supertonic 音频身份仍可读取，已有选定音频、归属、缓存期限和学习进度保留。

## Demo

- [试听页](../../../target/kitten-pico-playback-demo-20261130/listen.html)
- [Demo ZIP](../../../target/kitten-pico-playback-demo-20261130.zip)
- [音频与倍率清单](../../../target/kitten-pico-playback-demo-20261130/manifest.json)

解压后双击 `listen.html`。法语 Amelie／Theo、英语 Eleanor／Otis，各有快速和慢速，每组合包含单词、短句、段落，共 24 个试听项。12 条 WAV 均为原速，快慢项引用相同文件。页面播放时调整速度并保持音高。下载 WAV 后直接播放则为原速。

## 测试包与人工测试

- [Windows x64 便携 ZIP](../../../target/pico-delivery-20261130/Lexique-0.1.0-windows-x64-portable-speech.zip)
- [已解压可执行文件](../../../target/pico-delivery-20261130/Lexique-0.1.0-windows-x64-portable-speech/Lexique.exe)
- [包内说明](../../../target/pico-delivery-20261130/Lexique-0.1.0-windows-x64-portable-speech/README.txt)
- [构建收据](../../../target/pico-package.log)

ZIP 为 128,046,164 字节，安装内容 479,740,610 字节。包包含模型、独立 Python、依赖、编码器和许可材料，不含学习数据。使用新目录解压，在已有 WebView2 的 Windows x64 上启动 `Lexique.exe`；数据保存在该目录内的 `Lexique-data/`。

1. 设置中切换男女声、慢速和快速，播放试听短句，检查清晰度及速度差异。
2. 查询法语单词与例句，播放；查询动词变位并播放表达。
3. 保存一个测试生词，播放听音卡；切换语速后重播，确认内容和进度保持。
4. 关闭并重新启动，核对语音偏好、笔记和卡片；可断网重复播放与新词生成。

应用现有语音入口保持法语；英语仅供 Demo 验证。

## 自动验证

- 前端 `pnpm lint`、`pnpm typecheck`、`pnpm build`：通过。
- Rust `cargo fmt --all`、`pnpm rust:test:build`、`pnpm test:rust`：通过；预编译与执行分开，保留后端 60 秒硬限。
- `pnpm desktop:build --no-bundle`：Windows x64 release 通过。
- Pico 合成单元检查：2 项通过，覆盖原速参数、男女声和坏音频拒绝。
- portable 工具检查：3 项通过，覆盖输入错误、输出保护、真实资源 ZIP 完整性、许可材料和不包含学习数据；[日志](../../../target/pico-package-resource-test.log)。
- 核心资源相对路径回归：通过；重复生成保持已验证资源，损坏输出可重建。
- [独立运行时报告](../../../target/pico-runtime-check-20261130/report.json)：实际 socket 连接被阻断，4 项男女声／重音／`y` 合成及 Opus 解码通过，24 kHz，5.45 秒。
- [Windows 原生播放报告](../../../target/issue-56/pico-wpm-20261130/wpm-results.json)：10 项实播通过，覆盖男女声 80／180／240 WPM、单词、听音卡和变位；保持音高、偏好保存失败、无效输入、重启和缺失模型提示通过，学习记录及选定音频保持。测试进程已清理。
- Demo 自检：12 条原声非空、有限、非静音、无 PCM 截幅；24 个试听项覆盖 8 种组合。

完整命令日志位于 `target/pico-*.log`，生成和验证脚本位于 `scripts/`。

## 限制

用户复核报告金属感、哭腔及 `avoir` 错音，当前听感与发音验收未通过；定位样例见[发音复核记录](pico-pronunciation-review-2026-11-30.md)。未验证其他 OS／架构、缺少 WebView2 的干净机器或整机离线首装。此包用于本地开发测试；eSpeak 精确二进制对应源码及 GPL 组合边界仍是公开发行门槛，详见[许可记录](kitten-pico-nano-licensing-2026-11-29.md)。
