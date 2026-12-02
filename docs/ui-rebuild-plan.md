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

### Batch 1：组件底座、三主题迁移与应用壳层

**目标**：建立 Tailwind CSS + `shadcn/ui` 底座、三主题 CSS 变量体系、Rust/前端主题枚举更新、离线字体/水墨底图资产、共享壳层与动效基础设施。

**主要改动范围**：
- `apps/desktop/package.json`、`vite.config.ts`、Tailwind 配置与 `apps/desktop/src/components/ui/*`（`shadcn/ui` 基础原语）。
- `crates/storage/src/interface.rs`、`crates/storage/tests/*`、`apps/desktop/src/platform/interface.ts`、`apps/desktop/src/content.ts`：主题枚举全面切换为 `e_ink | neo_ink | gray_eink`（默认 `neo_ink`），同步更新快照与偏好测试。
- `apps/desktop/src/styles/`：三主题 `--lx-*` token、合成层动效变量与 `prefers-reduced-motion` / `prefers-reduced-transparency` 规则；随包接入 OFL 拉丁子集字体（`Noto Serif`、`JetBrains Mono`）与原创自绘中式水墨山水 WebP 底图（`< 180 KB`）。
- `apps/desktop/src/App.tsx`、`apps/desktop/src/navigation.tsx`：分组式可折叠左导航（底部仅留设置）、顶部共享双功能命令栏、设置分组壳层框架。

**验收门槛**：
- `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过。
- `pnpm rust:fmt`、`pnpm rust:test:build`、`pnpm test:rust`（含 `interface` 与快照相关测试）通过。
- Playwright `shell.spec.ts`、`interface-preferences.spec.ts` 更新并全绿；`1180×800` 与 `360×600` 下三主题切换无布局漂移、无横向溢出、零外部网络请求。

---

### Batch 2：查词与解析模块（词典、动词变位、翻译与 OCR）

**目标**：按 MD3E 蓝本重构高频查词阅读与语言解析三大视图，接入页签指示条、朗读微脉冲与分段控件。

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

**主要改动范围**：
- **设置面板**：界面偏好（三语与三主题单选卡片）、词典与资源（`dictionary-settings.tsx`、`dictionary-resources.tsx`、`cefr.tsx`）、语音（`speech-settings.tsx` 的 WPM Slider 与试听）、复习（`review-settings.tsx`）、快捷键与 OCR（`selection-settings.tsx`）、服务（`translation-settings.tsx`）、备份与恢复（`backup-settings.tsx`、`backup-preview.tsx`、`backup-restore.tsx`、`restore-confirmation.tsx`、`retained-copies.tsx`）。
- **全局状态与弹窗**：`startup.tsx`、`runtime-status.tsx`、`leave-guard.tsx`，统一使用 `shadcn/ui` Dialog 原语与焦点陷阱。

**验收门槛**：
- 前端全套检查：`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm test:e2e` 全部通过。
- 后端与文档检查：`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build`、`pnpm test:rust`、`pnpm test:docs` 全部通过。
- 专项验收：
  - 三主题 × `1180×800` / `360×600` 视觉与零横向溢出检查；
  - 键盘全链路焦点、对话框 `Escape` 与焦点还原、`prefers-reduced-motion` 验证；
  - 离线断网验证（零外部网络请求、本地字体与自绘水墨 WebP 正常加载）；
  - Windows 原生桌面构建与关键链路冒烟验收，结果记录到 `docs/verification.md`；macOS 实机与发行门槛继续保留为未验收项。

## 第三方组件与动效采用台账（实施期填写）

每引入一项来自候选资源库的组件或动效源码，须在下表登记后方可合入对应批次：

| 批次 | 组件 / 动效项 | 来源库与路径 | 许可 | 应用页面与用途 |
| --- | --- | --- | --- | --- |
| 待 Batch 1 登记 | — | — | — | — |
