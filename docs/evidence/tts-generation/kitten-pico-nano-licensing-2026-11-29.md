# KittenTTS 2 Pico/Nano: commercial redistribution and runtime licensing

Evidence date: 2026-11-29. Scope: a commercial MIT Lexique distribution, offline French/English CPU synthesis on Windows/macOS, x64/ARM64. This is a licensing and source-path review, not product admission or a platform execution result.

## Decision

**Pico and Nano permit commercial use and bundled redistribution.** Both official model cards explicitly say: “Apache-2.0 (the models, voice packs and the bundled G2P files).” KittenML's package source also carries Apache-2.0. Neither model card imposes a noncommercial restriction. The runtime needs its own compliance materials: the current French frontend imports GPL phonemizer and dynamically loads GPL eSpeak-NG; the English frontend uses permissive components plus LGPL num2words, and its BART G2P still requires Torch/Transformers despite ONNX acoustic inference.

Commercial permission is not the same as permission to distribute the entire runtime solely under MIT. Lexique's original source may retain MIT notices; third-party assets retain their licenses. If linked/imported components constitute one combined GPL work, the conveyed combined work must satisfy GPLv3. MIT and Apache-2.0 are compatible with GPLv3, so this is an obligation to distribute appropriately, not a blanket prohibition on commercial bundling. [S1–S5, S13]

Recommended direction: package one selected Pico or Nano CPU model family with French/English assets, a minimal ONNX runtime, and a clearly documented GPL-compliant French helper. Keep the English G2P dependencies explicit. Do not ship the evaluation virtualenv as the production runtime. The precise helper/application boundary and corresponding-source delivery remain release gates.

## Fixed upstream evidence

| Artifact | Revision/version examined | Evidence and result |
| --- | --- | --- |
| Pico model repository | `a5632deac7d92f6178db814d933eba746a97f2dc` | Official card explicitly covers models, voice packs and bundled G2P under Apache-2.0. [S1] |
| Nano model repository | `0843ae614780b04e4260c91b601e374c4b81250d` | Same explicit license scope. [S2] |
| KittenML source | `5802f6b956844919ecf210f4e55f4750a6ad7c6f` | Full Apache-2.0 LICENSE; current PyPI package `kittenml 0.9.8`. [S3] |
| Bundled English BART G2P | `g2p/g2p_bart_en_us/README.md` at the above model revisions | Apache-2.0 metadata; Kitten source identifies original `PeterReid/graphemes_to_phonemes_en_us`, whose card also declares Apache-2.0. [S4, S7] |
| Model repository license file | API file lists at those revisions | Neither list includes a standalone LICENSE or NOTICE. The explicit card grants are present; the release bundle must supply the Apache-2.0 text and preserve applicable upstream notices. [S1, S2, S5] |

Both repositories include `config.json`, `vocab.json`, per-language ONNX/safetensors weights, `voices_fr.npz`, `voices_en.npz`, `g2p/cmu_misaki_us.json`, and the BART config/generation config/safetensors. Preserve the card and source identity with the distribution. Apache section 4 requires a license copy, prominent notices on modified files, retention of relevant attribution/copyright/patent/trademark notices, and applicable NOTICE contents. It does not require publication of source for an unmodified model or authorize use of upstream trademarks. [S1–S5]

The historical registry was used to locate the candidate; the revisions and source paths above were fetched live. Dependency versions below are either current PyPI metadata or observed dist-info names in the parent's evaluation environment. They do not establish the final release dependency lock.

## Runtime paths that matter

### French

The verified path is:

`KittenTTS2Tiny.model → Frontend → LangG2P → phonemize_v1.get_g2p('fr') → vendored frontend.espeak.EspeakG2P('fr-fr') → phonemizer.backend.EspeakBackend → EspeakWrapper → eSpeak-NG shared library + espeak-ng-data`.

This is **library linkage within Python**, not invocation of an eSpeak command-line subprocess. Kitten's `espeak.py` imports `espeakng_loader` and `phonemizer`, calls `EspeakWrapper.set_library(...)`, and sets the data path. Phonemizer's wrapper uses ctypes; the loader also exposes a `ctypes.CDLL` loader. Kitten's French path uses the vendored wrapper; the source comment comparing it with Misaki does not mean the French path must import all of Misaki. [S6, S8, S9]

