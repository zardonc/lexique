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

## 分发托管与镜像策略（`ocr-onnx-v1`）

- **默认主源（独立不可变 GitHub Release tag `ocr-onnx-v1`）**：`https://github.com/zardonc/lexique/releases/download/ocr-onnx-v1/`，与客户端默认清单地址（`manifest.json`）严格绑定，独立于 `speech-assets-v1` 与应用版本 Release。工作流仅允许发布 `ocr-onnx-v1`；后续若需升级至 `ocr-onnx-v2`，须先同步更新客户端 `apps/desktop/src-tauri/src/ocr/model_manager.rs` 中的 `default_manifest_urls()`。
- **备用源（清单与压缩包镜像，状态：Pending）**：本次发行仅使用 GitHub Release 单一源，备用清单地址与 HuggingFace 压缩包镜像仓库均暂未创建并留空待后续补充。后续创建镜像并上传同名资产后，可通过手动工作流 [ocr-assets.yml](../../.github/workflows/ocr-assets.yml) 的 `huggingface_base_url` 输入、仓库变量 `LEXIQUE_OCR_HF_MIRROR_URL` 或 CLI `--mirror-url` 接入压缩包镜像（例如 `https://huggingface.co/<owner>/<repo>/resolve/main/ocr-onnx-v1`），并通过 `LEXIQUE_OCR_MANIFEST_URLS`（或客户端代码更新）补充备用清单地址；GitHub Release 链接始终位于 `manifest.json` 的 `urls[0]` 优先使用。
- **缺失回退单一源**：当未配置镜像地址，或探测（`HEAD`，必要时回退 `Range: bytes=0-0`）发现任一资产在镜像上缺失/不可达时，告警并记录具体 HTTP 状态码或异常原因，仅写入 GitHub Release 单一源到 `manifest.json`，避免分发失效链接。
- **发布产物与不可变校验**：3 个平台运行库 ZIP（macOS `libonnxruntime.dylib` 固定写入 `0o755` 可执行权限位）+ 4 个跨平台模型包 ZIP（共 7 个 ZIP 及对应 `.sha256`）+ `manifest.json`。扩展已有 Release 时会先运行 `verify-release-compat` 校验线上已有资产的 `size` 与 SHA-256（远端缺 `digest` 时下载远端 ZIP 核验），并下载已有 `*.zip.sha256` 运行 `verify-sidecar` 核对校验文件内容，任一冲突即中止，绝不覆盖旧 ZIP 或保留失配校验文件。
- **清单不可变**：已有 `manifest.json` 与新生成的清单字节一致时复用；不一致时发布流程在上传缺失资产之前终止，不删除或覆盖现有清单。要发布不同的清单，需使用新的资源 Release，并同步更新客户端清单地址。

本地按锁文件复现构建（示例，不配置镜像则自动使用 GitHub 单一源）：

```sh
python -B -X utf8 scripts/package_ocr_onnx.py build-from-lock \
  --lockfile resources/ocr-onnx/ocr-onnx-lock.json \
  --output target/ocr-onnx-dist \
  --primary-base-url https://github.com/zardonc/lexique/releases/download/ocr-onnx-v1
```

## 当前验证状态与边界

- 已完成：上游版本/提交固定、全部运行库与模型文件字节体积及 SHA-256 登记、`ppocrv5_latin_dict.txt` 法语重音核验、MIT / Apache-2.0 完整许可文本归档，确定性 ZIP 打包（含 macOS 可执行权限位）、单源／HuggingFace 镜像探测诊断与回退、`manifest.json` 校验及复用 Release 兼容性检查，以及手动发布工作流（`ocr-assets.yml`）。HuggingFace 镜像仓库状态：**Pending**（未创建，默认仅使用 GitHub Release）。
- 应用内下载、断点续传和本地 ZIP 导入管理器（#269）及 `ort` 动态加载纯 Rust 推理引擎（#270）已实现；Windows/macOS 原生实机推理验收状态见 [#271 验证记录](../../docs/evidence/issue-271/README.md)。
