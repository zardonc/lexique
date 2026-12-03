# Pico 法语并发串扰修复

用户确认问题发生在打包应用，`avoir`、`fort`、`côte` 等单词出现错音、多余音节，并伴有金属感和哭腔。

## 定位与修复

应用常驻 worker 同时处理三个请求，Pico 的法语前端共享同一个 eSpeak 实例。eSpeak 使用可变的内部缓冲区；共享实例被并发调用时，一个请求会读到另一个请求的音素或混合结果。使用实际打包模型及 Python 前端，600 次三线程调用中 589 次与串行音素不同；例如 `côte` 收到 `Bonjour` 的音素，`fort` 也收到其他输入的音素。该结果直接证明生成环节存在集成错误。

修复仅在共享前端转换音素期间加锁，ONNX 推理继续保留三个并发请求；合成仍为 1.0 倍速，播放设置不变。生成身份更新为 `nfc/y-i-grec/kitten-phonemizer-v1-serialized`，新请求不复用旧版缓存。已有选定音频和学习数据不删除。

## 检查

- [修复前复现](../../../target/pico-concurrency-probe.json)：600 次中 589 次音素不一致。
- [修复后回归](../../../target/pico-concurrency-fixed.json)：600 次音素转换全部一致；24 次真实并发生成的语言、音素 token、音色向量、原速参数及有效波形通过。
- 回归脚本 `scripts/verify_pico_concurrency.py`：验证后不可用，已废弃；保留历史验证结果。原验证由交付的独立 Python 执行，使用真实模型与前端。模型含随机解码算子，因此检查送入模型的准确音素与声线，不要求不同调用的波形逐字节相同。
- Rust 格式、`pnpm rust:test:build`、`pnpm test:rust`、`pnpm desktop:build --no-bundle`：通过；后端执行保留 60 秒硬限。
- Pico 单元检查 2 项通过；[新运行时离线检查](../../../target/pico-runtime-fixed-check-20261130/report.json)通过。
- [修复包原生播放回归](../../../target/issue-56/pico-fixed-wpm-20261130/wpm-results.json)：10 项通过，包括男女声、快慢、单词、听音卡、变位、重启、偏好保存失败与资源缺失；学习记录和选定音频保持，测试进程已清理。
- ZIP 完整性、随包 worker 源码与当前修复相同、不包含学习数据：通过；包体 128,046,499 字节，完整命令日志在 `target/pico-fixed-*.log`。

## 人工复核

- [修复版 Windows x64 ZIP](../../../target/pico-delivery-fixed-20261130/Lexique-0.1.0-windows-x64-portable-speech.zip)
- [修复版可执行文件](../../../target/pico-delivery-fixed-20261130/Lexique-0.1.0-windows-x64-portable-speech/Lexique.exe)
- [修复后的发音试听页](../../../target/pico-fixed-pronunciation-20261130/listen.html)
- [样例音素与波形记录](../../../target/pico-fixed-pronunciation-20261130/report.json)

将新 ZIP 完整解压到新目录，启动 `Lexique.exe`，使用男女声分别查询并播放 `avoir`、`fort`、`côte`。设置 200 WPM 对应 1.0 倍速，可以先排除播放变速影响，再测试快慢。旧目录中已经选定的错误音频会保留；如继续使用旧学习数据，应通过听音卡的重新生成入口替换需要复核的音频。

试听页包含三个裸词和三个完整短句，男女声各一组，共 12 对同源 WAV／Opus。先按 1.0 倍速比较发音，再调整倍率检查金属感。

## 限制

已修复能复现的并发音素串扰。用户进一步确认孤立单词在 WAV／Ogg 和 Demo／应用中仍读错，句内发音均正确；孤立词问题尚未解决，见[短词条件复核](pico-shortword-review-2026-11-30.md)。其他平台、干净机器和公开发行许可门槛未验证，沿用[Pico 交付限制](kitten-pico-integration-2026-11-30.md)。