| Component | License | Commercial bundled consequence |
| --- | --- | --- |
| Kitten source/frontend | Apache-2.0 | Retain Apache license and notices; modifications need notices. Combined GPL distribution, if applicable, must satisfy GPLv3. |
| phonemizer `3.6.0` | GPL-3.0-or-later: license text and wrapper source header | Commercial use allowed. Conveying a combined Python application that imports this GPL library requires GPL compliance for the covered combined work, including corresponding source. [S8] |
| espeakng-loader `0.2.4` wrapper | MIT source LICENSE | MIT covers the loader code, not the bundled native library/data. The observed dist-info contains no LICENSE file; explicitly include the upstream loader license. [S9] |
| eSpeak-NG | GPL-3.0-or-later; Windows getopt compatibility code has BSD-2-Clause notice | Preserve GPL and component notices, provide corresponding native/data build sources and modifications under the applicable terms. [S10] |

Loader's current build workflow names eSpeak-NG `1.52.0`, and its source tree contains an eSpeak submodule at `4870adfa25b1a32b4361592f1be8a40337c58d6c`. Those are useful provenance leads, **not proof that every installed 0.2.4 platform wheel was built from that exact tree**. Resolve each shipped wheel's native/data provenance and matching build inputs before release. The README advertises all four target OS/architecture combinations; that is not Lexique execution evidence. [S9]

### English

The top-level tiny frontend routes `en` to its vendored `EnglishG2P`, using:

`tts_norm → misaki.en.G2P(trf=False, british=False, fallback=Kitten Fallback) → Misaki lexicon → converted CMUdict → bundled BART G2P`.

Kitten's Fallback constructor imports `torch` and `transformers.BartForConditionalGeneration`, loads the local BART safetensors, and uses Torch for inference. Misaki's current `en.py` also imports Torch/Transformers. Therefore **English is not an ONNX-only dependency closure** merely because the speech model is ONNX. CMUdict alone does not preserve the complete upstream fallback behavior for out-of-vocabulary words. [S6, S7, S11]

Misaki loads `en_core_web_sm` when `trf=False`; if absent, it calls `spacy.cli.download`. Install the matching model package in advance and verify offline first use. Kitten fetches model G2P directories via Hugging Face when using a remote repository; use complete local assets in the release. English source defines `block_espeak()` and `assert_no_espeak()` helpers, but definition alone is not proof they execute in the production call path. The inspected English constructor does not call `block_espeak()`. Validate the actual imports for the chosen package; do not infer that a bilingual worker automatically has a strict no-eSpeak property. [S6, S7, S11]

| Component | License/evidence | Distribution requirement |
| --- | --- | --- |
| Misaki `0.9.4` | Apache-2.0 source license | Preserve code/data notices. Its optional English extra declares phonemizer-fork/espeakng-loader, but Kitten's custom English fallback avoids using that eSpeak fallback; installation extras and executed imports are different scopes. [S11] |
| spaCy `3.8.18` | MIT | Include license and transitive notices. [S12] |
| `en_core_web_sm 3.8.0` | Official model metadata: MIT | Preserve model notices, including listed source acknowledgments. OntoNotes is listed as commercial data licensed by Explosion; this does not change the released model's MIT declaration or grant rights to redistribute raw OntoNotes. WordNet attribution remains relevant. [S12] |
| Converted CMUdict | Model card says Apache-2.0 for bundled G2P; original CMUdict grants permissive redistribution with copyright/conditions/disclaimer | Keep CMU's original notice alongside Kitten's card rather than treating conversion as removal of original notice obligations. Exact CMU snapshot/conversion provenance remains a gate. [S2, S7, S14] |
| BART G2P weights + Transformers | Apache-2.0 model declaration and Transformers license | Keep both model and library licenses/notices; pin actual versions. [S4, S15] |
| Torch | Permissive primary project license, with many bundled third-party licenses | Current PyPI `torch 2.15.0` metadata has a multi-license expression. Audit the exact binary's LICENSE/NOTICE payload instead of labeling the whole wheel simply BSD. [S15] |
| num2words `0.5.14` | LGPL, installed COPYING is LGPL 2.1 | Preserve license/source access and allow modification/replacement; verify source headers and exact release's later-version option. It is imported by Kitten's `tts_norm` and Misaki. LGPL is not a noncommercial restriction. [S16] |

