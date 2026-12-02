# UI 原型页面覆盖

日期：2026-12-01。分支：`docs/ui-rebuild-planning`。状态：页面级原型已补齐，待设计评审。

[统一预览入口](../.stitch/designs/index.html)支持页面、三主题和 1180／360px 窗口切换。[Stitch 关联](../.stitch/metadata.json)记录当前屏幕与文件资源。

## 页面清单

| 页面 | 本地原型 | 内容范围 |
| --- | --- | --- |
| 词典 | [词典](../.stitch/designs/dictionary-eink.html) | 查询、释义、例句、朗读、词频、CEFR 与关联笔记 |
| 生词笔记 | [生词](../.stitch/designs/notebook.html) | 精简列表、详情、分类及显式保存 |
| 语法笔记 | [语法](../.stitch/designs/grammar-notebook.html) | 标题／本地保存状态／时间列表、正文编辑、独立问答卡保存 |
| 动词变位 | [变位](../.stitch/designs/conjugation.html) | 原形歧义候选、代表性时态区块、朗读、着色与排序入口 |
| 翻译与 OCR | [翻译](../.stitch/designs/translation-ocr.html) | 原文、截图入口、服务未启用状态、选词查词 |
| 听音复习题面 | [题面](../.stitch/designs/review-question.html) | 播放入口、答案隐藏、展开答案 |
| 答案与评分 | [答案](../.stitch/designs/review-answer.html) | 词头、IPA、释义、例句、四档评分与撤销入口 |
| 界面设置 | [界面](../.stitch/designs/settings-interface.html) | 界面语言与主题偏好 |
| 词典与资源 | [资源](../.stitch/designs/settings-resources.html) | MDX 排序／重关联／移除、CEFR 下载与 TSV 导入、来源许可 |
| 语音设置 | [语音](../.stitch/designs/settings-speech.html) | 声音、语速、试听与保存 |
| 复习设置 | [复习](../.stitch/designs/settings-review.html) | 现有复习偏好与额度 |
| 快捷键与 OCR | [快捷键](../.stitch/designs/settings-shortcuts.html) | 划词／截图快捷键、保存与注册错误 |
| 服务设置 | [服务](../.stitch/designs/settings-services.html) | 未启用／DeepL／OpenAI 兼容服务、凭据和配置 |
| 备份与恢复 | [备份](../.stitch/designs/settings-backup.html) | 手动备份、选择、验证、预览与整体恢复 |

以上 14 个页面共享导航、字体、圆角和三主题变量。词典另保留 [neo 默认稿](../.stitch/designs/dictionary-neoink.html)与 [gray 默认稿](../.stitch/designs/dictionary-gray-eink.html)，结构来自同一词典基准。

## 状态补充

[学习与数据操作状态页](../.stitch/designs/workflow-states.html)包含 15 种可切换状态：识词题面、语法题面、识词答案、语法答案、音频等待、音频失败、额度用尽、暂无到期卡、复习完成、保存失败、编辑冲突、离开未保存笔记、内容导入预览、内容导出及恢复确认。该页为本地伴随原型。

题面与答案分开呈现；听音题面隐藏词头、IPA、释义和例句。笔记正文与语法问答卡分别保存；本地保存状态不表述为云同步。恢复确认先展示替换数据的影响，并要求勾选确认。

## 视觉与资源

- 三主题布局一致；Noto Sans 用于界面与正文，Noto Serif 用于词头；卡片 12px、内层 8px，操作区域至少 40px。
- neo 使用暖纸、朱砂印记、纸纹及山水／松树／小舟墨景；装饰集中在导航下部和主区边缘，阅读卡片维持实色表面。
- 明确可辨认的操作采用带名称的图标按钮；保存、取消等操作保留文字。
- 原型使用 Tailwind CDN、Material Symbols 与字体资源。用户列出的十一项 UI／动效库尚未正式采用，候选用途见 [资源登记](ui-resource-evaluation.md)。

## 评审边界

页面展示使用示例内容，变位仅展示代表性区块，未逐条展开全部 23 区块；状态页也不替代全部业务状态矩阵。主题词汇与练习保留“未接入”。原型控件未连接应用数据，部分动作仅展示入口。组件选型、完整键盘交互、窄窗列表／详情往返和原生验收留待实施阶段。具体检查结果见 [验证记录](ui-prototype-verification.md)。

主题切换入口集中在界面设置，左导航底部仅保留设置。翻译页不展示图片上传或粘贴图片功能。
