# Pico 快慢语速 Demo

当前试听与应用测试包见 [2026-11-30 交付记录](kitten-pico-integration-2026-11-30.md)。本页保留 2026-11-29 的变速 WAV 评估结果；用户已确认原声正常，后续统一采用原速生成、播放器变速。

分支：`feat/kittentts-pico-builtin`；基于 `c8905bc`。
范围：正式替换前的独立人工试听，未修改应用语音实现或学习数据。

## 试听文件

- [试听页](../../../target/kitten-pico-demo-2026-11-29/listen.html)
- [Demo ZIP](../../../target/kitten-pico-demo-2026-11-29.zip)
- [输入、校准与波形结果](../../../target/kitten-pico-demo-2026-11-29/manifest.json)
- [生成日志](../../../target/kitten-pico-demo-generation.log)
- 生成脚本 `scripts/generate_kitten_pico_demo.py`：验证后不可用，已废弃；保留本记录中的历史验证结果。

双击 `listen.html`，或解压 ZIP 后打开其中的同名文件。音频已包含变速，播放器保持 1 倍速。
每种组合均有单词与短语、短句、段落三条 WAV，共 24 条；`normal/` 另保留 12 条原速录音。

| 语言 | 声线 | 慢速 | 快速 |
| --- | --- | --- | --- |
| 法语 | Amelie 女声 | 100 WPM | 240 WPM |
| 法语 | Theo 男声 | 100 WPM | 240 WPM |
| 英语 | Eleanor 女声 | 100 WPM | 240 WPM |
| 英语 | Otis 男声 | 100 WPM | 240 WPM |

仅使用缓存的 `KittenML/kitten-tts-2-pico`，快照 `a5632deac7d92f6178db814d933eba746a97f2dc`，
ONNX int8、CPU、24 kHz 单声道；合成参数 `speed=1.0`。输入沿用已试听的 Pico 样例。
运行复用临时目录 `kittentts-evaluation-2026-11-29/.venv`，没有安装项目依赖。

## 验证

执行 `uv run --no-project --no-sync --offline --python <已有环境>/Scripts/python.exe scripts/generate_kitten_pico_demo.py --model-dir <Pico缓存快照> --reference-manifest <已有试听manifest.json> --output <新输出目录>`：通过。

脚本实际检查 24 条变速音频非空、有限、非静音、无 PCM 截幅，保存后帧数与采样率匹配；
全部 8 种组合齐备，快速时长均短于对应慢速，导出时长符合校准倍率。
峰值超过 0.95 时降低增益，保留原始峰值与增益记录。`git diff --check`：通过。

WPM 基准使用每个声线的完整短句和段落计量。短词沿用基准，不承诺逐条精确 WPM。
Demo 使用 librosa 相位声码器保持音高变速；应用采用 WebView 播放器保持音高，两者算法不同。
本轮设置 Hugging Face／Transformers 离线模式并成功使用本地缓存，未施加系统级断网。

## 人工反馈与后续交付

参考试听中，用户已认可 Pico 法语和英语音质，并指出法语有轻微背景噪声。本次快慢语速结果等待人工确认。
请按样例文件名反馈清晰度、语速、吞音、噪声或失真，并确认是否采用这四条声线。

确认后接入 Pico worker／常驻进程、24 kHz 编码与模型身份、声线 WPM 基准及随包资源；
保留现有选定音频、缓存归属和学习进度，完成相关回归及 Windows x64 portable 构建。
48 kbit/s Opus 与原生实播尚未验证，应用包尚未生成；运行时通知、对应源码与分发边界沿用
[许可报告](kitten-pico-nano-licensing-2026-11-29.md)的待办门槛。