`kitten-text-processing 0.1.0` is separately declared by kittenml. Its source metadata is `Apache-2.0 AND MIT`, has no runtime dependencies, and includes NeMo/Sacremoses provenance notices. Do not assume it replaces tiny `tts_norm.py`: the inspected tiny English path still imports num2words. Determine whether the selected tiny entry point actually needs the standalone normalizer before including it. [S3, S6, S17]

### Acoustic inference and audio output

| Component | License | Packaging conclusion |
| --- | --- | --- |
| ONNX Runtime `1.32.0` | Installed official package `onnxruntime/LICENSE`: MIT; `ThirdPartyNotices.txt` present | Commercial bundling permitted. Ship the full matching third-party notices. Int4 tiny graphs need ORT >=1.20 per Kitten's source/model cards. The GitHub/docs license URLs were not retrievable in this run; the actual installed license was read directly, and PyPI independently identifies MIT. [S1–S3, S18] |
| NumPy and Python | NumPy BSD-3-Clause; Python PSF license with bundled notices | Include the exact runtime's licenses/transitive materials. Local-only model resolution still uses Hugging Face Python imports in the current implementation; removing that dependency needs a verified alternative entry point. [S6, S19] |
| soundfile `0.14.0` | BSD-3-Clause Python wrapper | `generate_to_file` imports it; array-returning `generate` does not need it for file output. Commercial redistribution allowed with notices. [S6, S20] |
| libsndfile | LGPL-2.1-or-later, confirmed by source header | Distinct from soundfile's BSD license. Provide notices and corresponding library source/modifications; preserve the LGPL mechanism permitting user replacement/relinking and debugging of modifications. Shared-library distribution is the practical route. Static embedding requires appropriate relinkable materials. Audit enabled codecs separately. [S20, S21] |

For basic 24 kHz PCM WAV output, an existing audio writer or Python's standard-library `wave` can avoid shipping soundfile/libsndfile. This is a possible packaging change, not a tested replacement in this report. It does not remove French GPL or English G2P dependencies. [S6]

## MIT, GPL and process boundaries

GPL allows sale and commercial redistribution. GPLv3 sections 5/6 require recipients' freedoms and corresponding source for covered combined works; section 5 also permits mere aggregation with independent works. Supplying only a URL to today's upstream repository is not a complete plan for the exact binary's corresponding source and build modifications. Prefer an accompanying source archive or equivalent compliant source download for each binary release, including build scripts and applicable installation information under section 6. [S13]

Importing GPL phonemizer and calling the GPL native library in one Python worker is materially different from placing unrelated executables in the same installer. Package that linked helper as a GPLv3-compliant combined program, retaining MIT/Apache notices for its compatible components. Lexique's original MIT source remains available under MIT; the combined distribution cannot erase GPL requirements.

A command-line helper exchanging ordinary text/phoneme output may support an independent-program/aggregate analysis. **A subprocess is not an automatic GPL exception**: the FSF FAQ distinguishes ordinary pipes/sockets from intimate communication exchanging complex internal structures, and notes that semantics matter as well as mechanism. Moving the same tightly coupled worker behind JSON IPC does not by itself settle the boundary. Document the actual interface and covered source; resolve whether the application is independent or part of the covered combination before claiming a solely MIT application distribution. Apache-2.0 is compatible with GPLv3, not GPLv2-only. [S13]

## Practical release package and remaining gates

