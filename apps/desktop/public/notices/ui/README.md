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

Tailwind CSS 3.4.19、PostCSS 8.5.34、Autoprefixer 10.7.1 仅在构建期运行，均为 MIT；
版本及完整依赖固定于 `pnpm-lock.yaml`。运行时不加载第三方 CDN。
水墨背景为用户提供的 `Misty Song Dynasty Mountain Landscape.png`，用户于 2026-12-02
声明无版权限制；保留原构图并压缩为本地 WebP，不标记为项目原创或重新授予 MIT 许可。
项目代码修改沿用项目 MIT；第三方源码与字体保留各自许可。
