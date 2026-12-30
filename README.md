# Lexique

**English** · [简体中文](README.zh-CN.md) · [Français](README.fr.md)

A French dictionary, conjugation reference, notebook and spaced repetition companion for your desktop. No account required. Your learning data stays on your computer.

An independent Web notebook build supports manual vocabulary, examples, categories and durable dual-card identities in browser storage. Build it with `pnpm web:build`; see [Web development and scope](docs/development.md#独立-web-学习端280).

![Dictionary in the Neo-Ink theme](docs/screenshots/dictionary-neo-ink.png)

## Learn from what you read

- **Offline dictionaries.** French–English–Chinese core senses, supplementary FreeDict dictionaries and your own MDX files. The first core content batch includes sourced examples and CEFR grades; your imported CEFR resource takes priority. Lexique 3.83 frequency helps you choose what to learn.
- **Verb conjugations.** Look up recorded inflected forms across 23 mood and tense sections, including ordinary and pronominal expressions. Highlight matches, choose coloring and save your preferred order.
- **Notes and spaced repetition.** Vocabulary, examples and grammar notes with shared categories and CSV, Markdown and ZIP exchange. FSRS 6 schedules meaning, listening and grammar cards, with rating undo.
- **Reading and translation.** Capture selected text, recognize screen regions with offline French OCR, and edit the original text. Configure your own DeepL or OpenAI compatible translation service.
- **Offline voices.** Supertonic 3 runs on the CPU with French female and male voices. Words, examples and conjugations share approximate 80–240 WPM playback preferences.
- **A quieter workspace.** English, Chinese and French interfaces, switchable paper themes, explicit save protection, and local backup and restore.

### Feature tour (Neo-Ink theme)

**Conjugation reference** — 23 mood and tense sections with match highlighting, coloring modes and custom block order:

![Conjugation reference](docs/screenshots/conjugation.png)

**Vocabulary and grammar notes** — dual-pane editor with categories, frequency badges and CSV/Markdown/ZIP import and export:

![Vocabulary notebook](docs/screenshots/notebook.png)

**Spaced repetition** — distraction-free FSRS 6 review stage for recognition, listening and grammar cards:

![Spaced repetition](docs/screenshots/flashcards.png)

**Translation and offline OCR** — editable source text, screen-region French OCR and optional DeepL or OpenAI-compatible translation:

![Translation and OCR](docs/screenshots/translation-ocr.png)

## Switchable paper themes

Lexique supports switching between three built-in paper themes at any time under **Settings → Interface**, alongside **English**, **简体中文** and **Français** interface languages:

| Theme | Look and behavior |
| --- | --- |
| **Neo-Ink** (default) | Warm rice-paper tones, subtle Song-style ink landscape backdrop and calligraphic heading accents. |
| **E-Ink** | High-contrast monochrome paper surface with crisp borders, zero shadows and minimal transitions. |
| **Grayscale E-Ink** | Layered warm-gray surfaces with restrained slate, moss and terracotta functional accents. |

### E-Ink

Dictionary lookup and vocabulary notes in the high-contrast **E-Ink** theme:

![Dictionary in the E-Ink theme](docs/screenshots/themes-eink.png)

![Vocabulary notebook in the E-Ink theme](docs/screenshots/themes-eink-notebook.png)

### Grayscale E-Ink

Dictionary lookup and **Settings → Interface** (language and theme switcher) in the **Grayscale E-Ink** theme:

![Dictionary in the Grayscale E-Ink theme](docs/screenshots/themes-gray-eink.png)

![Interface language and theme settings in the Grayscale E-Ink theme](docs/screenshots/themes-gray-eink-settings.png)

## Download and install

Download Lite or Full for Windows 11 x64 and macOS from [Lexique v0.1.0](https://github.com/zardonc/lexique/releases/tag/v0.1.0). Separate speech resources for each platform are available in [speech-assets-v1](https://github.com/zardonc/lexique/releases/tag/speech-assets-v1), and optional ONNX OCR assets are published in [ocr-onnx-v1](https://github.com/zardonc/lexique/releases/tag/ocr-onnx-v1).

| Platform | Lite | Full | Separate speech resources |
| --- | --- | --- | --- |
| Windows 11 x64 | Portable ZIP | Portable ZIP with offline speech | Windows x64 speech ZIP |
| macOS Apple Silicon arm64 | Unsigned DMG | Unsigned DMG with offline speech | macOS arm64 speech ZIP |
| macOS Intel x64 | Unsigned DMG | Unsigned DMG with offline speech | macOS x64 speech ZIP |

Lite and Full include the same dictionaries, conjugations, frequency and French OCR. Lite omits only the offline speech pack. Every download has a `.sha256` sidecar.

- **Windows:** extract the whole ZIP into a writable folder and open `Lexique.exe`. WebView2 is required. Keep `Lexique-data/` beside the executable when updating or moving the app, and close the app first.
- **macOS:** mount the DMG and drag Lexique to Applications. If macOS blocks the unsigned app, try opening it, then use System Settings → Privacy & Security → Open Anyway. Native CI builds and CPU speech synthesis are checked; GUI and device acceptance remain pending.
- **Adding offline speech to Lite:** open **Settings → Speech** to download the matching platform ZIP or import it locally. Both application paths are verified on Windows; macOS GUI installation still needs device testing. Lexique checks the complete archive before extracting into your user resource directory. The immutable `speech-assets-v1` resources can be reused across app updates; Full already includes offline speech.
- **Google Drive sync:** configure a Google Desktop OAuth Client ID and Client Secret in **Settings → Sync → Advanced settings**, then sign in. These builds require a custom client; use the same client on all devices.

## Current limits

Topics and Practice are marked `pending`; their sidebar entries are temporarily hidden while the underlying indices and copy remain preserved. OneDrive and browser review remain planned. Custom MDD media, full CEFR coverage and missing English conjugation meanings have separate coverage limits. macOS device testing, clean-machine acceptance, signing and notarization remain open. See [verification](docs/verification.md).

## Technology and open source

Tauri 2, React and TypeScript, Rust and SQLite. The FSRS core also compiles to WASM. Tesseract OCR and Supertonic 3 speech run locally. The browser development preview does not persist learning data.

Application code is [MIT licensed](LICENSE). Third-party dictionaries, fonts, models and runtimes retain their own included licenses; Supertonic models include OpenRAIL-M use restrictions. See [resource admission](docs/development-readiness.md).

If Lexique helps you learn French, give the project a **Star**. Report problems or suggest improvements in [Issues](https://github.com/zardonc/lexique/issues). Build and test instructions live in [Development](docs/development.md).