1. Select one model size/quantization and pin both language assets at the verified revision. Bundle config, vocabulary, French/English voice packs, selected ONNX graphs, and complete English G2P assets; omit other languages and float32 speech weights when unused. Record model card, Apache text and applicable notices.
2. Build a minimal CPU dependency closure from the actual tiny path. French needs ONNX Runtime, NumPy, local resolution support, GPL phonemizer, MIT loader, GPL eSpeak library/data and the vendored Kitten frontend. English additionally needs Misaki, spaCy/model, num2words, Torch, Transformers and bundled CMU/BART assets. Do not promise the small ONNX weight size as the complete runtime size.
3. Treat the standard `pip install kittenml` dependency set as an evaluation environment. Its declared requirements include Torch/torchaudio, Transformers, scipy/librosa, diffusers, s3tokenizer, resemble-perth, hydra/omegaconf and more. Several serve other model families/features; ONNX CPU tiny speech does not inherently require all of them. An unexecuted dependency still carries distribution obligations if shipped. A trimmed dependency set must pass import and synthesis checks; this report does not certify a ready-made trimmed wheel. [S3]
4. Prepare exact corresponding source/build materials for GPL/LGPL components and any covered helper/application combination; preserve all Apache/MIT/BSD/PSF notices. Close the helper boundary determination and CMU-derived asset provenance. Verify loader wheel native/data inputs and libsndfile codec/build versions. Keep dynamic LGPL components replaceable under the applicable terms.
5. Verify each of Windows x64, Windows ARM64, macOS x64 and macOS ARM64: binary availability, CPU inference, required dylib/DLL loading, offline fresh first use, no spaCy/Hugging Face downloads, PCM output/playback and installation/signing compatibility. Source/platform advertisements are not these checks.
6. Complete Lexique admission independently: fixed French/English pronunciation samples and user listening, voice selection, 24 kHz handling versus existing assumptions, calibrated WPM, cache/model identity and failure propagation, complete compressed/installed/download footprint, and Full/Lite delivery/license materials. Existing product remains on Supertonic; this report changes no implementation or selection decision. See [development readiness](../../development-readiness.md).

## Sources

All online sources below were read directly unless explicitly identified as a local installed payload. Mutable dependency sources describe the reviewed upstream state; release packaging must preserve exact source revisions matching its binary artifacts.

