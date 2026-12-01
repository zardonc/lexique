# Windows x64 便携应用验证记录（2026-11-29）

核心查询、笔记保存、复习状态保留、正常重启、离线目录搬移、CEFR 叠层及核心资源恢复通过。完成 79 项原生验证断言，未发现应用回归。44 个选定义项的应用字段与审核包一致。用户补充手动结果：真实学习者语义验收完成，Windows 选择器选文件与取消通过，官方 FLELex 下载、导入及 CEFR 信息显示正常。

## 环境与方法

- Windows 11 Home x64，版本 `10.0.26300`；WebView2 `158.0.4370.45`。
- 候选源码 `c8905bc8c800d09102a3a18effc4361d2c6e57a9`；核心资源 `core-162-v1+gender-2`，格式 2。
- 程序来自用户提供的 `target/acceptance-20261128/Lexique-0.1.0-windows-x64-portable/`；独立测试副本位于 `target/issue-164/verification-20261129-*/`。
- 操作真实打包 EXE、WebView2、Tauri IPC 与 SQLite。界面查询、收藏、编辑、保存、CEFR 文件输入及移除使用实际界面；持久化与评分另以原生 IPC 和 SQLite 回读核对。
- 自动化验证日期 2026-11-29；手动测试补充结果由用户提供。
- 原包和既有用户学习数据保持；故障注入仅作用于独立副本。任务启动的 Lexique 进程已退出，Wi-Fi 与互联网连接已恢复。

## 按步骤结果

| 文档项目                    | 结果      | 实际验证                                                                         |
| ----------------------- | ------- | ---------------------------------------------------------------------------- |
| 准备：完整解包、独立可写目录与环境记录     | PASS    | 保留程序和词典、变位、词频及 notices；独立数据目录                                                |
| 1.1 查询指定词               | PASS    | être、école、œil、aujourd’hui、ferme、gens，另核对审核包所有词头                             |
| 1.2 五项字段、来源、词性、性别、无伪造等级 | PASS    | 法文、IPA、英中释义和 usage 可见；来源可展开；ferme 的 ADJ／NOM 分开，NOM 为 f；gens 无固定性别；未导入时无 CEFR |
| 1.3 三条收藏、笔记、例句和复习       | PASS    | être、école、ferme；另经完整界面收藏与 Save 验证三条。école 加入复习并提交 good 评分                   |
| 1.4 离线正常退出、重启和完整目录搬移    | PASS    | 正常退出码 0；记录、摘要出处、例句、卡片、进度、评分和音频选择表前后相同；搬移后仍能编辑读取笔记                            |
| 2 应用与 44 义项包逐项对照        | PASS    | 44／44 的 FR、IPA、EN、ZH、usage 和可选性别一致；辅助动词、词性区别与长文本均逐项检查                        |
| 2 真实学习者语义验收 | PASS | 用户反馈语义验收完成 |
| 2 发音验收 | NOT RUN | 本次验收包未包含语音模型，跳过发音验收；用户反馈语音已在前期验收通过 |
| 3.1 Windows 选择器选文件 | PASS | 用户手动测试通过 |
| 3.1 合成 A 导入和等级          | PASS    | 导入 2 行；école A1、ferme 的名词 B1                                                 |
| 3.2 笔记和识义卡叠层            | PASS    | 保存数据未写入等级；笔记显示等级；卡片正面无等级或性别，背面有 A1 与 f                                       |
| 3.3 离线重启保留等级            | PASS    | 重启后仍为 2 行并保留原等级                                                              |
| 3.4 无效替换                | PASS    | 有可见错误；保留此前 A1／B1 与已保存内容                                                      |
| 3.4 原生选择器取消 | PASS | 用户手动测试通过 |
| 3.5 合成 B 替换、移除、重启       | PASS    | école 变 A2；Remove CEFR resource 后等级消失；笔记、例句、进度保持；再次启动仍未导入                    |
| 3.6 官方 FLELex 文件 | PASS | 用户通过官方路径下载并导入；CEFR 信息显示正常 |
| 4.1 移走核心目录              | PASS    | 查询显示 missing 错误；收藏内容、笔记、例句、评分和到期状态保持                                         |
| 4.2 恢复核心目录              | PASS    | 正常重启后查询恢复                                                                    |
| 4.3 空 SQLite            | PASS    | 查询显示 corrupt 和 checksum mismatch；学习数据保持                                      |
| 4.4 恢复原 SQLite          | PASS    | 正常重启后查询恢复；没有静默空成功或数据丢失                                                       |
| 5 旧版升级、备份与回退            | NOT RUN | 用户明确要求跳过；没有选择旧版或操作旧版数据                                                       |

