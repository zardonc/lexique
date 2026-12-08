# UI 与动效资源初核

状态：布局已确认，组件底座未定。当前采用清单为空；下表中的用途是候选用途，不表示已经引入。项目现有领域组件及 RuntimeAdapter 优先复用。本轮不安装依赖。

## 候选与用途

| 资源 | 已核对的官方信息 | Lexique 候选用途与边界 |
| --- | --- | --- |
| [shadcn/ui](https://ui.shadcn.com/docs) | 官方文档及源码文档可查；本次文档查询返回 Radix Dialog 实现，包含可访问名称及焦点相关原语 | 主底座候选：导航、弹窗、页签、表单；选定后再核对具体基础原语、完整许可及 Tailwind 接入成本，不与另一套完整底座叠加。 |
| [coss ui](https://coss.com/ui/docs) | 官方仓库说明基于 Base UI 和 Tailwind，可复制源码；README 声明仓库 MIT；LICENSE 页面本次返回站点故障内容，正文未独立核对 | 主底座候选：分段控件、表单、弹窗和工具栏。须继续读选定组件源码及许可文件。 |
| [HeroUI](https://heroui.com/) | 官方源码文档确认 React Aria 及样式层；官网也展示完整模板 | 主底座备选；不能沿用附件“核心骨架均需 Pro”的笼统结论，免费组件和付费模板须分别核对。 |
| [Arc UI](https://uiarc.dev/) | 官网及官方仓库区分免费和 Pro 项；支持源码／shadcn CLI，并说明减少动态效果行为；部分示例有 Next.js 特定依赖 | 仅在确定现有组件缺口后考察单项交互。附件“唯一免费快捷键录制器”的说法尚未证实；不据此引入。 |
| [BoardUI](https://boardui.com) | 当前官网声明免费组件仓库为 MIT，另有 Pro 模板和团队许可；本次未取得目标组件许可正文 | 可参考桌面设置与列表组织。多级分类树超出当前已确认领域范围，不因资源存在而新增。 |
| [Watermelon UI](https://ui.watermelon.sh) | 官网声明提供 React 组件、动效、区块与模板；本次首页提取未能证明具体 Fluid Tabs／Continuous Tabs 的源码和许可 | 可考察页签活动指示。具体实现及许可未确认前不列入采用清单。 |
| [Bencho](https://bencho.dev) | 本次仅取得交互式 React 组件与微交互的简短介绍 | 附件中的 Card swap、sounds.ts 及授权尚未确认；本期不新增翻卡音效。 |
| [Transitions.dev](https://transitions.dev) | 官方仓库和 LICENSE 区分两类授权：动效允许个人／商业应用内使用但限制作为竞争动效库再分发；工具代码为 MIT。片段说明包含减少动态效果保护 | 在组件阶段完成后，按需参考面板展开、尺寸和图标过渡；采用前确认具体片段属于免费或已授权范围并保留要求。不能统一标为 MIT。 |
| [Aceternity UI](https://ui.aceternity.com) | 首页可访问，但本次提取内容不足以核对具体组件、源码与许可 | 当前没有已确定的必要组件用途；按页面缺口再查，不为装饰增加特效。 |
| [DesignBookmark Motion](https://designbookmark.com/motion) | 页面提供 Command button、Tab pill、Parallax ticket 等可复制演示；并非只能作为外链目录描述 | 仅作必要交互的视觉参考。未核对逐项代码许可，不能把可复制等同于可随 MIT 项目再分发。 |
| [Ruixen](https://ruixen.com) | 官网定位营销页面组件与区块，支持不同 Tailwind 与原语组合，区分免费目录和 Pro 模板 | 仅在实际音频／折叠面板组件有缺口时继续查；附件的 Live Waveform／Editorial Accordion 名称与授权尚未确认。 |

## 官方来源补充

- [coss 官方仓库](https://github.com/cosscom/ui)；[LICENSE 入口](https://github.com/cosscom/ui/blob/main/LICENSE)。
- [Arc 官方仓库](https://github.com/kuratlielia/arc-library)。
- [Transitions 官方仓库](https://github.com/Jakubantalik/transitions.dev)、[LICENSE](https://github.com/Jakubantalik/transitions.dev/blob/main/LICENSE)和[使用条款](https://transitions.dev/terms.html)。
- shadcn/ui、HeroUI 同时经 Context7 查询各自官方仓库文档；HeroUI 返回资料包含 Web 与 Native，后续只采用 Web 目标对应证据。

## 后续选型

先在 Stitch 确认代表页面，再按实际控件缺口比较一个主底座。记录采用项的组件名、页面用途、源码版本、依赖及许可；已有业务组件保留，只改表现和必要的交互装配。
本次没有确认任何库满足完整准入，也没有锁定版本。原始提取保留于本工作树忽略目录 target/ui-resource-research/primary-source-capture.json，供后续复用。
