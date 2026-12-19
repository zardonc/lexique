# Changelog

All notable changes to Lexique are documented in this file.

## [v0.1.0] - 2026-12-19

First formal release of Lexique for Windows 11 x64 and macOS arm64 / x64.

- Add a unified multi-engine OCR pipeline (`OcrManager`) with resident Tesseract.js Web Worker (`fra + eng`, Windows default), pure-Rust Apple Vision (`objc2-vision`, macOS default), optional local ONNX PP-OCR (`ort` dynamic loading for RapidOCR mobile and PaddleOCR server packs in `latin` and `ch`), Tencent Cloud OCR (TC3-HMAC-SHA256 v3), and AI Vision OCR presets (plain text, Markdown, LaTeX, GFM tables) with SSE streaming.
- Add shared multi-profile LLM provider management under Settings → AI & Services, migrating existing OpenAI-compatible translation settings while keeping AI profiles and OCR preferences local across backups and sync.
- Defer deletion of loaded ONNX runtimes and preserve OCR previews while editing; hide unimplemented Topics and Practice sidebar entries.
- Add reproducible `ocr-onnx-v1` asset packaging and manual release workflow hosted on GitHub Releases (optional HuggingFace mirror remains pending).
- Embed the default Google Desktop OAuth client inside the native release binaries so users can sign in directly for Google Drive sync; AI service endpoints, models, and API keys remain blank for user configuration.

Windows 11 x64 portable ZIPs and unsigned macOS arm64 / x64 DMGs are provided in Lite and Full variants. Existing `speech-assets-v1` packs remain compatible, and optional ONNX OCR assets are distributed separately via `ocr-onnx-v1`.

Online translation and cloud/AI OCR remain disabled by default. macOS device testing, clean-machine acceptance, signing, and notarization remain pending.

## [v0.1.0-beta.4] - 2026-12-14 (Pre-release)

- Add Microsoft and Google translation without API credentials, with independent connection tests, system proxy support, and incremental results for long text.
- Add five translation provider shortcuts with immediate preference saving, request cancellation when switching, and setup guidance for DeepL and OpenAI-compatible services.
- Preserve paragraph breaks and Chinese sentence boundaries; improve service recovery hints and keep translation preferences local across backup restoration and synchronization.
- Reuse existing draft release assets when recovering an interrupted release build.

This pre-release initially provides Windows 11 x64 portable ZIPs and unsigned macOS x64 DMGs in Lite and Full variants. macOS arm64 packages are added after successful builds. Existing `speech-assets-v1` packs remain compatible.

Online translation is disabled by default. Microsoft and Google use public services on a best-effort basis; failures remain visible without automatic provider switching. Google Drive still requires the same Google Desktop OAuth client on each device.

Windows native translation, live-network and backup restoration checks are recorded for the feature source. macOS device testing, clean-machine acceptance, signing and notarization remain pending.

## [v0.1.0-beta.3] - 2026-12-12 (Pre-release)

- Add exact-first approximate dictionary and conjugation lookup, with case, accent and French apostrophe normalization, a visible match hint, and candidate switching.
- Add up to 10 persistent recent dictionary lookups in the lookup sidebar; restore query navigation when switching dictionary tabs.
- Preserve canonical headwords when saving vocabulary and keep local lookup history across restarts, backup restores and synchronization checkpoint replacement. Recent history stays local and is excluded from learning backups and cloud synchronization.
- Fix release artifact collection for macOS packages.

Windows 11 x64 portable ZIPs and unsigned macOS arm64 / x64 DMGs are available in Lite and Full variants. Existing `speech-assets-v1` packs remain compatible.

Google Drive requires a Google Desktop OAuth Client ID and Client Secret in Settings → Sync → Advanced settings; use the same client on all devices.

Windows x64 native lookup, recent-history persistence and backup restoration checks passed on the feature source. macOS device testing, clean-machine acceptance, signing and notarization remain pending.

## [v0.1.0-beta.2] - 2026-12-12 (Pre-release)

- Add Google Drive synchronization for vocabulary, grammar notes, categories, flashcards and review progress across desktop devices, with manual and scheduled synchronization.
- Add conflict resolution, new-device recovery from checkpoints, and synchronization status in Settings and the sidebar.
- Preserve review quotas, undo history and record identities during synchronization; improve credential recovery and visible failure diagnostics.
- Refine conjugation controls and the Google Drive sign-in interface across the three themes.

Windows 11 x64 portable ZIPs and unsigned macOS arm64 / x64 DMGs are available in Lite and Full variants. Existing `speech-assets-v1` packs remain compatible.

Google Drive requires a Google Desktop OAuth Client ID and Client Secret in Settings → Sync → Advanced settings; these builds do not include a default OAuth client. Use the same client on all devices.

Windows multi-device acceptance is recorded for the December 11 test package. macOS device testing, clean-machine acceptance, signing and notarization remain pending. OneDrive, browser review, Topics and Practice remain planned.

## [v0.1.0-beta.1] - 2026-12-06 (Pre-release)

First public pre-release of Lexique for Windows 11 x64 and macOS arm64 / x64, an offline-first French dictionary, verb conjugation, note-taking, and FSRS spaced-repetition desktop application built with Tauri 2, React, TypeScript, Rust, and SQLite.

### Highlights & Implemented Features