## 离线区间与学习状态

全新启动、保存、正常重启及 CEFR 区间：`2026-11-29T22:12:05.5805879Z` 至 `2026-11-29T22:12:39.9952834Z`。目录搬移区间：`2026-11-29T22:14:26.1789677Z` 至 `2026-11-29T22:14:39.7082372Z`。使用 `netsh wlan disconnect` 断开 Wi-Fi；Ethernet／Ethernet 2 原已断开。各区间开始、结束及各原生批次结束的已连接物理网卡数均为 0；前后 HTTPS 探测失败。两个区间结束后均成功恢复原 Wi-Fi 配置和互联网连接。

笔记为 `验证 2026-11-29：<词头> 独立便携副本`；界面保存补充检查使用 `UI 验证 2026-11-29：<词头>`。école 例句为 `Cette école est près de chez moi.`，其他词分别为 `Cet être est vivant.`、`La ferme est ancienne.`。école 识义卡为 card_id `1`、revision `1`、phase `learning_last`，due_at `1795990929`（UTC `2026-11-29T22:22:09+00:00`）。完整记录、来源、评分及时间见 JSON 证据。

## 记录到的错误与限制

| 类型 | 触发与精确错误 | 验证结论 |
| --- | --- | --- |
| 自动化环境阻塞 | `Computer Use native pipe is unavailable: failed to connect native pipe: 系统找不到指定的文件。 (os error 2)` | 自动化通道未能操作原生选择器；用户补充手动选择和取消均通过 |
| 预期语音缺失 | 添加复习后出现 `Could not start offline speech: 系统找不到指定的路径。 (os error 3)` | 此包没有语音模型；已建卡、笔记与进度保留。本次发音验收跳过，用户反馈语音已在前期验收通过 |
| 预期无效 CEFR | `Could not load CEFR grades: Expected the exact 10-column FleLex_TT_Beacco.tsv header Retry` | 可见错误，旧等级和学习数据保留 |
| 预期核心缺失 | `Dictionary is missing.Error detailsCould not read resource \\?\C:\Users\inthe\IdeaProjects\lexique\target\issue-164\verification-20261129-recovery-1\dictionary\core-pilot-79\core.sqlite3: 系统找不到指定的路径。 (os error 3)Reload` | 错误可见且保存内容可读；恢复后查询成功 |
| 预期核心损坏 | `Dictionary is corrupt.Error detailsResource checksum mismatch: \\?\C:\Users\inthe\IdeaProjects\lexique\target\issue-164\verification-20261129-recovery-1\dictionary\core-pilot-79\core.sqlite3Reload` | 错误可见且保存内容可读；恢复后查询成功 |

本次没有修改应用代码、词典内容或学习者审核包。本包未执行发音验收；语音前期通过的结论来自用户反馈。其他平台和正式发布未验收。

## 44 个义项的记录

每行 PASS 表示该选定义项在应用中的显示与审核包一致。字段检查覆盖 FR、书面 IPA、EN、ZH、usage、词性及可选名词性别。用户反馈整体语义验收已完成，未单列各义项的 accept／correct／unsure 决定或修改意见；下表保留应用对照结果。本次验收包未包含语音模型，因此跳过发音验收；用户反馈语音已在前期验收通过。

