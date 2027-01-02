# 核心词性来源排除

冻结词性组经内容核验确认来源误标时，`decisions.pos_exclusions` 保存词头、词性、
原冻结行位、`approved_source_error_exclusion` 决定、理由和正文证据链接。
`planned_bindings`、独立词元来源、词头身份及批次范围完整保留；对应词性从
`pending_pos` 移除，不创建无依据的义项或例句。校验拒绝缺少决定的移除、行位不匹配、
重复决定、无证据，以及已排除词性重新进入待建设或已准入内容。

运行资源保留完整冻结范围，覆盖报告将这些行位标为 `source_error_excluded`，
单独统计 `source_error_excluded_groups`。排除属于已处理的范围决定，不计为完整义项。
其余实际义项仍需每义项一至三条自然法语例句及完整英中翻译。

## 核验记录

| 批次 | 词头／词性 | 冻结行位 | 原始源 | 正文核验与决定 |
| --- | --- | ---: | --- | --- |
| content-304-0010 | aube / PRE | 4435 | Lexique 3.83 物理行 10797，包含表头 | FLELex 行 1013 仅 NOM；Lefff 行 85596 仅阴性名词。[Wiktionnaire 固定版本](https://fr.wiktionary.org/w/index.php?title=aube&oldid=40086902)及 [TLFi](https://www.cnrtl.fr/definition/aube)均无介词义；`à l’aube de` 中的 aube 是名词。排除该 PRE 来源误标，保留名词义及冻结绑定。 |
| content-304-0011 | autrefois / PRO:ind | 4465 | Lexique 3.83 物理行 11328，包含表头 | FLELex 行 1095 与 Lefff 行 90021 均仅副词。[Wiktionnaire 固定版本](https://fr.wiktionary.org/w/index.php?title=autrefois&oldid=39715838)与 [TLFi](https://www.cnrtl.fr/definition/autrefois)无不定代词义；罕见名词用法不支持 PRO:ind。排除该 PRO:ind 来源误标，保留副词义及冻结绑定。 |
| content-304-0011 | autre / ADV | 4463 | Lexique 3.83 物理行 11324，包含表头 | FLELex 行 1094 与 Lefff 行 90017–90019 无副词义。[Wiktionnaire 固定版本](https://fr.wiktionary.org/w/index.php?title=autre&oldid=40082197)与 [TLFi](https://www.cnrtl.fr/definition/autre)将 `rien autre` 认定为 `rien d’autre` 省略 `de` 的古旧不定形容词／代词构式。排除 ADV 来源误标，保留真实形容词与名词义及冻结绑定。 |
| content-304-0011 | autres / ADJ:num | 4466 | Lexique 3.83 物理行 11332，包含表头 | Lefff 行 90024 与 [Wiktionnaire 固定版本](https://fr.wiktionary.org/w/index.php?title=autres&oldid=40112042)仅支持不定形容词复数，TLFi 无数词形容词类别。排除 ADJ:num 来源误标，保留另有依据的副词短语元素及冻结绑定。 |

| content-304-0015 | border / NOM | 4593 | Lexique 3.83 物理行 16006，包含表头 | 原词形 `bordes` 为阴性复数名词 `borde`，被误还原为 `border`。[border 固定版本](https://fr.wiktionary.org/w/index.php?title=border&oldid=39724879)、[borde 固定版本](https://fr.wiktionary.org/w/index.php?title=borde&oldid=39724877)及 [TLFi](https://www.cnrtl.fr/definition/borde)支持来源误标决定；`border collie` 为不同多词词条。保留原词元来源和冻结绑定，不将其改成其他词头。 |

| content-304-0020 | cela / NOM | 4776 | Lexique 3.83 物理行 22176；同形 PRO:dem 为 22177，包含表头 | [Littré](https://www.littre.org/definition/cela) 的历史类别 `nom général de chose` 指示事物，不能据此建立现代独立词汇名词；[Académie 第九版](https://www.dictionnaire-academie.fr/article/A9C1236)明确为指示代词，已有冻结 PRO 义项 286。[TLFi 名词检索](https://www.cnrtl.fr/definition/cela/nom)不支持另立此名词义。排除历史类别映射至现代 NOM 的来源误标；保留原词元来源、冻结行位与 NOM 绑定。 |

| content-304-0022 | chaque / PRO | 4805 | FLELex TT-Beacco 物理行 2218；Lexique 3.83 物理行 23018，包含表头 | [Wiktionnaire 固定版本](https://fr.wiktionary.org/w/index.php?title=chaque&oldid=39977977)与 [TLFi](https://www.cnrtl.fr/definition/chaque)支持名词前的限定词用法，未确立独立代词义。排除通用 PRO 来源映射；词头、全部词元来源、等级、冻结行位及 PRO 绑定保持。该词头没有其他真实义项，保留在范围和批次清单中，不创建代词例句。 |

| content-304-0027 | con / PRO:per | 4995 | Lexique 3.83 物理行 28089；FLELex 行 2801–2802 | [Wiktionnaire 固定版本](https://fr.wiktionary.org/w/index.php?title=con&oldid=39970498)的法语正文含名词、形容词和感叹词，没有人称代词义；新喀里多尼亚的称呼用法位于名词节。FLELex 仅支持 NOM 和 ADJ。排除 PRO:per 来源误标，保留全部真实义项、原词元来源、冻结行位及绑定。 |

原始 [Lexique 3.83](https://www.lexique.org/databases/Lexique383/Lexique383.tsv) 的许可、
版本和物理行号继续保存在权威源的 `lexical_sources`，不改写原始数据。
历史 `auparavant / PRE`、`avenir / VER` 及 `aussi / CON`、`avenue / ADJ` 有独立正文
依据，按其历史语域或实际构式编写内容，与上述四项排除分别处理。
`autres / ADV` 仅作为 `entre autres` 的副词短语元素准入：Lefff 3.4 行 242434、
[Wiktionnaire 固定版本](https://fr.wiktionary.org/w/index.php?title=entre_autres&oldid=39383941)
及 TLFi 均支持该短语，单独的 `autres` 不是副词。使用说明明确短语构式与恒复数形式。

第三十二批的来源误标决定：

| 批次 | 词头／词性 | 冻结行位 | 原始源 | 正文核验与决定 |
| --- | --- | ---: | --- | --- |
| content-304-0032 | court-circuit / VER | 5161 | 冻结 VER 词性绑定 | [Wiktionnaire 修订 39535646](https://fr.wiktionary.org/w/index.php?title=court-circuit&oldid=39535646)仅有名词义；[Académie A9C4660](https://www.dictionnaire-academie.fr/article/A9C4660)标记阳性名词，[A9C4661](https://www.dictionnaire-academie.fr/article/A9C4661)将动词归于不同词头 `court-circuiter`。排除本词头的 VER 来源误标，保留冻结绑定、行位、原词元来源与名词义。 |

完整构建期独立核验报告保存在本机 `target/issue-304-execution/batches-0010-0011-admission.md`
和同名 JSON。正式 R1/R2/R3、全量完成门及发行验收仍按 [#304](https://github.com/zardonc/lexique/issues/304)
的依赖关系执行。第十一批另有定点核验报告 `batch-0011-pos-admission.md` 及同名 JSON，
保存在同一证据目录。
