# Lexique 新 UI 重构分批实施计划

日期：2026-12-02。对应设计规格见 [UI 重构规格](ui-rebuild-spec.md)，并纳入 [开发路线](roadmap.md#ui-重新设计与细化2026-11-28-新增) 的独立 UI 交付批次。

## 分支与准备流程

1. 当前分支 `docs/google-drive-sync-planning` 上完成全部规划文档校验（`pnpm test:docs` 与 `git diff --check`），提交并创建 PR。
2. PR 合并后清理当前规划分支，再基于最新 `main` 创建独立功能分支 `feat/ui-rebuild-md3e`。
3. 严格按以下 4 个批次增量交付；每批均需通过前端 lint / typecheck / build 及受影响范围测试后再进入下一批，保持现有功能与学习数据保护不退化。

## 分批实施路线

```mermaid
flowchart LR
  B1["Batch 1: 底座、三主题与壳层"] --> B2["Batch 2: 词典、变位与翻译"]
  B2 --> B3["Batch 3: 笔记与闪卡复习"]
  B3 --> B4["Batch 4: 设置、弹窗与全量验收"]
```

2026-12-04–05 配套修复包括第三组词尾规则一致性、打包资源校验、法／英语音和文件选择按钮主题化，范围与确认的界面细化见[规格](ui-rebuild-spec.md)；最终回归与当前限制见[验证记录](verification.md)。底图为 178,970 字节，满足原定 `< 180 KB`；字体保持已确认的 3.4 MB 预算。

### Batch 1：组件底座、三主题迁移与应用壳层

**目标**：建立 Tailwind CSS + `shadcn/ui` 底座、三主题 CSS 变量体系、Rust/前端主题枚举更新、离线字体/水墨底图资产、共享壳层与动效基础设施。

**实施状态（2026-12-02）**：Batch 1 已完成，前端检查、264 项后端测试及 535 项全量浏览器回归通过；结果与限制见[验证记录](verification.md)。Batch 2–4 已完成开发，综合回归与原生结果见同一记录；断网验收按用户要求暂缓。旧主题偏好与包含旧主题值的备份按新枚举校验拒绝，不做隐式转换。

**主要改动范围**：
- `apps/desktop/package.json`、`vite.config.ts`、Tailwind 配置与 `apps/desktop/src/components/ui/*`（`shadcn/ui` 基础原语）。
- `crates/storage/src/interface.rs`、`crates/storage/tests/*`、`apps/desktop/src/platform/interface.ts`、`apps/desktop/src/content.ts`：主题枚举全面切换为 `e_ink | neo_ink | gray_eink`（默认 `neo_ink`），同步更新快照与偏好测试。
- `apps/desktop/src/styles/`：三主题 `--lx-*` token、合成层动效变量与 `prefers-reduced-motion` / `prefers-reduced-transparency` 规则；随包接入 OFL 拉丁子集字体（`Noto Serif`、`JetBrains Mono`）与用户指定的宋代画风水墨山水 WebP 底图（`< 180 KB`）。
- `apps/desktop/src/App.tsx`、`apps/desktop/src/navigation.tsx`：分组式可折叠左导航（底部仅留设置）、顶部共享双功能命令栏、设置分组壳层框架。

**验收门槛**：
- `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过。
- `pnpm rust:fmt`、`pnpm rust:test:build`、`pnpm test:rust`（含 `interface` 与快照相关测试）通过。
- Playwright `shell.spec.ts`、`interface-preferences.spec.ts` 更新并全绿；`1180×800` 与 `360×600` 下三主题切换无布局漂移、无横向溢出、零外部网络请求。

---

### Batch 2：查词与解析模块（词典、动词变位、翻译与 OCR）

**目标**：按 MD3E 蓝本重构高频查词阅读与语言解析三大视图，接入页签指示条、朗读微脉冲与分段控件。

**实施状态（2026-12-02）**：Batch 2 已完成开发；词典主阅读区／侧栏、来源弹窗、活动页签指示条、朗读脉冲、变位分段控制与响应式网格、翻译双栏均已接入，图片上传与粘贴图片入口已移除。检查结果与原生验收边界见[验证记录](verification.md)。Batch 3–4 已完成开发。

**主要改动范围**：
- **词典**：`dictionary.tsx`、`core-sense.tsx`、`dictionary-html.tsx`、`example-source.tsx`、`example-speech.tsx`、`frequency.tsx`、`cefr.tsx`、`vocabulary-source.tsx`。采用主阅读卡 + 辅助侧栏布局，译义独立成行，例句成组展示，明确图标操作（朗读/收藏）去文字并保留 `aria-label` 与 ≥40px 热区；接入多源 Tab 活动指示条与来源信息弹窗。
- **动词变位**：`conjugation.tsx`、`conjugation-table.tsx`、`conjugation-coloring.tsx`、`conjugation-order.tsx`。接入分段控件切换着色模式与排序，优化 23 区块网格密度与非颜色匹配标识。
- **翻译与 OCR**：`lookup-input.tsx`、`translation-panel.tsx`、`ocr-input.tsx`、`screen-capture.tsx`。按规格保留可编辑原文、截图取词、在线翻译状态与选词查词，移除图片上传与粘贴图片入口。

**验收门槛**：
- `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过。
- Playwright `dictionary*.spec.ts`、`core-*.spec.ts`、`example-*.spec.ts`、`conjugation*.spec.ts`、`translation.spec.ts`、`ocr.spec.ts`、`selection.spec.ts`、`screen-capture.spec.ts`、`speech*.spec.ts` 全绿。
- 词典 HTML 沙箱隔离边界与大文本 5,000 字截断行为保持不变。

---

### Batch 3：学习核心模块（笔记与闪卡复习）

**目标**：重构生词/语法双栏笔记与专注闪卡复习舞台，落实无阻塞揭示动效与全部工作流状态。

**实施状态（2026-12-02）**：Batch 3 已完成开发。双栏笔记、窄窗往返与草稿焦点恢复、精简列表、导入导出弹窗、居中复习舞台、答案揭示与评分按压动效、1–4 键盘评分均已接入；显式保存／取消、导入失败恢复、听音隐词与既有调度逻辑保留。受影响的 264 项浏览器回归全部通过，检查与原生验收边界见[验证记录](verification.md)。Batch 4 已完成开发。

**主要改动范围**：
- **笔记**：`notebook.tsx`、`vocabulary-view.tsx`、`grammar-editor.tsx`、`learning-categories.tsx`、`note-export.tsx`、`note-import.tsx`、`note-import-dictionary.tsx`、`grammar-import.tsx`。采用双栏并排（窄窗往返），列表行精简为选择框、词头/标题、词频、本地保存状态与时间；保留显式保存/取消、离开保护、编辑冲突、批量操作与导入导出弹窗。
- **闪卡复习**：`review-queue.tsx`、`review-cards.tsx`、`review-rating.tsx`、`grammar-review.tsx`、`use-review-scope.tsx`、`batch-progress.tsx`。采用居中专注卡片舞台，实现平滑答案揭示与轻按压评分反馈（不做 3D 翻牌），完整保留听音卡隐词规则、音频等待/失败、额度用尽、暂无到期、复习完成与一级撤销。

**验收门槛**：
- `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过。
- Playwright `notebook.spec.ts`、`notes-classification.spec.ts`、`grammar-*.spec.ts`、`note-*.spec.ts`、`review*.spec.ts`、`queue-*.spec.ts`、`automatic-queue.spec.ts` 全绿。
- 连续键盘评分与切卡无动画阻塞，听音卡题面不泄露词头/IPA/释义。

---

### Batch 4：设置分组、全局弹窗与综合验收

**目标**：完成 7 个设置子面板、启动/恢复/离开保护弹窗重构，执行全量回归、无障碍与性能验收。

**实施状态（2026-12-02）**：Batch 4 已完成开发。七组设置接入一致的控件与间距，界面偏好使用三语／三主题单选卡片，WPM 使用 80–240 滑块；启动／恢复视图和运行状态沿用既有状态机。全局模态流程统一接入 `shadcn/ui`／Radix Dialog，保留勾选解锁、忙碌保护、失败重试、取消与焦点返回；结果见[验证记录](verification.md)。断网验收按用户要求暂缓，未将本批开发完成作为发行验收结论。

**主要改动范围**：
- **设置面板**：界面偏好（三语与三主题单选卡片）、词典与资源（`dictionary-settings.tsx`、`dictionary-resources.tsx`、`cefr.tsx`）、语音（`speech-settings.tsx` 的 WPM Slider 与试听）、复习（`review-settings.tsx`）、快捷键与 OCR（`selection-settings.tsx`）、服务（`translation-settings.tsx`）、备份与恢复（`backup-settings.tsx`、`backup-preview.tsx`、`backup-restore.tsx`、`restore-confirmation.tsx`、`retained-copies.tsx`）。
- **全局状态与弹窗**：`startup.tsx`、`runtime-status.tsx`、`leave-guard.tsx`，统一使用 `shadcn/ui` Dialog 原语与焦点陷阱。

**验收门槛**：
- 前端全套检查：`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm test:e2e` 全部通过。
- 后端与文档检查：`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build`、`pnpm test:rust`、`pnpm test:docs` 全部通过。
- 专项验收：
  - 三主题 × `1180×800` / `360×600` 视觉与零横向溢出检查；
  - 键盘全链路焦点、对话框 `Escape` 与焦点还原、`prefers-reduced-motion` 验证；
  - 离线断网验证（零外部网络请求、本地字体与水墨 WebP 正常加载）：2026-12-02 按用户要求暂缓，保留为后续验收项；
  - Windows 原生桌面构建与关键链路冒烟验收，结果记录到 `docs/verification.md`；macOS 实机与发行门槛继续保留为未验收项。

## 第三方组件与动效采用台账（实施期填写）

每引入一项来自候选资源库的组件或动效源码，须在下表登记后方可合入对应批次：

| 批次 | 组件 / 动效项 | 来源库与路径 | 许可 | 应用页面与用途 |
| --- | --- | --- | --- | --- |
| Batch 1 | Button、Input、Tabs | [shadcn/ui 固定源码](https://github.com/shadcn-ui/ui/tree/c1ead5c92572ce6e95dc7bb3221feaf2b3aa59a7/apps/v4/registry/new-york-v4/ui)；本机 `components/ui/` | MIT；[随包通知](../apps/desktop/public/notices/ui/README.md) | 导航、共享命令栏、七组设置壳层；主题类名与 40px 热区调整 |
| Batch 1 | 设置页签键盘原语 | `@radix-ui/react-tabs` 1.2.1；上述 Tabs 的运行依赖 | MIT | 键盘方向键、Home／End、活动页签与面板关联 |
| Batch 1 | 样式编译与类名组合 | Tailwind CSS 3.4.19、PostCSS 8.5.34、Autoprefixer 10.7.1、clsx 2.1.1、tailwind-merge 2.6.2、class-variance-authority 0.7.1 | MIT；class-variance-authority 为 Apache-2.0 | Tailwind 语义 token 与 Button 变体；保留既有 Safari 15 构建目标 |
| Batch 1 | 离线字体与水墨底图 | [资产来源、大小与原图](../apps/desktop/src/assets/README.md) | 字体 OFL 1.1；山水图由用户提供并声明无版权限制 | Noto Serif 法语标题、JetBrains Mono 音标／数字、neo_ink 静态背景 |
| 主题细化 | Ma Shan Zheng | [Google Fonts 固定提交 406197b](https://github.com/google/fonts/tree/406197b91ff39a93061c2c2eeaee67ddf2ae1f0d/ofl/mashanzheng)；`ma-shan-zheng-full.woff2`，3,250,336 字节；本地 FontTools 转换，无运行依赖 | SIL OFL 1.1；[随包许可](../apps/desktop/public/notices/ui/ma-shan-zheng-OFL.txt) | 水墨主题应用／页面标题与导航菜单的中文、数字 |
| 主题细化 | Quintessential | [Google Fonts 固定提交 301cce9](https://github.com/google/fonts/tree/301cce950230d811c62b13028a54fe6fe51f58f0/ofl/quintessential)；`quintessential-latin-ext.ttf`，73,892 字节；无运行依赖 | SIL OFL 1.1；[随包许可](../apps/desktop/public/notices/ui/quintessential-OFL.txt) | 同一标题／菜单的法语与英语字符；阅读正文保留原字体 |
| Batch 2 | Button／Input 与分段控制 | 复用 Batch 1 的 `components/ui/`；既有变位偏好／排序逻辑 | 沿用上述组件许可 | 查询、翻译、OCR、变位控制；不新增依赖 |
| Batch 2 | 来源弹窗与页签／朗读动效 | `apps/desktop/src/components/ui/information-dialog.tsx` 复用共享 Radix Dialog；`apps/desktop/src/styles/lookup.css`、既有主题动效 token | 项目代码 | 共享焦点约束／Esc；transform 指示条、播放状态脉冲、减少动效规则 |
| Batch 3 | Button／Input 与笔记操作 | 复用 Batch 1 的 `components/ui/`；既有笔记编辑、保存、分类与批量操作 | 沿用上述组件许可 | 笔记列表／详情、复习揭示与评分；不新增依赖 |
| Batch 3 | 导入导出弹窗与焦点循环 | `apps/desktop/src/components/ui/import-preview-dialog.tsx`；复用共享 Radix Dialog | 项目代码 | 导入映射／预览、导出选择；Tab 循环、Esc 取消、失败保留预览与触发器焦点恢复 |
| Batch 3 | 页签、答案揭示与评分按压 | `apps/desktop/src/styles/learning.css`；既有主题与减少动效 token | 项目代码 | transform／opacity 指示条与揭示、按压反馈；听音答案仅在揭示后挂载 |
| Batch 4 | Dialog 与 Slider | 上述 `shadcn/ui` 固定提交的 `dialog.tsx`／`slider.tsx`；本机 `components/ui/dialog.tsx`、`slider.tsx` | MIT；[随包通知](../apps/desktop/public/notices/ui/README.md) | 公共 Portal、焦点约束与返回、Escape／忙碌保护；WPM 80–240 键盘滑块，单滑块只保留一个 Thumb |
| Batch 4 | 弹窗与滑块运行原语 | `@radix-ui/react-dialog` 1.3.1、`@radix-ui/react-slider` 1.6.1 | MIT，WorkOS；许可全文沿用 Radix 通知 | 设置、来源、导入导出、离开、恢复、词典重连、删除与复习弹窗；不改变存储或 IPC |
| Batch 4 | 设置表单、单选卡片与弹窗动效 | 复用 Button／Input；既有原生 Select／Checkbox；`styles/settings.css` 与主题 token | 组件沿用上述许可；其余为项目代码 | 三主题共享布局、密码输入脱敏、transform／opacity 弹窗过渡与减少动效 |
| Batch 4 | 成功通知 Toast | 自编 `apps/desktop/src/components/ui/toast.tsx`；原生 manual Popover 与固定定位回退、ARIA 状态区 | 项目 MIT；无新增依赖 | 收藏、复制、笔记及设置保存；不抢焦点、手动关闭、焦点暂停与失焦重新计时 |
