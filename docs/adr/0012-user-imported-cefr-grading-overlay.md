# CEFR 来源准入与当前本机导入叠层

2026-12-28，依据 [ADR 0002](0002-source-and-resource-licensing.md) 与
[#302 准入报告](../resource-admission-302.md)，官方 FLELex 的 CC BY-NC-SA 4.0
数据可作为独立来源按非商业条件转换和分发；原“NC 禁止随包、CEFR 仅允许用户自选
导入”的政策不再适用。作者汇编牌组的等级仍须核实其独立来源链。内置等级的实际
组织、字段与 BY-SA 核心的组合及分发材料由后续内容实现验收，本决策不宣称已接入。

2026-11-27 已实现、2026-11-29 Windows x64 已验收的行为继续保持：应用在设置中提供
UCLouvain 官方下载与许可说明页（`https://cental.uclouvain.be/cefrlex/flelex/download/`，
目标文件 `FleLex_TT_Beacco.tsv`），由系统浏览器打开；用户自行下载后可将 `.tsv`
导入本机 `Lexique-data/`，并可随时替换或移出。当前仓库和默认包只有 MIT 对齐规则，
没有 FLELex 等级数据；这描述当前实现，不构成新的禁止准入政策。

导入后的 `A1–C2` 等级仅作为本机只读展示叠层，配合随包 MIT 对齐与义项排除规则（不含任何 FLELex 等级值）在核心词典查询、生词本及闪卡背面显示；未导入时不展示等级占位，词频亦不换算为等级。该叠层不写入生词记录、微型兜底摘要、笔记内容交换导出或学习数据备份与同步，避免用户学习数据携带非商业共享限制。

同时，内置核心词典（`core-162-v1`）在保持既有四字段（法语定义、IPA、英语、中文）100% 必填标准不变的前提下，仅为名词（`NOM`）义项补充按义项归属的可选性别字段（`m`、`f`、`mf` 或 `null`），沿用固定 `CC BY-SA 4.0` 词典来源归属。新收藏的核心摘要保存该字段；既有已保存记录和历史备份按 [ADR 0003](0003-note-content-survives-dictionary-changes.md) 与 [ADR 0004](0004-one-vocabulary-record-with-reference-digest-and-notes.md) 保持原样，不作回写覆盖。
