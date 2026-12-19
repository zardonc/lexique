# 本地 ONNX OCR 运行库与模型包资源准入

本目录记录可选**本地 ONNX OCR**（`onnx_local`，RapidOCR / PaddleOCR 统一底座）的上游来源、固定版本、SHA-256 校验和及完整许可原文，遵循[开发准备清单](../../docs/development-readiness.md)与 [ADR 0002](../../docs/adr/0002-source-and-resource-licensing.md)。

大体积 `.onnx` 模型权重与平台动态库不提交至 Git 仓库，而是通过 [package_ocr_onnx.py](../../scripts/package_ocr_onnx.py) 按 [ocr-onnx-lock.json](ocr-onnx-lock.json) 组装为确定性分发 ZIP 与版本化 `manifest.json`，由用户在应用内按需下载或本地 ZIP 导入。

## 运行库（ONNX Runtime CPU 动态库）

- 上游仓库：[microsoft/onnxruntime](https://github.com/microsoft/onnxruntime/releases/tag/v1.23.2)
- 固定版本：`v1.23.2`（提交 `a83fc4d58cb48eb68890dd689f94f28288cf2278`）
- 许可：MIT，完整原文见 [onnxruntime-LICENSE.txt](licenses/onnxruntime-LICENSE.txt)
- 角色：用户按需下载或本地导入，运行时由 `ort`（`load-dynamic`）从 `Lexique-data/resources/ocr/runtime/<version>/` 动态加载，不增加主安装包体积。

| 平台 | 上游归档 | 体积（字节） | SHA-256 |
| --- | --- | ---: | --- |
| `windows-x64` | `onnxruntime-win-x64-1.23.2.zip` | 78,127,794 | `0b38df9af21834e41e73d602d90db5cb06dbd1ca618948b8f1d66d607ac9f3cd` |
| `macos-arm64` | `onnxruntime-osx-arm64-1.23.2.tgz` | 9,999,931 | `b4d513ab2b26f088c66891dbbc1408166708773d7cc4163de7bdca0e9bbb7856` |
| `macos-x64` | `onnxruntime-osx-x86_64-1.23.2.tgz` | 11,676,322 | `d10359e16347b57d9959f7e80a225a5b4a66ed7d7e007274a15cae86836485a6` |

## 模型包（RapidOCR mobile / PaddleOCR server × `latin` / `ch`）

- ONNX 转换来源：[RapidAI/RapidOCR](https://github.com/RapidAI/RapidOCR/releases/tag/v3.10.0) `v3.10.0`（提交 `38ed48d802cfb9f91d24153258427beef2b3d50c`），许可 Apache-2.0（[rapidocr-LICENSE.txt](licenses/rapidocr-LICENSE.txt)）
- 原始权重与字典来源：[PaddlePaddle/PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR/tree/5cf92330404ea5860077b488557bdce2268e980e)（提交 `5cf92330404ea5860077b488557bdce2268e980e`），许可 Apache-2.0（[paddleocr-LICENSE.txt](licenses/paddleocr-LICENSE.txt)）
- 署名通知：[ATTRIBUTION.md](licenses/ATTRIBUTION.md)（随每一份生成的运行库与模型 ZIP 打包）

### 法语重音字符核验

`latin` 语种包使用 `ppocrv5_latin_dict.txt`（2,616 字节，836 行，SHA-256 `ccbcc45730b3fbbd9050c5bc74db6a99067141ef1035e3d14889a84a6b9b1aff`），已逐项核验包含法语核心重音、合字与弯撇号：`é è ê ë à â ç ù û ô î ï œ æ ’ '`。

### 固定模型包矩阵

| 包 ID | 档位 | 语种 | 检测模型 (`det.onnx`) | 方向分类 (`cls.onnx`，可选) | 识别模型 (`rec.onnx`) | 字典 (`keys.txt`) |
| --- | --- | --- | --- | --- | --- | --- |
| `rapidocr-latin-mobile` | `mobile` | `latin` | `ch_PP-OCRv4_det_mobile.onnx` | `ch_ppocr_mobile_v2.0_cls_mobile.onnx` | `latin_PP-OCRv5_rec_mobile.onnx` | `ppocrv5_latin_dict.txt` |
| `rapidocr-ch-mobile` | `mobile` | `ch` | `ch_PP-OCRv4_det_mobile.onnx` | `ch_ppocr_mobile_v2.0_cls_mobile.onnx` | `ch_PP-OCRv4_rec_mobile.onnx` | `ppocr_keys_v1.txt` |
| `paddleocr-latin-server` | `server` | `latin` | `ch_PP-OCRv5_det_server.onnx` | `ch_PP-LCNet_x0_25_textline_ori_cls_mobile.onnx` | `latin_PP-OCRv5_rec_mobile.onnx` | `ppocrv5_latin_dict.txt` |
| `paddleocr-ch-server` | `server` | `ch` | `ch_PP-OCRv5_det_server.onnx` | `ch_PP-LCNet_x0_25_textline_ori_cls_mobile.onnx` | `ch_PP-OCRv5_rec_server.onnx` | `ppocrv5_dict.txt` |

完整下载 URL 与逐文件 SHA-256 见 [ocr-onnx-lock.json](ocr-onnx-lock.json)。

## 当前验证状态与边界

- 已完成：上游版本/提交固定、SHA-256 与体积登记、`ppocrv5_latin_dict.txt` 法语重音核验、MIT / Apache-2.0 完整许可文本归档，以及确定性 ZIP 打包与 `manifest.json` 校验脚本单测。
- 应用内下载、断点续传和本地 ZIP 导入管理器（#269）及 `ort` 动态加载纯 Rust 推理引擎（#270）已实现；Windows/macOS 原生实机推理验收状态见 [#271 验证记录](../../docs/evidence/issue-271/README.md)。
