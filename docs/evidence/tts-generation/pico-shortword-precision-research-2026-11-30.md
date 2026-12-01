# Pico 法语独立词：推理链路与精度对照

当前证据更支持短输入条件下的模型合成问题，而非 Ogg 编码、应用播放或单纯音素转写错误。尚不能把原因确定为训练数据不足或量化缺陷；float32 与原始波形的发音对照仍需人工验收。

## 已确认的边界

用户已确认 `avoir`、`fort`、`côte` 单独生成时读错，Demo、应用、WAV 与 Ogg 一致；三个词在完整句子中正确。句号、参考句子的声线向量行和句内截词均不满足独立词验收，见[既有反馈](pico-shortword-review-2026-11-30.md)。并发音素串扰已修复，但没有解决此问题。

本轮重新获取官方模型 API：当前快照仍为 `a5632deac7d92f6178db814d933eba746a97f2dc`，未发现更新的 Pico 模型快照。官方模型卡明确提供 int8 ONNX、int4 ONNX 与 float32 PyTorch；本轮只比较当前 int8 与同一快照的 float32 法语 Pico，未更换模型家族。[1][2]

重新获取官方代码 `5802f6b956844919ecf210f4e55f4750a6ad7c6f` 后，与应用运行时按 Python AST 比较：`_tokens`、`_chunk`、`_run`、`_pack`、`_torch_model`、`generate_stream`、`generate`、`phonemize` 八个方法一致，`torch_model.py` 文件逐字节一致。较新官方版本增加了 int4 文件选择和版本检查；当前 int8 的合成、token 边界、声线行及裁剪逻辑未见此类差异。[3][4]

## 新实验

- [36 条 WAV 试听页](../../../target/pico-shortword-research-20261130/listen.html)
- [输入、时长与运行记录](../../../target/pico-shortword-research-20261130/precision-results.json)
- [实验脚本](../../../target/pico-shortword-precision-probe.py)
- [执行日志](../../../target/pico-shortword-research-20261130/precision-probe.log)
- [官方方法对照结果](../../../target/pico-shortword-research-20261130/source-equivalence.json)

Amelie 女声、Theo 男声，三个问题词及对应完整句子，分别用 int8 ONNX 和 float32 PyTorch 推理，共 24 次。所有输入显式指定法语、`speed=1.0`，页面播放为 1.0。每对精度实验使用完全相同的 token 和声线向量。12 次独立词推理各保存一份处理后 WAV 和同次推理的原始波形；原始波形不经过首尾裁剪、限幅和淡入淡出，含模型自身首尾停顿。句子另存 12 条处理后 WAV。

| 单词 | 单独生成的音素 | 参考句子中的同词音素 |
| --- | --- | --- |
| avoir | `avwˈaʁ` | `avwˈaʁ` |
| fort | `fˈɔʁ` | `fˈɔʁ` |
| côte | `kˈoːt` | `kˈoːt` |

这三个词的音素子串在独立词和句子中完全相同，所有字符均存在于词表，没有被 `_tokens` 静默删除。故本批错音不能用“G2P 把 avoir 转成 évoir”解释。相同音素仍会因整段输入不同而经过不同的上下文编码和韵律预测；这使短输入的神经合成成为主要待查范围。[3][4]

24 次输出均非空、有限，时长数组与 token 长度一致，每个时长至少一帧。最大波形峰值为 0.4993，没有触及限幅阈值。12 对 int8/float32 的音素时长逐项完全一致，包括独立词及句子、男女声。这削弱了“int8 把时长预测改坏”的假设，但不能排除声学特征、音高或解码器方面的量化影响，也不能证明两种精度发音一样。

当前 ONNX 图包含 154 个 `DequantizeLinear` 节点、一个 `RandomNormalLike` 节点。官方 Torch 解码器同样使用随机噪声，因此两次输出的波形或文件是否逐值相同不是正确性判据。[4] 本轮不以自动 ASR 或音频数值有效性代替发音验收。

## 原因判断与解决路线

1. **短输入的声学或韵律建模问题：当前优先假设。** 同词音素相同、整句正确、孤立词错误，且标点和声线行调整无效，证据指向整段上下文参与的合成过程。仍需 float32 试听才能进一步区分原始模型与量化或导出；没有训练集覆盖证据，不能断言训练中缺少单词。
2. **量化或 ONNX 导出：尚待排除。** 若 float32 独立词正确而 int8 错，应继续比较非量化 ONNX 与 PyTorch，区分量化和导出。若非量化 ONNX 通过，可优先评估它的 CPU、体积与打包成本，避免直接把完整 Torch 环境放入应用。官方提供的 float32 权重为 29,000,600 字节，这不是完整运行时大小。[1]
3. **首尾处理：可通过同次推理原始波形验证。** 若原始独立词正确、处理后错误，修正共享后处理即可。现行处理只有首尾帧裁剪和约 5 ms 淡入淡出；本批没有限幅。原始与处理后都错误，才可排除此环节。[3]
4. **若 float32 原始独立词仍错：** 精度升级和应用后处理都不足以解决。保留 Pico 约束时，应寻求上游修正权重或带独立词及目标音色样本的针对性训练；需要训练材料、流程和重新验收，现有公开推理参数并不提供“词典独立读法”开关。另一条产品路线是使用许可允许离线分发、经人工确认的独立词录音作为词音资源，句子继续由 Pico 生成；这是待评估方案，本轮未接入或下载此类资源。

人工对照应先听同一声线、同一独立词的 int8 与 float32，再比较各自原始波形和处理后文件，记录元音、额外音节、词首词尾完整度及金属感。句子仅作参考，不能用句内读法替代独立词。

## 验证与限制

本轮新增精度及原始波形实验；应用代码、模型选择和测试安装包未变更。没有进行新一轮应用构建，也没有把实验输出标为已通过发音验收。下一步选择以人工独立词试听结果为依据。

## 上游问题核查

[独立上游调研](pico-shortword-upstream-research-2026-11-30.md)未找到针对这三个 Pico 独立词的已发布修复。比较新旧官方模型树，法语 int8、float32、音色和词表资产未变，更新增加的是 int4 图；更新版本号或改用 int4 没有已证实的修复依据。

官方 tracker 的 #194、#196 有法语开头多余元音或噪声的报告，但涉及 Nano/Mini；#194 的报告者明确表示其所测 Pico 没有该现象。报告和首 token 时长上限提案未获维护者确认，不能作为当前 Pico 错音的根因或直接修复。公开微调工具仍在准备中，针对独立词训练尚不是可直接执行的官方流程。具体一手来源及检索边界见独立调研。

## 一手来源

1. [Pico 模型卡，固定模型快照](https://huggingface.co/KittenML/kitten-tts-2-pico/blob/a5632deac7d92f6178db814d933eba746a97f2dc/README.md)：精度后端、模型许可及音色。
2. [官方模型 API](https://huggingface.co/api/models/KittenML/kitten-tts-2-pico)：本轮抓取的最新快照和文件清单；[本地记录](../../../target/pico-shortword-research-20261130/hf-model.json)。
3. [官方 Pico/Nano/Mini 推理实现，固定代码提交](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/model.py)：token、声线选择、推理入口和后处理。
4. [官方 float32 推理实现，同提交](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/torch_model.py)：时长、音高/噪声与解码器。
