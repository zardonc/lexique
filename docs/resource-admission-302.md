# 核心内容与分级来源准入（#302）

政策基准：2026-12-28；来源取证：2026-12-29 UTC。对应 [#302](https://github.com/zardonc/lexique/issues/302) 与
父规格 [#296](https://github.com/zardonc/lexique/issues/296)。本报告给出逐来源／字段的
可用范围，供 [#303](https://github.com/zardonc/lexique/issues/303) 首批内容贯通使用。
项目代码保持 MIT；项目自身非商用，新核心允许采用 NC-SA；第三方内容分别许可。
现有核心与两份 FreeDict 的已准入内容保持原许可，官方 FLELex 可以单独按 NC-SA
准入。Anki 汇编的上游链未逐字段闭合，本次没有新增可直接再分发的 Anki 字段。

## 来源、版本与字段范围

“可用”指下列固定内容在所列义务下可用于后续实施，不表示本报告已生成资源或更改
运行时。作者宣告覆盖其有权许可的贡献，不自动覆盖引用的教材、词典和其他原作。

| 来源／版本 | 字段与许可 | 已可采用的范围 | 待核实及发布影响 |
| --- | --- | --- | --- |
| [项目源码](../LICENSE)，基线 `44af484e959e59fffd8fb8dc1d7dc6aee0f5e0fc` | 自有应用／转换器，MIT | 保留 MIT 通知；非商用承诺约束项目运作 | 第三方内容不随源码改为 MIT |
| [现有核心](../resources/core-pilot-79/README.md)，`core-162-v1+gender-2`，格式 2 | 法语定义、IPA、英语、中文与可选名词性别；所选贡献／改写 CC BY-SA 4.0 | 4,062 已准入义项组／16,248 已复核必填字段；名词性别 2,133／2,134；保留逐字段来源和例外 | 4,087 冻结组中 25 组未准入；592 扩展组仍按原边界待审；不扩充为新准入范围 |
| [batch-97](../resources/core-pilot-79/batch-97/README.md)，冻结行 801–850 | 48 组／192 字段，CC BY-SA 4.0；两组零字段注释 | 可作为首批固定样例，使用已审定所选跨度与限定 | 不采用两组零字段注释补造词典内容，不从原作引用页扩大提取 |
| [Anki 作者 README](https://github.com/bonorca/the-only-french-deck/blob/a8b42d9433c7258950bfb00e02b8fe01a9587de2/README.md)、[LICENSE](https://github.com/bonorca/the-only-french-deck/blob/a8b42d9433c7258950bfb00e02b8fe01a9587de2/LICENSE)，提交 `a8b42d9433c7258950bfb00e02b8fe01a9587de2` | 作者声明牌组 CC BY-NC-SA 4.0；词条集合、作者分级、释义和例句分别判断 | 可以核查候选词与用户报告的正确性；独立从已准入来源取得同一词头与字段 | 词条集合及作者分级混合四来源；释义／例句未注明逐条原作；不能把声明视为完整上游授权，相关字段暂不进入新发布资源 |
| [FLELex 官方下载](https://cental.uclouvain.be/cefrlex/flelex/download/)，`FleLex_TT_Beacco.tsv`，2026-12-29 UTC 直接下载快照 | `word`、`tag`、A1–C2／总频率与 `level`；CC BY-NC-SA 4.0 | 官方直接发布的数据可独立转换、选取词元／词性及推断等级，保留 NC-SA 许可、署名、文献与改动；无需因旧 NC 禁令额外索取商业授权 | 下载页无不可变发布号；实施时固定本次快照，逐词义关联与实际混合构建另验；不覆盖教材原文或牌组自定等级 |
| [Lexique 3.83](../resources/lexique-3.83/provenance.json)，文档提交 `298010e765c49673317aa5b5c3b068df0351725a` | 词形、词元／词性、性别、`freqlemfilms2`；CC BY-SA 4.0 | 保留 Boris New、Christophe Pallier 及原文列出的贡献者；既有频率／性别用途和来源材料可复用 | 词频不是 CEFR；牌组参考词频定级不等于原作者提供等级 |
| [FreeDict 法英 0.4.1](../resources/freedict-fra-eng-0.4.1/provenance.json)，原内容 2018-08-11 | 8,505 TEI 记录；GPL-2.0-or-later | 现有部分变位英语译义及独立查询词典继续保留原许可、AUTHORS、COPYING、完整源和转换器 | 旧 TEI 记载 Ergane／MBRODICT 来源；保留该历史，不把 GPL 头部扩张为所有外部原作授权或新核心统一许可 |
| [法英 MDX](../resources/freedict-fra-eng-mdx-0.4.1/manifest.json)，2026-11-10 转换 | 8,505 记录／8,417 键，273,758 B；内容 GPL-2.0-or-later，转换器 MIT | 全 TEI→HTML／MDX 转换保留英语内容许可和对应源；复用同一法英源包 | 转换日期不是内容更新；可选下载及移除随包查询文件由后续票实现 |
| [FreeDict 法中 2025.11.23](../resources/freedict-fra-zho-2025.11.23/provenance.json) | 10,947 TEI 记录／10,777 原始键；包声明 CC BY-SA 3.0 Unported | 已接受的固定开发小样／现有查询范围保持，归属 Karl Bartel、FreeDict、WikDict、Wiktionary、DBnary，转换仍保留 3.0 | 新核心或扩大提取须解决既有 D2 记录的 WikDict／DBnary 底层快照及许可版本链；原小样通过不代表整个新范围通过 |

核心的原始 `curated-inputs.json` 版本是 `core-162-v1`，构建器追加 `+gender-2`；
它们属于 `core-pilot-79` 同一资源，不存在另一个应重新生成的 `core-162-v1` 来源目录。
[核心 NOTICES](../resources/core-pilot-79/NOTICES.md)保留逐字段贡献者、原作和改写说明；
FranceTerme／Licence Ouverte 1.0、Soulice 1836 公版原作与 Wikisource 转录的各自边界
继续保持。既有 D2 [2026-11-29 验收](evidence/d2-closeout/verification-2026-11-29.md)
是用户报告的语义结果及当时 Windows x64 包的证据，不是新内容的独立正确性证明。

## 牌组声明与上游来源链

固定 README 实际列出四项收词来源，去重约 7,800、删约 1,100，再分成 A1–C1；
分级参考 FLELex 与 Lexique 3。下面的许可判定不把这些近似数量当作独立覆盖验收。

| 作者实际指出的来源 | 本次核查与权利边界 | 逐字段决定 |
| --- | --- | --- |
| [Wiktionary OpenSubtitles Top 20K，修订 71478454](https://en.wiktionary.org/w/index.php?title=Wiktionary:Frequency_lists/French/OpenSubtitles_Top_20K&oldid=71478454) | 总页指向 [前 5,000 词页面](https://en.wiktionary.org/w/index.php?title=Wiktionary:Frequency_lists/French_wordlist_opensubtitles_5000&oldid=84502903)，后者署名编制者 Hermitd，底层字幕来自 OpenSubtitles；页面显示 BY-SA。作者再归并词形取前 5,000。未说明实际使用修订、归并表和底层字幕再分发依据 | 页面／字幕／作者集合分别处理；不复制字幕原文，也不按牌组 NC-SA 声明统一改标该列表。单词可从已有核心等独立来源选择，牌组集合仍待审 |
| CLE A1–B2 教材 | 作者未给教材名称、版次、页码或提取字段。[出版社法律说明](https://www.cle-international.com/mentions-legales)没有给这项牌组提取及再分发授权 | 教材词表的选择编排、定义和例句未闭合；相应汇编字段待核实。一般词头不自动等同受保护原文，但不能据此许可整份提取集 |
| FLELex A1–B1 全部及 B2 常用词 | [官方项目](https://cental.uclouvain.be/cefrlex/flelex/)说明频率来自外语教材／简易读物，TT 与 CRF 不同；TT-Beacco 新增从分布信息推断的等级。官方下载页对所发布词汇数据明确授予 NC-SA | 官方直接数据准入，不必等待教材原文权限；教材原文不在该数据授权范围。牌组筛选与改级不等于原始 FLELex 值，作者未给版本与逐词映射 |
| 《A Frequency Dictionary of French》5,000 词，补收 80 多词 | 作者未给版次／页码；[Routledge 第一版资源页](https://resourcecentre.routledge.com/books/9780415775311)列 Deryle Lonsdale、Yvon Le Bras，内容含英语释义、例句、译文和统计，支持材料限购书用户。公开说明／研究可处理材料不等于公开再分发授权 | 不能认定牌组使用的是该版，亦不授权提取正文、例句或词表编排；其与牌组释义／例句的实际关系未知 |

OpenLexicon 与这四项来源分别记录：[Lexique 3.83 固定原作者说明](https://github.com/chrplr/openlexicon/blob/298010e765c49673317aa5b5c3b068df0351725a/datasets-info/Lexique383/README-Lexique.md)
明确其数据 BY-SA 4.0，与仓库现有词频／性别用途相符。作者 README 链接 Lexique 3，
没有明确声称从 OpenLexicon 提取这份 OpenSubtitles 表；不能把 OpenLexicon 总仓库
许可、Lexique 数据许可或相近字幕研究名称当成牌组所有来源的授权。

Anki 词条和等级正确性属于用户提供的已验证信息；本报告只确认结构／版本比对和
可公开核查的来源，不把该反馈升格为逐义项教育认证。作者称约 6,800 词足以应付 B2，
依据是其学习英语的经验及网站资料；这是作者观点，不是 Lexique 的词汇量阈值、B2
覆盖结论或考试保证。释义／例句来源未逐项注明，不推断其全部原创、全部来自某部
词典或仅因文字通顺即有再分发权。不采用不完整 Anki 变位表及其音频引用。

## 来源版本与数量比对

固定作者提交 `a8b42d9433c7258950bfb00e02b8fe01a9587de2` 的提交日期为
2026-12-22 23:46:48 UTC；本次单独查询最新发布为 [008](https://github.com/bonorca/the-only-french-deck/releases/tag/008)，
发布于 2026-12-22 23:39:29 UTC。用户本地文本没有可证明对应该发布或提交的版本标识。
以下对比 [固定 notes.txt](https://github.com/bonorca/the-only-french-deck/blob/a8b42d9433c7258950bfb00e02b8fe01a9587de2/deck-source/notes.txt)，
不以文件修改时间认定来源版本。

| 结构／口径 | 用户文本 | 固定上游文本 |
| --- | ---: | ---: |
| 原文件字节 | 5,977,856 | 6,774,093 |
| 非空数据行／不同 NFC 词头 | 6,795／6,795 | 6,795／6,795 |
| 每行列数 | 8 | 9 |
| 词头列／标签列（从 1 起） | 1／8 | 2／9；第 1 列为 GUID |
| A1／A2／B1／B2／C1 标签数 | 808／1,336／2,205／2,006／440 | 808／1,336／2,205／2,006／440 |

按声明的标签列解析 `CECR::A1` 至 `CECR::C1`，NFC、区分大小写的词头／等级比对
上游独有、本地独有、等级变化均为 0；无空词头或缺等级。README 的分级表合计也是
6,795，约 6,800 是取整描述。比对没有覆盖释义、例句或音频，也不证明两文件整体
相同或本地 release 归属。

官方直接 FLELex TT-Beacco 快照另为 718,413 B／14,236 数据行，包含 `word`、`tag`、
六级频率、总频率和 `level` 共 10 列；不是上述 6,795 行牌组，也不能按其数量认定
完整 A1–B2 义项覆盖。原始文件仅保留在本次忽略证据目录，后续实现沿用固定快照。
署名保留 FLELex／UCLouvain CENTAL 与官方所列贡献者、François、Gala、Watrin、Fairon
的 FLELex 2014 论文，以及 Pintard、François 的
[Beacco 推断方法论文（2020）](https://aclanthology.org/2020.readi-1.13/)；这些文献说明
方法和来源，不构成逐词教育认证。

## 改写、相同方式共享与发布

[CC BY-SA 4.0 法律文本](https://creativecommons.org/licenses/by-sa/4.0/legalcode.en)与
[CC BY-NC-SA 4.0 法律文本](https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode.en)
第 2、3、4 节分别规定授予权利、署名／改编和数据库权利。许可只涵盖许可人有权
授予的权利；不需授权的事实或法定例外按其实际适用条件判断，不作为整份汇编的
默认许可依据。单纯格式转换允许，但不会把原数据变成 MIT 或全新原创。

每项采用字段／例句保留作者或指定署名者、原作 URL、固定版本、许可链接、原有
版权／免责声明、原有修改记录及本次实际改写属性。翻译、缩写或改写已准入 BY-SA
资料继续遵守其相同方式共享；新的 NC-SA 来源改编采用 NC-SA 4.0 或其允许的后续／
兼容许可。表面换词不使未知教材或例句获得授权。

CC 的[正式兼容清单](https://creativecommons.org/share-your-work/licensing-considerations/compatible-licenses/)
没有把 BY-NC-SA 列为 BY-SA 4.0 的适配者许可；不能把已有 BY-SA 改编直接改为
NC-SA。独立、可辨识的集合或来源层可以同包保留各自许可，参见
[CC 集合许可说明](https://creativecommons.org/faq/#if-i-create-a-collection-that-includes-a-work-offered-under-a-cc-license-which-licenses-may-i-choose-for-the-collection)。
项目自身非商用不减少既有 BY-SA 内容的下游权利，也不替商业用户授予 NC 内容使用权。
NC 的判断按法律文本“主要旨在或面向商业利益／金钱报酬”的用途标准，不能只凭
应用免费或运营方名称作判断。

若 BY-SA 定义与 NC-SA 等级只作为独立作品／来源层组合，原内容分别许可；若构建
形成混合改编，或提取全部／实质部分并形成享有专门数据库权利的新库，第 4 节可能
使新数据库本身属于改编材料，其个别内容仍分别保留权利。两种 SA 条件是否可同时
履行必须结合实际构建判断，不能仅靠分表、增加 `license` 字段或换文件格式解决。
因此独立 FLELex 准入成立，具体 BY-SA／NC-SA 合并发布仍留给 #303 验证；无法成立
时保留独立资源组织，不发布未闭合的混合改编。

法英 TEI 头部与完整 COPYING 独立确认 GPL-2.0-or-later；法中头部与 COPYING 独立
确认 BY-SA 3.0。MDX／SQLite／独立变位译义转换保留对应内容许可；GPL 内容保留
完整对应源、修改说明和重建材料，不借转换器 MIT 改标。法中原小样保持已接受的
快照范围，扩大提取的底层版本疑问与既有小样验收分别记录。

## 首批范围与未决事项

#303 首批可以复用 batch-97 的 48 个已准入组及现有核心同一来源的 FR／IPA／EN／ZH
和可选性别，保留其逐字段 BY-SA 4.0 来源。先以无来源支持的等级为未知贯通；新
例句只从已有准入所选内容形成适当改写，逐句登记来源、实际修改及许可，或者采用
有独立可证明权利的自写内容。此报告不生成例句，也不把仅有定义的组声称为已有
完整例句。官方 FLELex 的原始词元／词性／推断等级可作为另一独立 NC-SA 来源层
选择并验证；它不以 Anki 汇编全部权利闭合为前提。

未决事项集中为：Anki 教材／频率书版本及逐字段原作；牌组分级的来源映射与修改；
本地文件 release 归属；FreeDict 法中新扩展的底层快照／版本链；实际核心与分级的
集合／改编／数据库组织；新例句义项关联与语言质量。未知 Anki 字段和未闭合混合
改编不进入新发布物，已准入核心及官方独立 FLELex 可继续实施。政策准入不证明新
词库、资源下载、平台运行、离线首装或正式发行完成；这些由 #296 的后续票验收。

## 核查证据与验证

完整工单／评论、固定 README／LICENSE、官方 CC 法律原文、FLELex 下载及数据、
两份官方 FreeDict 归档及 TEI 头部、机械比对回执和原始 API／检索日志保留在实施
工作树忽略目录 `target/issue-302/`；原始语料及用户本地路径不纳入本次提交。
`evidence.md` 记录实际 UTC 取证时间、测试提交、Windows x64、命令和完整 binary
patch；其绝对证据根由实施交付回执提供。

验证范围是文档：修改前记录旧 NC 禁令／仅导入政策冲突；修改后执行
`pnpm test:docs`、`git diff --check`、政策一致性扫描、来源 URL／固定提交核查，
按 #302 六项验收条件逐项核对本报告。没有修改运行时、依赖、构建、打包或学习数据，
lint／typecheck／build、Rust、浏览器和原生回归均不属于本次文档验证，未运行。