- **Offline Multi-Source French Dictionary**:
  - Bundled reviewed **Lexique FR–EN–ZH** core dictionary (`4,062` POS groups), **FreeDict French–Chinese**, and supplemental **FreeDict French–English** MDX.
  - Custom **MDX** dictionary import (up to 15 user dictionaries, persistent tab order, on-demand sandboxed HTML rendering) and optional local **FLELex CEFR** level overlay import.
  - Explicit verb lemma suggestions from conjugated forms and one-click round-trip navigation between dictionary entries and conjugation tables.
- **Full Offline Verb Conjugation**:
  - Lookup any inflected simple, compound, or pronominal verb form across 23 mood/tense blocks with accent- and apostrophe-tolerant matching.
  - French mood filtering, three stem/ending highlighting modes, persistent custom block ordering, English verb glosses (partial coverage), and per-expression offline audio playback.
- **Vocabulary & Grammar Notes**:
  - Unified notebook with separate **Vocabulary** and **Grammar** tabs, shared multi-label categories, explicit save/unsaved-leave protection, search, and sorting.
  - Lexique 3.83 subtitle word-frequency labels (`High` / `Medium` / `Low` / `Unknown`) and sentence excerpt provenance from dictionary entries.
  - Batch import and export in **CSV**, **Markdown**, and **ZIP** formats.
- **FSRS Spaced-Repetition Flashcards**:
  - Powered by `fsrs-rs` 6.6.2 (deterministic native & WASM scheduling) with independent progress for **Recognition**, **Listening**, and **Grammar Q&A** cards.
  - Configurable retention (70%–99%), daily new/review quotas, single-level undo across restarts, pause/resume, and bounded audio pre-generation/retention management.
- **Offline Speech Synthesis (Supertonic 3 CPU)**:
  - French female and male voices with shared 80–240 WPM playback speed, audition preview, and 48 kbit/s Ogg Opus caching for words, examples, and verb expressions.
  - Available in **Full** builds out of the box, or installable into **Lite** builds via **Settings → Speech** (one-click download from `speech-assets-v1` or local `.zip` import).
- **Translation, Global Selection & Offline Screen OCR**:
  - Global text selection shortcut and multi-monitor screen-region **offline French OCR** (Tesseract WASM) feeding directly into an editable text panel for explicit dictionary lookup.
  - Selection and screenshot shortcuts are recorded by pressing a key combination in Settings, with explicit saving and visible registration conflicts.
  - Windows selection capture uses UI Automation and falls back to native Ctrl+C for applications without a selection interface, including Notepad++ and PromptOptimizer.
  - Windows selection captures webpage text when a child control keeps focus, and reads selections inside Lexique before updating the input panel.
  - Optional online translation via **DeepL** and **OpenAI-compatible** APIs (BYO credentials stored in native OS credential storage) with bilingual speech playback.
- **Interface, Themes & Backup**:
  - Trilingual UI (**English**, **简体中文**, **Français**) and three paper-inspired themes (**Neo-Ink**, **E-Ink**, **Grayscale E-Ink**) with zero runtime external CDN dependencies.
  - Manual `.lexique-backup` full backup, preview, controlled restore, and standalone startup recovery.

### Packages in This Pre-release

- **Windows 11 (`x64`, portable `.zip`)**:
  - `Lexique-0.1.0-beta.1-windows-x64-lite.zip` — core app without bundled offline TTS model.
  - `Lexique-0.1.0-beta.1-windows-x64-full.zip` — core app with bundled offline TTS model.
  - `Lexique-speech-windows-x64-v1.zip` — standalone offline speech pack (hosted under tag `speech-assets-v1`).
- **macOS (`arm64` Apple Silicon & `x64` Intel, unsigned `.dmg`)**:
  - `Lexique-0.1.0-beta.1-macos-arm64-lite.dmg` / `Lexique-0.1.0-beta.1-macos-arm64-full.dmg` + `Lexique-speech-macos-arm64-v1.zip`
  - `Lexique-0.1.0-beta.1-macos-x64-lite.dmg` / `Lexique-0.1.0-beta.1-macos-x64-full.dmg` + `Lexique-speech-macos-x64-v1.zip`

### Known Limitations & Testing Notes

- **Pre-release & Unsigned Binaries**: Windows executables and macOS `.dmg` bundles are currently unsigned and unnotarized. Windows SmartScreen or macOS Gatekeeper may display a warning on first launch (on macOS, open via Right-Click → Open or System Settings → Privacy & Security).
- **macOS Verification Status**: macOS `arm64` and `x64` native CI builds, Full resource inventories and offline French CPU synthesis smoke tests pass. GUI playback, selection/OCR permissions, clean-machine installation and physical Mac acceptance remain pending.
- **Unimplemented Roadmap Modules**: **Topics** (`主题词汇`) and **Practice** (`练习`) remain visible as disabled entries in the sidebar and are not yet implemented. **Cloud Sync** (Google Drive / OneDrive), **MDD embedded media**, and the **Web/Browser review app** are planned for later releases.
- **Windows WebView2 Requirement**: Windows 11 portable builds use the system Microsoft Edge WebView2 runtime and do not bundle or auto-download it.

The matching Windows and macOS speech resources are published under `speech-assets-v1`. Windows application download and local ZIP import are verified; macOS GUI import and playback remain pending device acceptance. Publication uses a manual-only workflow with explicit human acceptance, preserves existing archives and extends the platform manifest.