- **S1:** [Pico pinned card](https://huggingface.co/KittenML/kitten-tts-2-pico/blob/a5632deac7d92f6178db814d933eba746a97f2dc/README.md), [official model metadata/file list](https://huggingface.co/api/models/KittenML/kitten-tts-2-pico).
- **S2:** [Nano pinned card](https://huggingface.co/KittenML/kitten-tts-2-nano/blob/0843ae614780b04e4260c91b601e374c4b81250d/README.md), [official model metadata/file list](https://huggingface.co/api/models/KittenML/kitten-tts-2-nano).
- **S3:** [Kitten source LICENSE](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/LICENSE), [PyPI 0.9.8 metadata/dependencies](https://pypi.org/pypi/kittenml/0.9.8/json).
- **S4:** [Bundled G2P card](https://huggingface.co/KittenML/kitten-tts-2-nano/blob/0843ae614780b04e4260c91b601e374c4b81250d/g2p/g2p_bart_en_us/README.md), [original PeterReid model card](https://huggingface.co/PeterReid/graphemes_to_phonemes_en_us/blob/main/README.md).
- **S5:** Apache-2.0 full text and sections 2–4, 6 in [Kitten's pinned LICENSE](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/LICENSE).
- **S6:** Pinned Kitten [model.py](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/model.py), [frontend routing](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/frontend/__init__.py), [phonemize_v1](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/frontend/phonemize_v1.py), [espeak wrapper](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/frontend/espeak.py), [tiny normalization](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/frontend/tts_norm.py), [lazy package imports](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/__init__.py).
- **S7:** [Pinned English frontend](https://github.com/KittenML/KittenTTS/blob/5802f6b956844919ecf210f4e55f4750a6ad7c6f/kittenml/kittentts2_tiny/frontend/english.py).
- **S8:** [phonemizer GPL text](https://github.com/bootphon/phonemizer/blob/master/LICENSE), [wrapper GPL header and ctypes implementation](https://github.com/bootphon/phonemizer/blob/master/phonemizer/backend/espeak/wrapper.py), [PyPI 3.6.0](https://pypi.org/pypi/phonemizer/3.6.0/json).
- **S9:** [loader MIT LICENSE](https://github.com/thewh1teagle/espeakng-loader/blob/main/LICENSE), [loader source](https://github.com/thewh1teagle/espeakng-loader/blob/main/src/espeakng_loader/__init__.py), [build workflow](https://github.com/thewh1teagle/espeakng-loader/blob/main/.github/workflows/build.yml), [source tree/submodule revision](https://api.github.com/repos/thewh1teagle/espeakng-loader/git/trees/main?recursive=1), [platform claims](https://github.com/thewh1teagle/espeakng-loader/blob/main/README.md), [PyPI 0.2.4](https://pypi.org/pypi/espeakng-loader/0.2.4/json).
- **S10:** [eSpeak-NG license explanation](https://github.com/espeak-ng/espeak-ng/blob/master/README.md#license-information), [COPYING](https://github.com/espeak-ng/espeak-ng/blob/master/COPYING).
- **S11:** [Misaki LICENSE](https://github.com/hexgrad/misaki/blob/main/LICENSE), [English G2P/spaCy loading](https://github.com/hexgrad/misaki/blob/main/misaki/en.py), [PyPI 0.9.4/extras](https://pypi.org/pypi/misaki/0.9.4/json).
- **S12:** [spaCy MIT LICENSE](https://github.com/explosion/spaCy/blob/master/LICENSE), [official en_core_web_sm 3.8.0 metadata](https://github.com/explosion/spacy-models/blob/master/meta/en_core_web_sm-3.8.0.json), [spaCy package metadata](https://pypi.org/pypi/spacy/3.8.18/json).
- **S13:** [GPLv3 text](https://github.com/bootphon/phonemizer/blob/master/LICENSE), [FSF FAQ: aggregation](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation), [plugins/linkage](https://www.gnu.org/licenses/gpl-faq.html#GPLPlugins), [Apache compatibility](https://www.gnu.org/licenses/gpl-faq.html#GPLIncompatibleLibs). FAQ is the FSF's interpretation, not a binding ruling on Lexique's actual interface.
- **S14:** [CMUdict original LICENSE](https://github.com/cmusphinx/cmudict/blob/master/LICENSE).
- **S15:** [Torch 2.15.0 official metadata/license expression](https://pypi.org/pypi/torch/2.15.0/json), [Transformers 5.24.1 official metadata](https://pypi.org/pypi/transformers/5.24.1/json), [Transformers full Apache license](https://github.com/huggingface/transformers/blob/main/LICENSE). Exact shipped binary notices remain required.
- **S16:** [num2words official metadata](https://pypi.org/pypi/num2words/0.5.14/json); LGPL 2.1 text also read from evaluation `Lib/site-packages/num2words-0.5.14.dist-info/COPYING`.
- **S17:** [normalizer license metadata/dependency list](https://github.com/KittenML/kitten-text-processing/blob/main/pyproject.toml), [NOTICE](https://github.com/KittenML/kitten-text-processing/blob/main/NOTICE), [PyPI 0.1.0](https://pypi.org/pypi/kitten-text-processing/0.1.0/json).
- **S18:** [ONNX Runtime 1.32.0 official metadata](https://pypi.org/pypi/onnxruntime/1.32.0/json); full MIT license and third-party notice presence verified at evaluation `Lib/site-packages/onnxruntime/LICENSE` and `ThirdPartyNotices.txt`.
- **S19:** [Python source license](https://github.com/python/cpython/blob/main/LICENSE), [NumPy source license](https://github.com/numpy/numpy/blob/main/LICENSE.txt). Complete license inventories must come from the selected production binaries; these entries are not a completed third-party audit.
- **S20:** [soundfile BSD LICENSE](https://github.com/bastibe/python-soundfile/blob/master/LICENSE), [soundfile/lib LGPL distinction and wheel documentation](https://github.com/bastibe/python-soundfile/blob/master/README.rst), [0.14.0 metadata](https://pypi.org/pypi/soundfile/0.14.0/json).
- **S21:** [libsndfile LGPL text](https://github.com/libsndfile/libsndfile/blob/master/COPYING), [source header allowing LGPL 2.1 or later](https://github.com/libsndfile/libsndfile/blob/master/src/sndfile.c), [build/codec dependencies](https://github.com/libsndfile/libsndfile/blob/master/README.md).

## Verification and limitations

Read repository scope, local environment guidance and resource licensing gates. Fetched official model metadata/cards and Kitten source; read component license/source paths and selected installed license payloads. Document-only work: no inference, package installation, application edits, or platform tests. The parent owns execution and full evaluation-environment inspection. Current dependency metadata is not an exhaustive SBOM or proof of native binary build provenance. Licensing obligations are stated above; unresolved combined-work scope, provenance, packaging and platform gates prevent a blanket release-ready claim.
