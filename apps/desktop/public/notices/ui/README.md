# UI 第三方通知

- `shadcn/ui`，MIT：[许可全文](shadcn-MIT.txt)。Button、Input、Tabs、Dialog、Slider 源码参考固定提交
  `c1ead5c92572ce6e95dc7bb3221feaf2b3aa59a7` 的
  [new-york-v4/ui](https://github.com/shadcn-ui/ui/tree/c1ead5c92572ce6e95dc7bb3221feaf2b3aa59a7/apps/v4/registry/new-york-v4/ui)。
  本项目调整导入、三主题样式与 40px 热区，只保留当前使用的变体。
- `@radix-ui/react-tabs` 1.2.1、`@radix-ui/react-dialog` 1.3.1、`@radix-ui/react-slider` 1.6.1
  及其 Radix 运行依赖，MIT：[许可全文](radix-MIT.txt)。
  原语提供设置分组键盘导航、弹窗焦点约束与 WPM 滑块键盘／指针操作。
- `class-variance-authority` 0.7.1，Apache-2.0：[许可全文](class-variance-authority-Apache-2.0.txt)。
- `clsx` 2.1.1，MIT：[许可全文](clsx-MIT.txt)。
- `tailwind-merge` 2.6.2，MIT：[许可全文](tailwind-merge-MIT.txt)。
- Noto Serif 与 JetBrains Mono 的 Fontsource 5.3.0 拉丁字体，SIL OFL 1.1：
  [Noto Serif 许可](noto-serif-OFL.txt)、[JetBrains Mono 许可](jetbrains-mono-OFL.txt)。
- Ma Shan Zheng，Copyright 2018 The Ma Shan Zheng Project Authors，SIL OFL 1.1：
  [许可全文](ma-shan-zheng-OFL.txt)。用于水墨主题的中文及数字。
- Quintessential，Copyright 2012 by Brian J. Bonislawsky DBA Astigmatic (AOETI)，SIL OFL 1.1：
  [许可全文](quintessential-OFL.txt)。用于水墨主题的英语／法语及 Latin Extended 字符。

Tailwind CSS 3.4.19、PostCSS 8.5.34、Autoprefixer 10.7.1 仅在构建期运行，均为 MIT；
版本及完整依赖固定于 `pnpm-lock.yaml`。运行时不加载第三方 CDN。
水墨背景为用户于 2026-12-04 提供并授权使用的 `Misty Song Dynasty Landscape with Fisherman.png`；
保留原构图并压缩为本地 WebP，不标记为项目原创或重新授予 MIT 许可。
项目代码修改沿用项目 MIT；第三方源码与字体保留各自许可。

Dialog 的非 Radix 运行依赖：

| 依赖 | 固定版本 | 随包许可 |
| --- | --- | --- |
| aria-hidden | 1.2.6 | [MIT](aria-hidden-MIT.txt) |
| react-remove-scroll | 2.7.2 | [MIT](react-remove-scroll-MIT.txt) |
| react-remove-scroll-bar | 2.3.8 | [MIT](react-remove-scroll-bar-MIT.txt) |
| react-style-singleton | 2.2.3 | [MIT](react-style-singleton-MIT.txt) |
| get-nonce | 1.0.1 | [MIT](get-nonce-MIT.txt) |
| use-callback-ref | 1.3.3 | [MIT](use-callback-ref-MIT.txt) |
| use-sidecar | 1.1.3 | [MIT](use-sidecar-MIT.txt) |
| detect-node-es | 1.1.0 | [MIT](detect-node-es-MIT.txt) |
| tslib | 2.9.1 | [0BSD](tslib-0BSD.txt)、[版权通知](tslib-Copyright.txt) |

除 react-remove-scroll-bar 外，上表许可与版权通知直接取自固定版本 npm 包。
react-remove-scroll-bar 2.3.8 的 npm 包声明 MIT，但未附许可文件；随包全文取自
[作者仓库固定提交](https://github.com/theKashey/react-remove-scroll-bar/blob/8ca9ba5ea52de03308fe8ced94f7b159a44d28ff/LICENSE)。
该提交的 package.json 为 2.3.7；2.3.8 元数据中的 gitHead 在作者仓库无法解析，
因此此通知不声称已验证 2.3.8 的完整源码归档。此来源限制保留为正式分发准入项。
