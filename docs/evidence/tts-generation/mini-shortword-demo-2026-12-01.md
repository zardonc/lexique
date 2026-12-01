# Mini 法语独立词人工试听

在用户确认 Pico FP32 原始波形仍存在孤立词发音错误、且暂不与 Supertonic 3 混用后，使用 KittenTTS 2 Mini 法语 ONNX int8 CPU 生成独立单词试听 Demo 供人工校验。

声线选取女声 Camille（Female 1）与男声 Louis（Male 1），涵盖 3 个核心问题词（`avoir`、`fort`、`côte`）及 3 个留出对照词（`école`、`heureux`、`bonjour`），共 12 条新 WAV。每次输入仅含单个原始单词，生成与页面默认播放速度均为 1.0；未添加标点或承载句，无句内截词和离线变速。

- [试听页](../../../target/mini-shortword-demo-20261201/listen.html)
- [可独立解压的 Demo 压缩包](../../../target/mini-shortword-demo-20261201.zip)
- [音色、音素与文件记录](../../../target/mini-shortword-demo-20261201/manifest.json)
- [生成脚本](../../../target/mini-shortword-demo.py)
- [生成日志](../../../target/mini-shortword-demo-20261201/generation.log)

核心问题词附 6 条上一轮 Pico int8 原速独立词 WAV（Amelie 女声、Theo 男声）作为发音对照；两种模型音色不同，Pico 参考未重新生成。

## 模型与检查

本轮从官方 Hugging Face API 获取 Mini 当前快照 `8e89ae2a718ee4bb893c67d67657e520e6112faf`，仅下载法语 ONNX int8 所需资产（`config.json`、`vocab.json`、`voices_fr.npz`、`kitten_tts_2_mini.onnx`，模型权重 82,711,386 字节）至临时评估缓存目录。官方模型卡标明许可为 Apache-2.0，见[抓取的模型卡](../../../target/mini-shortword-demo-20261201/model-card.md)及[官方元数据](../../../target/mini-shortword-demo-20261201/upstream-metadata.json)。运行时许可边界仍按[既有许可调研](kitten-pico-nano-licensing-2026-11-29.md)处理。

Mini 配置使用 `phonemizer="v2"`，六个词的法语音素分别为 `avwˈaʁ`、`fˈɔʁ`、`kˈoːt`、`ekˈɔl`、`øʁˈø`、`bɔ̃ʒˈuʁ`，全部字符均在词表内。推理串行执行（`threads=2`，离线模式），显式传入 `language="fr"`、`speed=1.0`。单次 CPU 生成耗时：首条冷启动约 3.15 秒，后续每词约 0.80–1.05 秒。

12 条输出均通过非空、有限、非静音、无限幅峰值（0.11–0.77）、24 kHz 单声道和 WAV 回读检查。页面 18 项本地音频/下载引用及 ZIP 压缩包（541,409 字节，21 项内容，不含模型权重或学习数据）完整性检查通过。

## 人工测试

直接打开试听页，或解压 Demo 压缩包后打开其中的 `listen.html`。分别听 Camille／Louis 在 1.0 倍速下的表现：

- 核心问题词：确认 `avoir` 首元音是否为 `/a/`（无先行杂音或 `é` 偏移）、`fort` 是否有多余音节、`côte` 的元音与词尾是否准确。
- 留出对照词：确认 `école`、`heureux`、`bonjour` 的起音清晰度与自然度，以及是否存在金属感或哭腔。

文件数值检查不证明发音正确；Mini 尚未通过人工验收。本轮仅生成独立实验 Demo，未修改应用代码、未替换应用内置模型，也未重新构建应用。

## 首轮试听反馈与女声语调对照

用户试听首轮 Mini Demo 反馈：
- 单词读音本身正确；
- 男声（Louis）基本正确；
- 女声（Camille）所有单词均有声调上扬，虽读音正确但听感奇怪。

为区分「仅 Camille 声线偏上扬」与「无句末标点触发法语续接升调」，补充生成 Mini 全部 3 个法语女声（`Camille`、`Chloe`、`Manon`）在「裸词」与「加句号（`.`）」两种输入下的 24 条对照（`avoir`、`fort`、`côte`、`école`，`speed=1.0`）：

- [女声与语调对照试听页](../../../target/mini-female-intonation-20261201/listen.html)
- [对照压缩包](../../../target/mini-female-intonation-20261201.zip)（832,937 字节，26 项内容校验通过）
- [清单](../../../target/mini-female-intonation-20261201/manifest.json) · [脚本](../../../target/mini-female-intonation-demo.py) · [日志](../../../target/mini-female-intonation-20261201/generation.log)

## 最终听审结论与模型决策（2026-12-01）

用户复核女声与语调对照后确认：
- `Chloe` 声线略有上扬，相对另两个女声更好；
- `Camille` 与 `Manon` 始终声调上扬，加句号（`.`）没有改变该现象。

结合此前结果（Pico INT8 与 FP32 原始波形孤立词均读错；Nano 存在起音先行声音；暂不采用 KittenTTS 与 Supertonic 3 混用方案），**用户决定暂时不替换应用语音模型**，保留本分支的验证结论与调研文档归档，不合入模型替换代码。

一手来源：[官方 Mini 模型卡，固定快照](https://huggingface.co/KittenML/kitten-tts-2-mini/blob/8e89ae2a718ee4bb893c67d67657e520e6112faf/README.md)、[官方模型 API](https://huggingface.co/api/models/KittenML/kitten-tts-2-mini)。
