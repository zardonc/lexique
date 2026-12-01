# Nano 法语独立词人工试听

使用 KittenTTS 2 Nano 法语 int8 ONNX CPU 生成 `avoir`、`fort`、`côte`。Juliette 女声、Gabriel 男声各三条，共六条新 WAV。每次输入仅含一个原始单词，生成与页面默认播放速度均为 1.0；没有添加标点或承载句，没有句内截词和离线变速。

- [试听页](../../../target/nano-shortword-demo-20261130/listen.html)
- [可独立解压的 Demo 压缩包](../../../target/nano-shortword-demo-20261130.zip)
- [音色、音素与文件记录](../../../target/nano-shortword-demo-20261130/manifest.json)
- [生成脚本](../../../target/nano-shortword-demo.py)
- [生成日志](../../../target/nano-shortword-demo-20261130/generation.log)

页面附六条上一轮 Pico int8 原速独立词 WAV，分别为 Amelie 女声、Theo 男声。两种模型的音色不同，参考只用于比较单词发音；Pico 参考没有重新生成。

## 模型与检查

本轮核对官方模型 API，Nano 当前快照为 `0843ae614780b04e4260c91b601e374c4b81250d`；复用已有缓存中的同快照法语权重、音色、配置与词表。官方模型卡标明模型、音色及附带 G2P 文件为 Apache-2.0，见[抓取的模型卡](../../../target/nano-shortword-demo-20261130/model-card.md)及[官方元数据](../../../target/nano-shortword-demo-20261130/upstream-metadata.json)。运行时许可边界仍按[既有许可调研](kitten-pico-nano-licensing-2026-11-29.md)处理。

单词音素分别为 `avwˈaʁ`、`fˈɔʁ`、`kˈoːt`；与 Pico 实验一致，每个字符都在 Nano 词表中。推理串行执行，显式传入 `language="fr"`、`speed=1.0`。六条输出通过非空、有限、非静音、无限幅峰值、24 kHz 单声道和 WAV 回读检查。

运行命令：评估环境 Python 的 `-B -X utf8 target/nano-shortword-demo.py`，通过；完整日志保存在上述路径。Demo 文件及页面本地链接检查通过。压缩包包含试听页、六条 Nano 和六条 Pico WAV、清单与模型卡，不含模型权重或学习数据。

## 人工测试

直接打开试听页，或解压 Demo 后打开其中的 `listen.html`。分别听每个词的男女声，检查 `avoir` 的首元音、`fort` 的多余音节、`côte` 的元音与词尾，以及金属感或哭腔。反馈请注明单词、Juliette／Gabriel 和具体异常。

文件数值检查不证明发音正确；Nano 尚未通过人工验收。本轮只生成实验 Demo，没有替换应用模型或重新构建应用。

一手来源：[官方 Nano 模型卡，固定快照](https://huggingface.co/KittenML/kitten-tts-2-nano/blob/0843ae614780b04e4260c91b601e374c4b81250d/README.md)、[官方模型 API](https://huggingface.co/api/models/KittenML/kitten-tts-2-nano)。