| Sense ID | 应用对照 | 逐项学习者意见 | Field | Proposed correction and reason |
| --- | --- | --- | --- | --- |
| etre-aux-compound-tense | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| etre-noun-living-being | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| etre-verb-copula | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| avoir-aux-compound-tense | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| avoir-verb-possession | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| faire-verb-do | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| le-definite-article | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| le-personal-direct-object | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| de-preposition-origin | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| qui-interrogative-person | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| qui-relative-subject | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| mon-possessive-adjective-speaker | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| bien-adjective-decent-behaviour | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| bien-adv-manner | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| bien-noun-possession | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b91-537-école-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b86-264-adj | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b86-265-nom | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| pas-negative-adverb | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| pas-noun-footstep | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b85-230-child | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b86-253-nom | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b103-1137-acteur-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b97-822-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b109-1450-lâche-adj-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b110-1451-lâche-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b115-1750-tien-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b116-1751-tien-pro-pos-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| je-personal-subject | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| ne-negative-adverb | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| et-additive-coordination | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| un-cardinal-one | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| un-indefinite-article | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| un-indefinite-pronoun | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| ca-informal-demonstrative | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| tout-adjective-entire | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| tout-indefinite-adjective-distributive | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| ce-demonstrative-determiner | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| bon-interjection-acknowledgement | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b85-243-which | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b86-261-pro-pos | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b113-1610-mlle-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b102-1057-mme-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |
| b107-1334-planète-nom-selected | PASS | 未单列 | FR / IPA / EN / ZH / usage / gender | 用户未单列修改意见 |

## 命令与证据

原生执行使用本地 Playwright、已安装 WebView2 与项目 `native24Fixture`／`readState`，Python 由 `uv python find` 解析。每个原生验证进程保持 60 秒执行硬限，正常退出另检查退出码 0。原生界面与 IPC 检查均 PASS；没有重编译或重跑全量源码测试。

| 命令（从 apps/desktop 运行） | 结果 |
| --- | --- |
| `node ../../target/acceptance-20261128/verify-sections.mjs baseline 4` | PASS，12 项，整机离线 |
| `node ../../target/acceptance-20261128/verify-sections.mjs ui-save 1` | PASS，5 项，界面收藏／编辑／保存及重启 |
| `node ../../target/acceptance-20261128/verify-sections.mjs cefr 3` | PASS，10 项，整机离线 |
| `node ../../target/acceptance-20261128/verify-sections.mjs packet 1` | PASS，45 项含启动及 44 个义项 |
| `node ../../target/acceptance-20261128/verify-sections.mjs recovery 1` | PASS，5 项 |
| `node ../../target/acceptance-20261128/verify-relocation.mjs 2` | PASS，2 项，整机离线 |

- [步骤](manual-verification.md)、[审核包](learner-review-packet.md)。
- [汇总 JSON](../../../target/verification-archive-20261129/evidence/target/acceptance-20261128/verification-20261129.json)、[离线记录](../../../target/verification-archive-20261129/evidence/target/acceptance-20261128/offline-result.json)、[离线搬移记录](../../../target/verification-archive-20261129/evidence/target/acceptance-20261128/offline-relocation-result.json)。
- [CEFR 记录](../../../target/verification-archive-20261129/evidence/target/acceptance-20261128/cefr-result.json)、[义项记录](../../../target/verification-archive-20261129/evidence/target/acceptance-20261128/packet-result.json)、[恢复记录](../../../target/verification-archive-20261129/evidence/target/acceptance-20261128/recovery-result.json)。
- [卡片背面](../../../target/verification-archive-20261129/evidence/target/issue-164/verification-20261129-cefr-3/recognition-back.png)、[搬移后的笔记](../../../target/verification-archive-20261129/evidence/target/issue-164/verification-20261129-relocation-moved-2/moved-notes.png)。

文档验证：从仓库根运行 `pnpm test:docs`，使用独立临时 Git index 纳入尚未跟踪的验收文档，
真实 index 未改变。599 份文档、4,615 个本地链接检查通过，431 个本机证据链接按检查器规则单独计数；
`git diff --check` 通过。日志见[文档检查](../../../target/verification-archive-20261129/evidence/target/acceptance-20261128/manual-results-docs.log)。
