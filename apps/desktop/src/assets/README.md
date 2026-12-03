# 离线 UI 资产

Batch 1（2026-12-02）随前端构建内置以下文件，运行时不访问字体或图片 CDN。

| 资产 | 固定来源与许可 | 随包文件与大小 |
| --- | --- | --- |
| Noto Serif Latin | [Fontsource 5.3.0](https://www.npmjs.com/package/@fontsource/noto-serif/v/5.3.0)，上游 [Noto Serif](https://github.com/notofonts/latin-greek-cyrillic)，SIL OFL 1.1 | 400／600 正体 WOFF2，14,400 + 15,312 字节 |
| JetBrains Mono Latin | [Fontsource 5.3.0](https://www.npmjs.com/package/@fontsource/jetbrains-mono/v/5.3.0)，上游 [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono)，SIL OFL 1.1 | 400／600 正体 WOFF2，21,168 + 21,860 字节 |
| 水墨山水 | 用户提供 [PNG 原图](ink-landscape-source.png)，并声明无版权限制（2026-12-02） | [WebP](ink-landscape.webp)，1536×1024，171,050 字节 |

字体共 72,740 字节，低于 300 KB 预算；WebP 低于 180 KB。字体文件直接取自固定版本
Fontsource 的 `files/*-latin-{400,600}-normal.woff2`，未二次修改或改名。
Noto Serif 用于法语词头与标题；JetBrains Mono 用于音标及等宽数字，拉丁子集缺少的
IPA／汉字由本机字体回退，不随包增加大型中文字体。

山水原图为用户附件 `Misty Song Dynasty Mountain Landscape.png`，采用宋代山水画风格：
雾中山峦、书法性笔触、干笔飞白、墨色渐变、宣纸纹理与大面积留白。保留原始构图、
题字与 1536×1024 尺寸，仅以 Pillow 的 WebP 编码（quality 81、method 6）压缩。
原始 PNG 的 SHA-256 为 `129ee826aa993169ce23b917fab88ce03ac351bcc985cef81c26a07adca9b591`。
来源权限记录依据用户声明，不将这张图标记为项目原创或重新授予 MIT 许可。
原始 PNG 与旧 [SVG 草稿](ink-landscape.svg)仅供来源与制作记录，不参与运行时加载；运行时仅使用静态 WebP。
暖纸色阅读遮罩与页面表面由主题 CSS 提供。

原始许可与组件通知随 `public/` 一起复制到构建目录，见
[Noto Serif OFL](../../public/notices/ui/noto-serif-OFL.txt)、
[JetBrains Mono OFL](../../public/notices/ui/jetbrains-mono-OFL.txt)及
[UI 第三方通知](../../public/notices/ui/README.md)。
