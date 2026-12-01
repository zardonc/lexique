# Pico French isolated words: upstream research

Checked 2026-11-30. No documented upstream fix was found for isolated `avoir`, `fort`, or `côte`. The supported diagnostic is **the same pinned Pico in FP32 Torch**, with identical tokens, voice style and `speed=1.0`; its result can distinguish quantized/export-path effects from a defect shared by both backends. Training deficiency remains a hypothesis.

## Evidence boundary

Human evidence supplied for this task: all three isolated words are wrong in WAV and Ogg but correct in sentences; frontend phonemes are `avwˈaʁ`, `fˈɔʁ`, `kˈoːt`. The concurrency fix did not resolve the isolated error. A period, sentence-length style row, and sentence cropping have already failed acceptance; cropping also introduces unacceptable liaison. These observations were not independently reproduced here.

## Verified upstream facts

- **Versions:** current Pico head remains `a5632deac7d92f6178db814d933eba746a97f2dc` (2026-11-18). The previous release is `da8c9d029e16d9302f1827adb303d92316e25f73` (2026-11-13). Comparing official tree metadata shows unchanged French int8 ONNX, FP32 safetensors, voice pack and vocabulary; the newer commit adds int4 graphs. Current Python repository head is `5802f6b956844919ecf210f4e55f4750a6ad7c6f` (2026-11-19). Tiny support arrived November 13; its subsequent November 18 change adds int4 selection. The GitHub releases listing still names legacy 0.8.1; it is not a newer multilingual Pico release. [1][2][3]
- **Precision:** Pico officially supplies French int8 ONNX, int4 ONNX and FP32 Torch. Int8 stores symmetric, per-output-channel quantized weights and dequantizes for FP32 arithmetic. Documentation describes quantization-aware distillation of text/prosody and decoder components. It explicitly rejects dynamic int8 activation quantization for these vocoders. Thus legacy 0.8 quantization behavior should not be assumed for Pico 2. [4][5]
- **Frontend:** pinned config selects `phonemizer="v1"`; French uses `fr-fr` eSpeak with stress enabled. All supplied symbols exist in the pinned vocabulary: `ˈ=156`, `ː=158`, `ʁ=128`, alongside the segmental letters. They therefore survive the official token mapper. Removing stress or length is not a documented French repair. The vendored training phonemizer describes `wav_path|phonemes|speaker_id` records and vocabulary coverage checks; this establishes representation, not how many isolated words training contained. [4][6][7]
- **Short-input mechanics:** tokens are `[0] + phoneme IDs + [10,0]`; style uses row `min(token_count-1, last_row)`. Torch contextual encoders feed the prosody predictor; duration is rounded sigmoid-bin sum divided by speed, minimum one frame. Each frame is 600 samples at 24 kHz (25 ms). The first chunk retains its start pause; only excess final-token pause is trimmed, followed by roughly 5 ms fades. Sentence context can consequently change internal predictions even when the target word's phonemes match. That is an inference from the source, not a diagnosis. [5][8][9]

## Issues, evaluation and supported fixes

Official tracker **#194** reports spurious lead-in vowels in French Nano, explicitly excluding Pico as far as its reporter tested. **#196** reports overlong start-token noise in Mini and French Nano, including a reporter's FP32/int8/int4 comparison and proposed duration cap. Both are open and have no comments at this check. These are third-party reports hosted in the official tracker, not maintainer-confirmed evidence for Pico isolated pronunciation. The cap is a proposal, not a supported release fix. **#190** has a collaborator saying fine-tuning tooling is being prepared; this is not released remediation guidance. [10][11][12]

Upstream's published comparison uses held-out text and aggregate ASR/speaker/pitch measures; its explicit int4 table covers **60 sentences per language**, with Pico French CER 2.13 versus FP32 2.05. These scores do not establish isolated-word pronunciation or rule out rare phoneme errors. The Pico model card does not publish isolated-word coverage or a training corpus breakdown. [4][5]

For the parent's existing experiments, compare raw and processed output plus per-token durations at `speed=1.0`. FP32 correctness would implicate some difference in the quantized/export/runtime path, without identifying which one. The same defect in both would weaken an int8-specific explanation and leave context encoding, prosody, acoustic decoding and learned behavior unresolved. Equal durations alone do not establish equal acoustic pronunciation. Do not treat arbitrary stress edits, a duration cap, or a newer int4 file as an established remedy.

## Limitations and verification

Read-only GitHub REST and Hugging Face metadata/config/vocabulary/model-card reads passed. Revision equality and French artifact identity were checked through official API tree entries. Issue searches covered French, Pico, short, isolated and pronunciation; this is targeted research, not proof that no relevant report exists anywhere. No weights were downloaded, no synthesis or project build ran, and no fix was implemented. Only this report was created.

## Sources

[1] [Pico current metadata](https://huggingface.co/api/models/KittenML/kitten-tts-2-pico), [commit history](https://huggingface.co/api/models/KittenML/kitten-tts-2-pico/commits/main), [pinned tree](https://huggingface.co/api/models/KittenML/kitten-tts-2-pico/tree/a5632deac7d92f6178db814d933eba746a97f2dc), [previous tree](https://huggingface.co/api/models/KittenML/kitten-tts-2-pico/tree/da8c9d029e16d9302f1827adb303d92316e25f73).

[2] [Tiny initial implementation](https://github.com/KittenML/KittenTTS/commit/e344006520a67c09c97998f95b8eee262cdf2cb1), [int4 support](https://github.com/KittenML/KittenTTS/commit/8e85481473094a916d8d3356fe24beb8b3255f28), [current head](https://github.com/KittenML/KittenTTS/commit/5802f6b956844919ecf210f4e55f4750a6ad7c6f).

[3] [GitHub release metadata](https://api.github.com/repos/KittenML/KittenTTS/releases?per_page=10).

[4] [Pinned Pico model card](https://huggingface.co/KittenML/kitten-tts-2-pico/blob/a5632deac7d92f6178db814d933eba746a97f2dc/README.md), [pinned config](https://huggingface.co/KittenML/kitten-tts-2-pico/blob/a5632deac7d92f6178db814d933eba746a97f2dc/config.json).

[5] [Tiny backend, training frontend, quantization and evaluation documentation](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/docs/kitten-tts-2-tiny.md).

[6] [Pinned phoneme vocabulary](https://huggingface.co/KittenML/kitten-tts-2-pico/blob/a5632deac7d92f6178db814d933eba746a97f2dc/vocab.json).

[7] [Training phonemizer representation](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/frontend/phonemize_v1.py), [stress-preserving eSpeak frontend](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/frontend/espeak.py#L69-L108).

[8] [Token mapping, style selection and waveform processing](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/model.py#L208-L238).

[9] [FP32 inference and duration alignment](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/torch_model.py#L33-L58).

[10] [Issue #194: lead-in vowels](https://github.com/KittenML/KittenTTS/issues/194), [comments](https://api.github.com/repos/KittenML/KittenTTS/issues/194/comments).

[11] [Issue #196: start-token duration proposal](https://github.com/KittenML/KittenTTS/issues/196), [comments](https://api.github.com/repos/KittenML/KittenTTS/issues/196/comments).

[12] [Issue #190: fine-tuning](https://github.com/KittenML/KittenTTS/issues/190), [collaborator response](https://api.github.com/repos/KittenML/KittenTTS/issues/190/comments).
