# KittenTTS 2 Pico 法语孤立词发音

2026-11-30 · Lexique 技术调研

`avoir`、`fort`、`côte` 的既有对照显示，目标词在单读和句读中的音素一致。Pico 根据整段 token 序列预测时长、基频与能量，因此相同的目标音素可以产生不同的声音。复核词条音频时，用原语者独立读词作参照，分别辨别音素偏差、韵律变化和合成伪影。[Pico PyTorch 前向](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/torch_model.py) · [Jun 与 Fougeron，2002](https://doi.org/10.1515/prbs.2002.002)

## 上游实现

- **前端输入。** Pico 的法语模型约 720 万参数，默认 ONNX INT8，另有 ONNX INT4 与 PyTorch FP32。Tiny 系列法语用 eSpeak NG 与 Misaki 后处理，再按词表过滤字符。诊断应保留完整 token、目标词对应的片段和被过滤符号。即使目标片段相同，其他词、边界和位置仍会改变整段模型输入。[Pico 模型卡](https://huggingface.co/KittenML/kitten-tts-2-pico) · [Tiny 发布说明](https://github.com/KittenML/KittenTTS/blob/main/docs/kitten-tts-2-tiny.md) · [前端实现](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/frontend/__init__.py)
- **韵律与解码。** 封装添加边界 token，按完整 token 数选取 256 维声线向量。前 128 维传给解码器，后 128 维传给韵律预测器。PyTorch 前向用 ALBERT 与预测器编码序列，预测时长除以全局 `speed` 后取整并限制至少一帧。模型据此将 token 展开到帧级，预测 F0 与能量，再用 Pico 的 iSTFTNet 解码。公开 ONNX 接口输入为 `input_ids`、`style` 和 `speed`，输出为波形与整数时长。24 kHz 下每个时长帧为 600 个样本（25 ms）。[推理封装](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/model.py) · [PyTorch 前向](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/torch_model.py) · [模块定义](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/networks/modules.py) · [ONNX 接口](https://github.com/KittenML/KittenTTS/blob/main/docs/kitten-tts-2-tiny.md#repository-layout)
- **自然语境差异。** 法语重音的实际表现取决于词在韵律短语中的位置。Rolland 与 Loevenbruck 观察到短语末音节延长和 F0 变化。按模型时长从句子切出目标词会继承句中音高、时长和协同发音。整句适合作语境对照。[Jun 与 Fougeron，2002](https://doi.org/10.1515/prbs.2002.002) · [Rolland 与 Loevenbruck，2002](https://www.isca-archive.org/speechprosody_2002/rolland02_speechprosody.html)

## 现有样本中的时长差异

对同一声线的孤读和句读，按目标词的相同 token 子序列匹配 INT8 导出的预测帧数。三个词与 Amelie、Theo 两款声线组成的六组对照中，每组至少有一个目标 token 的帧数不同。例如 `avoir` 的词尾 `/ʁ/` 在两款声线中均为孤读 6 帧、句中 1 帧。这里比较的是默认推理条件，整段输入与按长度选择的声线向量同时变化。预测帧数可用于定位听感差异，具体异常仍由试听判断。另一个实验在同音素、同声线向量条件下对照 INT8 和 FP32，12 组的预测帧数逐项一致。[原始对照数据](../../../target/pico-shortword-research-20261130/precision-results.json) · [精度实验记录](pico-shortword-precision-research-2026-11-30.md)

现有两份原速试听可直接用于决策。先在 Pico 内比较同一孤立词的原始波形和处理后波形，再听 Pico FP32 和 Nano 的独立读法。Nano 试听使用不同声线，适合判断该声线能否满足词条需求。此前加句号、换用句子的声线向量和句内截词均已完成试听，均未达到独立词验收要求。[Pico 精度试听](../../../target/pico-shortword-research-20261130/listen.html) · [Nano 对照试听](../../../target/nano-shortword-demo-20261130/listen.html) · [既有听审记录](pico-shortword-review-2026-11-30.md)

## `avoir` 首元音听审

用户反馈，试听的 `avoir` 独立词样本均未通过，首音 `a` 听起来接近 `é`。该反馈针对这个词，适用于本轮试听过的 Pico 和 Nano 对照。两套实验记录的模型输入均以 `a` 开头（`avwˈaʁ`）。对比 Pico INT8 的首个 `/a/`，Amelie 从孤读的 3 帧变为句中的 2 帧，Theo 在两种条件下都是 3 帧。Theo 的数据表明首元音预测时长相同仍能出现听感差异。后续声学对照应检查词首元音及其前面的边界段，以原语者单读为参照。当前 `é` 是听感描述，确切音值有待测量。[Pico 对照数据](../../../target/pico-shortword-research-20261130/precision-results.json) · [Nano 清单](../../../target/nano-shortword-demo-20261130/manifest.json)

## `avoir` 起音的声学对照

以现有 Pico、Nano 音频与 Vion Nicolas 的巴黎法语孤读作对照。用 10 ms RMS 窗检查起音能量，使用 Praat Burg 法以 5 ms 步长估算 F1、F2，男性声线分析上限为 5 kHz，女性为 5.5 kHz。模型时长标示帧分配位置，听辨边界仍以波形和人耳为准。[Praat 手册](https://praat.org/manual/Sound__To_Formant__burg____.html) · [人声来源与署名](https://commons.wikimedia.org/wiki/File:Fr-avoir.ogg) · [测量数据](../../../target/avoir-onset-analysis/measurements.json)

- Nano 两款声线均有与主起音分开的低能量前段。Gabriel 在约 50–225 ms 有约 −31 至 −37 dBFS 的先行声音，之后降至约 −62 dBFS，再进入主起音。Juliette 有更弱的先行声音，也有清楚的能量间隔。试听页分别从 365 ms 和 340 ms 开始播放裁剪版，剩余 PCM 样本与原件逐值一致。
- Pico 的 INT8 和 FP32 原始孤读波形在约 310–340 ms 前接近静音，接着进入连续起音。以 Theo INT8 为例，F1 估值从 340 ms 的约 721 Hz 降至 400 ms 的约 460 Hz，F2 约为 1.7 kHz。FP32 和封装后的 WAV 在此段表现相近。该走势支持检查元音随时间的变化，单个共振峰数值无法确认听感上的 `[e]`。

用户听审确认，巴黎法语人声参考的首音正确。Nano Gabriel 裁去前 365 ms、Juliette 裁去前 340 ms 后，两个版本的首音听起来都很接近 `/a/`，但都略逊于人声参考。由于裁切点之后的采样值保持一致，这次对照支持先行声音对原样本的 `é` 听感有贡献。剩余的听感差异及原因待查。2026-12-01 用户进一步确认 Pico FP32 原始音频的孤立词仍存在发音错误，排除“仅 INT8 量化或封装后处理导致”的假设；后续 Mini 试听与暂不替换决策见[Mini 独立词试听记录](mini-shortword-demo-2026-12-01.md)。若要推广裁切方法，应先用其他独立词检验是否会误切较轻的正常起音。[起音试听页](../../../target/avoir-onset-analysis/listen.html) · [测量脚本](../../../target/avoir-onset-analysis/measure.py)

## 修复顺序

1. **先决定词条音频来源。** 以 `avoir`、`fort`、`côte` 和一小组留出词为样本，固定各模型的法语声线、速度、版本和运行条件。随机播放近似等响度的 Pico 单读、现有 Supertonic 单读、Nano 单读和原语者独立读词，另提供整句对照。分别记录可辨认度、具体元辅音、韵律及截断或杂音。若现有路径通过听审，继续使用。若 Nano 的留出集也通过，再权衡体积和运行成本。少量稳定例外可使用已审核且许可允许分发的独立词录音。[Tiny 发布说明](https://github.com/KittenML/KittenTTS/blob/main/docs/kitten-tts-2-tiny.md) · [Lingua Libre 录音索引](https://commons.wikimedia.org/wiki/Category:Lingua_Libre)
2. **只修已证实的前端错误。** 若另一词项确有缺音、同形词读音选错或必要符号被过滤，用匹配词义的人声或词典读音核对，再按模型词表做小范围覆盖。三个既有样例的目标音素一致，改写为相同 token 不会改变模型输入。[前端实现](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/frontend/__init__.py) · [法兰西学院标准读音及变体说明](https://www.dictionnaire-academie.fr/prononciationAPI.html)
3. **必须保留 Pico 时再定位声学问题。** 在 FP32 研究脚本固定单词 token、style、速度和随机状态，先比较原始波形与封装输出。仅封装输出异常时检查裁剪、淡入淡出及生产端采样率。原始波形也异常时定位可疑音段并查看 F0、能量和频谱。若需验证时长影响，用同词同声线参考的对齐时长替换对齐前的预测帧数，保持边界和至少一帧约束。此干预也会改变帧级 F0 和能量预测的输入，需结合盲听判定改善幅度。逐音素时长覆盖需要修改研究用 PyTorch 前向或重导图。法语 Montreal Forced Aligner 可辅助定位音段，发音质量由听审判定。[PyTorch 前向](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/torch_model.py) · [推理封装](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/model.py) · [法语 MFA 模型卡](https://huggingface.co/MontrealCorpusTools/french_mfa)

## 证据范围

交接记录中的 12 组 INT8 与 FP32 配对预测时长一致。整数时长相同仍允许 F0、能量、解码和噪声不同。官方披露的法语 Pico INT4 和 FP32 Whisper 字符错误率分别为 2.13% 和 2.05%，依据 60 条留出句子。当前公开资料未给出 Pico 法语训练集中独立词的比例。Nano 裁切后的听感改善已在 `avoir` 的两条样本中观察到，能否推广到其他词仍待验证。[量化与评测](https://github.com/KittenML/KittenTTS/blob/main/docs/kitten-tts-2-tiny.md#quantization) · [PyTorch 前向](https://github.com/KittenML/KittenTTS/blob/main/kittenml/kittentts2_tiny/torch_model.py)
