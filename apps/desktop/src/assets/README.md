# 离线 UI 资产

Batch 1（2026-12-02）随前端构建内置以下文件，运行时不访问字体或图片 CDN。

| 资产 | 固定来源与许可 | 随包文件与大小 |
| --- | --- | --- |
| Noto Serif Latin | [Fontsource 5.3.0](https://www.npmjs.com/package/@fontsource/noto-serif/v/5.3.0)，上游 [Noto Serif](https://github.com/notofonts/latin-greek-cyrillic)，SIL OFL 1.1 | 400／600 正体 WOFF2，14,400 + 15,312 字节 |
| JetBrains Mono Latin | [Fontsource 5.3.0](https://www.npmjs.com/package/@fontsource/jetbrains-mono/v/5.3.0)，上游 [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono)，SIL OFL 1.1 | 400／600 正体 WOFF2，21,168 + 21,860 字节 |
| Ma Shan Zheng | Google Fonts 固定提交 [`406197b91ff39a93061c2c2eeaee67ddf2ae1f0d`](https://github.com/google/fonts/tree/406197b91ff39a93061c2c2eeaee67ddf2ae1f0d/ofl/mashanzheng)，SIL OFL 1.1 | [400 正体 WOFF2](fonts/ma-shan-zheng-full.woff2)，3,250,336 字节，7,015 个字符映射 |
| Quintessential | Google Fonts 固定提交 [`301cce950230d811c62b13028a54fe6fe51f58f0`](https://github.com/google/fonts/tree/301cce950230d811c62b13028a54fe6fe51f58f0/ofl/quintessential)，SIL OFL 1.1 | [400 正体 TTF](fonts/quintessential-latin-ext.ttf)，73,892 字节，368 个字符映射 |
| 水墨山水 | 用户提供 [PNG 原图](ink-landscape-source.png)，并声明无版权限制（2026-12-02） | [WebP](ink-landscape.webp)，1536×1024，171,050 字节 |

运行时字体共 3,396,968 字节；完整中文毛笔字形使用 3.4 MB 字体预算，WebP 低于 180 KB。拉丁字体直接取自固定版本
Fontsource 的 `files/*-latin-{400,600}-normal.woff2`，未二次修改或改名。
电子墨水主题用 Noto Serif 显示法语词头与标题，JetBrains Mono 显示音标及等宽数字。
拉丁子集缺少的 IPA／汉字由本机字体回退。

水墨主题仅在应用／页面标题、导航菜单等点缀处使用手写字体：中文与数字使用 Ma Shan Zheng，英语／法语使用 Quintessential。
词典释义、词头、变位词形、翻译正文、输入和操作按钮继续使用原有易读字体，音标保留等宽字体。
CSS `unicode-range` 将中文和数字交给 Ma Shan Zheng，Latin Extended 及法语重音字符由
Quintessential 显示；IPA 保留等宽及系统字形回退。Ma Shan Zheng 从固定源码 TTF 用 FontTools
转换为 WOFF2，完整保留字符映射；Quintessential 保留原始 TTF 和保留字体名称。
已核对 `ÀÂÆÇÉÈÊËÎÏÔŒÙÛÜŸàâæçéèêëîïôœùûüÿ`、
中文界面和 `0123456789` 的字形存在。两种电子墨水主题保持原字体。

山水原图为用户附件 `Misty Song Dynasty Mountain Landscape.png`，采用宋代山水画风格：
雾中山峦、书法性笔触、干笔飞白、墨色渐变、宣纸纹理与大面积留白。保留原始构图、
题字与 1536×1024 尺寸，仅以 Pillow 的 WebP 编码（quality 81、method 6）压缩。
原始 PNG 的 SHA-256 为 `129ee826aa993169ce23b917fab88ce03ac351bcc985cef81c26a07adca9b591`。
来源权限记录依据用户声明，不将这张图标记为项目原创或重新授予 MIT 许可。
原始 PNG 保留作为来源记录；运行时仅使用静态 WebP。
浅米白阅读遮罩与页面表面由主题 CSS 提供，保留淡淡山水；变位表使用不透明白底，避免背景干扰。

原始许可与组件通知随 `public/` 一起复制到构建目录，见
[Noto Serif OFL](../../public/notices/ui/noto-serif-OFL.txt)、
[JetBrains Mono OFL](../../public/notices/ui/jetbrains-mono-OFL.txt)、
[Ma Shan Zheng OFL](../../public/notices/ui/ma-shan-zheng-OFL.txt)、
[Quintessential OFL](../../public/notices/ui/quintessential-OFL.txt)及
[UI 第三方通知](../../public/notices/ui/README.md)。
