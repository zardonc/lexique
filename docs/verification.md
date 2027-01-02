# 骨架验证记录

## 第 0034 批核心内容（2027-01-02）

冻结范围内 51 个词头完成 335 个已准入义项与 394 条三语例句，保留 36 个原核心。
内容、补充词性和例句来源的独立审核、权威源与派生清单校验、核心范围与内容测试、
前端 lint／typecheck／build、24 项核心 UI 回归及 Rust 单独预编译与测试通过；
Rust 保持 60 秒硬执行超时。所有核心与内容在运行 JSON 和 SQLite 中一致，
SQLite 为 49,745,920 字节，前 34 批完整。
`DET:ART` 接入三端校验与三语冠词标签，旧读取器与资源须配套回退，
保留新摘要及备份供支持该值的读取器处理；字段、schema 与快照版本保持。
验证限于 Windows x64 开发环境与自动化界面；额外词性候选、原生 GUI、其他平台
和全量正式三轮审核继续分别验收。见[第 0034 批报告](evidence/core-304-batch0034.md)。

## 第 0033 批核心内容（2027-01-02）

冻结范围内 54 个词头完成 373 个已准入义项与 374 条三语例句，保留 23 个原 CoreSense。
独立内容及最终来源、编号和用法复核、权威源与派生清单校验、核心范围与内容测试、
核心构建、Rust 单独预编译与测试均通过；Rust 测试 53.25 秒，保持 60 秒硬超时。
SQLite 为 47,534,080 字节，第 0031、0032、0033 批的 JSON 与 SQLite 内容全部一致。
原身份、行位、绑定、出处和其他批次保持，读取边界仍为 8,609。
验证限于 Windows x64；额外词性候选、全量内容与正式三轮审核仍待分别验收。
完整来源、保持性和检查记录见[第 0033 批报告](evidence/core-304-batch0033.md)。

## 第 0031 批核心内容（2027-01-02）

冻结范围内的 54 个词头完成 521 个已准入义项与 521 条三语例句，
保留 29 个原 CoreSense（含已批准的通信义英语解释修正）和全部冻结绑定。
独立内容与最终来源整合复核、权威源及派生清单校验、核心范围与内容测试、
核心构建、Rust 单独预编译与测试均通过；Rust 测试 45.13 秒，保持 60 秒硬超时。
生成的 SQLite 为 45,129,728 字节，第 0031、0032 批的义项与例句通过 JSON 和 SQLite 保持性比对。
读取边界保持 8,609。验证限于 Windows x64，额外词性候选及全量正式审核继续单独验收。
完整范围、来源与检查记录见[第 0031 批报告](evidence/core-304-batch0031.md)。

## 第 0032 批核心内容（2027-01-02）

冻结范围内的 54 个词头完成 479 个已准入义项与 500 条三语例句，
保留 38 个原 CoreSense 和全部冻结绑定。独立内容与整合审核、权威源及派生清单校验、
核心范围和内容测试、核心构建、Rust 单独预编译与测试均通过；Rust 测试用时
54.34 秒，保持 60 秒硬超时。生成的 SQLite 为 39,399,424 字节，
全部 479 个义项与 500 条例句通过运行内容保持性比对。
验证限于 Windows x64，额外词性候选及全量正式审核继续单独验收。
完整范围、来源、保持性与命令记录见[第 0032 批报告](evidence/core-304-batch0032.md)。

## OCR 资源与桌面 Release 体积优化（PR #308，2026-12-30）

桌面固定使用 `OEM.LSTM_ONLY`，准备脚本仅复制普通、SIMD 和 Relaxed SIMD
三份 LSTM 引擎，并清除输出目录中的三份旧非 LSTM 引擎。
两份语言模型、worker 和全部适用许可继续保留，资源说明见
[OCR 资源](../resources/tesseract-fra/README.md)。
Release 使用 `opt-level = "s"`、Thin LTO 和单个 codegen unit，保留 panic 展开。
WASM 继续采用已有独立 profile。

Windows x64 首次优化构建成功，程序为 33,184,256 字节；旧 `50d9aa6f` 验证包
程序为 50,631,168 字节，减少 17,446,912 字节（34.46%）。
原生 WebView2 运行该优化程序，验证唯一内置词典、`aller` 的 A1、学习保存、
正常退出重启后的记录保持及禁用外部请求后的内嵌 OCR worker 法语识别。
二十次交替查词与 OCR 用时保存在烟测结果中，不作为系统性能基准。

本机证据位于 `target/issue-308-executable-optimization/`；原生运行目录为
`target/issue-59/executable-optimization/`。

| 验证 | 结果与证据 |
| --- | --- |
| OCR 准备 | 4 项通过，覆盖材料复制、旧引擎清除、重复准备及非法版本／模型；`ocr-prepare-tests.log` |
| OCR 集成 | 52 项通过，三种 LSTM 引擎分别识别真实法语图像，并覆盖缺失模型重试、取消、空白识别和设置；`ocr-focused.log` |
| 前端与格式 | lint、typecheck 和 workspace rustfmt 通过；`lint.log`、`typecheck.log`、`rust-fmt.log` |
| Release 构建 | `pnpm desktop:build --no-bundle` 通过；包含生产前端构建和原生 Release 编译；`build-s.log` |
| 共享后端 | `pnpm rust:test:build` 独立预编译后，`pnpm test:rust` 490 项及四个包 doctest 通过，保留执行硬限 60 秒；workspace check 通过；`rust-test-build.log`、`test-rust.log`、`rust-check.log` |
| 便携打包 | 30 项通过；`portable-tests.log` |
| Release 备份 | `cargo test --locked -p lexique-desktop --release --lib --no-run` 独立预编译后，`node scripts/test-rust.mjs --desktop-lib backup_operations::tests` 10 项通过，含 panic、取消及恢复失败后的状态释放，保留执行硬限 60 秒；`native-backup-precompile.log`、`native-backup.log` |
| 原生烟测 | 优化程序查词、学习、重启和本地 OCR 通过；`native-optimized-s.log` 与原生运行目录中的 `results.json` |

本轮验证 Windows x64 开发环境与已有 WebView2；干净机器、其他硬件、macOS
实机及最终测试包的人工验收仍需分别进行。

## 来源与审核证据仓库归档（PR #308，2026-12-30）

完整来源快照、审核记录及冻结清单保存于
`resources/core-pilot-79/source-evidence.zip`，八个成员共 187,728,817 字节，
压缩后 13,095,668 字节。七份原始材料与归档前的 Git 内容逐字节一致；
输入校验清单同步更新许可通知的摘要。构建直接读取并验证归档，运行时不解压。

应用仅携带运行数据库、等级、例句和必要许可／署名／修改说明。
完整 coverage 与构建审核报告保存于资源目录之外；重复 prepare 清除旧来源材料，
Windows/macOS 打包拒绝残留证据。设置提供本地“许可与署名”及在线“来源与审核”；
原生来源入口使用固定提交的仓库归档链接。查词、等级、例句及学习数据保持。

本机证据位于 `target/issue-308-source-split/`，平台为 Windows x64。

| 验证 | 结果与证据 |
| --- | --- |
| 归档与资源构建 | 当前权威源 14 项、补充内容 2 项通过；归档损坏／通知变更拒绝与 4,062 载荷保持 2 项通过；资源剥离、固定版本链接、重复 prepare 和包外 coverage 的 3 项回归通过；`source-tests.log`、`content-tests.log`、`authority-regressions-final.log`、`core-regressions-v2.log` |
| 打包 | Windows 30 项、macOS 7 项通过，检查运行材料完整及来源证据排除；macOS 为命令夹具验证；`portable-tests-v2.log`、`macos-tests-v2.log` |
| 界面 | 32 项相关回归通过，覆盖设置入口、三语窄窗、CEFR、核心契约及已有保存行为；`ui-focused-v2.log` |
| 原生入口 | 桌面测试单独预编译后，来源目录与固定链接 2 项通过；`native-links-compile.log`、`native-links-tests.log` |
| 共享后端 | 已预编译资源测试后，完整 490 项及四个包 doctest 通过，执行硬限保留 60 秒；`core-native-compile.log`、`rust-tests-resumed.log`、`rust-tests-resumed.exit.txt` |
| 静态检查 | lint、typecheck、前端生产 build、Rust workspace 格式与 diff 检查通过；保留既有 chunk 体积提示；`lint-v2.log`、`typecheck-v2.log`、`frontend-build.log`、`fmt-resumed.log` |
| 文档 | 5,313 个本地链接检查通过；`docs-v2.log` |

Windows release 测试包的源码提交、文件核对及实测体积以包内
`BUILD-INFO.json` 和对应测试目录的 `DELIVERY-VERIFIED.json` 为准。
Windows GUI 人工验收、干净机器及 macOS 实机验收待执行。
历史来源缺失导致的宽集回归问题仍按下方记录保留，本次未重跑历史全量内容检查。

## 单内置词典与内置 CEFR（PR #308，2026-12-30）

内置 CEFR 响应允许在未导入用户文件时返回等级；词条、义项与数量仍须匹配请求。
`aller` 的动词等级为 A1，名词义项省略等级展示；缺失等级的义项不显示未知提示。用户导入优先，错误替换保留旧文件，
移除导入后恢复内置等级。应用目录、原生查询与 Windows/macOS 打包仅提供
`builtin-core`（Lexique FR–EN–ZH）；自选 MDX 上限为 17 份。
FreeDict 法中小样、法英 MDX 及变位英语释义不再随应用交付，完整变位表保持可用。
历史来源 ID、摘要、笔记、评分和用户 MDX 文件保持；旧目录读取只过滤退役来源，
历史备份继续按既有导入与恢复路径接收。

本机证据位于 `target/issue-308-followup/`，平台为 Windows x64。

| 验证 | 结果与证据 |
| --- | --- |
| CEFR 与单核心界面 | 38 项相关回归通过，覆盖内置 A1、未知义项、错误响应、导入优先、来源保存、17 份 MDX 与失败保持；`ui-focused-green.log`、`ui-capacity-green.log` |
| 缺失等级的义项标题 | 核心词典与 CEFR 界面 24 项回归通过，缺失等级时标题仅显示词性，已知 A1、例句、来源与读取失败提示保持；lint、typecheck、生产 build 通过；`target/issue-308-cefr-display/ui-green.log`、`lint.log`、`typecheck.log`、`build.log` |
| 原生 CI 测试资源 | 原生 CI 使用 `pnpm rust:test:build` 显式准备测试夹具后预编译，完整后端 490 项与四个包 doctest 通过，保留 60 秒执行硬限；`target/issue-308-cefr-display/rust-precompile.log`、`rust-tests.log`。FreeDict 测试夹具不进入应用包 |
| 完整界面 E2E | 提交 `c37407da`：976 项中 975 项在全套通过；三语言／三主题的表达播放用例达到 30 秒测试上限后，单独复验 23.1 秒通过；`e2e-all-final.log`、`conjugation-speech-retry.log` |
| 前端静态检查 | lint、typecheck、生产 build 通过；`lint-final.log`、`typecheck-final.log`、`frontend-build-final.log` |
| 构建与打包入口 | 桌面入口 12 项、Windows 便携包 29 项、macOS 打包 6 项通过；包含重建时移除退役资源及单核心包检查；`build-args-green.log`、`portable-tests.log`、`macos-package-tests.log` |
| 原生 release 构建 | `pnpm desktop:build --no-bundle` 通过；`prepackage-build.log` |
| 完整变位资源 | 39 项原有回归通过；更新后的英语不可用与资源复用回归分别通过，完整表与多词形匹配保持；`conjugation-tests.log`、`conjugation-green.log`、`conjugation-tables-final.log` |
| 原生学习与资源 | release 宿主预编译后，CEFR 2 项、词典目录 13 项、备份恢复 7 项、笔记导入 41 项及 Markdown 12 项通过，各组执行硬限为 60 秒；`native-precompile.log`、`native-*.log` |
| 原生备份 | 23 项通过，包含 v1–v6 快照、退役来源目录和学习数据保持；`native-backup.log` |
| 共享后端 | 独立预编译后，完整后端 490 项与四个包的 doctest 通过，执行硬限保留 60 秒；`rust-precompile-final.log`、`rust-final.log` |
| 格式与 diff | workspace、原生 rustfmt 与 `git diff --check` 通过；`fmt-final.log`、`native-fmt-final.log` |
| 文档 | 684 份文档、5,313 个本地链接检查通过；`docs-delivery.log` |

GUI、干净机器和 macOS 实机仍由人工验收；浏览器夹具与原生 SQLite 检查各自证明
对应边界。正式发行、全量核心内容及三轮语言审核不属于本轮验收。
回滚须将应用与内置资源一并还原，并使用升级前备份；保留当前学习快照以免覆盖
新增学习记录。旧版目录读取器不接受仅核心的目录清单。

## 第十至十二批核心内容（#334–#336，2026-12-31）

Windows x64；分支 `feat/304-content-0010-0012`，输入基线
`d7be6caf52d8ea00962457405917157a699cc01b`。三批分别覆盖 `attraper`–`autoroute`、
`autour`–`axe`、`aérer`–`barbecue`，共 149 个词头、187 个真实义项、189 条三语例句；
新增 91 个义项，保留 96 个原义项及原来源、等级、三条既有例句和全部冻结绑定。
批次外 6,932 个词头保持。权威源为 4,493 已准入义项、4,082 待建设词性组。

`aube/PRE`、`autre/ADV`、`autrefois/PRO:ind`、`autres/ADJ:num` 经独立正文核验确认为
来源误标，`decisions.pos_exclusions` 保存明确决定与证据；冻结行位、词元来源、
绑定和真实义项保持。运行报告单列四个排除组，不计为完整义项。
见[来源排除记录](evidence/core-304-pos-exclusions.md)。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保存 | 三批 187 义项、189 条三语例句全部通过；原字段和批次外条目保持；`batches-0010-0012-validation.json` |
| 独立内容复核 | 三批最终复核均 PASS，零内容阻断；`batch-0010-content-recheck.md`、`batch-0011-content-recheck.md`、`batch-0012-content-recheck.md` |
| 来源误标与代码 | 两份定点正文报告及小范围代码审核 PASS；保留冻结 8,604 行位；`batches-0010-0011-admission.md`、`batch-0011-pos-admission.md`、`pos-exclusion-code-review.md` |
| 源与批次 | `pnpm test:core:scope` 的 16 项源测试、13 项批次测试及 `pnpm core:scope:validate` 通过；`batches-0010-0012-core-scope-tests.log`、`batches-0010-0012-scope-validation.log` |
| 资源与读取器 | `pnpm rust:test:build` 通过；`pnpm test:rust` 的 492 项测试与四包 doctest 通过，保留后端硬 60 秒执行限制；`batches-0010-0012-rust-test-build.log`、`batches-0010-0012-rust-tests.log` |
| 文档 | 文档及本地链接检查通过，`git diff --check` 通过；`batches-0010-0012-docs.log` |

查询回归预期包含本轮新增的 `avoir/NOM`、`avec/ADV`、`aussi/CON` 与
`aujourd'hui/NOM` 冻结行位；完整字段、顺序及别名查询断言继续通过。

SQLite 为 25,710,592 字节，低于临时 128 MiB 上限；体积优化后续单独处理。
本机完整日志在 `target/issue-304-execution/`。构建期复核不替代正式 R1/R2/R3；
全量完成门、聚合门、入口门及根 #304 保持开启。CI 由用户手动重跑，macOS 实机、
原生 UI 和发行制包仍按各自门槛验收。

## 第十三至十五批核心内容（#337–#339，2026-12-31）

Windows x64；分支 `feat/304-content-0013-0015`，输入基线
`3c00045f216af01423ada3238749a7b724721110`。三批共 149 个词头、190 个真实义项、
191 条三语例句，新增 91 个义项，保留 99 个原义项及
1 条原例句、原来源、等级和全部冻结绑定。批次外 6,932 个词头保持。
权威源为 4,584 已准入义项、3,990 待建设词性组。

`border/NOM` 为确证来源误标；[排除记录](evidence/core-304-pos-exclusions.md)
保留具体原词形、固定版正文证据和冻结行位。真实 `bonne/ADV` 仅按固定短语元素
准入，`boucher/ADJ` 保留关系形容词义，`bonsoir/INT` 保留真实冻结绑定。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保存 | 190 义项、191 条三语例句通过；原字段和批次外条目保持；`batches-0013-0015-validation.json` |
| 独立内容复核 | 三批最终报告均 PASS；报告文件由整合记录 `content_review_reports` 指定 |
| INT、PRO 和冻结行读取 | 独立代码复核 PASS；真实 INT/4590、PRO/4790 与 4088、8604 接受，8605 和未知 POS 拒绝；`int-pro-frozen-row-code-review.md` |
| 测试自动化 | 无本机任务证据目录的 Python/Node 回归通过；`test:core:schema` 接入源检查和 CI；`int-frozen-row-clean-green.json` |
| 源与清单 | `pnpm test:core:scope` 的 17 项源测试、13 项批次测试和 1 项 Node schema 测试，以及 `pnpm core:scope:validate` 通过 |
| 资源与后端 | `pnpm rust:test:build`、`pnpm test:rust` 的 493 项测试及四包 doctest 通过；后端硬 60 秒执行限制保持 |
| 前端与格式 | INT、PRO 修改的 lint、typecheck、build、rustfmt 通过，记录在 `pro-reader-checks.json` 和 `pro-reader-rustfmt.log` |

核心 SQLite 为 26,681,344 字节，低于临时 128 MiB 上限。完整日志保存在
`target/issue-304-execution/`；文档、本地链接和 diff 检查在交付记录中单列。

旧前端会因一个 INT、PRO 或超 4087 行位拒绝整份查询／词汇响应；旧快照读取器会因包含
新值的学习 digest 拒绝整份快照，相关同步 checkpoint 导入也会拒绝。应用回退须使用
匹配的旧资源及旧读取器可读的升级前备份；保留当前学习数据和新版备份，不执行实际迁移或恢复。
原生 UI、实际快照恢复、macOS 实机和发行制包仍待各自验收。正式 R1/R2/R3、
全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 重跑由用户手动处理。

## 第十六至十八批核心内容（#340–#342，2026-12-31）

Windows x64；分支 `feat/304-content-0016-0018`，输入基线 `ea36edc58b1409cafe01a965b746288d236ffb34`。
三批共 161 个词头、192 个真实义项、192 条三语例句，
新增 106 个义项，保留 86 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 6,920 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 192 个义项均有完整三语例句；`batches-0016-0018-validation.json` |
| 独立内容验证 | 三批最终报告均 PASS；整合记录指定实际报告文件 |
| 源与清单 | 17 项源测试、13 项批次测试、1 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 27,729,920 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

INT、PRO 和扩展冻结行位继续需要配套读取器；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 第十九至二十一批核心内容（#343–#345，2026-12-31）

Windows x64；分支 `feat/304-content-0019-0021`，输入基线 `34392cf5ce2ed13f0d11fe972aa496f0a4e74636`。
三批共 163 个词头、190 个真实义项、190 条三语例句，
新增 83 个义项，保留 107 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 6,918 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 190 个义项均有完整三语例句；`batches-0019-0021-validation.json` |
| 独立内容验证 | 三批最终报告均 PASS；整合记录指定实际报告文件 |
| 源与清单 | 17 项源测试、13 项批次测试、1 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 28,712,960 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

INT、PRO 和扩展冻结行位继续需要配套读取器；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 第二十二、二十三及二十五批核心内容（#346、#347、#349，2026-12-31）

Windows x64；分支 `feat/304-content-0022-0024`，输入基线 `620b56c1c74cb2351acbae9d4b75161a5e2d4330`。
三批共 160 个词头、191 个真实义项、191 条三语例句，
新增 86 个义项，保留 105 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 6,921 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 191 个义项均有完整三语例句；`batches-0022-0023-0025-validation.json` |
| 独立内容验证 | 三批最终报告均 PASS；整合记录指定实际报告文件 |
| 源与清单 | 17 项源测试、18 项批次测试、1 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 29,696,000 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

INT、PRO 和扩展冻结行位继续需要配套读取器；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 第二十六批核心内容（#350，2026-12-31）

Windows x64；分支 `feat/304-content-0026`，输入基线 `43b74944dc1ebe439d97b695a8de3f0b1178e3cc`。
本批共 50 个词头、65 个真实义项、65 条三语例句，
新增 29 个义项，保留 36 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 7,031 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 65 个义项均有完整三语例句；`batches-0026-validation.json` |
| 独立内容验证 | 两个分部最终报告均 PASS；精确覆盖全部65项；整合记录指定实际报告文件 |
| 分部输入与任务关系 | 清单及 tasks.json 同步64项与1项分部输入；任务键、冻结范围和依赖边保持 |
| 精确查询与格式 | comment 查询覆盖原133–135行及新增名词行4939；Rust格式检查通过 |
| 源与清单 | 17 项源测试、18 项批次测试、1 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 30,035,968 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

INT、PRO 和扩展冻结行位继续需要配套读取器；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 第二十四批核心内容（#348，2026-12-31）

Windows x64；分支 `feat/304-content-0024-final`，输入基线 `002aec287a9770849275e058295a7e7e2760d873`。
本批共 48 个词头、64 个真实义项、64 条三语例句，
新增 37 个义项，保留 27 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 7,033 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 64 个义项均有完整三语例句；`batches-0024-final-validation.json` |
| 独立内容验证 | 本批独立复核 PASS；精确覆盖全部64项；整合记录指定实际报告文件 |
| 源与清单 | 17 项源测试、18 项批次测试、1 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 30,363,648 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

INT、PRO 和扩展冻结行位继续需要配套读取器；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 第二十七批核心内容（#351，2026-12-31）

Windows x64；分支 `feat/304-content-0027`，输入基线 `9460380edfcbbd7a6e2d95f3f9918464436f8ebb`。
本批共 50 个词头、216 个真实义项、219 条三语例句，
新增 192 个义项，保留 24 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 7,031 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 216 个义项均有完整三语例句；`batches-0027-validation.json` |
| 独立内容验证 | 四个固定范围独立复核 PASS；精确覆盖全部216项和219例句；整合记录指定实际报告文件 |
| 源与清单 | 17 项源测试、19 项批次测试、1 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 31,596,544 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

INT、PRO 和扩展冻结行位继续需要配套读取器；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 第二十八批核心内容（#352，2026-12-31）

Windows x64；分支 `feat/304-content-0028`，输入基线 `b96aad4da020e1b1b7af54c80b40ded01d90b7f1`。
本批共 56 个词头、165 个真实义项、165 条三语例句，
新增 134 个义项，保留 31 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 7,025 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 165 个义项均有完整三语例句；`batches-0028-validation.json` |
| 独立内容验证 | 四个固定范围独立复核 PASS；精确覆盖全部165项和165例句；整合记录指定实际报告文件 |
| 源与清单 | 17 项源测试、19 项批次测试、2 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 32,489,472 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

已批准 concernant / ADJ 的8,605行位补充，原有身份与绑定保持。上限8,604的旧读取器拒绝含新增义项的整份响应。
应用与资源须配套升级；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 第二十九批核心内容（#353，2027-01-01）

Windows x64；分支 `feat/304-content-0029`，输入基线 `bf20ef53f8f14e13a680bf524accbb7737e85803`。
本批共 57 个词头、221 个真实义项、222 条三语例句，
新增 199 个义项，保留 22 个原义项和 0 条原例句，
原核心字段、来源、等级及全部冻结绑定保持；批次外 7,024 个词头保持。

| 检查 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保护 | 221 个义项均有完整三语例句；`batches-0029-validation.json` |
| 独立内容验证 | 四个固定范围64/54/52/51项完整独立复核 PASS；精确覆盖全部221项和222例句，230个来源候选全部裁决；整合记录指定实际报告文件 |
| 源与清单 | 17 项源测试、19 项批次测试、2 项 Node schema 测试及全量清单检查通过 |
| 资源与后端 | 资源预编译、493 项后端测试和四包 doctest 通过；硬 60 秒执行限制保持 |

核心 SQLite 为 34,381,824 字节，低于临时 128 MiB 上限。日志保存在 `target/issue-304-execution/`。
文档、本地链接及 diff 检查在交付记录中单列。

现有8,605行位读取边界、全部身份与绑定保持。上限8,604的旧读取器拒绝含新增义项的整份响应。
应用与资源须配套升级；应用回退使用匹配旧资源及旧读取器可接受的
升级前备份，保留当前学习数据和新版备份。本次没有学习数据迁移或恢复。
正式 R1/R2/R3、全局完成门、聚合门、入口门及根 #304 保持 OPEN；CI 由用户手动处理。

## 核心资源临时容量扩充（#304，2026-12-31）

内容扩充期间，构建质量契约、生成报告与 Rust 核心读取器统一采用 128 MiB
资源上限。超过原 24 MiB 的有效 SQLite 可以继续查询，资源校验、4 MiB 响应上限、
字段约束和学习数据库保持。资源体积优化后续单独处理。

Windows x64 的焦点回归通过：以实际核心资源添加 SQLite 填充页，验证大于
24 MiB 的完整资源可查询 `être`，校验不一致仍拒绝。本机证据为
`target/issue-304-execution/capacity-regression-after.log`；workspace rustfmt 通过。
28 项源与批次测试、全量源和清单校验、资源预编译、492 项后端测试与四个包的
doctest 通过，后端硬 60 秒执行限制保留；文档的 684 份材料、5,314 个本地链接
检查通过。完整命令日志位于同目录的 `capacity-*.log`。
扩大后的资源需配套新读取器；回退应用时同时恢复旧核心资源，学习数据无需迁移。
原生 UI、macOS 实机及发行制包仍需分别验收；CI 由用户手动处理。

## 第七至九批核心内容（#331–#333，2026-12-31）

Windows x64；分支 `feat/304-content-0007-0009`，输入基线
`163ea8ab794aa0355ef8f6ef540c2a8c8ae956d3`。第七批 `anxiété` 至 `archéologique`
为 60 词头／64 义项，第八批 `archéologue` 至 `assassinat` 为 51 词头／64 义项，
第九批 `assassiner` 至 `attrape` 为 58 词头／64 义项，每义项均有一条三语例句。
合计新增 104 个义项，保留 88 个原义项的核心字段、来源、身份、预分配绑定、
已有等级和例句，批次外 6,912 个词头保持。权威源包含 4,402 个已准入义项与
4,177 个待建设词性组。SQLite 为 24,748,032 字节，低于 24 MiB 上限，
剩余 417,792 字节；后续批次须逐批实测资源边界。

| 验证 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保存 | 三批全部 192 个义项、192 条三语例句通过，批次外条目与原核心保持；`batches-0007-0009-validation.json` |
| 独立内容复核 | 三批均 PASS，零内容阻断；`batch-0007-content-validation.md`、`batch-0008-content-recheck.md`、`batch-0009-content-recheck.md`；第九批两条中文译文按审核明确建议校正，见 `batch-0009-parent-minor-corrections.json` |
| 源与批次 | `pnpm test:core:scope` 的 15 项源测试、13 项批次测试及 `pnpm core:scope:validate` 通过；`batches-0007-0009-core-scope-tests.log`、`batches-0007-0009-scope-validation.log` |
| 构建与原生读取器 | `pnpm rust:test:build` 通过；`pnpm test:rust` 的 491 项测试及四个包的 doctest 通过，保留硬 60 秒执行限制；`batches-0007-0009-rust-test-build.log`、`batches-0007-0009-rust-tests.log` |
| 文档 | `pnpm test:docs` 的 684 份文档、5,314 个本地链接检查通过；`batches-0007-0009-docs.log` |

完整证据位于本工作区 `target/issue-304-execution/`。`arrondissement` 词头的
FLELex A1 不赋给数学取整义，新义项等级保持 `null`；新字段来源链接保留贡献分支，
发布与工单验收使用固定提交。第九批四项非阻断措辞建议留待正式审核。
全量内容、正式 R1／R2／R3 及全局门尚未完成。本轮未运行原生 UI、macOS 实机
或发行制包；CI 重跑由用户手动处理。应用回退须同时恢复旧核心资源，学习数据库保持。

## 核心内容与审核任务原生关系（#304，2026-12-31）

GitHub 已发布全部 135 张内容票、405 张审核票、四个全局门、十二个聚合门与
九个入口门，共 565 张任务与门工单，另保留根任务 #304。
独立回读审计通过：565 条原生层级边、966 条原生阻塞边全部存在，
每节点最多 45 条入边或出边，错误与缺失边均为零。

截至本次图审计，#325–#330 六张内容票已按固定提交验收关闭；
#328–#330 对应提交 `163ea8ab794aa0355ef8f6ef540c2a8c8ae956d3` 与
[PR #878](https://github.com/zardonc/lexique/pull/878)。根任务、全部正式审核票、
全局门、聚合门及入口门保持开启。#869–#877 分别将前阶段全局门连接至
每组 45 张审核票，须在前阶段完成且验收确认后关闭。

本机证据位于 `target/issue-304-execution/publication/`：
`fanout-audit-summary.json`、`fanout-publication-summary.json` 与
`audit-fanout.mjs`；固定提交闭票证据见
`target/issue-304-execution/batches-0004-0006-close-receipts.json`。
构建期内容复核不替代正式 R1／R2／R3。CI 重跑由用户手动处理。

## 第四至六批核心内容（#328–#330，2026-12-31）

Windows x64；分支 `feat/304-content-0004-0006`，输入基线
`5a92345939054fcf4142e023207a7fe44079d783`。第四批 `aide-soignant` 至 `allongé`
为 50 词头／64 义项／65 三语例句；第五批 `allumer` 至 `aménager` 为
54 词头／64 义项／64 三语例句；第六批 `américain` 至 `anxieux` 为
49 词头／64 义项／64 三语例句。合计新增 119 个义项，保留 73 个原义项的
核心字段、来源、固定身份与预分配绑定，以及批次外 6,928 个词头。
`aller` 原有 A1 等级与例句保留。权威源包含 4,298 个已准入义项与
4,281 个待建设词性组；构建 SQLite 为 23,732,224 字节，低于 24 MiB 上限。

| 验证 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保存 | 三批全部 192 个义项、193 条三语例句通过，原核心与批次外条目保持；`batches-0004-0006-validation.json` |
| 独立内容复核 | 三批均 PASS，无未解决内容阻塞；`batch-0004-content-recheck.md`、`batch-0005-content-recheck.md`、`batch-0006-content-final.md` |
| 源与批次 | `pnpm test:core:scope` 的 15 项源测试、13 项批次测试及 `pnpm core:scope:validate` 通过；`batches-0004-0006-core-scope-tests.log`、`batches-0004-0006-scope-validation.log` |
| 构建与原生读取器 | `pnpm rust:test:build` 通过；`pnpm test:rust` 的 491 项测试及四个包的 doctest 通过，保留硬 60 秒限时；`batches-0004-0006-rust-test-build.log`、`batches-0004-0006-rust-tests.log` |
| 文档 | `pnpm test:docs` 的 684 份文档、5,314 个本地链接检查通过；`batches-0004-0006-docs.log` |

完整证据位于本工作区的 `target/issue-304-execution/`。全量内容建设及正式
R1／R2／R3 尚未完成，构建复核不替代正式审核或全局完成门。本轮未执行
原生 UI、macOS 实机或发行制包；CI 重跑由用户手动处理。
应用回退须同时恢复旧核心资源，不改动学习数据库。

## 第二、三批核心内容（#326、#327，2026-12-31）

Windows x64；分支 `feat/304-content-0002-0003`，输入基线
`6ceb5fa9eeb814a97e975f35bd88c5f8a2c4d46f`，本机证据位于
`target/issue-304-execution/`。第二批覆盖 `accumuler` 至 `adorable`
的 54 个词头、64 个义项与 66 条三语例句；第三批覆盖 `adorer` 至 `aide`
的 57 个词头、64 个义项与 64 条三语例句。合计新增 78 个义项，保留
50 个原义项的核心字段、来源、固定身份与预分配绑定，以及批次外 6,970 个词头。
权威源包含 4,179 个已准入义项、4,400 个待建设词性组。
构建 SQLite 为 22,700,032 字节，低于 24 MiB 上限。

| 验证 | 结果与本机证据 |
| --- | --- |
| 逐义项覆盖与保存 | 两批全部义项及三语例句通过，原核心与批次外条目保持；`next-batches-validation.json` |
| 独立内容复核 | 第二批 54 词头／64 义项／66 例句 PASS；第三批 57 词头／64 义项／64 例句 PASS，均无内容阻塞；`batch-0002-content-final.md`、`batch-0003-content-validation.md` |
| 源与批次 | `pnpm test:core:scope` 的 15 项源测试、13 项批次测试和 `pnpm core:scope:validate` 通过；`next-core-scope-tests.log`、`next-scope-validation.log` |
| 构建与原生读取器 | `pnpm rust:test:build` 通过；`pnpm test:rust` 的 491 项测试和四个包的 doctest 通过，保留硬 60 秒限时；`next-rust-test-build.log`、`next-rust-tests.log` |
| 文档 | `pnpm test:docs` 的 684 文档、5,314 个本地链接检查通过；`next-docs.log` |

全量内容与正式 R1／R2／R3 尚未完成，构建复核不能替代正式审核或全局完成门。
新增出处链接随内容分支推送；本轮未执行原生 UI、macOS 实机或发行制包。
应用回退须同时恢复旧核心资源，不改动学习数据库。

## 第一批核心内容（#325，2026-12-31）

Windows x64；分支 `feat/304-content-0001`，权威源 `core-source-304-v1`，
本机证据位于 `target/issue-304-execution/`。第一批 `content-304-0001` 覆盖
`a` 至 `accueillir` 的 56 个词头、64 个义项与 64 条三语例句，新增 39 个义项。
当前源包含 4,101 个已准入义项、4,478 个待建设词性组。
原有 25 个义项的核心字段与出处、固定身份、预分配绑定及批次外 7,025 个词头保持。
构建 SQLite 为 21,872,640 字节，低于 24 MiB 运行资源上限。

| 验证 | 结果与本机证据 |
| --- | --- |
| 逐义项内容与保存 | 56 词头、64 义项、64 条例句均通过；每条例句的法语、英语和中文非空，原 25 义项及批次外条目保持；`batch-0001-validation.json` |
| 独立内容复核 | 全部 64 义项与三语例句逐项通过，零未解决内容阻塞；核验 39 新义项的词性、名词性别、释义、来源与未知等级；`batch-0001-content-recheck.md`、`batch-0001-content-recheck.json` |
| 权威源与批次 | `pnpm test:core:scope` 的 15 项源测试、13 项批次测试通过；`pnpm core:scope:validate` 通过；包含第二义项缺例句、缺译文、未完成词性拒绝；`core-scope-tests-final.log`、`scope-validation-final.log` |
| 资源与原生读取器 | `pnpm rust:test:build` 通过；读取器接受已预分配行位至 8,604，拒绝越界；新行位的真实 SQLite 查询返回三语例句；`rust-test-build-final.log`、`rust-tests-final.log` |
| 后端与编译 | 独立预编译后 `pnpm test:rust` 的 491 项测试及四个包的 doctest 通过，保留硬 60 秒执行限时；Rust 格式与 `pnpm wasm:build` 通过；`rust-tests-final.log`、`rust-fmt-final.log`、`wasm-build.log` |
| 文档 | `pnpm test:docs` 链接与格式检查通过；`docs-final.log` |

本轮为第一批内容建设与独立构建验证。全量内容及正式 R1／R2／R3 尚未完成，
不能以本轮复核关闭任何正式审核或全局门。新增来源链接随内容分支发布。
未执行原生 UI、macOS 实机或发行制包；应用回退须同时恢复旧核心资源。

## 全量核心范围与唯一源（#304）

Windows x64；实现提交 `ed0320d0`，权威源 `core-source-304-v1`，本机证据位于 `target/issue-304/`。
冻结范围为 7,081 词头、4,062 已准入义项及 4,517 待建设词性组，
135 内容批次及 544 个内容／审核任务与完成门；详见[范围清单](core-scope-304.md)。
当前运行库保持全部旧 CoreSense 载荷、稳定 ID、25 个等级与 18 条三语例句。
SQLite 为 21,385,216 字节；批次最大实际输入 281,376 字节，最大预计输入
503,233 字节，均低于 512 KiB。范围等级 3,116 词头只属于后续内容输入。

| 验证 | 结果与本机证据 |
| --- | --- |
| 权威源与运行集成 | 当前冻结源 14 项通过，包含全部 4,062 载荷与旧准入输入逐项相等、原 ID、注释排除、预分配行位、完整 CoreSense／出处契约、协议前缀大小写、性别来源对应、字段阈值及非法输入保留旧库；`source-scheme-final.log` |
| 固定批次及审核依赖 | 11 项通过；135 批次精确覆盖、同词头不拆分、补内容不漂移、预算超限拒绝、全局三轮完成门；`batches-contract-final.log` |
| 源／派生清单 | 完整源及固定清单校验通过，独立输入成功导出；`source-scheme-validation.log`、`manifest-scheme-final.log`、`export-final.log` |
| CI 核心资源入口 | CI 与桌面构建使用同一权威源；核心集成测试独立预编译后 8 项通过，执行硬限 60 秒；`manual-source-prepare.log`、`manual-core-test-build.log`、`manual-core-tests.log` |
| 旧核心与首批补充 | 20 项核心及 2 项补充回归通过；`core-suite.log` 中相应模块 |
| 共享 Rust 后端 | 先执行 `pnpm rust:test:build`，更新后的核心测试单独预编译；`pnpm test:rust` 490 项通过，保留硬 60 秒上限；`rust-tests-build.log`、`rust-core-build.log`、`rust-tests-final.log` |
| 编译与静态检查 | Rust workspace check、rustfmt、前端 lint／typecheck／生产 build 通过；`rust-check.log`、`rust-fmt.log`、`lint.log`、`typecheck.log`、`frontend-build.log` |
| 便携打包 | 29 项通过，保留核心补充与独立通知；`packaging-tests.log` |
| Windows 人工验证包入口 | 接受当前权威资源 `core-source-304-v1`，保留原有文件清单、资源摘要及二进制匹配校验；31 项便携打包测试通过，含权威版本进入 ZIP 与未知版本拒绝；`manual-packaging-tests.log` |
| Windows 原生 CEFR | release 测试宿主单独预编译后，2 项通过；保持导入优先、未命中未知、原子替换、重启和移除行为，执行限时 60 秒；`native-build-final.log`、`native-cefr-final.log` |
| 文档 | 链接与格式检查通过；`docs-scheme-final.log` |
| 历史全量内容回归 | 424 项执行，22 失败、106 错误、4 跳过；部分旧来源原始快照缺失，宽集未通过。当前冻结源另以 14 项集成独立复验通过；`core-suite.log`、`source-scheme-final.log` |

187 个候选及旧报告中的 592 扩展组保持待核实，扩展逐项清单／审核证据尚未恢复。
全量内容建设和三轮语言审核未执行；R1 必须等待全量内容完成门。
冻结的未来行位保持；当前 Rust 读取器只接受前 4,087 行的已完成义项，
超出该范围的内容在运行构建前明确拒绝并保留原库，须随全量内容建设扩展读取器。
本票不修改学习数据库或接口，资源更新沿用既有摘要、笔记和评分保持路径。
界面交互未变化，浏览器全套未重复执行；GUI、干净机器、macOS 和正式发行未验收。

## 首批核心等级、例句与学习流程（#303）

功能实现基线为 `3cf89e97347f245727a4e2b40113294b22989aa0`，平台为 Windows x64。
最终内容 `core-content-303-v2` 含 34 个已准入义项、25 个官方等级、18 条三语例句，
含新增官方来源与未知等级回归；本机执行清单记录其最终代码提交。
具体结构、来源与规模见[首批核心内容](core-content-303.md)。
本机证据保留在 `target/issue-303/`。

| 验证 | 结果与证据 |
| --- | --- |
| 前端 | lint、typecheck、生产 build 通过；全套 Playwright 972 项通过，`lint.log`、`typecheck.log`、`build.log`、`e2e-all.log` |
| CEFR 随包设置 | 官方许可允许非商业再分发；等级已编入应用并随资源提供，设置移除重复下载按钮。最新 lint、typecheck、build 通过，CEFR 设置／显示 5 项和核心查询／摘录／学习保存 29 项通过；`flelex-permission.html`、`lint-final.log`、`typecheck-final.log`、`build-final.log`、`cefr-settings-green.log`、`core-ui-final.log` |
| 核心构建 | `test_core_pilot` 与 `test_core_content` 22 项通过；最终内容的构建／校验及补充模块 2 项重验通过；非法输入不替换既有资源；`python.log`、`content-v2.log`、`core-prepare-v2.log` |
| 来源／许可校验 | 等级限定官方 FLELex 来源及 NC-SA 许可，例句绑定已准入义项来源及许可；接受同一 CC 许可的官方等价链接。最终 22 项 Python 回归与实际内容构建通过，错误许可、许可 URL 或来源 URL 均保留旧资源；`license-validation-content.log`、`license-validation-core-pilot.log`、`license-validation-resource.log` |
| 共享后端全套 | 最终内容先预编译，再运行 `pnpm test:rust`：490 项通过、0 项忽略，V03 按原预算通过，执行硬限仍为 60 秒；`rust-build-v2.log`、`rust-v2.log` |
| 便携打包 | 29 项通过，包含补充内容与通知进入 ZIP 的实际文件校验；`packaging.log` |
| Windows SQLite | 最终核心集成 8 项通过，包含官方等级／未知项的生成目录回归，以及真实库收藏、笔记、评分后替换资源并重启，摘要／笔记／进度完整保持；`rust-v2.log` |
| Windows 原生 CEFR | 预编译原生测试程序后运行 2 项通过，覆盖导入优先、未命中保持未知、错误替换保留文件、重启与移除；`native-cefr-execution.log` |
| 可移植核心 | rustfmt 检查、WASM 编译通过；`rust-fmt.log`、`wasm.log` |
| 来源绑定与规模 | 25 个非空等级逐项匹配已准入官方快照原始行、既有词性映射及用户导出值，18 条三语例句核对所选定义；`measurement.json`、`content-author/source-selection.json` |
| 文档 | 跟踪文件链接检查通过；`docs-final.log` |

本次文档更新确定资源交付政策：完整来源快照与审核证据归档至仓库路径
`resources/core-pilot-79/source-evidence.zip`；应用包仅保留 `core.sqlite3`、等级与例句资源及最小许可／署名通知，
设置本地入口为“许可与署名”，来源和审核链接指向对应版本的仓库记录。
归档内容、构建校验读取归档及运行时不自动解压的验证单独记录。上表历史打包验收记录保持原样，
不作为本次政策或实现的验证结果。

历史资源宽检查共 406 项，存在 21 项失败、106 项错误及 4 项跳过。
其中 124 项失败／错误指向旧工作树中缺失的来源捕获文件；其余三项在起点提交
`e98d3b01c65825f3a8c678542111477c6b8daee9` 的构建代码下复现相同名词性别绑定错误。
见 `python.log`、`baseline-historical.log`。这些历史检查不作为已通过结果。

本轮未执行更新后的完整桌面包 GUI、干净机器、macOS 或正式发行验收。
浏览器夹具与原生 SQLite／CEFR 检查分别证明其对应边界。

## 外置 Cargo 产物 CI 配置修复（#298、#299）

三份工作流的五处 job 级 `env` 在工作流创建时引用 `runner.temp`。
该位置允许的上下文中没有 `runner`，本机 actionlint 1.7.12 对五处均报错，
与 `33489104` 的工作流创建失败和空任务清单一致。

backend、Web/BFF、Windows portable 及手动发行的 Windows／macOS job
现在从首个运行步骤把独立最终目录写入 `GITHUB_ENV`。Linux／macOS 使用
`RUNNER_TEMP`，Windows 使用 PowerShell 的 `RUNNER_TEMP` 环境变量；
macOS 保留架构后缀。后续 Cargo、桌面／Web 装配及打包步骤继承相同目录。

本机 actionlint 对三份修复工作流通过。逐项执行实际环境设置语句，覆盖
Linux／Windows shell、含空格的临时路径和两种 macOS 架构后缀，
并以固定 Cargo 的 metadata 核对各最终目录。原始失败和成功日志、环境回执
保存在本机公共缓存根 `evidence/ci-298-299-20261229-210818/`。
托管检查、产物和最终关闭状态见 [#298](https://github.com/zardonc/lexique/issues/298)
与 [#299](https://github.com/zardonc/lexique/issues/299) 的修复交付记录。

Windows portable 的工具回归发现临时目录使用 8.3 短路径时，桌面参数夹具把
短路径与 Cargo 解析后的同一完整路径作字符串比较。已有路径断言在本机短路径
临时目录下复现；夹具现在通过原生 realpath 统一实际目录，继续检查参数分隔符、
含空格的外置目录、profile 和资源拷贝。对应命令和日志保存在上述证据目录。

macOS 的 Cargo 配置夹具使用 `Path.resolve()` 统一临时目录根，保证 `/var`
与 `/private/var` 指向同一目录时，最终路径断言仍核对完整 target／profile。
本机普通与目录别名环境的 portable 回归各 28 项通过，macOS 托管结果见
上述工单的最终提交和运行证据。

## 工单 #297–#302 验收核对（2026-12-29 本机日期）

本次核对 `main` 的源码为 `33489104cde8c49fcd6aacf708a56a4452222561`。
逐票对照原验收条件、已合并实现和保留收据，向六张票补充了逐项证据。

| 工单 | 核对结果 |
| --- | --- |
| [#297](https://github.com/zardonc/lexique/issues/297#issuecomment-8209186790) | 五项条件满足，已关闭；工具链比较和完整 Rust／Windows Release 结果引用原实现头，当前实际 Cargo/rustc 均为 1.101.0 |
| [#298](https://github.com/zardonc/lexique/issues/298#issuecomment-8209260883) | 保持开放；桌面路径和打包验证通过，当前 native／release CI 的工作流创建失败，尚缺有效构建与产物消费结果 |
| [#299](https://github.com/zardonc/lexique/issues/299#issuecomment-8209261454) | 保持开放；默认／外置消费者及 PWA 更新重检通过，当前 Web/BFF／backend CI 的工作流创建失败，尚缺构建及上传结果 |
| [#300](https://github.com/zardonc/lexique/issues/300#issuecomment-8209240449) | 六项条件满足，已关闭；按本票允许记录局限的条件交付工作区隔离，直接共享仍为 `limited` |
| [#301](https://github.com/zardonc/lexique/issues/301#issuecomment-8209241631) | 六项清理与交付记录条件满足，已关闭；复核原清理、保留、构建、打包及计量收据 |
| [#302](https://github.com/zardonc/lexique/issues/302#issuecomment-8209188332) | 六项来源核查与政策记录条件满足，已关闭；Anki 未闭合字段及实际混合资源组织继续按报告交由后续内容验收 |

| 当前源码验证 | 结果 |
| --- | --- |
| `pnpm test:build-args`、`pnpm test:web:artifacts`、`pnpm test:rust:runner` | 分别 12、8、7 项通过 |
| Windows／macOS 打包控制流回归 | 分别 28、5 项通过；macOS 使用隔离原生命令夹具 |
| `cargo fmt --all --check`、`pnpm test:docs` | 通过；首次文档检查覆盖 678 份文档和 5,293 个本地链接 |
| `pnpm web:build`、`node scripts/check-wasm.mjs` | 通过，当前公共最终目录的 WASM 完成 Web 装配与 ABI 执行 |
| PWA 等待 worker 更新 | `WEB_PRODUCTION=1 WEB_BFF=1 WEB_PORT=1496`，实际 Chromium／BFF 夹具执行 `pwa.spec.ts` 的 `a real waiting worker` 用例，1 项通过，总用时 10.8 秒；测试服务已退出 |

原 #299 记录中唯一未通过的 PWA 更新用例在当前源码定向重检通过；原始失败记录
保留其对应的源码和测试范围。完整 197 项 Web、Rust 和原生构建本次未重跑。
完整 Rust、默认／外置构建、Windows 原生与冷暖样本沿用已标明源码基线的保留证据。
本次日志、逐票评论副本及回执位于本机公共缓存根的
`evidence/issue-297-302-closeout-20261229-204857/`。

当前源码的 [scaffold checks](https://github.com/zardonc/lexique/actions/runs/52655312530)、
[BFF checks](https://github.com/zardonc/lexique/actions/runs/52655310848) 和
[release workflow](https://github.com/zardonc/lexique/actions/runs/52655314121)
均为 `completed/failure`，`headSha` 与上述 main 一致，`jobs` 为空。
GitHub 报告工作流文件问题，构建任务尚未开始。#298／#299 保留该缺口，
父规格 #296 的后续收口继续依赖有效 CI 结果。Docker、macOS／ARM64 实机、
真实云服务、完整语音输入与正式发行条件保持各自已记录的验收范围。

## PR #295 首次 Merge 分类与删除对账

验证源码基于 `b40c6f9542582e190c59f71e90970236e283a0c6`。
首次 Merge 合入检查点后重放未被覆盖的待发分类关联操作，再应用后续远端提交，
避免旧检查点恢复已移除的关联。检查点实体复用普通操作的 WASM generation 删除屏障；
成员关系在实体和别名完成对账后安装，已删除 owner 的旧关联不再进入学习投影。
未知缺失身份继续报错，不降低快照校验。

| 验证 | 结果 |
| --- | --- |
| Google Drive／OneDrive 分类移除与分类删除回归 | 修复前 4 项失败，修复后 4 项通过；包含未改动关联、手动同步、新副本读取、分类范围与删除屏障 |
| 原始两条复审复现 | 2 项通过；空分类列表和移除最后一项关联可正确 Merge |
| 分类范围、首次 Merge、快照重放、数据集切换及退役重配相关浏览器回归 | 56 项通过，含 4 项新增回归；实际 IndexedDB／WASM 与双网盘协议夹具 |
| `node --test scripts/test-web-sync.mjs` | 24 项通过 |
| `pnpm lint`、`pnpm typecheck` | 通过 |
| `pnpm build`、Web Vite 构建 | 通过；桌面保留既有包体积提示，Web 复用已有 WASM |
| `pnpm test:docs`、`git diff --check` | 通过 |

命令、源码提交及执行日志见[分类修复验证记录](../target/pr295-classification-fixes/README.md)。
本次使用 Windows Edge、实际 IndexedDB 和既有 WASM，网盘传输由协议夹具提供。
持久化结构与协议不变；完整原生往返、真实云账号、物理移动设备和 hosted CI
仍按各自平台验收，现有 WASM、构建产物与用户学习数据保留。

## PR #295 快照重放与首次设置合并（2026-12-29）

本地 `feat/spec-276-web-multicloud` 的未提交修复基于
`9134ec11d881f2af053827b85b768902e4f79ee6`；审阅来源为
`ddba840aa2d87b6421f44b650093a27e351af064`。验证覆盖本地基线及保留补丁，
不代表远端 PR 已包含修复；基线中已有的其他已提交改动保留。

快照安装、同步投影和本地读取共用词汇格式适配，接受可移植格式中合法的空可选字段，
仍拒绝非法来源信息。既有已恢复记录和保存元数据可直接读取，无数据迁移。
导入的保存请求保留原始 Unicode 写法；重放比较统一词头等价编码和缺省可选字段，
仍拒绝实际内容或来源查找键不同的请求。首次 Merge 的检查点设置复用普通操作的
WASM 字段级 HLC 仲裁，较新的本地或云端字段均可胜出并进入已发布检查点。

| 验证 | 结果 |
| --- | --- |
| Windows Edge，实际 IndexedDB 和既有 WASM；新增及相关旧浏览器回归 | 24 项通过，含 7 项新增回归；Google Drive／OneDrive 使用协议夹具 |
| `node --test scripts/test-web-sync.mjs` | 24 项通过，含既有可移植元数据读取及非法来源拒绝 |
| `pnpm lint`、`pnpm typecheck` | 通过 |
| `pnpm build` | 通过；保留现有包体积提示 |
| 桌面目录 `pnpm exec vite build --config vite.web.config.ts --mode web` | 通过；复用既有 WASM，保留现有包体积提示 |

完整命令、日志及本地差异见[修复验证记录](../target/pr295-fixes-20261229/README.md)。
持久化版本和词汇结构不变；旧 Web 版本仍有原重放比较问题，降级前应保留学习快照。
本次未执行完整桌面→Web→桌面原生重放、真实云服务或物理移动设备验收，
未重跑 Rust／原生 CI，历史 V03 预算失败仍未据此解决。现有 WASM 和 `target`
保留原位，未操作用户学习库。

## 第一阶段工具链与缓存交付（#301，2026-12-29）

本机已清理公共根下四个旧 profile 的 20 个 Cargo 中间目录，共 12,035 个文件、
8,179,176,514 字节。清理后原公共区的 38,455 个文件仍在；仓库原 `target` 的
45,087 个文件、旧 Cargo WASM／Windows 程序、资源、历史包、证据、9 个工作树
和 8 份 stash 保留。现用工作区中间缓存与公共最终目录不在清理范围内。
命令、冷／暖样本、保留清单和回退约定见 [#301 交付](evidence/issue-301/README.md)。
Rust/Cargo 固定 1.101.0，后续任务采用工作区隔离和 `targets\lexique` 最终目录；
直接共享模式仍为 `limited`。平台、完整 PWA 更新及语言审核保持单独验收。
清理后的 481 项 Rust 测试、Web/WASM/BFF 构建与一致性、Windows Release、Lite 打包
及隔离原生离线查询／重启通过；工具回归 101 项通过、1 项因缺少语音发行输入跳过。
验证结束公共区占用约 22.25 GB（含新增验证内容），相较清理前净减少约 7.36 GB。

## Rust 1.101.0 与公共最终目录（2026-12-29）

仓库固定工具链与 BFF Docker 编译镜像均为 Rust 1.101.0。Windows x64 已实际使用
Cargo/rustc 1.101.0 构建；后续默认 Cargo 最终目录为
`C:\Users\inthe\IdeaProjects\cargo-build-cache\targets\lexique`，中间目录继续使用公共根下
工作区 hash。Docker 最终目录默认为 `/cargo-build-cache/targets/lexique-bff`。
原有 `lexique\target` 保留原位，未搬移或清理；所记录的 45,043 个文件均仍存在，
旧 Cargo WASM 与旧 Windows Release 程序逐字节不变，旧 Web 准备 WASM 已留存副本。
学习数据及其他项目设置未修改。

| 验证 | 结果与证据 |
| --- | --- |
| 默认目录、覆盖与回退 | Cargo metadata 与桌面产物解析器均指向公共最终目录；环境、显式目录及只读取 metadata 的旧布局回退通过，见 `metadata.json`、`layout.json` |
| Rust 格式、编译与测试 | `cargo fmt --all --check` 通过；先 `pnpm rust:test:build`，再 `pnpm test:rust`；481 项、54 个独立测试程序及四组 doctest 通过，执行硬限仍为 60 秒，见 `rust-receipt.json`、`rust-summary.json` |
| 前端与 Windows Release | lint、typecheck 通过；`pnpm desktop:build --no-bundle --target x86_64-pc-windows-msvc --profile release` 通过，程序实际位于公共最终目录，见 `frontend-receipt.json`、`desktop-receipt.json` |
| WASM、Web 与 BFF | `pnpm bff:build`、排程／学习构建、ABI 及排程／学习／备份一致性通过；新 WASM 为 2,781,459 字节，Cargo、准备文件与 Web 发出文件逐字节相同，Node/Worker bundle 存在，见 `wasm-receipt.json`、`artifacts.json` |
| 公共缓存与清理隔离 | 1.101.0 主探针及 1.99.1 工具链 miss 对照通过，默认报告位于公共最终目录的 `cache-probes/run-cr9a5d_w/`；匹配依赖复用、六类 miss、不同包名同名程序暖构建及并行通过，相同包身份样本仍误复用，`shared_mode=limited`，隔离回退与临时 A 清理／B 保留通过 |
| 打包与原生运行 | Lite 包 60,476,489 字节、188 个文件校验通过，包中程序与公共 Release 程序一致；隔离 SQLite 离线启动、三份词典九次查询、变位 IPC 与重启通过，自有 host／worker／helper 均为零，见 `package.json`、`native-smoke.log`、`native-destination.txt` |
| 工具回归与保留 | `pnpm test:tooling` 为 101 项通过、1 项因缺少已验证语音包／Opus 输入跳过；语音打包回归使用 Cargo metadata 与显式 Windows x64 目标验证资源失败保留交付；旧目录与产物保留检查通过，见 `tooling-summary.json`、`speech-regression.log`、`preservation-after.json` |

本节执行报告位于
`C:\Users\inthe\IdeaProjects\cargo-build-cache\evidence\rust-1.101.0-public-target`，
原生夹具也位于公共缓存区。执行使用原提交 `2225ebf5` 加本次实现内容，业务 Rust／前端
源码未改；构建、产物路径与打包结果均基于新配置验证。
本机没有 Docker，官方镜像标签已核对，容器构建未执行；托管 CI、macOS 实机／DMG、
完整语音发行输入和真实云账户未验证。完整 PWA 更新用例未重跑，原有失败记录保留。

## 公共构建目录与隔离回退（#300，2026-12-29）

Windows x64 使用固定 Rust/Cargo 1.99.1，MSVC 环境已初始化。公共根为
`C:\Users\inthe\IdeaProjects\cargo-build-cache`；默认配置采用
`../cargo-build-cache/{workspace-path-hash}`，本 checkout 的有效中间目录为公共根下
`75\2a4aa884731324`，最终产物仍在 `lexique\target`。
配置优先级、目录约定和回退见[开发说明](development.md#公共-cargo-中间缓存300)。
现有 Cargo/Web WASM 各 2,784,184 字节且逐字节不变，所记录的 138 个 target 子目录均保留；
资源、历史包、证据和学习数据未清理，Vane-Snip 和其他项目设置未修改。

**公共跨项目共享未通过准入，当前启用工作区隔离回退。** 公共依赖在匹配条件下实际复用，
但 Cargo 1.99.1 的同名程序在后续暖构建中可读到另一工作区内容；相同包身份也会误复用。
独立中间目录的冷／暖构建正确，这只集中管理编译目录，不代表默认配置已实现跨项目复用。
1.101.0 仅作为工具链 miss 的已安装对照，没有据此宣称新版修复共享限制。

| 验证 | 结果与证据 |
| --- | --- |
| 临时工作区公共依赖 | `libm 0.2.16`、`arch`、dev、Windows MSVC：首个工作区 `fresh=false`，第二工作区与暖构建 `fresh=true`；完整命令、产物路径、两套实际 Cargo/rustc 版本和生成源码见 `probes/run-qxrckw4y/report.json` |
| miss 条件 | 依赖改为 `0.2.15`、新增 `force-soft-floats`、release、wasm32、`-Cdebuginfo=1`、Cargo/rustc 1.101.0 各样本均 `fresh=false`；源位置也可能限制复用，未承诺任意项目通用 |
| 同名最终程序与并行 | 不同包名的首次输出及并行输出正确，公共目录出现明确锁等待；之后重建 A 读到 `flags`，相同包身份的 B 读到 A，共享模式记为 `limited`；隔离回退两项目冷／暖输出均正确 |
| 单项目清理隔离 | 新建系统临时 A/B 使用相同包身份及独立 hash 中间目录；只清理 A 的新建编译产物，B 程序逐字节保留且输出正确，资源、证据与中间目录哨兵均保留；完整路径、命令及归属检查见 `probes/run-qxrckw4y/cleanup-report.json` |
| 配置、回退及最终目录 | 仓库配置、环境、CLI 的优先级通过；切换中间目录到原 target 的回退通过；单独改变最终目录不改变中间目录，见 `priority.json` |
| 桌面 Release | 最终隔离配置下 `pnpm desktop:build --no-bundle --target x86_64-pc-windows-msvc --profile release` 冷构建通过；保留既有 18 项编译警告，见 `desktop-cold.log` |
| Web/WASM/BFF | `pnpm bff:build`、排程／学习构建、WASM ABI、排程／学习／备份一致性全部通过；发出的 WASM 与 Cargo 文件一致，34 个 Web 生产文件与 #299 保留产物逐字节相同，Node/Worker bundle 存在，见 `wasm.log`、`artifacts.json` |
| Rust 测试 | 先 `pnpm rust:test:build`，再 `pnpm test:rust`；481 项通过，54 个程序各执行一次及四组 doctest 通过，测试程序从公共中间目录的 Cargo JSON 发现；执行硬限保持 60 秒，见 `rust-summary.json` |
| 基础与工具检查 | rustfmt、lint、typecheck 通过；`pnpm test:tooling` 为 101 项通过、1 项因缺少已验证语音包／Opus 输入跳过，见 `checks-receipt.json`、`tooling-summary.json` |
| Web 原生 WASM 烟测 | 生产页面通过评分、刷新后持久化及撤销；使用独立端口 1452，既有服务保留，见 `web-smoke.log` |
| Windows Lite 包与原生烟测 | 最终包 60,513,552 字节，188 个文件校验通过；独立 SQLite 离线启动、三份词典九次查询、变位原生 IPC 与重启通过，自有 host／worker／helper 均为零，见 `final-package.json`、`final-native-smoke.log`、`final-native-destination.txt` |

首次最终隔离目录的 Rust 测试预编译为 **308.35 秒**。桌面完整命令冷构建为
**555.27 秒**，暖构建为 **383.70 秒**，包含前端和资源准备；该次暖构建仍重编了
应用 crate。WASM 在最终隔离目录的首次冷编译由 Cargo 报告
**1 分 36 秒**，见 `wasm-first.log`；最终配置的 Web/BFF 命令为 **30.17 秒**，该次 WASM
已预热。运行期间其他构建可能并发，这些值是实际墙钟记录，不作为隔离条件下的性能倍率。
完整构建后测量的编译目录文件逻辑大小为该工作区 **10.39 GiB**、公共根累计 **18.42 GiB**，见
`cache-size.json`；硬链接未去重，文件系统实际分配未测。它与发布包体积分别计量。

执行报告位于 `target/implement-300/`，原生烟测使用新建的独立 portable 数据目录。
清理测试源码与 B 产物保留在报告所记录的系统临时目录，位于 Lexique 现有 target 之外。
首轮工具计时用例在并发冷编译期间失败，源不变的完整复核通过；原始日志保留于
`checks-first.log`，该次延迟未单独归因。共享模式的失败保留在探针报告中，没有将
`status=passed`（探针完成）冒充 `shared_mode` 准入通过。

Docker、托管 CI、macOS 实机／DMG、完整语音发行输入及真实云账户未运行。
本次 Web 仅验收主复习烟测；完整 PWA 的 Service Worker 更新用例仍保留 #299 记录的失败，
编译目录调整不改变该项验收状态。Cargo clean 仅用于新建外部临时 A 的隔离测试；
未清理 Lexique 当前 target，未搬移旧 target，也未清理公共缓存根。

## Web/WASM、测试与外置最终产物（#299，2026-12-29）

Web 准备、WASM ABI、排程及学习／备份对照检查共用 Cargo metadata 的最终产物
目录解析；Web 云盘备份回归同样读取实际原生 learning 程序。专用 WASM target、
profile、编译设置和运行断言保持，Rust runner 继续从编译 JSON 发现测试程序。
Docker 编译阶段解析并交接 WASM，Node 阶段消费该文件；Web／BFF 和后端 CI 使用
runner 临时目录，上传真实 WASM、生产 Web／BFF 和各自的对照／资源证据。
使用方式见[开发说明](development.md#检查与构建)。

验证代码提交为 `d22c96f389bd7cb46dcabdd93e1208bc51f380e9`。
Windows x64 使用固定 Rust 1.99.1 与 pnpm 11.25.0，证据位于
`target/implement-299/`；外置目录记录于 `external-output.txt`。
当前 `target` 未搬移或清理，原有 Cargo 和 Web WASM 均为 2,784,184 字节，
最终逐字节对照保持一致；旧对照报告及副本备份另保存在该目录的
`preserved-evidence/`，资源来源、历史包和学习数据保持。

| 检查 | 结果与证据 |
| --- | --- |
| 默认及外置布局 | 两种布局的 `pnpm bff:build`、`pnpm scheduling:build`、`pnpm learning:build`、ABI 和三项对照检查通过；`{default,external}-layout.log`、`{default,external}-receipt.json` |
| 实际 Web／BFF 输出 | 两种布局的生产 Web WASM 与对应编译文件逐字节一致，34 个生产 Web 文件在两种布局完全一致，Node／Worker bundle 均存在；`{default,external}-artifacts.json`、`production-layout-identity.log` |
| 工具回归 | `pnpm test:tooling` 102 项通过，含 8 项 Web 外置产物／缺失路径／无工具链交接检查；`test-tooling.log` |
| 前端与 BFF | `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm bff:lint`、`pnpm bff:typecheck` 通过，`pnpm bff:test` 88 项通过；对应命令名日志 |
| Rust 预编译与执行 | 两种布局均先运行 `pnpm rust:test:build`，再以 `RUST_TEST_THREADS=1 RUST_TEST_NOCAPTURE=1 pnpm test:rust` 执行 481 项；默认／外置完整命令分别为 41.50／43.45 秒，54 个测试程序各执行一次及四包 doctest 完成，硬 60 秒上限保持；`{default,external}-rust-{precompile,tests}.log` |
| 默认 Web 云盘备份 | Google Drive 与 OneDrive 的两项实际浏览器／原生备份往返通过；`web-default-verified.log` |
| 外置完整 Web 回归 | 197 项执行结果为 180 通过、5 失败、12 按环境跳过，单次全量未全绿；`web-external-verified.log`。四项需显式原生 fixture 的失败在补齐后通过，计时失败项独立复查通过；原始记录保留 |
| 原生 SQLite 与浏览器恢复 | 从 `cargo test --locked --release -p lexique-desktop --lib --no-run --message-format=json` 取得当前测试程序；Google Drive／OneDrive 四项 A/B/C 合并、覆盖与 GC 恢复，以及浏览器 JSON／桌面 ZIP 往返均通过；`native-lib-artifacts.jsonl`、`web-native-recheck.log`、`web-snapshot-recheck.log` |
| 生产 Web／PWA | 10 项专项中 9 通过、1 个 SW 更新用例失败；生产听力评分／撤销专项通过；`web-production-verified.log`、`web-speech-production-recheck.log`。完整及专项组合覆盖 197 个唯一用例，196 通过，1 失败，无剩余跳过；`web-summary.json` |
| CI 产物路径与 WASM 保持 | 本机执行工作流的 WASM step-output 命令，外置上传文件存在且路径匹配；原有两份 WASM 字节保持一致；`ci-artifact.log` |
| 两路代码审查 | `5ccc15db → d22c96f3` 的 Standards／Spec 各 0 项问题 |

SW 更新用例 `pwa.spec.ts:151` 在外置、独立重检和默认布局对照中均未收到预期的
`domcontentloaded` 事件。相关业务源码未修改，默认／外置生产文件逐字节一致；
该问题尚未定位，运行断言保持。自动同步节流项独立重检通过，其全量失败记录仍保留。
本机无 Docker，未执行容器构建及烟测；托管 CI、真实网盘账号、移动端和其他平台
未执行。本票不改变公共缓存启用、人工验收、签名或正式发行门槛。

## 桌面外置最终产物（#298，2026-12-28）

桌面构建、Windows portable 和 macOS DMG 打包共用 Cargo metadata 的最终产物
目录解析，支持默认布局、配置／环境目录及显式 `--target-dir`，并按 target 和
profile 读取应用。目标架构同时支持 Cargo 分层 `build.target` 配置，显式参数和
环境优先；不支持的 `test`／`bench` profile 在构建和打包前失败。
资源生成目录仍为仓库 `target/desktop-*`；语音、OCR 来源、
历史交付与证据保持各自语义。当前 `target` 未搬移或清理，WASM 源码、profile、
Web 准备和相关 CI 入口未修改。使用方式见[开发说明](development.md#检查与构建)。

Windows x64 使用 Rust 1.99.1、pnpm 11.25.0、Node 26.13.1 与 Python 3.14，
证据位于 `target/implement-298/`。原生发行 CI 与 portable CI 已配置 runner
临时目录作为最终产物目录，上传包和资源证据保持既有目录。

| 检查 | 结果与证据 |
| --- | --- |
| 完整工具测试 | `pnpm test:tooling` 通过，93 项检查；包括桌面参数 12 项、Cargo 解析／Windows 打包 28 项和 macOS 打包控制流 5 项；`tooling-final.log` |
| 前端静态检查 | `pnpm lint`、`pnpm typecheck` 通过；`static-review.log` |
| 实际桌面构建 | 外置目录下执行 `pnpm desktop:build --no-bundle --target x86_64-pc-windows-msvc --profile release --target-dir <外置目录>` 通过，包含前端生产构建；`native-build-review.log`、`native-output.txt` |
| 实际 Windows 打包 | 相同外置目录执行 `package_portable.py --variant lite --target x86_64-pc-windows-msvc --target-dir <外置目录>` 通过，ZIP 为 60,513,550 字节，验证 188 个文件；`native-package-review.json` |
| Windows 原生烟测 | `f228a56a` 的隔离包通过三份随包词典共九次离线查询、变位原生 IPC 读取及重启；`native-smoke-review.log`，完整 `report.json`／`cleanup.json` 位于 `target/release-v0.1.0-beta.1/issue298-native-review/`，自有进程和 worker 均已清理 |
| 文档与差异 | `pnpm test:docs`、`git diff --check` 通过；`docs.log` |
| 打包失败路径 | 缺失应用、错误架构、失效配置、资源缺失及旧资源不匹配均保持失败；外置缺失时不读取本地旧应用 |

macOS 的默认 x64 Full 与外置 arm64 自定义 profile Lite 控制流在隔离原生命令
夹具中通过，包括 speech 资源、可执行文件和架构检查；本轮未执行真实 Mac 构建、
`lipo` 或 DMG 生成。Windows ARM64 仅验证打包夹具，未编译或运行真实 ARM64 应用。
托管 CI、签名、公证、干净机器与正式发行未执行；本票不更改这些发行门槛。
Rust 业务逻辑、存储和 UI 流程未修改，本轮未重跑完整 Rust／浏览器 E2E 集。

## PR #295 原生 CI 执行顺序（2026-12-25）

`88a8aabcde7f6fdf1da66f89cadbb13c6655f238` 的 Windows x64 原生 CI 编译通过，
后端集在原有 60 秒硬限退出。`review_scope_undo` 在约 28 秒启动，
`queue_cache` 与 `vocabulary` 在约 42 秒启动；三者在截止时仍未结束。
runner 先执行这三组、`review` 与 `replica_membership`，再执行较长同步与词典组，
避免尾部才启动长存储测试。其余程序最多四个并发；V03 继续独占，全部 artifact 与
doctest、60 秒硬限、失败传播及进程树终止保持。

Windows x64 固定工具链，证据位于 `target/ci-295-windows-timeout/`：

| 检查 | 命令与结果 |
| --- | --- |
| 原始调度回归 | `node --test --test-name-pattern='prioritizes long review and storage' scripts/test-rust.test.mjs`，修复前失败；实际子进程启动记录表明三组长存储测试未获得优先级 |
| 并发回归 | `node --test --test-name-pattern='four at a time' scripts/test-rust.test.mjs`，修复前实际最多三个子进程，回归失败 |
| runner | `node --test scripts/test-rust.test.mjs`，7 项通过，包括独占、并发、全部测试、doctest、失败传播及完整进程树超时终止 |
| 后端预编译 | `pnpm rust:test:build` 通过，编译独立于执行预算 |
| 后端执行 | `RUST_TEST_THREADS=1 RUST_TEST_NOCAPTURE=1 pnpm test:rust`，481 项通过，完整命令 35.34 秒；54 个预编译程序逐一核对均只执行一次，四个包的 doctest 全部完成，runner 保留 60 秒硬限 |

同一 CI 提交的 macOS Intel 编译通过，后续 V03 的 size 50／repeat 2 事务为
113.021428 ms，超过 100 ms；竞争写入为 212.281833 ms，低于 250 ms。
该平台的计时失败原因尚未确定，预算与断言保持，后续托管 CI 继续验证。

## 多云边界与具名 WASM 入口（2026-12-25）

本轮基于 `d01415620ed1e4c16fea8dfe88fef84c6e229141`。Web 与对照脚本共用冻结
`JsonEntry` 表，保留现有 26 个 Rust ABI 编号及缓冲区限制。提供商无关的 `RemoteStore`、
远端文件、错误、受限字节读取与路径重建位于 `remote-store.ts`；Google 元数据与
OneDrive folder 标识分别由适配器校验。原生共用 HTTP、错误、数据集发现类型和回环
OAuth 校验，保留各自 redirect host、PKCE、超时、管理员授权及凭据槽。
读取／清理凭据失败继续保留 error source，并隐藏敏感存储文本。

GC 故障注入沿证明父子链选择唯一当前证明，再损坏其最新检查点，验证上一检查点与
保留增量恢复全部评分、撤销、身份、额度及协议 frontier；墓碑按实体集合核对完整内容与数量，最终协议记录排序后逐字段比较。无关损坏仍由现有完整性门控阻断。

Windows x64／Node 26.13.1／pnpm 11.25.0／Rust 1.99.1／已安装 Edge，完整日志与补丁
保留在 `target/remaining-optimizations/`。Cargo 从 `rustup which cargo` 解析，
原生检查使用 MSVC 开发环境与已安装 Python；编译与硬性 60 秒 Rust 测试执行分别进行。

| 检查 | 命令与结果 |
| --- | --- |
| 前端 | `pnpm lint`、`pnpm typecheck`、`pnpm build`、固定 Cargo 路径下的 `pnpm web:build` 通过；保留现有 chunk-size 提示 |
| Edge | `pnpm exec playwright test --config playwright.web.config.ts google-sync.spec.ts onedrive-sync.spec.ts onedrive-transport.spec.ts onedrive-restart.spec.ts dataset-switch.spec.ts replica-rejoin.spec.ts sync-gc.spec.ts review.spec.ts snapshot.spec.ts grammar.spec.ts`，完整集 83 项通过、3 项失败、1 项跳过；`sync-gc.spec.ts google-sync.spec.ts -g 'recovers through the previous checkpoint\|checkpoint at 50 segments'` 其中 50 分段检查点隔离复跑通过；`sync-gc.spec.ts -g 'recovers through the previous checkpoint'` 的两种网盘恢复检查通过。最终共覆盖 86 项，包括实际浏览器进程退出后的上传恢复、两种网盘 GC、历史重排、跨数据集、退役与完整快照；原生互通用例需另行平台执行 |
| 原生 | `cargo test --locked --release -p lexique-desktop --lib --no-run` 预编译通过；`node scripts/test-rust.mjs --desktop-lib <filter> --test-threads=1` 的 `google_drive::`、`onedrive::`、`sync_runtime::`、`cloud_error::`、`translation_credentials::` 分别通过 51、15、60、1、6 项，共 133 项；保留 Google 原有 1 项 ignored |
| Rust 编译与格式 | `cargo fmt --all --check`、`cargo check --locked --workspace` 通过；保留既有警告 |
| WASM 对照 | `pnpm test:learning`，133 项逐字段一致；`pnpm test:learning:backups`，22 项逐字段一致；无宿主导入，临时缓冲与重复内存检查通过 |
| 文档与范围 | `pnpm test:docs`、`git diff --check` 通过；五个 OCR／查词布局文件相对 `4268f564` 的净差异为零；`.gitignore` 的 `debug.log` 已包含于基线提交 |

固定工具链重建的 WASM 为 2,784,184 字节、gzip 635,408 字节，仍高于小于
350 KiB（358,400 字节）的设计目标。独立 profile、依赖、锁文件及协议格式保持。
本轮未运行完整 storage／core 后端集、真实网盘账号、原生 GUI 或 Docker，
不扩大为这些通过结论，也不改变发行准入门槛。

托管 CI 在基线提交上有 11 项通过，macOS Intel 原生检查的 `rustc` 因 SIGSEGV 退出；
编译器诊断建议 `RUST_MIN_STACK=33554432`。工作流仅为 `macos-15-intel` 设置该值，
后续推送的托管 CI 须确认此设置与本轮新差异，当前不宣称该平台检查已通过。



## 同步新数据集与即时副本状态（2026-12-25）

本轮在 `9abffeea` 的工作区验证。Drive v3 的 400 `Invalid Value` 响应在
`location` 缺省或为 `null`、且 `reason` 为 `invalid` 时回退目录重扫；明确的
`pageToken` 错误继续恢复，无关字段的 400 保持可见。

Web 新建数据集在草稿中保存新副本身份，严格事务同时改写绑定、同步状态、待发操作及
匹配操作 ID 的评分／撤销历史协议记录；已发布评分保留原记录，排程与额度不重新计算。
操作 ID、载荷和事务组保持，协议回到 epoch 1，序号从 1 连续分配，`next_seq` 跟随
待发数量。事务中止或评分存储 quota 失败保留原身份、历史与 outbox；安装后发布失败或
重开重试沿用新身份。检查点历史与待发协议位置一致，新副本恢复评分／撤销与排程。
原生 `SyncView::refresh()` 同时更新 epoch 和副本清单；断开在同一事务清除当前数据集
已知副本、成员／确认／重配元数据与验证提交，epoch 回到 1，未绑定时 UI 副本清单为空。
学习数据与 outbox 保留；清理中断时成员状态、验证提交、epoch 与待发操作完整回滚。

Windows x64／Node 26.13.1／已安装 Edge，完整命令与日志在
`target/remaining-sync-fixes/`：

本次历史与断开修复重跑前端检查、Edge 同步、Rust 格式／编译／同步／后端及文档检查，
日志使用 `history-` 前缀。正式 PWA、桌面布局、WASM 与排程对照保留同日先前记录；
这些检查未在本次修复后重跑。

| 检查 | 命令与结果 |
| --- | --- |
| 前端 | `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm web:build` 通过；保留现有 chunk-size 提示 |
| Edge 同步 | `pnpm exec playwright test --config playwright.web.config.ts google-sync.spec.ts replica-rejoin.spec.ts dataset-switch.spec.ts -g 'Drive 400 cursor recovery\|disconnecting\|retired Web replica\|dataset return\|returned operation\|new Google dataset\|failed commit freezes\|damaged committed media\|checkpoint retry publishes\|Web review subscribes\|dataset preserves pending\|returns to a dataset\|merges back\|switches from epoch two'`，31 项通过。覆盖两种网盘已发布评分的待发撤销、待发评分／撤销历史重排、评分存储中止／quota 回滚、发布失败／重开重试与新副本恢复，保留 cursor、退役、丢失本机确认及跨 epoch 合并／替换检查 |
| 正式 PWA | `WEB_PRODUCTION=1` 下执行 `pnpm exec playwright test --config playwright.web.config.ts pwa.spec.ts -g 'production offline reopen retains the unload reminder'`，1 项通过；实际优化 WASM、Service Worker 和 IndexedDB 离线重开 |
| 桌面布局范围 | `pnpm exec playwright test --config playwright.config.ts screen-capture.spec.ts lookup-layout.spec.ts -g 'keyboard selection submits\|neo_ink lookup views fit a 1366px' --workers=1`，2 项通过 |
| Rust 编译与格式 | `pnpm rust:fmt`、`pnpm rust:check`、`cargo test --locked --release -p lexique-desktop --lib --no-run`、`pnpm rust:test:build` 通过；保留既有编译警告 |
| 原生同步 | 预编译后执行 `node scripts/test-rust.mjs --desktop-lib sync_runtime:: --test-threads=1`，60 项通过；包括 epoch 与 roster 即时刷新、退役断开后空清单、已知副本与验证提交清理、清理失败回滚及本机待发数据保留 |
| 后端 | `pnpm test:rust`，481 项通过；原生同步与后端均保留 runner 的硬性 60 秒执行上限，首次编译独立进行 |
| WASM 逐字段对照 | `pnpm learning:build`、`pnpm test:learning`，133 项通过；`pnpm test:learning:backups`，22 项通过。真实 WASM 无宿主导入，大对象临时缓冲释放及重复内存使用检查通过 |
| 排程对照 | `pnpm scheduling:build`、`pnpm test:scheduling`，74 个固定向量与 4,096 个校准向量通过；原生／WASM 最大绝对和相对误差均为零 |
| 文档与差异 | `pnpm test:docs`、`git diff --check` 通过；已有 `.gitignore` 改动保持，五个 OCR／查词布局文件相对 `4268f564` 的净差异为零 |

独立 Cargo `wasm` profile 的产物为 2,784,184 字节、gzip 635,408 字节，较原 gzip
1,030,794 字节缩小约 38%；仍未满足小于 350 KiB（358,400 字节）的设计目标。
Web、CI、Docker 与对照脚本使用同一构建路径。原提交 `98c1bc06` 保留，五个无关文件
的完整恢复补丁位于 `target/remaining-sync-fixes/unrelated-desktop.patch`。
多云边界、回环 OAuth 与具名 WASM 入口的验证见上方对应记录。
真实网盘账号、原生 GUI、Docker 镜像与托管 CI 未在本轮执行；这些记录不改变发行准入门槛。

## PR #295 成功回调迟到于退出（2026-12-22）

本轮修复基于 `bee1de103abeff1f6f3e714ba70c3e0f778ee3a1`。开始登录时建立不含凭据的
密封锚点，并将同一登录身份绑定到临时 OAuth Cookie。成功回调与续期只写该身份的凭据
Cookie，不修改锚点或临时授权；退出清除锚点后，迟到成功响应不能恢复 BFF 会话。
新登录进行中及完成后，旧回调不能覆盖其锚点、临时授权或凭据。重新授权保留一个当前
会话，继续支持同账号回调未返回 refresh token 的既有回退。

Windows x64／Node 26，完整日志位于仓库 `target/`：

| 检查 | 命令与结果 |
| --- | --- |
| 原始复现 | 在 `apps/bff` 执行 `node --test --test-timeout=60000 --test-name-pattern='late successful.*callback cannot restore logout' test/logout-race.test.mjs`，修复前两种提供商在退出后应用迟到成功响应，session 返回 200 而非 401；修复后 session 与 token 均返回 401。`pr295-successful-callback-red.log`、`pr295-successful-callback-green.log` |
| BFF HTTP／OIDC | `pnpm bff:test`，88 项通过；`pr295-successful-callback-bff.log`。覆盖退出后的无新登录、新登录进行中及完成后、正常重新授权、旧失败回调、迟到续期、单次 consent retry、凭据撤销、旧会话迁移及密钥轮换 |
| Edge 新回归 | 在 `apps/desktop` 执行 `pnpm exec playwright test --config playwright.web.config.ts e2e-web/auth-race.spec.ts --grep 'late successful'`，2 项通过；`pr295-successful-callback-edge-focused.log`。真实浏览器在另一标签退出后安装成功回调的 Set-Cookie，仍没有登录锚点；重载后 session 返回 401，前端 `cloudSession` 拒绝认证。使用手动重定向隔离模拟域名导航 |
| Edge 认证与检查点回归 | 在 `apps/desktop` 执行 `pnpm exec playwright test --config playwright.web.config.ts e2e-web/auth-race.spec.ts e2e-web/dataset-switch.spec.ts --grep 'previous epoch checkpoint\|callback\|refresh'`，12 项通过；`pr295-successful-callback-edge.log`。覆盖两种提供商的成功／失败迟到响应、退出、跨标签续期和旧 epoch 检查点去重，保持安装事务中止与重试检查 |
| BFF 规范及构建 | `pnpm bff:lint`、`pnpm bff:typecheck`、`pnpm --filter @lexique/bff build` 通过；`pr295-successful-callback-lint.log`、`pr295-successful-callback-typecheck.log`、`pr295-successful-callback-bff-build.log`。Node 与 Workers 产物构建成功 |
| 前端规范与构建 | `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过；`pr295-successful-callback-frontend-lint.log`、`pr295-successful-callback-frontend-typecheck.log`、`pr295-successful-callback-frontend-build.log` |

临时授权 Cookie 由下一次登录覆盖、显式退出清理或十分钟到期，不由成功回调清理。
迟到响应可以留下旧身份凭据 Cookie，但没有匹配锚点不能用于 session 或 token 请求；
下一次登录或退出清理这些 Cookie。旧凭据型锚点须重新登录，旧版应用拒绝新锚点，
应用回滚同样须重新登录；没有服务端数据库或本机学习数据迁移。

云盘与身份服务使用模拟服务，尚未执行真实 Google／Microsoft 账号、托管 HTTPS、
移动端及原生 GUI 验收；没有新的 Rust 或原生测试结果。本轮 Edge 只验证响应安装、
重载后的 BFF 与前端认证拒绝；完整登录界面交互尚未验收。

## PR #295 检查点去重与进行中登录隔离（2026-12-22）

本轮修复基于 `19d898949c264d0c1e19c19b1ffbb6df21007a37`。
跨数据集改写前将原操作记录保存在本机元数据中，返回时核对目标日志、检查点及有效成员链
的覆盖边界。已在目标发布且内容一致的待发操作不再重排发布，即使旧 epoch 日志不再加载；
未发布编辑继续使用新副本身份及连续序号发布，同 ID 内容不一致仍拒绝合并并保留 outbox。
原位置、本机确认与学习投影在同一严格事务安装，发布确认原子移除对应原位置。
OAuth 失败响应不修改任何 Cookie，保护新登录进行中所需的临时授权及成功后的会话；
错误状态、OIDC 拒绝与既有凭据撤销路径保持，成功登录及显式退出继续清理 Cookie。

Windows x64／Node 26，完整日志位于仓库 `target/`：

| 检查 | 命令与结果 |
| --- | --- |
| BFF 原始复现 | 在 `apps/bff` 执行 `node --test --test-timeout=60000 --test-name-pattern='in-progress login' test/logout-race.test.mjs`，修复前两种提供商均返回 403 而非 302，修复后通过；`pr295-pending-login-red.log` |
| 检查点原始复现 | 在 `apps/desktop` 执行 `pnpm exec playwright test --config playwright.web.config.ts e2e-web/dataset-switch.spec.ts --grep 'previous epoch checkpoint'`，修复前两种提供商均将同一 op_id 发布两次，修复后通过；`pr295-checkpoint-red.log`、`pr295-checkpoint-green.log` |
| BFF HTTP／OIDC | `pnpm bff:test`，79 项通过；`pr295-followup-bff.log`。两种提供商均验证旧失败响应在新登录回调前、完成后及续期成功后应用，session 和后续 token 请求仍成功 |
| Edge 定向回归 | 在 `apps/desktop` 执行 `pnpm exec playwright test --config playwright.web.config.ts e2e-web/dataset-switch.spec.ts e2e-web/auth-race.spec.ts e2e-web/replica-membership.spec.ts`，29 项通过；`pr295-followup-edge.log`。覆盖确认丢失、切换上传失败、旧 epoch 仅检查点保留、重开保存、安装事务中止与重试；已发布操作仅出现一次，未发布编辑仍上传，原位置在确认后移除；内容冲突、正常往返、多个 epoch、成员管理与并发刷新回归通过 |
| 前端规范与构建 | `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过；`pr295-followup-lint.log`、`pr295-followup-typecheck.log`、`pr295-followup-build.log` |
| BFF／Web 规范与构建 | `pnpm bff:lint`、`pnpm bff:typecheck`、`pnpm bff:build` 通过；`pr295-followup-bff-lint.log`、`pr295-followup-bff-typecheck.log`、`pr295-followup-bff-build.log`。Web 构建使用锁定 Rust WASM，BFF Node 与 Workers 产物均构建成功 |
| 文档及 diff 检查 | `pnpm test:docs` 与 `git diff --check` 通过；`pr295-followup-docs.log` |

原位置元数据只属于本机，不改变云端协议或快照形状，旧版应用可忽略它；回滚到旧应用
会失去上述检查点去重保证。ReplaceLocal、重配和完整备份恢复清除原位置；备份恢复
保留学习内容并分配新本机身份，不恢复旧待发操作的发布位置。

云盘与身份服务使用模拟服务，未执行真实 Google／Microsoft 账号、托管 HTTPS、移动端、
原生 GUI 或发行验收。此次没有 Rust 源码修改或新的原生测试结果。
远端 CI 须与本轮提交 SHA 匹配后另行判断。

## PR #295 数据集往返与刷新失败隔离（2026-12-22）

本轮修复基于 `88c04cbbdc77b4081bd8fd35fc9db57af3bb5bbb`，该基线的 12 项 CI 均通过。
Web 跨数据集连接原子分配新副本身份，并按该身份重排待发操作；从 A 合并到 B 再回 A 后，
新操作继续发布，不复用 A 已有的副本序号。同一数据集的成员 epoch 追平保留原身份。
token 错误响应保留真实状态和错误，不修改登录／续期 Cookie，避免旧失败删除新登录或
并发成功续期。前端以按提供商的同源 Web Lock 串行刷新，锁覆盖响应处理，使后续标签
使用浏览器已安装的轮换 Cookie；短期令牌及页面内去重仍仅在内存。

Windows x64／Node 26 的证据保留于 `target/spec-276-resume/followup-3/`：

| 检查 | 结果 |
| --- | --- |
| BFF HTTP／OIDC 全套 | 75 项通过，`bff-all.log`；两种提供商的迟到失败保留新登录，并发刷新失败在成功前／后抵达均不删除登录锚点，后续刷新成功；无效凭据、准入、签名和密封错误仍被拒绝 |
| 实际 Edge 定向回归 | 23 项通过，`browser-green.log`；包含两种提供商 A → B → A 后保存／发布、待发编辑、双标签单次轮换刷新、旧失败、新登录、退出及成员 epoch 追平与去重 |
| 复现 | `bff-red.log` 中 4 项因会话 401 失败；`browser-red.log` 中 6 项复现会话 401、并发刷新 401 及副本序号冲突 |
| lint／typecheck、BFF lint／typecheck、桌面与 Web 构建 | 通过，对应 `lint.log`、`typecheck.log`、`bff-*.log`、`build.log`、`web-build.log`；Web 构建重编译锁定 WASM |
| 文档及 diff 检查 | 通过，`docs.log` 与 `git diff --check` |

令牌错误的 BFF 直接并发请求仍可返回 401；实际 Web 调用方以跨标签锁避免同时使用
同一轮换令牌，错误响应不会删除另一请求已保存的有效会话。会话查询只验证密封身份与
准入，不能替代成功令牌刷新。退出仍清除登录锚点和全部请求携带的续期 Cookie。

真实 Google／Microsoft 账号、托管 HTTPS、原生 GUI、移动端、Docker／Node 24 及发布
验收仍保持原有边界。此次没有 Rust 修改或新的原生执行结果；本轮提交须使用自身 CI。
Standards 与 Spec 在本线程对本轮修复差异分别完成审查，未发现新增阻断问题；并非独立
或穷尽整个大型 PR 的审查。原有 `.gitignore` 修改和历史失败证据保持。

## PR #295 数据集切换与登录续期隔离（2026-12-22）

基于 `e4fbca58cd09325edac77cc104c63d1eab2e5bc7` 的补充修复：Web 首次连接其他数据集时
不再用旧 dataset 的 epoch 查找新成员链；Merge 保留本机学习与待发修改，ReplaceLocal
使用目标检查点，原子重建同步绑定与序号。对同一数据集的跨 epoch 去重规则保持。
BFF 续期 Cookie 按 session_id 命名，旧响应不能覆盖新登录已轮换的令牌；登录清理旧续期
Cookie，退出清除请求携带的全部续期 Cookie。密封 AAD 绑定完整名称，解密密钥按用途复用。

本轮红绿及审查证据保留于 `target/spec-276-resume/followup-2/`：

| 检查 | 结果 |
| --- | --- |
| BFF HTTP／OIDC 全套 | 69 项通过，`renewal-overwrite-green.log`；增强的 Google／OneDrive 回归先复现下一次刷新 401，再验证新登录已续期后仍接受后续刷新；跨登录名称移植续期 Cookie 被拒绝 |
| Edge 数据集切换及成员管理 | 13 项通过，`dataset-and-membership-green.log`；两种提供商的 epoch 2 → 其他 epoch 1 数据集合并／替换、待发学习保持、后续云端会合及原成员回归 |
| Edge 退出／新登录 Cookie 竞态 | 4 项通过，`renewal-browser-green.log`；两种提供商退出后迟到响应保持隔离，新登录已续期后旧响应不影响后续刷新，退出清理全部会话续期 Cookie |
| lint、typecheck、桌面／Web 构建、BFF lint/typecheck、文档及 diff | 通过，`review-2-*.log`；Web 构建重编译锁定 WASM |

`dataset-switch-red.log` 保留四个成员链失败，`renewal-overwrite-red.log` 保留两种提供商
的 401。浏览器与云盘使用真实 IndexedDB／Cookie 及合成服务，不替代真实账号、托管 HTTPS
或原生 GUI 验收。此次未修改 Rust，原生 481／11 项结果保持原测试提交归属；未重新运行
原生全套或清除历史 V03 失败样本。基线最新 CI 为 11 项通过、arm64 取消，后续提交须
分别确认自身 CI；Intel 重跑通过只证明该次通过，原时延超限原因仍未确定。
Standards 与 Spec 在本线程对本轮修复差异分别完成审查，无新增阻断发现；并非独立或
穷尽整个大型 PR 的审查。已报告的 Google 浏览器测试 disposed-response 失败样本仍保留；
本轮测试在停止夹具前等待路由完成，不能据此断言历史不稳定原因已确认。

## PR #295 并发退出与跨 epoch 待发操作（2026-12-22）

本轮修复基于 `cdb8dd078bec4b90ed2e0d398d916ba5a481e001`。BFF 登录锚点与续期 Cookie
分离，迟到续期不能恢复退出后的登录，也不能替换后续登录。活动 SQLite／Web 副本沿成员
转换链取得原 epoch 的覆盖边界，仅重排未覆盖操作；云端已发布但本地未确认的操作不再
发布。SQLite 检查点对账、学习投影、历史序号与新 epoch/outbox 同事务提交，失败原子回滚。

Windows x64 本轮执行证据保留于 `target/spec-276-resume/followup-2/`，提交及 tree 身份
见该目录的 `receipt.md`。新增故障回归分别先复现并发退出、原生 `MembershipChanged`
及 Web 已覆盖操作再次发布，再核对修复结果。

| 检查 | 结果 |
| --- | --- |
| BFF 全套 HTTP／OIDC 测试 | 68 项通过，`bff-all.log`；包括两种提供商退出后迟到续期及随后重新登录 |
| Edge 并发退出 | 2 项通过，`browser-auth.log`；另一标签清库退出，迟到响应不恢复登录 Cookie，重开 session 返回 401 |
| Edge 成员／副本同步 | 7 项通过，`web-membership-green.log`；包括两次 epoch 转换、本地确认事务中止、已覆盖操作去重、评分／撤销及后续同步 |
| 共享后端全套 | 481 项通过、0 项忽略，`native-all.log`；先 `pnpm rust:test:build`，再 `pnpm test:rust`，执行保留硬 60 秒上限 |
| SQLite 活动副本定向回归 | 两种提供商覆盖待发修改、发布响应丢失、两次 epoch 转换、操作／事务组身份、评分／撤销历史与后续序号；安装失败保持学习、outbox 和计数器 |
| lint、typecheck、桌面／Web 构建及 BFF lint/typecheck | 通过，`lint.log`、`typecheck.log`、`build.log`、`web-build.log`、`bff-lint.log`、`bff-typecheck.log`；Web 构建重新编译锁定 WASM |
| Rust 格式及文档链接检查 | `pnpm rust:fmt`、`pnpm test:docs` 通过，`rust-fmt.log`、`docs.log` |

后续 backend CI 在 `3baadf04` 的 Clippy 步骤发现检查点对账函数改为接收 `&Connection`
后仍有 42 处重复借用。修复仅移除该函数内部多余的 `&`；与 CI 相同的
`cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --all-targets -- -D warnings`
及 `pnpm rust:fmt` 在本地通过，见 `backend-clippy-green.log`、`backend-rust-fmt.log`。
预编译后的 11 项原生副本回归及文档链接检查通过，见 `native-membership-green.log`、
`backend-docs.log`；执行仍保留硬 60 秒上限。远端检查结果仍须与后续提交匹配。

Standards 与 Spec 由本线程分别审查本轮修复差异，未发现新的阻断问题；没有独立或逐行
穷尽整个大型 PR 的审查结论。481 项为共享后端测试，不替代历史 458 项桌面原生库测试。
基线 `cdb8dd07` 的 12 项 CI 已全部通过，后续提交须匹配其自身 CI 结果。

Edge 退出测试将 HTTPS 测试域路由至本地实际 BFF 和合成 IdP，验证真实 Cookie 处理，
不作为托管 HTTPS 或真实账号验收。历史扩展 Web 回归的 91 通过／1 跳过／2 失败、
waiting-worker 导航超时样本及已有同步限制继续保留。真实 Google／Microsoft、原生 GUI、
托管 HTTPS、物理移动／音频、Docker／Node 24 和正式发行仍按 #287／#294 分别验收。

## PR #295 退出、缓存与活动副本追平（2026-12-21）

修复源码 `c05229d8` 保留待退出 provider 标记，重开及跨标签继续隔离；服务端退出成功后才
解除。未提交清理标记的非空库须重新确认，避免重试删除期间新增的数据。静态缓存保留当前、
等待安装和存活页面所需版本，旧页面未响应时暂缓回收；关闭或更新后在下一次查询回收。
有效离线 Web 副本保留原身份，将检查点之外的本机操作与 outbox 去重后以新 epoch／序号
发布，评分和撤销保留原协议身份。

Windows x64／实际 Edge、IndexedDB、Web Locks 与源码匹配 WASM 的验证结果：

| 检查 | 结果 |
| --- | --- |
| 退出、离线重开、事务中止后再次确认及跨标签过期确认 | 最终 5 项通过，`target/spec-276-resume/logout-final.log` |
| Google／OneDrive 有效离线副本携编辑、评分和撤销追平 | 两种提供商通过，保留身份、操作 ID 及后续序号；`final-focused.log` |
| 正式 PWA 的临时会话、离线评分恢复、旧缓存回收及真正离线退出重开 | 最终 4 项通过，`production-delivery.log`；保留旧页面离线资源及无关缓存 |
| 扩展同步、重配、GC、快照、复习和失败回归 | 91 项通过、1 项跳过、2 项失败；`review-stable.log` |
| 原生库十个串行分区 | 458 项通过、10 项既有忽略；`native-partitions.log`；Rust 源码未变，预编译独立，每区硬 60 秒保持 |
| lint、typecheck、桌面／Web 构建 | 通过；`final-{lint,typecheck,desktop-build,web-build}.log` |

扩展回归的失败为前台拉取节流及自动失败上传状态等待；后者在保持原超时和断言的定向
检查中通过，超时样本仍保留。真实 waiting worker 更新用例仍有 `domcontentloaded` 超时，
不能宣称稳定性问题已解决。Standards／Spec 在本线程对修复差异分别复核，三项新审查问题
已处理；不声称整个大型 PR 已逐行穷尽或独立审查通过。完整差异、命令和来源保留于
`target/spec-276-resume/followup-receipt.md`。

旧提交 `fe7a809` 的 12 项 CI 已恢复通过；新提交须单独等待 CI。真实 Google／Microsoft、
原生 GUI、托管 HTTPS、移动 Safari／PWA、物理播放与发行验收继续保持原门槛。

## PR #295 修复集成验证

集成源码 `6728709c` 在 Windows x64／实际 Edge 中通过 40 项受影响 Web 回归及 1 项
账号隔离检查，覆盖临时多标签、延迟刷新、升级后跨页清库、快照恢复、排程保存及事务失败。
lint、typecheck、桌面构建与独立 Web 构建通过。Standards 与 Spec 两个轴由父任务在本机
分别完成源码审查，未发现新增问题。根 `.gitignore` 修改和物理 `debug.log` 保持，日志不再跟踪。

生产 PWA 的临时会话及离线恢复 2 项通过，更新保护用例定向检查通过；该更新用例仍有
间歇性 `domcontentloaded` 超时样本，不能宣称稳定性问题已解决。完整日志、源码身份及审查
记录保留于集成工作树 `target/spec-276-resume/`。backend/native 复用已验证的 `97dc1a63`
修复证据，保留原硬 60 秒执行上限；本轮未重跑原生全量、真实网盘、移动或发行验收。

## Web 清库隔离广播与刷新交接（PR #295）

Windows x64 使用实际 Edge、IndexedDB、Web Locks 与共享 WASM，升级／设备会话 15 项
检查通过。升级阻塞保留可访问的生词与语法草稿；另一个标签页完成退出清库后，已关闭数据库
连接的旧页面也收到隔离广播并隐藏草稿。过期清库确认保持原记录，删除阻塞仍显示关闭标签指导。

临时页面刷新时延迟加载主模块，确认原页面已无共享锁后直接打开新标签；生词、outbox 与
临时标记保持，刷新恢复后数据仍可读，所有参与页关闭再打开则清空数据。浏览器 client 身份
保存在本机临时元数据中，由现有 service worker 交接导航身份并核对活跃页面；不依赖固定等待
时限。快照恢复继续保留本机标记且不导出该元数据。

生产 PWA 3 项通过：临时多标签／刷新与最后关闭清理、离线重开评分和重连同步、真实 waiting
worker 的草稿与 pending 更新保护。更新检查先确认笔记读取完成、草稿已保存、outbox 为零及
worker 已安装等待，再执行更新。`pnpm lint`、`pnpm typecheck`、`pnpm build`、独立 Web Vite
build 与文档检查通过；WASM 沿用源码匹配的已编译产物，未重编译 Rust。

精确 base／head／tree、红绿证据、执行命令和 artifact 身份保留于该修复工作树的
`target/review-295/receipt.md`。本轮未执行 backend/native 全量、真实网盘、移动／Safari、
物理音频、托管授权或发行验收；相应门槛保持。

## Web 临时会话与编辑保护（PR #295）

Windows x64 使用实际 Edge、IndexedDB 与共享 WASM，受影响 Web cohort 37 项及独立账号
隔离／备份清库流程 1 项通过。覆盖直接打开的临时多标签共享记录／outbox、最后会话关闭后
重新打开清理、快照恢复保留本机生命周期且不导出标记，以及生词／语法 schema 变更草稿
可访问但写入阻断。数据库删除与账号失配仍切换保护界面，隐藏未保存输入并保留待保护数据。

设置导航的保存／放弃／继续编辑、无效值、strict 事务中止及重试通过；失败保持草稿、设置
时钟和 outbox，成功只提交实际变化。共享设置组件的桌面 browser/native-fixture 保存重开
及失败保稿 2 项通过，相关检查不代替原生存储或 GUI 验收。`pnpm lint`、`pnpm typecheck`、`pnpm build`
及独立 Web Vite build 通过。桌面 debug.log 取消跟踪并保持物理日志，根 .gitignore 保持。

完整命令、红／绿回归、精确源码与 WASM 身份及结果保留于本次修复检出的
`target/review-295/`。本轮未修改 Rust 或执行 backend/native cohort，原硬 60 秒限制保持。
Google/Merge 与 foreground 节流的原缺口继续保留；实际网盘、移动／Safari/PWA、物理声音、
托管授权、Docker／Node 24 与发行门槛不由这些定向检查证明。

## 最终集成本机验证与实际验收缺口（#294）

Windows x64 的串行 native/backend cohort 针对 `bdbc148ce773fdd65387c59c0d726ac6e3df39da`
（tree `78c7384209acf8ba1cbb27502487d39c49f76fce`）执行。使用 pinned Cargo 1.99.1、
已初始化 MSVC、uv 管理的 Python 和独立缓存；先预编译再执行，保留原硬 60 秒 runner、
V03 工作负载／预算及每次尝试断言。完整 Rust 479 项与九组 desktop release 测试通过，
每组实际执行前后留存路径、时间与哈希及 compiler/run logs。#293 的旧日志后曾重编译
六个共享／storage binary；旧 101+39 项结果不作为本轮最终 artifact pass。

frontend lint／typecheck／build、必需四 crate 严格 all-target Clippy、locked workspace
编译、格式、BFF 64 项 HTTP、排程／学习／备份 conformance 和实际 WASM ABI 通过。
额外 workspace Clippy 的既有警告失败单列。desktop 完整 E2E 为 948 通过／11 失败，
资源准备结束后的同源码 OCR／MDX 定向 27 项通过；不将局部重跑称作完整套件通过。
Web schema-change 定向用例在显示 Reload 警告后等待不存在的 Save 控件而失败，
父任务已确认 version-change 进入 block 后卸载 dirty editor 的草稿保留回归。
完整 Web 为 122 通过／2 失败／5 个 production-only 忽略；另一个 foreground 节流
失败在恢复精确 WASM 后仍可复现。原日志／trace 保留，修复与受影响验证由父任务处理。

Google／OneDrive × Merge／Replace 的新增 A/B/C 场景使用实际 IndexedDB／共享 WASM，
验证离线修改、退役晚归隔离、完整备份、新身份当前 epoch 重配、全体活动副本 durable ack、
清理、最新检查点损坏后 previous+retained chain 精确恢复。比较完整协议记录／frontier，
再通过当前 native SQLite staging／recoverable switch 导出 desktop ZIP，回到 Web 完整
比较学习与评分／撤销／额度记录。HTTP/provider 为模拟，不操作真实账号或个人云数据。
最终精确 artifact 的 12 项组为 11 通过／1 失败：三项重配与八项既有 GC 通过，
Google/Merge 在 `deuxième` 新建时出现空输入／禁用按钮并超时。早期四场景通过单独保留，
未通过自动重跑或改断言掩盖最终失败；原因仍待父任务独立处理。

原生程序与 Windows x64 Lite 包构建通过（188 个文件核验），未运行 GUI 验收。
Workers dry-run 通过；Docker、Node 24、托管 HTTPS 与实际账号／移动设备观察缺失。
原始 WASM 4,914,326 字节、默认 gzip 1,030,794 字节，350 KiB 设计目标仍未达到。
生产 bundle 与浏览器实际 byte identity、运行边界及所有失败／忽略项见
[#294 最终证据](evidence/issue-294/README.md)。最终 emitted production 的精确 byte identity、
评分／撤销、OneDrive CSP、离线 PWA／SW 更新保护与受控语音共 6 项通过。
受控 speech start/error 不证明真实声音或
移动播放。实际网盘删除恢复、Windows GUI 会合、物理 Safari/PWA／音频和托管授权门槛
尚未完成，#287／#294 保持 OPEN，无关闭引用或发行／全平台通过声明。

操作预期、失败恢复与独立备份要求见[退役与恢复指南](cloud-retirement-and-recovery.md)、
[Google 自部署](google-web-self-deployment.md)与[OneDrive 配置](onedrive-web-deployment.md)。

## 双检查点恢复与受控滚动清理（#293）

Windows x64 使用实际 SQLite、native runtime 测试程序、Edge IndexedDB 和共享 WASM。
Google／OneDrive 数据面为 HTTP／RemoteSyncStore 故障夹具，不操作真实账号或个人数据集。
共享规划契约验证全体活动副本持久 ack、缺口／分叉／旧基线／冲突／outbox 阻断、最老恢复
边界、完整评分／撤销／额度记录比较及实际 v1 decoder 的 `UnsupportedVersion(2)`。

两端在发布不可变 v2 替代证明前，通过已有应用路径重放上一检查点与保留链，逐项比较
最新完整协议快照。实际 SQLite／Web 检查覆盖损坏最新、完整记录／身份／历史／额度／
frontier 恢复、失败 DELETE、丢失响应、404、数据库进度事务中止、重开重试、缺证明／ack、
新检查点暂停与安全重规划。SQLite 另验证只有检查点携带的重配内容无法重放时阻断 GC、
离线活动副本仍需 ack 和并发完整检查点分叉；Web 两种提供商均验证新增未决内容分支暂停。
提供商删除检查核对 dataset、完整内容和实际目录所有权，HTTP 失败不删除剩余工作。

清理仅删除已证明被替代的 oplog、提交清单和旧 ack，每轮最多 16 项。所有检查点及完整
学习／评分／撤销／额度历史和未发布 outbox 保留。重试计划按目标／数据集隔离，可信
证明按数据集保存；不改写历史清单、`dataset.json`、学习 schema 或备份格式。
浏览器恢复逐项比较完整协议记录及 frontier；本机并发修订号和设备本地评分收据名称
不属于跨副本协议身份，原始 rating／undo op_id、结果、时间、额度与内容保持。

命令、退出码、精确 SHA／tree、最终测试 executable／WASM 身份和原始证据由共享
`issue-293.md` 记录，日志及配方保留于本票工作树 `target/issue-293`。Rust 独立预编译后
执行，保持原硬 60 秒 runner 与 V03 工作负载／预算。完整集成套件和独立复核由父任务
执行。已发布 v1 应用二进制、真实网盘账号、原生 GUI、macOS／移动设备、Safari 和托管
服务未由这些检查验证，#287／#294 门槛保持独立。

## 退役副本晚归与受保护重配（#292，2026-12-20）

Windows x64 的定向验证使用实际 SQLite／native runtime 测试程序及实际 Chromium
IndexedDB／共享 WASM。Google 与 OneDrive 数据面使用 HTTP／RemoteSyncStore 边界模拟。
A／B／C 场景覆盖 C 离线修改、B 显式退役、C 零自动发布、重开隔离、完整备份、取消、
故障后重试、Merge／ReplaceLocal 新身份与会合。存储检查保留原评分、撤销、语法身份、
删除屏障和排程；Web 下载文件核对完整学习快照，原生运行时导出并验证真实 Stored ZIP。

备份取消、检查点下载、发布和 SQLite／IndexedDB 事务失败保留旧库、身份与待发操作。
桌面组件浏览器检查验证两项显式选择、保护未完成时禁用、备份失败及取消，IPC 为模拟。
Rust 测试独立预编译后执行，保持原硬 60 秒 runner 和 V03 工作负载／门槛。

完整命令、退出码、SHA／tree、可执行文件与 WASM 身份及原始日志见共享 `issue-292.md`，
原始证据保留于本票工作树 `target/issue-292`。完整集成套件和独立复核由父任务执行。
实际网盘账号、原生 GUI、macOS／移动设备、Safari、托管与部署验收仍属于 #287／#294；
上述模拟与编译不能替代这些验收。没有启用 GC。

## 持久副本确认与显式退役（#291，2026-12-20）

Windows x64 的共享协议／SQLite 检查覆盖不可变 v2 升级、实际 v1 decoder 的
`UnsupportedVersion(2)`、持久确认、幽灵浏览器副本、长期离线仍活跃、手动退役、
上传失败、缺口及成员分叉。Google 和 OneDrive 均使用注入的远端存储故障边界。
检查点和确认后的 SQLite 记录通过关闭／重开数据库验证；Rust 测试先独立预编译，
定向执行复用既有硬 60 秒 runner，不修改 V03 工作负载或门槛。

实际 Chromium 使用 IndexedDB 和编译的共享 WASM，通过模拟 Google／Graph 验证
三副本确认、设置中的二次升级确认、活动副本的 epoch 2／序号重置、不可变 `dataset.json`
及晚归编辑保留；两种提供商的成员清单上传失败均保留原 epoch、成员和学习数据。
强制中止检查点事务时没有副本 ack。桌面设置浏览器检查验证同一个确认组件和 IPC 请求；
这不等于实际桌面 WebView UI 验收。原生 IPC 参数和状态映射另作定向检查。

命令、退出码、精确 SHA／tree、实际与模拟边界及原始证据由共享 `issue-291.md` 记录，
本票原始日志保留在工作树 `target/issue-291`。完整集成套件与独立复核由父任务执行。
真实网盘授权、物理 Windows／macOS／移动设备、Safari、托管服务和 Docker 验收仍按
#287／#294 单独执行；没有启用 GC。活动旧 epoch 待发编辑须显式重配后继续发布，
晚归重配操作由 #292 完成。

## Web OneDrive 与机密 BFF（#290，2026-12-20）

Windows x64／PowerShell 7／Edge，浏览器使用实际 IndexedDB、共享 WASM 和生产 Node BFF。
Microsoft OIDC 与 Graph 是边界模拟。BFF 验证个人账号、`tid:sub` 租户隔离、动态 issuer、
签名及签名密钥 issuer、nonce／audience、默认拒绝白名单、刷新令牌轮换、Cookie、CSRF、
限流、退出和故障保留。专门 OneDrive 浏览器检查覆盖双副本、同卡／笔记冲突、实际原生
Stored 备份→OneDrive→新 Web 副本→native importer、Google 显式断开后转 OneDrive 的
双卡／语法／分类／完整历史／评分撤销与额度保持。实际 Edge 进程强关、同 profile 重开
复用持久 uploadUrl 和 missing ranges，验证 320 KiB 对齐续传、丢失响应、416、失效会话、
损坏回读、delta 重扫，以及断开／退出清除上传能力。生产 UI 检查验证 CSP 放行 unsigned
上传／下载、提供商选择及脱敏 Application ID 隔离诊断；不使用第二套同步引擎。

前端／Web／BFF lint、typecheck、build 与 BFF HTTP、OneDrive、Google 回归命令及原始
结果保留于本票 `target/issue-290`，精确 SHA／tree 与最终检查结果见共享 `issue-290.md`。
自动化通过后解除 #291 代码开发阻塞。编译后的 native learning 程序与实际 WASM 同时参与
格式检查；完整后端／原生套件仍由父集成执行，Rust runner 的硬 60 秒上限保持不变。
WASM gzip 仍高于 358,400 字节设计目标；既有包大小提示未降低。

[OneDrive 部署指南](onedrive-web-deployment.md)依据实施时官方 Entra 文档说明同一注册的
桌面公开流与 Web 机密流、个人／组织账号、精确回调、白名单与目录隔离诊断。
本任务没有真实 Microsoft 账号、物理 Windows↔Web 或实网跨云验收；上述模拟不能证明
真实授权或相同 approot 会合，保留 #294。#287 的 Google 实际验收与其他设备／托管／发行
门槛保持独立。

## Google 自部署与实际验收边界（#287，2026-12-20）

[Google 自部署指南](google-web-self-deployment.md)提供同项目 Desktop/Web 客户端、实施时官方
Testing/Production 规则、Workers/Docker 同源 HTTPS、精确回调、默认拒绝白名单、Google
客户端密钥／Cookie 密封密钥轮换、备份恢复及 origin 迁移步骤。
[验收矩阵](evidence/issue-287/README.md)逐项区分预期状态、实际观察和资源阻塞。

在 `5527edb58638aa83d412b0203439642063beecaa` 的运行源码上，Windows x64／Edge
159.0.4402.72 的锁定 WASM/Web/BFF 构建通过；12 项实际 loopback 部署包装器检查、
已编译 Node 包静态资源／真实 WASM／空白名单拒绝登录烟测，以及 1 项生产 PWA 离线
重开、持久评分／撤销资格与联网续传通过。Workers dry-run 装配 37 个资源和必需绑定。
云盘／OIDC 为合成边界，Worker 包装器使用本机绑定；HTTP loopback 和 dry-run 不证明
真实 HTTPS 授权、托管 Workers 或 Docker 镜像执行。

实际 Google 账号与 Windows↔Web 生词／语法／分类／双卡／评分撤销／四类冲突、桌面缺音频
准备修复、浏览器实际可听语音、物理移动强关／离线／续传及 iOS 标签页／主屏幕分区观察均
缺少本任务可用的账号、构建或设备资源，保持 blocked，#287 开放。既有 Google 人工验收
归属于原构建。#286 同源混合 Google 检查仍是 9 通过／1 意外导航失败，单例通过不抹除
组合失败；完整集成套件和本次原生 SQLite exchange 由父任务验收。WASM gzip 952,942
字节，358,400 字节目标仍未满足。其他正式发行门槛保持独立。

## Web 自动同步、设备保护与生产 PWA（#286，2026-12-20）

Windows x64、PowerShell 7、pnpm 11.25.0，实际 Edge／IndexedDB／共享 WASM。专门浏览器检查
覆盖 15 秒空闲、10 次评分、队列完成、60 秒前台节流及 online 拉取、冻结批次重开续传、双标签
单批发布、后台冲刷、原生离开提醒、账号挂载前阻断、下载备份后清库、临时会话异常重开、
多标签阻塞清理和退出清除上传会话。生产构建的实际 SW 通过 Node BFF 同源静态服务检查离线
强关重开、评分／撤销资格保持／在线续传，以及另一标签激活 waiting worker 后草稿保持与
pending 更新阻断。SW CacheStorage 实际条目仅包含同源 HTML/JS/CSS/WASM/字体。

BFF Node/Worker 包装器用实际 loopback HTTP 验证生产 HTML、SW、实际无宿主导入 WASM、
no-store 的无令牌 session 身份及退出；访问／CSRF／Cookie 回归保持。浏览器云盘和身份响应
为边界模拟；生产静态、IndexedDB、WASM 和 SW 未替换为内存实现。平台实机、真实 Google、
托管 HTTPS、Docker 镜像执行与移动 Safari 主屏幕未由这些检查验证，#287／#294 门槛保持开放。
全仓库／原生完整套件由集成分支统一执行；本票未修改 Rust runner 或 60 秒执行上限。

## Web Google Drive 手动同步（#285，2026-12-20）

Windows x64、Node 26.13.1、pnpm 11.25.0、Rust 1.99.1、MSVC，实际 Edge／IndexedDB／
共享 WASM。HTTP 是模拟的 Google CORS／同源 BFF，学习文件不经 BFF 中转。
三种首次连接、强账号／数据集／根绑定、提前续期与重新登录、不可变上传／响应丢失回读、
持久冻结批次、commit 最后发布及分页／失效游标重扫均由真实 WebRuntimeAdapter 执行。
四类冲突、评分分支与原始排程、HLC、删除额度／撤销和别名使用共享 Rust 决策；
损坏对象、写入失败及身份变化保留本机学习与待发操作。

| 检查 | 结果 |
| --- | --- |
| `google-sync.spec.ts` 与相邻 snapshot／speech／review／rating-failures／replays／persistence | 55 项通过、2 项跳过，包含全部 27 项 Google 检查；开发模式跳过生产语音检查及未配置的原生 SQLite exchange fixture；日志为本票工作树 `target/issue-285/browser-final.log`，完整 Web 套件仍由父任务执行 |
| 生产静态包语音评分／刷新／撤销 | 单独通过，1 项，7.9 秒；`WEB_PRODUCTION=1 pnpm test:web speech.spec.ts --grep production` 使用已发出的 WASM 和实际 IndexedDB |
| 2000 操作检查点 | 最终运行通过，55.8 秒；先前 240 秒超时被定位为每次编辑复制整个 outbox，改用 IndexedDB count 并跳过无订阅者的状态读取；保留原 240 秒检查上限 |
| 50 分段检查点及重试 | 最终运行通过，37.0 秒；原始冻结字节不变，捕获后已发布的两分段继续计数，新副本恢复完整评分历史、额度与设置 |
| 桌面 Stored 备份 → Drive → 新 Web 副本 → native shared importer | 已通过；真实原生 executable 在 60 秒限制下重新准入完整浏览器 v6，核对原始记录与评分 |
| `cargo test --locked -p lexique-core --test json_parity --no-run` 后单独执行 | 通过；1 项聚合测试覆盖独立学习／同步夹具；执行为 `spawnSync` 硬 60 秒，预编译独立 |
| `pnpm test:learning` | 132 项 native／实际 WASM 完整结果一致，包含 metadata、摘要、完整批次、身份及删除；无宿主导入，缓冲释放／大快照保持 |
| `pnpm test:learning:backups` | 22 项 native／实际 WASM 完整结果一致 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm web:build` | 通过；WASM 4,551,899 字节、gzip 952,942 字节，高于 358,400 字节设计目标；既有 chunk-size 提示保留 |
| Rust 格式、文档及差异检查 | 通过；完整命令、退出码、源码身份与红／绿证据见共享 `issue-285.md` |

category-delete／concurrent-rename 回归复现了多余的 note conflict，已按桌面删除规则修复，
最终双向交换通过；abort、quota、unwritable 三种同步写失败均保留记录、outbox 与副本状态。
续期网络／坏 JSON 与已存在对象上的 upload 401 均明确要求重新登录；不可当作响应丢失成功。
Web Lock 与提交后的 BroadcastChannel 刷新实际同步订阅；浏览器声音偏好和当前播放资格保持本机。

相邻快照测试中已有的原生 SQLite／recoverable-switch 夹具需要额外预编译的 Tauri lib 测试
程序，本票不复验该项；#282 原有证据独立保留。这里的 native round trip 是共享 importer，
不代表物理桌面 GUI、真实 Google、移动浏览器、Safari／Firefox、离线语音或发行通过。
自动调度／PWA／账号清理是 #286，真实账号／设备与整体门槛仍在 #287／#294。
全量后端／native 的累计 60 秒超时由父任务及独立 CI 跟进票管理，本票没有放宽 runner。

## Web 学习 JSON 备份与安全恢复（#282，2026-12-20）

Windows x64，Node 26.13.1、pnpm 11.25.0、Rust 1.99.1、MSVC 18.12.1。
独立 Web 使用实际 Chromium／IndexedDB／WASM。完整 v6 下载经共享 Rust 构造，保留稳定双卡／
语法卡、类别、水位、评分／撤销、原始排程、retained usage、历史 wire ID、别名及删除屏障；
实际本机界面／浏览器声音偏好、账号凭据、Cookie 和 outbox 不进入学习快照。

| 检查 | 结果 |
| --- | --- |
| `snapshot.spec.ts`，已预编译原生程序 | 10 项通过；真实下载、非空覆盖取消／备份确认、Unicode 等价词头、语法重名／分类、恢复后的编辑／评分／重放、最新撤销、补齐撤销历史时保持原评分 wire ID、本机偏好保持、删除额度／历史／屏障及损坏／未知版本／abort／quota／不可写回滚 |
| 浏览器 JSON → 原生 → 桌面 ZIP → 浏览器 | 真实原生 preview、隔离 SQLite 导入／回读、recoverable switch／startup cleanup、导出；实际 WASM／IndexedDB 恢复后强制 Browser.crash，重开仍可查询／撤销 |
| 原生裸 JSON 预览负例 | 1 项通过；实际 owned staging／preview 接受有效 JSON，裸 Included、损坏及未知版本保留目标库和输入文件；四个共享 crate 的 doctests 通过 |
| `pnpm test:learning:backups` | 22 项原生／实际 WASM 完整结果一致；旧 JSON v1–v6、两个 Stored 条目名、ZIP64 尺寸、丢弃 Included 音频、压缩／重复／损坏／非对象 JSON 拒绝；无宿主导入 |
| focused core/storage + doctests | 20 项通过；先单独 locked 预编译，原 runner 硬 60 秒执行；四个共享 crate 的 doctests 通过 |
| `pnpm test:learning` | 124 项完整原生／WASM 对照通过，包含大快照及缓冲释放 |
| 生产静态包 | 已发出的 WASM 实际评分、刷新和撤销通过 |
| lint、typecheck、桌面／Web build、Rust 格式和文档链接 | 通过；Web WASM 4,345,676 字节，gzip 911,935 字节，超过 358,400 字节设计目标；既有 chunk-size 提示保留 |

原生 fixture 是真实编译代码和隔离文件／SQLite 执行，不代表物理桌面 GUI／文件选择器验收。
物理桌面、移动、Safari／Firefox、真实云账号与整体验收继续由父规格及 #287／#294 管理。
全量集成套件由父任务串行执行。旧 reader／手工无词典记录的回退限制保持，不能删掉 v6 字段或
虚构导入来源以绕过旧版准入；需保留当前学习库并使用兼容的升级前备份与独立数据目录。

## Web 本机法语语音与听力评分门控（#283，2026-12-20）

Windows x64，Node 26.13.1、pnpm 11.25.0、Rust 1.99.1，真实 Chromium／IndexedDB／WASM。
听力默认仅在浏览器运行时暂缓；本机开关和 voice URI 不写同步 outbox，不改用户暂停、双卡身份
或历史。声音按规范化 `fr`／`fr-*` 匹配，优先 `fr-FR`／`fr_FR`，可选择其他法语变体。
仅当前卡片当前会话的 `onstart` 开放评分；取消、错误、切卡、新会话和声音消失清除资格。
评分、撤销及刷新恢复继续由既有 WASM 和 strict 事务完成。

| 检查 | 结果 |
| --- | --- |
| 本机语音浏览器回归 | 开关／声音选择／刷新、无声音和延迟出现、暂停与 outbox 保持、延迟开始、取消和旧会话／旧卡回调、权限／硬件错误、声音消失及偏好写入失败通过 |
| 真实持久化与 WASM | 听力实际调用原有 WASM 排程并提交 IndexedDB，刷新后撤销恢复进度；15 项既有评分／失败／重放／设置／双卡身份 Web 回归通过 |
| 生产静态包 | 2 项通过：识义与听力评分／刷新／撤销使用已发出的 WASM 和实际 IndexedDB；语音回调受控 |
| 桌面共享队列及播放回归 | 86 项通过，使用既有 native IPC fixture；桌面播放及缺音频路径保持 |
| 原生／WASM 对照 | 124 项完整结果一致，无宿主导入；原生 learning 示例复用 #281 相同 Rust 源码的已编译程序，本票重新构建 WASM 并执行对照 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm web:build`、Rust 格式 | 通过；WASM 4,311,185 字节，gzip 898,243 字节，仍高于 358,400 字节设计目标；既有 chunk-size 提示保持 |

语音回调受控只证明门控，不能证明声音实际输出、语音质量或断网可用。
真实移动法语播放及浏览器新建双卡回到物理桌面的音频准备属于 #287；Google／Microsoft 真实账号、
移动端、Safari／Firefox 与整体发布仍在父任务及 #294 验收。原生进度／音频身份、协议 v1 和快照 v6
均未改变。日志、浏览器 artifacts 与官方接口／MIT 参考材料在本票工作树 `target/issue-283/`，
具体源码提交和命令见共享 `issue-283.md`；完整集成套件由父任务执行。

## Web 语法、评分及持久一级撤销（#281，2026-12-20）

Windows x64，Node 26.13.1、pnpm 11.25.0、Rust 1.99.1，原生编译使用 MSVC。
独立 Web 入口复用语法笔记、问答卡、复习队列与设置界面，真实调用 WASM FSRS 和共享
额度／分类／暂停规则。IndexedDB strict 事务同时提交评分前状态、原始请求与结果、
时间／时区／学习日、额度、进度及 outbox；最新有效评分的撤销资格跨刷新与强关恢复。

| 检查 | 结果 |
| --- | --- |
| `pnpm test:web` | 32 项真实 Chromium 检查通过，生产包专用检查在开发模式跳过；包含既有 18 项 Web 回归 |
| 真实持久化与失败路径 | 语法创建→归类→评分→刷新撤销→再评分→强制浏览器进程退出／重开保持进度、两条评分历史、撤销资格和 outbox；双标签同卡只接受一份；abort、quota、不可写保留草稿并回滚业务及 outbox |
| 设置、删除与冲突 | 五项字段 HLC 与设置操作同事务；分类范围、自动加卡及用户暂停恢复通过；删除保留已消耗额度与历史；外部进度更新使撤销失效；冲突锁匹配当前 generation，解除锁不返还已消耗额度 |
| 大集合请求 | 10,000 条记录、10,001 张卡和 2,000 条历史／保留额度通过有界 WASM 请求；超额后队列报告 quota，历史保持 |
| 锁定 native learning 示例构建、`pnpm wasm:build`（由 `pnpm web:build` 执行）、`pnpm test:learning` | 124 项原生／真实 WASM 逐字段对照通过，无宿主导入；WASM 4,311,180 字节，gzip 898,385 字节，高于 358,400 字节设计目标 |
| `pnpm rust:test:build` 后的定向硬 60 秒 runner | 69 项通过：共享 JSON 1、复习 45、范围／撤销 7、语法 16；四个共享 crates 文档测试通过，执行截止时间保持 |
| 桌面共享界面回归 | 21 项通过（45.5 秒）：语法、分类、复习范围及分类生命周期；使用既有 native IPC fixture |
| 生产静态包检查 | 实际 `dist-web/index.html` 两次载入已发出 WASM，评分、刷新及撤销通过，无页面错误 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm web:build`、Rust 格式及文档链接 | 通过；构建保留既有 chunk-size 提示 |

入口 13 与入口 2 的有界批次仅整合 Rust 返回的排序键、额度和窗口位置，宿主不重写
FSRS 或队列规则。未实现的快照交换（#282）、云同步与浏览器语音（#283）继续返回真实错误；
默认听力暂缓是局部运行时事实，不改写用户暂停、历史或卡片进度。
日志、持久 profile 与产物位于本票工作树 `target/issue-281/`，源码提交及命令记录在共享
`issue-281.md`。完整集成套件由父任务执行。真实提供商／账号、物理原生 GUI、移动端、
Safari、Firefox 及旧版读者验收未执行，既有 #280 手工记录旧读者限制保持；本节不声明发行就绪。

## 独立 Web 学习端与真实浏览器存储（#280，2026-12-19）

Windows x64，Node 26.13.1、pnpm 11.25.0、Rust 1.99.1。独立 `dist-web/index.html`
复用三语、三主题笔记及分类组件，真实 WASM 校验手工内容并构造协议 v1 待发操作。
IndexedDB 的同一 strict 写事务提交业务记录、分类关系、双卡身份、outbox 和修订水位，
只有 `oncomplete` 确认。手工记录保持 `reference: null`、`digest: []`，原生读写及
快照 v6 准入兼容；既有识义卡排程不因补齐听力卡改变。

| 检查 | 结果 |
| --- | --- |
| `pnpm test:web` | 18 项真实 Chromium 检查通过（33.9 秒）：关闭重开、强制浏览器进程退出与持久 profile、双标签广播及修订冲突、幂等保存／双卡、分类改名及删除、到期排序、三语三主题 |
| 存储故障与升级 | 请求成功后 abort、配额不足及不可写均保留输入，业务／身份／outbox 回滚；blocked 升级保留数据，versionchange 关闭旧连接并拒绝旧标签写入 |
| 锁定 Rust 预编译及硬 60 秒定向 runner | 31 项原生测试和共享 crates 文档测试通过；覆盖手工快照的 SQLite 导入、编辑、导出和重读及既有生词回归 |
| 桌面笔记／分类浏览器回归 | 26 项通过（36.6 秒）；使用既有 native IPC fixture，不代替原生 GUI 验收 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm web:build` | 通过；独立包排除桌面权限／OCR 模块，保留 UI 许可；构建保留既有 chunk-size 提示 |
| 最终生产静态包 Chromium 检查 | `index.html` 实际载入 WASM，生词与双卡在标签页关闭重开后保持；无页面运行错误；`production-smoke.log` |
| `pnpm learning:build`、`pnpm test:learning` | 110 项原生／真实 WASM 逐字段对照通过；WASM 4,186,604 字节，gzip 870,165 字节，高于 350 KiB 目标 |

记录数不消耗排程入口 16 KiB 输入预算；超过既有 1 MiB 协议操作边界的内容失败且保留输入。
听力能力延后仅作用于运行时，不写暂停或重置进度。日志、构建与 profile 保留于本票工作树
`target/issue-280/`，源码提交及命令记录在共享 `issue-280.md`。
语法／评分／撤销、交换／云同步及浏览器语音由后续票交付；完整集成套件由父任务执行。
物理移动端、Safari、Firefox、原生 GUI 与真实提供商验收未执行，本节不声明发行就绪。

## 共享学习规则与真实 WASM JSON 对照（#278，2026-12-19）

Windows x64，Rust 1.99.1、pnpm 11.25.0、Node 26.13.1。
桌面实际调用 `lexique-core::learning` 的原始学习日额度、分类范围、暂停／到期资格及排序规则，
快照捕获和导入调用共享的 v6 构造及严格校验。FSRS 6.6.2、参数、时区及已确认评分历史保持。
单一无宿主导入 WASM 产物同时提供排程、同步、快照和已验证检查点判定，
入口限制及缓冲区生命周期见[共享学习 ABI](wasm-learning-abi.md)。

| 检查 | 结果 |
| --- | --- |
| 分别预编译后，沿用硬 60 秒执行器的原生定向测试 | 234 项通过：学习／快照等 113、同步评分 12、其他同步引擎 44、同步存储 30、远端契约 35；共享 crates 文档测试通过 |
| `pnpm learning:build`、`pnpm test:learning` | 真实 `WebAssembly.instantiate` 的 109 项完整结果与原生逐字段一致；含 34 项学习／同步独立预期、74 项排程向量及有效大快照 |
| WASM 请求／结果边界和大对象释放 | 超限、非法 UTF-8、过期及错误指针均拒绝；100 条记录的 1,245,434 字节有效结果内容保持；四轮 8 MiB 请求和四轮大结果读取后临时容量为零，线性内存稳定为 17,039,360 字节并复用 |
| WASM 体积 | 原始 4,186,628 字节，gzip 870,116 字节；高于小于 350 KiB（358,400 字节）的设计目标 |
| 桌面 Rust 库编译、格式与文档链接 | 通过；桌面编译保留既有未使用代码警告 |
| V03 相同数据库目录的基线／当前对照 | 两棵树均通过 4 项，事务和竞争写入预算及执行截止时间保持 |

对照覆盖四类冲突、HLC 平局、generation 删除屏障、同词双卡独立历史、原始时区与离线超额、
分类／暂停／排序及检查点选主。原生回归使用真实 SQLite；远端测试使用既有契约和故障注入边界。
日志和产物位于本票工作树的 `target/issue-278/`，提交、命令、平台及结果记录在共享实施证据 `issue-278.md`。

一次默认数据库目录的 V03 运行有一项超过 100 ms 事务预算（112.0859 ms）；相同目录的基线和当前
对照均通过，原始差异原因尚未确认。较大的合并测试批次触发 60 秒截止时间，分批后的上述测试均通过。
完整集成套件、原生 GUI、浏览器持久化／设备会合、其他平台与真实网盘账号验收由后续集成完成；
本节不声明 WASM 体积目标或发行就绪已经达成。

## 桌面 OneDrive 大对象、续传与 delta（#289，2026-12-19）

Windows x64，Rust 1.99.1、pnpm 11.25.0；锁定依赖，原生库先单独预编译，
再使用既有硬 60 秒 runner 执行定向测试。真实回环 HTTP 传输 4,194,304 与
4,194,305 字节对象；较大对象采用 3,276,800 字节片段，上传与会话状态请求
不携带 bearer，完成后回读实际字节，以长度与 SHA-256 判定不可变内容。

原生故障检查覆盖首片后 503、取消及 SQLite／store 重开、缺失范围查询、
中间响应丢失后的 416、404／410 与本地过期时间、无效范围、独立根目录／路径、
分页 delta 的持久游标、文件／父文件夹改名及省略名称的删除、410 完整扫描和重新
枚举、429／503 的 `Retry-After`、无效或中断分页及断开清理。失败保留待发学习；
部分对象和坏字节不能发布成功提交，重开后仍拒绝覆盖坏对象。

两份独立磁盘 SQLite 通过真实原生周期同步大于 4 MiB 的检查点：Google 绑定库先
通过共享引擎发布，断开后在 OneDrive 引导中上传 81 条语法记录、分类、两次评分
与一次撤销；中断后重开续传，第二副本导入，再返回一次撤销，完整稳定历史与
FSRS 状态收敛。Google 绑定阶段使用共享引擎存储夹具；Google HTTP 回归另行执行。
三语设置移除旧 4 MiB 能力错误，保留管理员授权及提供商切换流程。

| 检查 | 结果 |
| --- | --- |
| 锁定桌面 Rust 库预编译、`cargo fmt --all --check` | 通过；保留既有 5 项 speech cache 未使用代码警告 |
| 硬 60 秒 runner：`sync_runtime::`、`onedrive::`、`google_drive::tests::` | 55／14／48 项通过，分别 41.40／4.97／17.63 秒 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；保留既有构建 chunk-size 提示 |
| OneDrive／提供商／清理设置浏览器检查 | 17 项通过 |
| `pnpm test:docs`、`git diff --check` | 通过 |

日志位于本票工作树 `target/issue-289/`；提交、命令、通过／失败／跳过结果及
固定官方／MIT 参考源码由共享 `issue-289.md` 实施交接记录保存。
完整存储／集成套件由 #276 父任务串行执行。真实 Microsoft 个人、工作／学校及
组织策略账号，物理 Windows 便携 GUI、macOS Keychain／设备、发布验收仍未执行；
回环结果不代表 Microsoft 实网验收，实网门槛由 #294 统一收口。

## 桌面 OneDrive 小对象同步（#288）

Windows x64 的锁定原生预编译与现有硬 60 秒执行 runner 分开运行。回环 Graph
覆盖 approot 一级发现、数据集创建、分页、不可变会话上传、实际字节校验、冲突、
响应丢失、受限读取、限流、公开 PKCE 授权与续期错误。两份独立 SQLite 目录通过
同一原生同步周期会合分类、语法笔记、评分及撤销；这不是 Microsoft 实网验收。

三语设置自动化覆盖 UUID-only OneDrive 登录、错误格式阻断、管理员授权错误、
4 MiB 能力限制和断开 Google 后的显式提供商切换。既有 Google、设置、待清理、
替换和恢复回归继续单独核对。完整命令、源码 SHA、通过／失败／跳过和原始日志
由 #288 的集成交接记录保存。

真实 Microsoft 个人及工作／学校账号的 consent、AppFolder、冲突和双设备会合，
物理 Windows 设置交互、macOS Keychain／设备运行及 release 验收仍未执行。
本节记录 #288 当时的小对象边界；后续大对象续传和 delta 见上方 #289 记录。
完整存储及集成套件由 #276 集成阶段串行执行。

## Schema 25 与单活动云盘提供商（#279，2026-12-19）

Windows x64，功能分支 `t3/schema25-multicloud-providers`，实现基线
`2040e65d3310a45d63b271fe9327c47f4718fbfa`。Schema 24 的 Google 绑定、目录、游标、
冻结批次预分配文件身份、outbox、清单缓存及待清理暂停状态迁移至 Schema 25；
上传会话按提供商、目录及路径隔离。旧 Google 凭据首次读取迁至命名槽，写入失败保留旧槽。
原生运行时与设置契约公开唯一当前提供商和可用提供商，连接、授权或清理暂停时拒绝切换。

| 检查 | 结果 |
| --- | --- |
| Schema 24→25、迁移失败回滚／重试、会话隔离、恢复与冻结批次续传 | 61 项存储回归通过；含 3 项迁移、7 项恢复、16 项存储及 35 项远端同步测试，四个包的 doctest 通过 |
| 学习快照构造／准入／导入、历史迁移和本机 AI 配置保留 | 49 项通过，分别为 6／20／9／6／8；四个包的 doctest 通过 |
| 原生运行时、Google 适配器、Windows DPAPI 与整包恢复 | 98 项通过，分别为 43／48／6／1；原生周期实际消费升级前冻结批次，保留原提交身份 |
| 同步设置、清理、替换、恢复、学习、严格契约与提供商 UI | 62 项 Playwright 通过；提供商选择及三语连接错误另有 4 项最终回归通过 |
| `pnpm install --frozen-lockfile`、lint、typecheck、build、Rust 格式与预编译 | 通过；桌面构建仍有既有大 chunk 与未使用代码警告 |

测试使用真实历史 SQL 构造 Schema 24、SQLite、现有凭据存储边界及 loopback／注入远端。
预编译与执行分开，执行沿用现有硬 60 秒 runner。日志位于该工作区的 `target/issue-279/`；
提交与命令收据位于共享实施证据中的 `issue-279.md`。
云端协议 v1 与学习快照 v6 保持。基线旧读者的高版本检查及 Schema 24 上限已经源代码核验；
升级库回退使用升级前备份和独立目录，保留升级后的库与学习备份。

真实 Google 账号升级／撤销、旧应用二进制实际启动、Windows 原生设置页、macOS Keychain、
移动端及发布验收尚未执行。OneDrive 适配器属于后续任务；本阶段仅公布 Google Drive 可用。
完整集成测试由集成分支另行串行执行。

## 私有在线端控制面 BFF（#284，2026-12-19）

`apps/bff` 新增 Google Drive 授权／准入／续期／退出及 Workers／Node 24 Docker 共用 Fetch Handler。
Windows x64 定向验证覆盖实际回环 OAuth／RSA OIDC 服务与 HTTP Cookie 往返：签名及声明拒绝、
默认拒绝与已验证邮箱白名单、单次 consent 重试、刷新令牌轮换、Cookie 篡改／跨名移植、CSRF、
限流与 sealing key 轮换；临时上游故障保留已有会话并显示真实错误。

两种部署包装均通过相同 HTTP 授权流程及静态 HTML／实际 WASM 实例化；本机 Wrangler／workerd
实际启动后通过同源静态资源、禁止缓存的 providers 与缺白名单拒绝检查。
命令与平台证据由本任务 `target/issue-284/` 保留。Docker 镜像构建／容器执行、真实 Google 账号、
托管 Workers 域名及移动浏览器 HTTPS Cookie 验收尚未完成；CI 已配置 Docker 构建与容器烟测。
这些结果不替代 IndexedDB／同步数据面、原生存储或正式发行验收。

## 共享纯 Rust 同步判定（2026-12-19，#277）

Windows x64，桌面 SQLite 已改为在现有事务中调用 `lexique_sync::merge` 的操作、冲突、身份别名、generation 删除屏障、字段 HLC 与评分历史规则。保留所选评分分支及原 FSRS 结果，原始学习日、快照 v6 和事务发件箱语义保持；模块边界见[架构记录](architecture.md)。

`pnpm rust:test:build` 单独预编译后，复用 `scripts/test-rust.mjs` 的硬 60 秒执行器完成 119 项定向回归：同步引擎 56、同步存储 16、同步恢复 7、远端契约／故障注入 33、纯核心 7；共享 crates 文档测试通过。覆盖四类冲突、同词双卡独立评分、删除／迟到操作、身份合并后的撤销及备份恢复、五项设置 HLC 平局、重复应用和业务／outbox 原子性。原始日志保留在本票工作树的 `target/issue-277/`。

真实 Google 账号及桌面／浏览器设备会合未重测；远端契约测试不代表实网验收。完整后端与桌面／前端套件由规格集成验证执行。实际 WASM 调用、ABI 与跨端对照属于后续 #278，移动 Safari/PWA 与 OneDrive 继续按汇合工单分别验收，本节不扩大平台或发行就绪范围。

## 凭据清理修复再次审查（2026-12-18）

Windows x64，审查基线 `0f657d8ffa7a6db0f28dac4390ac49ad1e119d1d`。规范与需求分别审查本轮凭据清理、暂停和恢复差异；保留其他 OCR 工作区改动。
清理错误链保留本地失败原因及可选的远端撤销失败，公开显示与调试文本继续脱敏；OAuth 配置不可用时的备用清理分支复用同一脱敏错误类型，保留原有配置失败状态；共享 AI 整份保存使用立即事务保护配置检查与更新，防止覆盖并发新增 Profile；Windows 在正常或缺失的凭据文件中清理不存在的槽不创建或重写文件，损坏文件仍按既有规则备份并重建。持久暂停、显式重试、整包恢复标记保留及远端撤销单独失败的行为保持。

| 检查 | 结果 |
| --- | --- |
| 清理错误原因、并发 Profile 保存、不存在的凭据槽及备用清理错误脱敏回归（修复前） | 四项分别复现失败 |
| 原生 OAuth／同步／AI／Windows DPAPI／整包恢复定向回归 | 103 项通过、1 项忽略：分别为 48／38／10／6／1 项通过；包含不存在槽、损坏文件恢复及备用清理错误脱敏 |
| 全部同步界面 Playwright | 91 项通过 |
| 格式、workspace 编译、lint、typecheck、build、文档链接与差异检查 | 通过；最后一次备用清理修正后再次检查 Rust 格式与 workspace 编译 |

证据保留在 `target/sync-cleanup-review/`；原生测试预编译独立于硬 60 秒执行限时。
共享 crates 未改动，沿用下节已通过的 429 项共享后端验证。真实 Google 撤销、Windows 系统清理失败及 macOS Keychain 实机仍未执行。

## Google Drive 待清理暂停与显式重试（2026-12-18）

本机 Windows x64 未提交工作区，基线 `0f657d8ffa7a6db0f28dac4390ac49ad1e119d1d`。
断开前提交本机 `sync-disconnect-pending` 标记；清理失败保留账号、目录绑定和缓存，并阻止自动／手动同步、授权、凭据切换和远端数据集操作／修复。标记在重启与整包恢复后保留，不进入学习快照或云端载荷。清理成功后事务删除连接状态与标记；提交失败可幂等重试，仅远端撤销失败时仍完成本地断开并显示错误。
设置页与侧栏通过严格 `cleanup_pending` 字段显示暂停，提供“重试清理”；“重新加载”仅刷新状态，成功后须重新登录。

| 检查 | 结果 |
| --- | --- |
| 新增持久清理标记回归（修复前） | 已复现：状态响应缺少 `cleanup_pending`，1 项失败 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过 |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` | 预编译通过 |
| `node scripts/test-rust.mjs --desktop-lib sync_runtime:: --test-threads=1` | 37 项通过，覆盖文件重开、暂停准入、清理重试及事务提交失败 |
| `node scripts/test-rust.mjs --desktop-lib google_drive:: --test-threads=1` | 48 项通过、1 项忽略 |
| `node scripts/test-rust.mjs --desktop-lib ai_provider_commands:: --test-threads=1` | 9 项通过 |
| `node scripts/test-rust.mjs --desktop-lib restore_tests::preparation_preserves_b_and_ordinary_startup_installs_verified_a --exact --test-threads=1` | 1 项通过，验证整包恢复保留标记与学习数据 |
| Playwright 首条暂停／失败／重试回归 | 1 项通过，随后执行全部同步界面用例 |
| `pnpm --filter @lexique/desktop test:e2e`（全部 `sync-*.spec.ts`） | 90 项通过；补充远端撤销提示后，对 `sync-cleanup`／`sync-sidebar`／`sync-contract` 复验 14 项通过 |
| `cargo fmt --all --check`、`cargo check --locked --workspace`、`git diff --check` | 通过 |
| `pnpm rust:test:build`、`pnpm test:rust` | 预编译及共享后端 429 项通过，保持既有 60 秒硬限；先前一轮超时记录保留于下节 |
| `pnpm test:docs` | 通过 |

本轮日志保留在 `target/sync-cleanup-pending/`，先预编译再按既有硬 60 秒限时执行 Rust 测试。
原生回归使用真实 SQLite（含文件重开与延迟外键提交失败）及注入的凭据失败；Playwright 使用原生 IPC 夹具。
忽略项 `compiled_default_resolves_without_runtime_configuration` 需要私有编译期 OAuth 配置。
尚未实测真实 Google 撤销、Windows DPAPI 系统清理异常或 macOS Keychain；此修复不扩展已发布版本或平台验收结论。

## 配置删除与凭据清理失败回归

本机 Windows x64 未提交工作区，基线 `0f657d8ffa7a6db0f28dac4390ac49ad1e119d1d`。
共享 AI 配置的整份保存先检查已有 Profile 是否被遗漏，拒绝隐式删除且不写入替换密钥；
显式删除继续复用 SQLite 事务，并在 Profile 已不存在时清理主槽与默认迁移 Profile 的旧槽，
清理失败可再次重试。Google Drive 仅在本地 OAuth 凭据清理成功后删除账号、绑定和清单；
本地清理失败保留绑定并返回错误，远端撤销失败但本地清理成功时仍完成本地断开。

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all --check`、`git diff --check` | 通过 |
| `cargo check --locked --workspace`、`pnpm test:docs` | 通过；文档检查覆盖 663 文档、5,048 本地链接 |
| `pnpm rust:test:build`、`cargo test --locked --release -p lexique-desktop --lib --no-run` | 通过 |
| `node scripts/test-rust.mjs --desktop-lib ai_provider_commands:: --test-threads=1` | 9 项通过 |
| `node scripts/test-rust.mjs --desktop-lib google_drive:: --test-threads=1` | 48 项通过、1 项忽略 |
| `node scripts/test-rust.mjs --desktop-lib sync_runtime:: --test-threads=1` | 34 项通过 |
| `pnpm test:rust` | 触发既有 60 秒硬超时，未取得全量通过结果；日志未见断言失败 |

日志保留在 `target/credential-delete-fix/`。忽略项
`compiled_default_resolves_without_runtime_configuration` 需要私有编译期 OAuth 配置。
本轮使用真实 SQLite、原生 Rust 测试和注入的凭据存储失败，未实测 Windows DPAPI／macOS Keychain 的系统异常或真实 Google 授权。

## OCR 错误分类、设置同步与降级边界验证（2026-12-18）

本机工作区，基线 `4e364b4cd5cf84b267d9f964d6b85afae76a6590`，Windows x64。
验证范围覆盖：`translation-preferences` 写入 `profile_id`／`model_override` 后旧版带 `#[serde(deny_unknown_fields)]` reader 的拒绝行为及剥离两字段后的回退兼容；`ResidentOcrWorker` 30 秒超时映射为结构化 `timeout` 错误码（取消映射为 `cancelled`）；翻译页快捷 OCR 选择在连续截图间保持会话选择，并在「设置 → OCR」保存新全局默认时清除会话覆盖；共享 `ai_provider_commands::resolve_ai_provider_target`、`archive.rs` 有界 ZIP 解压辅助与 `OcrManager::recognize_with_token` 复用路径。

| 检查 | 结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 全部通过 |
| `pnpm --filter @lexique/desktop test:e2e e2e/service-ui-improvements.spec.ts e2e/ocr-pipeline.spec.ts` | **28 项通过、0 失败**（29.4 s，覆盖设置页变更全局默认覆盖旧快捷选择与 Web Worker `timeout` 分类） |
| `cargo fmt --all -- --check`、`pnpm rust:test:build` 与独立 `pnpm test:rust` | 全部通过（含 `#[serde(deny_unknown_fields)]` 降级边界测试） |
| `cargo test --locked -p lexique-desktop --lib`（`ocr::`、`translation_commands::`、`ai_provider_commands::`）与 `cargo check --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` | 全部通过（`offline_model_benchmark` 按用途忽略） |
| `pnpm test:docs`、`git diff --check` | 663 文档、5,048 本地链接、0 问题通过 |

未在本轮重跑全套 14 份 E2E 与 Windows 便携 release／macOS 实机验收，既有实机与发布门槛保持不变。

## 设置与翻译页交互优化（2026-12-17）

本机未提交工作区，基线 `b0d81941df72b871412b8696681b4f301bec2dbd`，Windows x64。
用户人工反馈确认翻译服务、OCR 与 AI OCR 翻译运行正常；此反馈属于修改前的测试结果。
本轮统一设置子标签与内容容器，增加保存翻译服务下方间距，并精简中、英、法设置说明。
设置页及翻译页 OCR 下拉菜单已恢复为单一原生 `<select>` 样式（移除自定义弹出层，避免同时出现两种下拉样式），重复选择当前翻译服务保留未保存的密钥草稿。
设置页 `label:has(> select)` 已收紧为 `width: fit-content; max-width: 100%` 并阻止点击 `<label>` 非控件区域时将 `click` 转发至 `<select>`，修复点击下拉框右侧空白或标签文字时菜单收起后立即重开的缺陷。
翻译页同语言不发送翻译请求，原文支持一键复制；截图按钮仅显示图标并保留可访问名称。
AI 视觉预设为独立菜单，仅在选中 AI 视觉且引擎就绪时显示；截图和新图片保留当前 Provider／预设，
快捷切换仍不改写全局默认。原有识别、流式输出、取消、降级与凭据处理继续沿用既有实现。

| 检查 | 结果与本机证据 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/ui-service-polish/lint-select-label-fix.log`、`typecheck-select-label-fix.log`、`build-select-label-fix.log` |
| `pnpm --filter @lexique/desktop test:e2e service-ui-improvements.spec.ts ocr-settings.spec.ts --workers=2` | **27 项通过**；覆盖单一原生 `<select>`、`<label>` 宽度收紧与点击标签不重触发 `<select>`、当前选项保留密钥草稿、同语言不发请求、截图含采集中状态保留 Provider、独立 AI 预设及未配置提示、原文复制成功／失败、OCR 设置及三套主题容器与保存按钮间距；`target/ui-service-polish/e2e-select-label-fix.log` |
| Windows x64 原生 WebView2 真实 Win32 鼠标点击复验 | 修复前：点击 `<select>` 右侧空白、标签文字及标签右侧空白均触发原生弹出层立即重开（`after: 1`）；修复后重新编译 `target/release/lexique-desktop.exe` 复测，4 类点击场景全部稳定收起（`after: 0`） |
| ONNX OCR 真实离线推理、打包与原生集成验证 | 发现并修复 `onnx_local.rs` 优先读取外部 `keys.txt` 导致 RapidOCR `latin_PP-OCRv5_rec_mobile.onnx` 内置 `character` 词表顺序偏移（修复前置信度 98.98% 但输出乱码）；修复后 `onnxruntime` v1.23.2 + `rapidocr-latin-mobile` 全部 SHA-256 校验通过，`scripts/bench_onnx_ocr.py` 对 `ocr-french.png` 实测冷启动 **1,006 ms**、热推理平均 **65 ms**（4 线程）、置信度 **98.98%**、法语重音／弯撇号／换行字符准确率 **100.0%**；Rust ONNX 单测 **30/30 通过**，Python 打包／基准单测 **7/7 通过**，Playwright ONNX E2E **19/19 通过**；原生 WebView2 应用验证 `need_download` → `ready`（UI 徽章 `就绪`）、重启持久化及翻译页默认引擎为 `onnx_local`；证据见 `target/onnx-verify-20261217/bench-french.json` |
| `pnpm test:e2e --workers=4` | **920 项通过／11 项失败**；失败项沿用精简前的文案、截图按钮文字或同语言翻译数据；`target/ui-service-polish/all-e2e-final.log` |
| `pnpm test:e2e --last-failed --workers=4` | **11 项通过／0 失败**；覆盖词典资源与 AI 本机隐私说明、法语／英语源文与译文的独立朗读、三主题纯图标截图及 360px 布局；运行时代码与全量检查相同，已覆盖全部 **931 项**；`target/ui-service-polish/e2e-last-failed.log` |
| `pnpm test:docs`、`git diff --check` | 通过；`target/ui-service-polish/docs-final.log`、`diff-final.log` |
| `pnpm test:native:fixtures`、`pnpm desktop:build --no-bundle` | Windows x64 通过；`target/manual-ui-services-20261217-v2/native-fixtures.log`、`build.log` |
| Windows x64 Full 本地测试包（v2） | **1,253 个文件校验与 ZIP 回读通过**；压缩包 220,858,753 字节，解压 539,673,479 字节；含离线语音及内置法英 OCR，不含个人学习数据和服务配置；`target/manual-ui-services-20261217-v2/test-package.json` |

新包及人工验证清单位于 `target/manual-ui-services-20261217-v2/artifacts/`，源码为上述基线加未提交修改。
旧版 v1 Full 测试包与压缩包已删除，其 288 个运行数据文件完整保留于
`target/manual-ui-services-20261217-v2/preserved-data-from-20261217-v1/Lexique-data/`；历史验证记录和发布资产保留。
本轮新界面的 Windows 原生实机、真实服务网络及其他平台执行尚未重新验收。

## AI 配置状态、设置标签与主题滚动条（2026-12-16）

本机未提交工作区，基线 `53a662b00da13b4fb86021b249798e9e3950dcc7`，Windows x64。
AI 翻译按绑定的共享 Profile 解析服务地址、默认模型／模型覆写与密钥状态，保留旧版配置读取；
快捷切换即时保存并读取目标 Profile，读取失败时保留已保存的服务选择、显示错误并禁用翻译。
Google／Microsoft 等非 AI 服务不读取闲置 AI 配置。
词典、OCR 与 AI／服务设置按功能采用横向子标签，保留普通草稿并清除切换后未保存的密钥；
三套主题覆盖标签选中／悬停／键盘焦点、窄窗换行及滚动条默认／悬停／按下状态。
MDX 沙箱文档随主题重新载入滚动条样式，HTML 清理、CSP 与空 `sandbox` 保持有效。

| 检查 | 结果与本机证据 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck` | 最终运行时代码通过；`target/settings-polish/lint-final.log`、`typecheck-final.log` |
| `pnpm build`、`pnpm desktop:build --no-bundle`（Cargo `--locked`） | 最终源码前端构建与 Windows x64 release 编译链接通过；`target/settings-polish/native-build.log` |
| `pnpm --filter @lexique/desktop test:e2e translation-profile-readiness.spec.ts settings-tabs-theme.spec.ts dictionary-tabs.spec.ts ocr-onnx-models.spec.ts ocr-settings.spec.ts settings-layout.spec.ts translation-switcher.spec.ts translation.spec.ts dictionary-resources.spec.ts cefr-gender.spec.ts --workers=4` | **117 项通过、0 失败**；包含绑定 Profile、缺少／不可读密钥、本地免密钥、模型覆写、删除绑定、非 AI 配置隔离、快捷切换失败、三语、三主题、360px 与桌面宽度、沙箱样式刷新与隔离；`target/settings-polish/focused-final.log` |
| `pnpm --filter @lexique/desktop test:e2e ui-followup.spec.ts --workers=2` | **12 项通过、0 失败**；包含翻译保存不可用时保留输入的密钥、不显示保存成功；`target/settings-polish/ui-followup-final.log` |
| `pnpm rust:fmt`、`pnpm rust:check` | Rust 格式及锁定工作区编译通过；`target/settings-polish/rust-format.log`、`rust-check.log` |
| `pnpm rust:test:build` 后独立运行 `pnpm test:rust` | **421 项通过、0 失败、0 忽略**，保留执行阶段硬 60 秒上限；`target/settings-polish/storage-build.log`、`storage-tests-isolated.log` |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` 后运行 `node scripts/test-rust.mjs --desktop-lib translation_commands::tests:: --test-threads=1` | **5 项通过**；覆盖绑定 Profile 凭据状态、旧配置迁移与不可读密钥，响应不泄漏密钥；`target/settings-polish/desktop-test-build.log`、`desktop-tests-final.log` |
| `node ../../target/settings-polish/native-ai-check.mjs ../../target/issue-253/settings-ai-20261216-final`（从 `apps/desktop` 运行） | 最终 release 程序使用 `LOCAL-DEV-ENV.md` 的测试 AI 配置；旧 URL／模型为空时绑定状态正确，真实连接 2224 ms、UI 翻译 **Bonjour → Hello**、快捷切换、三主题设置、正常重启保持及清除绑定密钥后的状态均通过；`target/issue-253/settings-ai-20261216-final/settings-ai-result.json`，清理后 hosts／workers 为空、helpers 为 0 |
| `node ../../target/settings-polish/native-scrollbar-check.mjs ../../target/issue-253/settings-scrollbars-20261216-final`（从 `apps/desktop` 运行），PNG 像素采样 | 最终 release 程序三主题 × 默认／悬停／按下 **9 项颜色均匹配主题值**；`target/settings-polish/scrollbar-colors-final.json`、`target/issue-253/settings-scrollbars-20261216-final/`，清理后 hosts／workers 为空、helpers 为 0 |
| `pnpm test:docs`、`git diff --check` | 文档格式／本地链接与差异格式检查通过；`target/settings-polish/docs-final.log` |

全量 E2E 调用 `pnpm --filter @lexique/desktop test:e2e --workers=4` 的留存结果为 **913 通过／4 失败**
（`target/settings-polish/all-e2e.log`）；四项未适配子标签导航的用例均在上述最终专项运行中通过。
最终工作区未重跑全量套件，不将专项结果表述为全量通过。初次并行负载下的存储运行触及硬 60 秒上限，
独立执行结果见表。macOS 原生界面、滚动条及 Keychain 未在本轮实机验证；本轮未发布安装包。

用于人工验证的 Windows x64 Full 离线包为
`target/settings-polish/offline-package-20261216/Lexique-0.1.0-beta.4-windows-x64-full.zip`，
220,800,162 字节，含离线语音；现有 `package_portable.py --variant full` 校验及回读 **1,250 文件通过**，
`pnpm test:native:fixtures` **3 项通过**。新包原始 CDP 原生检查通过启动、三份词典、变位、本地 CPU
语音合成、三主题设置、正常退出与重启保持；报告在
`target/issue-253/settings-offline-raw-cdp-20261216/offline-package-result.json`，清理后 hosts／workers／helpers 为空。
Playwright 仪表化检查在语音步骤发生 renderer access violation，dump 的异常地址位于
`RTSSHooks64.dll + 0x1490AF`；此检查未通过，诊断在 `target/settings-polish/offline-package-crash.json`。
未改动 RTSS 进程或设置，不将原始 CDP 结果表述为仪表化检查通过或整机离线验收。
已删除六组被替代的旧测试程序包、ZIP 与校验旁文件，释放约 2.33 GiB；旧包的两份运行数据、
历史验证日志与截图保留，清单见 `target/settings-polish/old-package-cleanup.json`。

## 多引擎 OCR 与共享 LLM 提供商验收（#261／#271，2026-12-15）

集成分支基线 `feat/multi-engine-ocr-and-shared-llm`（`0c2b6c643448e6898c43554ff1ae14aaa249050d`，
整合 #262–#270），验收分支 `feat/ocr-271`（补充 `ai-providers`／`ocr-preferences` 同步检查点隔离、
旧版降级兼容与 ONNX 便携目录搬移回归）；运行环境为 Windows 11 Home x64 `10.0.26300`。
完整命令、产物校验、忽略项说明与待验清单见 [#271 证据](evidence/issue-271/README.md)与
[检查记录](evidence/issue-271/checks.json)。

- **共享后端与存储**：`cargo fmt --all -- --check`、`cargo check --locked --workspace`（101.635 s）
  与独立预编译 `pnpm rust:test:build`（20.151 s）通过。`pnpm test:rust` 首次冷缓存运行因
  `speech_work` 耗时 42.68 s 触及 60 秒硬限（原因未单独归因）；复跑在 **50.675 秒**通过，
  **427 项、46 个测试程序与 4 包 doctest 全通过、0 忽略**，保持硬 60 秒执行上限。覆盖 `ai-providers`
  与 `ocr-preferences` 持久化、旧 `translation-preferences.openai_compatible` 首读无损迁移、
  学习快照 v6 与云同步检查点／outbox 排除、`preserve_*` 与 `replace_sync_checkpoint` 目标保留、
  以及 schema 24 与旧 `TranslationPreferences`（`#[serde(deny_unknown_fields)]`）的降级拒绝／剥离字段回退边界。
- **桌面原生库与 Windows x64 构建**：`cargo test --locked -p lexique-desktop --lib` **378 项通过、
  0 失败、9 项按用途忽略**（测试执行 57.59 s，含编译 318.831 s），其中 `ocr::`／`llm::`／
  `translation_store::`／`translation_credentials::` 占 **70 项通过、1 项忽略**（`offline_model_benchmark`
  需真实本地 ONNX 权重）。覆盖前／后处理、`request_id` 与 `CancellationToken` 取消、1 份原始截图缓存、
  默认关闭的单向离线降级、共享 `LlmProvider` 与 AI 视觉 SSE／64×32 `OK` PNG 回环测试、腾讯云官方
  TC3 v3 签名向量与回环错误映射、Windows DPAPI `tencent_ocr`／`ai_provider:<id>` 隔离与旧槽回读、
  ONNX 清单 ETag／镜像回退／HTTP `Range` 断点续传／SHA-256／路径穿越与符号链接拒绝／原子切换／
  便携 `Lexique-data/` 目录搬移保持，以及纯 Rust DBNet／`cls`／CTC 解码与 30 秒／10 分钟卸载钩子。
  `cargo build --locked --manifest-path apps/desktop/src-tauri/Cargo.toml` 编译链接通过（101.556 s），
  生成 `target/debug/lexique-desktop.exe`（46,713,856 字节）。
- **Python 打包／基准与前端回归**：经 `uv` 托管 Python 运行 `test_package_ocr_onnx.py`（5 通过，
  含 `pnpm test:ocr:onnx`）与 `test_bench_onnx_ocr.py`（2 通过）；`pnpm lint`、`pnpm typecheck`、
  `pnpm build` 全部通过。Playwright Edge 先通过 `e2e/ocr.spec.ts` 5 项冒烟（42.8 s），随后 14 份
  OCR／翻译／设置／截屏／快捷键／取词用例共 **187 项全部通过、0 失败、0 跳过**（138.771 s），
  覆盖设置页 9 分组、能力探测裁剪、AI Profile CRUD 与文本测试、OCR 引擎设置与 64×32 测试交互、
  翻译页轻量引擎／预设一键重识别、流式中止、结构化错误恢复入口、三语、三套主题及窄／宽视口。
  `pnpm test:docs` 全仓库文档格式与链接检查 0 问题通过。

限制与待验门槛（本轮不宣称通过）：未在本轮执行 `pnpm desktop:portable` release 便携包交互式
WebView2 多 DPI 截屏／常驻 Web Worker 热耗时实测、真实外部密钥的腾讯云 OCR 与 AI 视觉实网烟测、
真实 `onnxruntime` v1.23.2 与 RapidOCR／PaddleOCR 权重 ZIP 离线推理及内存回落实测，也未在真实
macOS 设备上验证 `arm64`／`x64` 编译、`apple_vision`（macOS 12 与 13+ 自动语种检测）、屏幕录制
权限系统设置直达或 macOS Keychain 槽位；相关清单均已在 [#271 证据](evidence/issue-271/README.md)
逐项登记。本分支尚未发布。

## Microsoft Edge 匿名翻译接入（2026-12-13）

运行时源码 `3295581e0e1353a3c1d30f5b52ece2941cbe1db3`，Windows x64。
微软通过固定 Edge HTTPS 端点提交 JSON，自动检测省略 `from`，中文映射为 `zh-Hans`，
无需登录、令牌、Cookie 或密钥。44 项桌面翻译测试、102 项翻译 E2E、lint／typecheck／build、
Rust 格式、锁定编译与生产构建通过；独立 Standards／Spec 审查均无发现。
原生双服务连接／切换取消、Microsoft 备份恢复／重启和进程 OS 代理 CONNECT 路由通过。
实际生产程序通过原始 CDP 完成显式法语、自动法语、中文回退法语及 4,500 字中文实网翻译，
UI 显示 `你好`，正常退出且无所属进程残留。新 188 文件 Lite ZIP 与实际执行程序一致。

Playwright 实网路径的翻译与 UI 断言通过，但关闭时的 WebView2 访问异常落在注入的
`RTSSHooks64.dll + 0x1490AF`，该次完整驱动保持失败；原始 CDP 对照通过。
完整命令、失败与对照、源码／产物绑定见[当前 Edge 验收](evidence/issue-259/edge-2026-12-13.md)。
成功真实活动代理 TLS、其他平台实机、干净机器／整机离线及正式发行分别验收；
既有完整 Rust 超时原因保持未确定。以下历史验证保留各自源码与原 Bing 实网结果归属。

## 免凭据翻译中文句界与共享 helper 修复（2026-12-13）

修复源码 `046bee0a5f5e467da1e8ab49f42daca9daf05a5a` 在 Windows x64 通过
两项指定中文句界的 red／green 回归及最终 53 项桌面翻译检查（5 项用途入口忽略），
`。！？` 无空白句界与拉丁标点原语义均覆盖。三个原生文件选择／状态驱动通过
新编译的主机，备份、整包恢复、重启、目标翻译偏好和学习状态保持。
详细 Google 原生 loopback IPC 的分片、错误、取消与实际 15 秒连接期限也通过；
四个 fixture 均无所属进程残留。
前端 lint／typecheck／build、Rust 格式及锁定编译通过；新源码的 188 文件 Lite ZIP
已校验并保存到稳定目录。完整前端 859 项与共享 Rust 418 项分别复用
`e3c5e32`／`12eda63` 的原证据，相关源码经差异核对一致，未重复执行完整套件。
具体命令、源码映射、产物与保留门槛见[#259 修复记录](evidence/issue-259/review-fixes-2026-12-13.md)。
原实网结果保留原源码身份；Microsoft 实网、成功代理 TLS、其他平台、干净机器与发行门槛保持。

## 免凭据翻译 Windows 集成验收（#259，2026-12-13）

运行时代码与最终原生驱动 `12eda63a21d2c929782f50e99d33481e2c85d664`，Windows 11
Home x64 `10.0.26300`。实际 Windows WebView2 验证 Google／Microsoft 翻译、设置页
独立连接测试、五项切换立即保存、双向切换取消、缺少配置的指引及重启持久化。
Bing 会话 HTML 的 600 KiB 合法页面通过，超过 1 MiB 仍拒绝；翻译 JSON 保持 256 KiB
上限。实际文件选择器完成两项服务的备份／整包恢复／重启，目标全部翻译偏好、
两个生词、两张卡、一条评分和保存操作重放保持。学习快照与同步检查点排除翻译
偏好及模型字段；两项服务不占凭据槽，schema 24 与协议保持。

实际旧应用支持 schema 24：Google／Microsoft 新枚举使整份翻译设置响应失败，
学习记录仍可读；切回三个旧值后完整偏好可读。原包与合成源库保留。
临时进程 HKCU 映射实际验证两项固定主机的 OS 代理 CONNECT 路由，机器原配置及
无关流量保持。最终生产程序的 Google 实网连接 95 ms，`Bonjour` 译为 `早上好`；
Microsoft 实网返回 `service_blocked_or_unavailable`，未执行翻译且无回退。

完整前端 E2E 859 项、桌面翻译分区 50 项通过；分区的 5 项用途专用入口分别记录，
既有 DeepL 专用 host 未重跑。lint／typecheck／build、Rust 格式、锁定编译及文档检查
通过；后端独立预编译后 418 项、43 个程序及四包 doctest 通过，命令墙钟 51.106 秒，
执行保持原硬 60 秒期限，精确数量和时间见
[#259 检查记录](evidence/issue-259/final-checks.json)。所有最终原生场景正常退出且无
所属进程残留，188 文件 Windows Lite 便携包校验通过。源码、构建、精确命令和旧
reader／binary 边界见 [#259 证据](evidence/issue-259/README.md)。

限制：Microsoft 实网可用性未通过；机器原 OS 代理未启用，合成代理路由不证明真实
代理后的成功 TLS 翻译。原后端超时原因未确定。macOS／ARM64 实机、干净机器、整机
离线、真实云端双设备、签名／公证、发行提交 CI 及正式发行继续分别验收，便携包未发布。

## PR #254 查词历史与 MDX 标准词头回归验收（2026-12-13）

Windows 11 Home x64 `10.0.26300`，运行时代码与原生验收驱动为
`d31b9a71234fb3eff52fa0a83634af314f0ce5e0`，tree
`13f4137e5607e1d2174e0a300ecfe68f28f6c061`。后续交付仅更新验收文档与标量结果，
运行时代码、驱动和资源保持一致。当前源码及拥有证据的工作树见
[#253 当前验收记录](evidence/issue-253/README.md)，完整命令和结果见
[当前检查记录](evidence/issue-253/final-checks.json)。

近期历史写入在显示结果之后继续完成；首次读取未结束时快速换词、切换候选及离开页面
三种回归和相关界面共 41 项 E2E 通过。MDX 在原始精确定位失败后通过既有懒索引核对
NFC 等价键，12 项公共接口测试通过；保留 NFD 源键、重复物理记录和 ordinal，
大小写或去重音差异仍不能越过严格身份边界。

新构建的 Windows release 程序与 188 文件便携资源校验通过。原生行为验证
NFC／NFD 自定义 MDX 的交互与严格查询、候选提示和缓存、独立笔记离开保护、
10 条历史重启持久化，以及五个标准词头、两卡和一评分的保持。
真实文件选择器完成备份导出、预览、整包恢复与重启，目标历史、笔记、记录 ID
和保存操作重放保持。原生数据库另验证学习快照与同步检查点替换，
本机历史不进入学习快照或云端记录，且保留恢复目标的本机历史。

现有 Larousse／Robert 真实文件完成 126 次近似 IPC 和 6 次严格正文读取；
新进程／解析器／索引及三来源轮换的最大首次查询 234.9 ms，缓存最大 8.8 ms，
保持 1,500／250 ms、200 条记录和 4 MiB 正文预算。
原生 host 工作集峰值 66.18 MiB、私有提交峰值 40.79 MiB，增长符合两份 reader／索引预算，
不包含 WebView2 子进程；OS 文件缓存未清空。完整标量见
[当前 MDX 样本](evidence/issue-253/final-native-latency.json)。

lint／typecheck／build、rustfmt、锁定 workspace 编译及 CI 范围严格 Clippy 通过。
独立预编译后 417 项后端测试和四包 doctest 通过，保持共用硬 60 秒执行上限。
9 个实际争用 V03 样本最大事务 40.89 ms、竞争写入 66.10 ms，原阈值保持。
三个原生场景均正常退出且无所属 host／worker／helper 残留。
本轮未验证 macOS／ARM64 实机 GUI、干净机器、整机离线、云端双设备、语音模型或正式发行；
便携验收包未发布。

## Windows 近似查词与最近记录整合验收（#253，2026-12-12）

Windows 11 Home x64 `10.0.26300`；集成基线 `68822a1ab0ea90f80b314dac18a0228374bfdb76`
包含 #249–#252。运行时修复提交 `4c9a7886b9254391448d28b66829341b08c1904e`，
原生提示驱动 `002aba5731ecbf56aef109718251fc9ec58c7d2e`，
完整 Rust 检查源码 `47ea27e218b0e4ee7099f1ddd805a67c3490c421`，
最终浏览器源码 `e2dd5c01d4a074e43af41ddbc063bc5abed1462a`。
原生包在提交前从同一运行时代码构建；之后仅修改验收驱动与文档。
源码 tree、平台、完整命令、数量、计时、内存和所属证据路径见
[#253 验收证据](evidence/issue-253/README.md)。

- 实际 Windows release／便携资源验证核心、法中、随包法英及导入 MDX 的
  精确优先、近似回退与严格关闭开关。真实 UI 覆盖候选／输入／历史、标签恢复、
  未提交输入与顶部提示、离开保护、格式 6 变位近似格、撇号精确等价和 D3 原形关联。
- 12 次成功查询后最多 10 条历史去重、NFC、顺序和原生重启保持；
  无结果及变位查询不增加历史，实际主窗口命令通过权限清单。
  收藏拒绝非严格核实的 `ETRE`，`a`／`à`／`été`／`être`／`école`
  保持五条独立标准词头、两卡与一评分。
- 原生文件选择器完成真实学习备份导出、预览、整包恢复与重启。
  staging 保留目标本机历史，恢复前后的标准词头、原笔记、记录 ID 和保存操作重放保持。
  公开存储入口另外实际导出／读取／导入学习快照和编码／验证／替换同步检查点，
  保持学习记录及目标本机历史；历史未进入学习快照或云端记录。
- 仓库外实际 Larousse（21,564,863 字节）及 Robert（56,125,853 字节）通过原生设置导入。
  每来源新进程／解析器／折叠索引查询，三来源轮换覆盖现有两解析器缓存淘汰重载。
  126 次近似 IPC 与 6 次严格正文读取通过，最大冷查询 **233.5 ms**、
  最大缓存查询 **9.7 ms**，每次满足 **1,500／250 ms** 与 **200 条／4 MiB** 预算。
  所属 native host 工作集峰值 **66.49 MiB**、私有提交峰值 **40.60 MiB**，
  增长低于两份 192 MiB reader 加 64 MiB 索引的合计预算；不包含 WebView2 子进程。
  未匹配正文不解码与响应边界继续由既有公开 MDX 回归覆盖。

前端 lint／typecheck／build、rustfmt、锁定 workspace 编译和独立 Rust 预编译通过。
完整独立 `RUST_TEST_NOCAPTURE=1 pnpm test:rust` **412 项通过、零忽略**，
四包 doctest 命令通过且无测试项；V03 保持原断言并实际报告争用。
执行仍受原硬 60 秒期限约束，预编译与 pnpm 启动／清单读取的开销单独记录。
最终完整 Playwright **780 项通过、零失败／跳过／重试（10.6 分钟）**，
最终 smoke **2 项通过**。原生模式、整包恢复及性能入口均正常退出且无所属残留进程；
Playwright 独占的 1445 服务已停止，未复用或停止其他 1420 服务。
现有原生桌面库九个分区 **291 项通过、4 项按用途忽略**
（私有 OAuth 配置、独立原生翻译 host、两个中断子进程入口），
含增强的历史恢复回归，分区的硬 60 秒限制保持。
原生目录准入 **2 项通过、零跳过**；完整文档检查通过，既有计划的五处标题空行已修正。

限制：实际大 MDX 的 Playwright instrumentation 曾产生 `0xC0000005`，
异常地址映射到 `RTSSHooks64.dll + 0x1490AF`；保留所属 dump、诊断及日志，用户 RTSS 保持。
实际大文件的原始 CDP 导入／查询通过，不据此宣称其他 instrumentation 稳定。
未验证 macOS、ARM64、干净机器、整机离线、云端双设备、语音模型或正式发行。

## 动词变位近似反查（#252，2026-12-12）

Windows x64；命令、断言与源码身份记录保留于 `target/issue-252/RESULTS.md`。
格式 6 变位查询保留大小写、重音、NFC、直／弯撇号与空白等价的精确阶段，
仅在零张表时按共享折叠规则回退；响应返回 `match_kind`，源表达、资源结构与固定摘要保持。

- 变位公开 API 覆盖 `croit`／`croît` 精确隔离、`j'ai` 与 Unicode 空白精确等价、
  `etre`／`ETRE`／`Être`／`etait`／`j'ai aime` 回退、多动词及不合法完整表达。
- 桌面资源查询边界验证固定资源路径、响应类型、输入拒绝和缺失资源错误。
- Playwright `nativeFixture` 覆盖三语、三主题、360px／1366px 提示显隐、近似单元格与
  多动词计数、严格词典关联、D3 原形建议、双向导航、保存保护、着色、顺序和逐表达朗读。
- 前端 lint／typecheck／build、锁定 Rust workspace 编译与 rustfmt 通过；100 项相关 E2E、
  14 项桌面后台测试及独立重跑的 407 项 Rust 测试通过，doctest 命令通过且无测试项。
  预编译与执行分离，V03 断言和硬 60 秒执行上限保持；首次执行的硬限超时日志仍保留。

限制：浏览器夹具与后台资源测试不证明打包原生 GUI、真实设备或 macOS 验收；
MDX 性能、便携目录原生验收和正式发行继续由对应分片与平台门槛验证。
改动文档的范围检查通过；全量文档检查仍报既有分片计划五处标题空行错误。

## MDX 近似查词与来源导航（#251，2026-12-12）

随包法英 MDX 与自定义 MDX 采用精确优先的交互式查询；未命中时，懒建立仅含折叠键和
物理 ordinal 的索引，复用现有两解析器缓存。候选按仅大小写差异优先及 Unicode 顺序排列，
返回首位词头的全部物理词条和全部候选。索引最多 64 MiB，单解析器预算 192 MiB；
128 MiB 文件、200 条记录／候选和 4 MiB 正文响应上限继续生效，候选文本计入响应预算。
收藏复核、已保存原文回读和导入补全继续使用严格精确接口。

多词典标签独立恢复精确、近似、空结果和错误状态，候选切换保留原始查询与当前选中词头。
翻译输入、系统选词和实际本地 OCR 后的快速查词复用交互式接口；完整词条导航保留原始
查询、匹配类型、候选和来源。三语、三主题及 360px／1366px 使用既有布局与离开保护。
本片与最近查询 #250 的本地集成保持，未增加资源、依赖、用户库 schema 或学习数据写入。

Windows x64 的八项 MDX 公开接口回归通过，覆盖精确优先、大小写／变音符号／撇号、
稳定候选与重复正文、严格关闭开关、200／201 候选边界及记录／字节上限。损坏的未匹配
正文仍可完成扫键近似查询，直接读取该正文明确失败。十四项桌面词典测试通过，包含
缓存复用、严格／交互分流、随包 FreeDict 来源校验及现有导入／补齐与数据保持。
前端 lint、typecheck、build、锁定 Rust workspace 检查和格式检查通过。
41 项相关 Playwright 检查通过，包含六项新增 MDX 多标签、翻译输入、系统选词与 OCR 导航
用例，并覆盖三语、三主题、窄屏、候选离开保护及现有翻译／OCR 失败和取消流程。
独立预编译后，43 个后端测试程序共 410 项和单独 doctest 已通过。完整 `pnpm test:rust`
尚未通过：一次执行在进入 doctest 时超过 60 秒总期限，另一次在既有 V03 事务时序断言失败。
执行器的硬限和 V03 阈值保持现有值。
浏览器与完整 Rust 执行记录、源码身份及命令日志保留于本工作树的 `target/issue-251/RESULTS.md`。

限制：真实打包原生 GUI、大体积 MDX 冷／热延迟与内存测量、macOS、干净机器和正式发行
验收继续由 #253 及各平台门槛完成；浏览器 `nativeFixture` 不构成这些验收。

## 内置 SQLite 词典近似查词（#249，2026-12-12）

Windows x64；命令和断言日志保留于 `target/issue-249/`，源码与测试提交对应关系见该目录的
`RESULTS.md`。内置法中与核心词典精确优先，未命中时按共享 Unicode 折叠规范返回标准词头，
响应携带 `match_kind` 与有序 `approximate_candidates`。核心既有撇号／连字别名保持精确，
大小写别名仅在交互式查询中作为近似结果。收藏复核、已保存原文回读与外部笔记补全禁用回退。

- 词典公开接口覆盖去重音、大小写、NFC、最小对立词、候选顺序、连字边界和严格关闭开关。
- 后台公开命令装配边界覆盖交互近似与非交互严格分流；既有 MDX 两解析器缓存保持。
- Playwright `nativeFixture` 及相关 37 项 E2E 覆盖三语提示显隐、候选／未保存笔记保护、
  正文／朗读／收藏／词频／CEFR 词头绑定，以及三主题、360px 与 1366px 布局。
- 前端 lint、typecheck、build 与锁定 Rust workspace compilation 通过；完整 Rust 执行结果
  及独立预编译记录见 `RESULTS.md`，runner 保持硬 60 秒上限。

限制：本片不证明真实打包桌面原生执行、MDX 近似性能或其他平台验收；MDX／变位近似、
最近查词记录及整合原生验收分别由 #251、#252、#250、#253 交付。

## 查词页最近查询记录（2026-12-12，#250）

查词页初始空态与词条结果共用常驻辅助侧栏；最近查询位于来源、变位入口和已收藏状态下方。
仅成功展示的标准词头写入本机 `app_metadata`，NFC 去重、置顶并保留最多 10 条；点击历史
沿用未保存草稿的离开保护。三语、三主题和 360px／1366px 布局共用既有响应规则。
浏览器预览使用会话内存；桌面命令仅授权本地 `main` 窗口，损坏值与写入错误保持可见。
学习快照和云端检查点均不包含历史，学习快照导入和同步检查点替换保留目标库的本机历史。
SQLite schema、学习记录身份和同步协议保持不变。

Windows x64 的 55 项相关 Playwright 检查通过，包含 18 项语言／主题／视口组合、
历史点击保护、成功标准词头、空结果／失败／取消和浏览器会话回退。
六项存储公开接口回归与两项桌面后台测试通过，包含真实 SQLite 重开、非法写入、
损坏元数据、维护锁拒绝、学习快照和同步替换。
lint、typecheck、前端构建及 Rust 格式检查通过；独立 Rust 预编译通过。
除 V03 外的 42 个后端测试程序及四个包的 doctest 通过，共 398 项测试，保留原有硬 60 秒执行器。
完整 `pnpm test:rust` 因既有 V03 事务锁预算断言失败，阈值保持不变。

执行日志保留于实施工作树的 `target/issue-250/`；源码和最终命令结果由
`target/issue-250/RESULTS.md` 记录。真实打包应用重启、真实 MDX 和多设备验收由 #253 继续完成。
本节不构成其他平台或正式发行验收。

## 同步凭据读取与本机诊断（2026-12-11）

Windows x64，源码 `2b3a848`；完整命令日志保留于 `target/review-confirmation/`，
该目录的 `final.patch` 记录相对基线 `08232a7` 的差异。

- Windows DPAPI 读取回归校验 `CredentialReadFailed` 及原始存储原因，凭据文件、学习数据和其他服务槽保持。
- 已绑定账号／目录的 `unavailable` 状态提供“重新登录 Google Drive”，错误原因保持可见；界面回归确认仅发起授权，不先断开绑定。
- 同步 DB 打开及元数据写入集中在连接模块；周期持久化与视图／回复分开。冲突实体、分支内容及 oplog 起始序号缺失时返回错误。
- 同步请求标识和 Drive 文件标识按各自域命名，保留已有字符集及长度限制。
- 空库按 v1 规格 §3.5 发布初始检查点：协议头及 5 项调度设置，无空 oplog；回归同时覆盖新建元数据及 Drive 已写入元数据，并验证空设备可拉取且不再次上传。
- `sync_cycle_history`、上传身份、介质异常及 `history` IPC 为本机运行诊断，规格与实施计划已记录；云端协议和学习快照保持原范围。

| 命令／边界 | 结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过 |
| `pnpm test:e2e sync-settings.spec.ts sync-connect.spec.ts sync-sidebar.spec.ts sync-contract.spec.ts sync-conflicts.spec.ts --workers=3 --reporter=list` | 50 项通过 |
| `pnpm rust:test:build`，随后 `pnpm test:rust` | 预编译通过；396 项通过，执行保持 60 秒硬限 |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` | 原生预编译通过 |
| `node scripts/test-rust.mjs --desktop-lib translation_credentials:: --test-threads=1` | 4 项通过 |
| `node scripts/test-rust.mjs --desktop-lib google_drive:: --test-threads=1` | 47 项通过，1 项跳过 |
| `node scripts/test-rust.mjs --desktop-lib sync_runtime:: --test-threads=1` | 32 项通过 |
| `cargo check --locked --workspace`、`cargo fmt --all --check` | 通过 |

跳过项为需要私有编译期 Desktop OAuth 配置的 `compiled_default_resolves_without_runtime_configuration`。
Windows x64 Lite 的用户多设备验收已在源码 `985a8b6` 的交付包上通过；本节的 `2b3a848`
未重新执行真实 Google Drive 账号／多设备验收，既有记录未附完整逐场景及请求量／耗时证据。
macOS／Keychain 属于独立平台验收；干净机器与生产 OAuth 属于正式发行门槛；
OneDrive、浏览器同步及 GC／设备退役属于后续开发。
具体划分见[实施计划的当前验收状态](google-drive-sync-v1-plan.md#当前验收状态)。

## Windows x64 多设备测试验收（2026-12-11）

用户确认源码 `985a8b6` 的 Windows x64 Lite 包多设备测试通过，Google Drive 多设备
测试包验收已完成。该包内置指定 Desktop OAuth 配置，无需外部 JSON 或手动填写 Secret；
188 文件、ZIP CRC、187 项清单、原生 A 保存／评分／重启和 B 独立副本检查通过。
本机检查的三个原生进程均正常退出。多设备通过结论来自用户实测反馈，未提供逐场景日志、
请求量或耗时；详见[多设备验收记录](evidence/issue-238/multidevice-2026-12-11.md)。

六份旧交付包及过时资源已清理，两个旧学习数据目录保持；本次约释放 1.2 GB。
验收归属上述交付二进制，后续代码整理另行验证。完整音频、其他平台、干净机器、
签名和正式 Google OAuth／发行仍按各自门槛验收。以下历史记录保留各自源码及当时限制。

## 同步代码规范整理（2026-12-11）

五处同步 `invalid` 构造统一到 `sync` 模块，原错误分类和文本保持。
同步及子模块的 JSON 查询路径集中命名，并通过 SQLite 参数绑定使用，
覆盖副本／检查点发布、冲突、评分撤销、数据集摘要及首次合并；协议、schema 和快照格式不变。

`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build` 通过；
完整 `pnpm test:rust` **395 项通过**，预编译独立执行且 60 秒硬限保持。
见[后端结果](../target/sync-maintenance-20261211/rust-tests.log)及
[编译结果](../target/sync-maintenance-20261211/workspace-check.log)。
本轮代码整理未重新打包或重做跨设备测试；用户通过的包仍归属 `985a8b6`。

## 同步诊断与备份恢复修复（2026-12-11）

本轮修复本地存储／凭据读取错误分类与上下文、无效 Drive 游标重扫、OAuth 清零所有权、立即事务和复制副本发布者碰撞；新增卡片别名历史的备份恢复及脱敏构建错误分类回归。补充覆盖合并前评分、合并后撤销的恢复：按已验证别名的规范卡片身份匹配评分与撤销，恢复后重试与继续评分通过，不同卡片和缺失评分仍拒绝。保留已有快照 v6 和自定义客户端功能。

预编译通过；Drive 46 项、同步运行时 28 项、构建脚本 4 项通过。完整后端 380 项通过、3 项因既有 core 资源访问被拒绝而失败，工作区 check 和桌面 runner 发现阶段同受资源权限限制；随后直接执行预编译程序验证桌面相关行为。格式与文档检查通过，60 秒执行硬限保持。真实 Google 服务、跨计算机及 macOS 未重验。详见[诊断与验证记录](evidence/issue-239/sync-diagnostics-2026-12-11.md)。

补充撤销边界验证：撤销相关 6 项、完整 sync_engine 54 项通过；storage 编译与格式通过。后端 runner 本次已执行 377 项通过、3 项因既有 core_pilot 资源访问权限失败，未触发超时；未重跑桌面库或跨计算机验收。

后续复验：使用实际 Python 解释器预编译后，完整 `pnpm test:rust` 通过；撤销相关 6 项、格式和文档链接检查通过。

## PR #247 凭据与首次连接修复（2026-12-11）

授权失效但仍绑定账号／目录时，凭据切换与恢复默认先确认，取消保留绑定。
首次授权零发现允许已有本地数据自动创建并发布初始检查点；无远端预览默认选择新建数据集。
DPAPI 解密不复制明文，解码错误字节清零；storage 维护冻结批次的 Drive 编号。

731 项浏览器、391 项后端、280 项桌面库测试通过（桌面库另有 4 项忽略）。
lint、typecheck、build、Rust 格式、严格后端 Clippy、工作区编译和原生构建通过。
后端单独执行通过，60 秒硬限保持。真实原生凭据确认、外部配置识别、
空白／部分／错误／完整填写、加密保存及重启保持通过；实际凭据对新包、源码和日志审计零命中。
新 Windows x64 Lite ZIP 的 188 文件及回读校验通过。

修复代码 `4eed38b` 的新 Google 授权及真实同机双便携目录验收通过：外部注入与自定义配置
均可使用，已保存自定义配置在不注入并重启后成功刷新令牌；非空学习库创建真实数据集并发布，
B 空库回拉、离线编辑与评分的正常重启保持、无需手动同步的自动刷新及发布、B 编辑后 A 回拉
均通过。共享内容、例句和完整识别卡排程收敛，待上传操作与冲突为零。
真实零发现账号自动创建、跨计算机、macOS、完整音频及干净机器发行验收仍待完成；
零发现分支由本地运行时与浏览器回归覆盖，`#231`／`#238` 保持开放。
详细命令与证据见[本次验证记录](evidence/issue-239/pr247-followup-fixes-2026-12-11.md)。

## Google Drive 登录配置、UI 优化与安全加固（2026-12-11）

基于 `feat/google-drive-sync-v1`（`d22ec4f`）创建工作分支 `feat/google-drive-sync-oauth-ui`：重构设置页「云端同步（Google Drive）」布局（顶部主登录卡片、按状态渐进展示详情与偏好、底部默认折叠的「高级设置」卡片），抽取 `CollapsibleSection`、`SecretInput` 与 `StatusBadge` 主题适配 UI 组件及 `sync-credentials.ts` / `use-sync-credentials.ts` 凭据逻辑模块；后端 `SyncView` 新增非敏感 `default_client_available` 字段，扩展 `OAuthConfig::default_available()`、`Zeroizing` 内存清零（含令牌、PKCE `verifier`/`state`、授权码、表单体及 Windows DPAPI `LocalFree` 前明文缓冲）、生产 OAuth 端点 `https://` 校验与 loopback 回调安全响应头，并同步更新术语表、规格、架构、产品、路线与 ADR 0013。

| 检查 | 结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过（0 错误 / 0 警告）；`apps/desktop/dist` 扫描未命中任何凭据或环境变量模式 |
| `pnpm test:e2e sync- --workers=3 --reporter=list` | 80 项全部通过（覆盖默认一键登录、一步自定义凭据登录、部分填写阻断、折叠态沿用已保存自定义凭据、已连接切换确认、无内置默认凭据引导、Secret 显隐与折叠/切页清空、三语及三主题窄屏适配） |
| `pnpm --filter @lexique/desktop exec playwright test settings-layout.spec.ts ui-theme-polish.spec.ts --workers=2 --reporter=list` | 13 项全部通过 |
| `cargo fmt --all --check` 与 `cargo check --locked --workspace` | 通过 |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` + 预编译库测试 | `google_drive::` 44 项通过（1 项需私有编译期配置的测试忽略）；`sync_runtime::` 29 项通过；`translation_credentials::` 4 项通过 |
| `pnpm rust:test:build && pnpm test:rust` | 377 项通过（42 个测试程序及 4 个 crate doctest，在 60 秒硬限内完成） |

限制：未执行真实 Google 账号 OAuth 授权、真实 Google Drive 读写、跨计算机同步、macOS 实机检查及新版 portable 安装包构建。

---

新增源码 `4e23be8` 的 Windows x64 双设备测试 ZIP：53,359,501 字节，188 文件及 ZIP
回读/CRC 通过。两份独立解压包的原生 WebView2/SQLite schema 24 启动、查词/保存/例句、
B 空库隔离、A 正常重启后内容/副本身份/完整 pending outbox 保留通过，测试进程正常退出。
客户端原值与此前 A/B/C 实际令牌对新包/前端/构建输出审计零命中；OAuth 配置未参与构建。
新 ZIP 已准备好，跨电脑真实 Drive 与完整音频验收仍待执行，见
[双设备测试包与步骤](evidence/issue-238/current-package.md#dual-device-package-at-4e23be8)。

2026-12-08，PR #239 新 UI 适配源码 `e80c0a7b2a73fa3c0aee459dc733d0fa06b0df5c`
整合 `main` 的 `ef54c3e184658ed739df9d16feab0e69a1a0bf62`：云端同步纳入独立设置分组，
侧栏状态保留同步／设置／冲突入口，首次连接与修复复用主题 Dialog／Button。
三语、三主题、360×600 窗口、隐藏分组、草稿保留、焦点恢复及电子墨水选中标签对比度均有回归覆盖。
`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm desktop:build --no-bundle` 通过；
`pnpm test:e2e --workers=4` **693 项通过（8.5 分钟）**，见[最终浏览器日志](../target/pr239-ui/e2e-e80c0a7.log)。
整合源码 `d4a2b3d` 的 `pnpm rust:test:build`、`pnpm test:rust` **361 项通过**及 rustfmt 通过，
后续提交仅修改 UI／夹具；后端执行硬限仍为 60 秒，见[后端日志](../target/pr239-ui/rust-tests.log)。
Windows x64 最终可执行文件的真实原生检查通过：同步状态与设置页、三主题、侧栏定位、
自动同步间隔／主题的正常重启持久化；[原生结果](../target/review-fixes/pr239-ui-native-e80c0a7/sync-ui-results.json)
与[清理结果](../target/review-fixes/pr239-ui-native-e80c0a7/cleanup.json)确认本次 host／worker／helper 均为零。
Standards／Spec 均按仓库的审查不可用规则在本地完成，无剩余发现，见[审查记录](../target/pr239-ui/review.json)。
本轮未重验全新 Google 授权、跨电脑真实 Drive、完整音频、其他平台原生或干净机器发行；PR 保持 draft。

`ae10ad7` 的全部 11 项 CI 检查通过。Windows x64 真实 Drive A/B/C 验收在
2026-12-02–03 UTC 完成：同账号授权、完整发布与空设备初始化、离线写入／重启／自动
上传、复制副本换身份、冲突裁决、删除／晚到撤销及配额、元数据损坏／删除隔离与修复均通过。
最终原生运行时 `9644a70` 的三端内容、保存排程、七条历史身份／活动标志一致，均为
synced、pending 0、conflicts 0，每日新卡额度 1、复习额度 0。20 项同步引擎回归在
3.17 秒通过，覆盖两种删除到达顺序、篡改分支拒绝和完整历史一致性。

B 的首次连接文本替换与自动 v6 保留备份通过，旧历史和冲突仍完整；Google 目标请求在
进程本地 CONNECT 代理阻塞时，原生 WebView 56 毫秒关闭，退出／重启保留 pending 并发布。
实际 A/B/C 令牌及客户端原值审计 4,205 文件、两个归档、1,787,320,759 字节零命中。
最终云端 33 对象、51,411 字节，测试元数据原字节已恢复且未在垃圾箱；本次进程均正常退出。
准确命令、诊断探针计量和限制见[真实 Drive 验收](evidence/issue-238/real-drive.md)。

原 Windows ZIP 未变；验收使用分别重建的原生程序。听力／完整音频、新 ZIP、其他平台原生、
干净机器、Google 正式审核及发行仍未验收，#238 保持开放，PR #239 保持 draft。
以下较早记录保留各自源码／包归属。

当前运行时 `a01a545` 已从源码 `20b83f3` 重新构建 Windows x64 包，188 文件回读校验通过；
实际 WebView2／SQLite 保存、识别评分、正常重启、评分幂等重试及 pending 保留通过，两个
本次进程正常退出。该包当时的 v6 备份／恢复被原生文件选择器控制失败阻断，真实 Drive
尚未执行；后续重建程序的验收见上文。旧包记录见[当前包记录](evidence/issue-238/current-package.md)。
该提交的 CI 后端断言已执行通过，随后 WASM ABI 检查因旧 schema 21 预期失败；
`scripts/check-wasm.mjs` 已改为当前 schema 24，同一编译产物的本地检查由失败转为通过。
这项脚本修正不改变运行时或新包，远端新提交结果仍待返回。

`577479b` 的 Intel macOS 重跑通过 V03，但整套后端执行达到 60 秒硬限；native CI
测试优化级别改为 3，保留单线程、默认数据库路径及全部原有计时断言。Windows x64
本地预编译 42 程序后，346 项后端在 37.365 秒通过，60 秒硬限不变。原始失败及本轮日志
保留在 `target/ci-577-*`；macOS 效果待远端验证，此配置不改变运行时或已交付包。

`d8666b8` 的 Intel macOS V03 通过，但单线程 conjugation／core_pilot 套件耗时合计
34.39 秒，整套后端仍触及 60 秒硬限。native CI 恢复四线程；V03 文件内三个数据库测试
串行隔离，保留测试内部真实写入竞争与全部预算。最终 Windows x64 全套 346 项在
52.007 秒通过，默认数据库路径、优化级别 3 及硬限保持。首轮竞争写入 279.14 毫秒超限
和最终通过日志均保留于 `target/ci-d866-*`，macOS 并发效果仍待 CI 验证。

`f17ff20` 的 Windows ARM 四线程执行完成 346 项业务断言，在最后一个零用例 doctest
结束前达到 60 秒硬限。历史 `d8666b8` 的同平台单线程后端及原生步骤均通过，后端步骤约
50 秒；Windows ARM 因此恢复一线程，其余 native 平台保留四线程。本地 Windows x64
当前源码一线程全套 346 项在 36.367 秒通过，默认数据库路径及硬限保持，日志保留于
`target/ci-f17-arm-*`。当前 Windows ARM 配置仍待新 CI 验证。

## Google Drive 已共享评分的删除／撤销配额复核（2026-12-02）

复核发现原修复未覆盖已共享评分后一端删除、另一端离线撤销的到达顺序。源码
`a01a5451e94987f8142f7590a5b8493f4af9c2b3` 在共享保留额度写入前检查有效撤销；四副本、
两种到达顺序及重复接收回归由失败转为通过，删除记录不会复活或重新占用额度。
346 项后端在 45.255 秒内通过，42 程序预热、默认数据库位置、四线程及 60 秒硬限保持。
原生完整备份／预览／启动恢复回归、格式、严格 CI Clippy、locked workspace 及准备程序自检通过。
CI 两处准备步骤改用既有四包预编译入口，避免漏编 `lexique-sync` 后在执行预算中编译；
尚待远端新提交检查。此前 241 项原生和 556／97 项浏览器结果仍属于下面记录的旧源码，
本轮未重跑这些全套检查。准确命令及未验收限制见[配额复核证据](evidence/issue-231-review-fixes/quota-undo.md)。

## Google Drive v1 六项审查修复（2026-12-02）

源码 `e866cded7bbcf06a7229e08c584e28ff65d97465` 修复两项标准审查和四项规格审查发现：
替换前核对旧评分／撤销／批量请求，先在隔离库验证完整检查点与增量，再备份及安装；新本地
身份高于原持久水位，失败保留原学习内容与请求。逻辑快照 v6 保存已解决及未解决的内容
备选、全部评分／撤销历史、删除凭据与保留额度，维持选定排程；原生普通完整备份、预览及
启动恢复已验证。物理 schema 保持 24，读取 v1–v6；缺失裁决标记拒绝，旧版本不读取 v6。

离线删除／评分两种到达顺序及晚到撤销的额度一致；远端有效分类边变更使旧草稿进入既有
冲突保护，无效重复不推进版本。独立数据集选择忽略旧文件夹，只复用本次刚创建的根目录；
空本地库发现单个既有数据集时先验证完整预览，再从检查点及增量自动初始化，多数据集保留
选择器，不完整或隔离数据阻断初始化。

345 项后端、241 项原生（3 项有意忽略的辅助入口）、lint／typecheck／build、Rust 格式、
locked workspace 和严格 CI Clippy 通过。后端最终执行 51.914 秒，原有 60 秒硬限、默认
数据库位置和四线程不变；原生九分区各保持单线程与 60 秒硬限。完整浏览器行为回归 556 项
通过；最终源码另有 97 项备份及同步检查通过。较早 V03 超限及后端硬 60 秒失败仍保留，
原因未确认；最终通过不代表修复了这些时序波动。准确命令、源码身份、回滚要求及限制见
[审查修复证据](evidence/issue-231-review-fixes/README.md)。

`6b8316a89ac628791486d1c83bda6b3dd46ee2c5` 的 Windows ZIP 已不能证明当前源码，须重新
构建与验收。该轮审查未执行真实 OAuth／Drive 操作；后续用户授权及真实六场景结果见上文。
听力卡／完整音频、其他平台、干净机器及正式发行仍未验收，PR 保持 draft，#238 保持开放。

## 桌面同步界面 S3c（#237，2026-12-01）

Google Drive 设置、首次连接摘要与三选一、侧栏状态及专用冲突裁决已接入 #236 的严格
IPC 契约。默认 OAuth 配置仅从原生外部配置读取；BYO 仅接受用户明确输入并保存在原生
内存。卡片选择提交分支首个稳定操作 ID，保留已保存排程与历史，不重跑 FSRS；笔记、例句
及语法可合并，分类仅二选一。未保存／过期冲突保护、介质修复、三语／三主题及窄窗口有
自动化界面检查，复用既有复习刷新并保留无冲突卡片展示。

前端 lint／typecheck／build 已通过，完整浏览器回归和文档检查结果记录在
[界面证据](evidence/issue-237/README.md)。本次没有原生修改或真实 Google 授权，
未重复 #236 的 337 项后端检查。真实原生存储／双设备与其他平台验收由
[#238 交接](evidence/issue-237/handoff.md)承接；已有大 CSV outbox、Clippy 和文档链接
集成阻塞保留，不以浏览器结果宣称 #231／发行就绪。

## 原生同步装配 S3b（#236，2026-12-01）

已装配真实 SQLite、GoogleDriveStore 与受保护 CredentialStore，包含串行后台批量周期、
防抖／最小上传间隔、持久退避、非阻塞网络取消、同机便携副本身份轮换和受限 main IPC。
首次连接提供本地／远端只读摘要，账号邮箱来自 Drive about.get；替换复用既有完整音频备份
及 maintenance／speech worker 暂停。locked workspace 编译、原生同步／备份／恢复与
33 项 Drive 模拟测试及完整 337 项后端测试通过。后端精确准备 42 个 EXE，
四 worker／默认数据库／60 秒硬限保留；已知 CSV、文档与 Clippy 基线情况见
[证据说明](evidence/issue-236/README.md)与[IPC 交接](evidence/issue-236/ipc.md)。
真实 Google、多设备、macOS 和前端验收仍由 #237／#238 承接。

## SQLite 双向同步引擎 S2（#234，2026-12-01）

真实 SQLite 引擎复用 schema-22 outbox／批次，新增必要的操作分支与不可变清单收据，
支持完整批次原子应用、上传后清单提交、检查点、首次合并／备份后替换／新建数据集，
以及实际记录与卡片锁定、稳定操作 ID 裁决和完整未选历史保留。schema 23 的两条升级路径
保持既有学习、身份、冻结上传、偏好与音频；旧版本回退需要既有备份及独立数据目录。
31 项 S2 合成 SQLite 回归和完整 330 项后端检查通过；四个 doctest 目标均为零项。
最终受控运行使用 `RUST_TEST_THREADS=4`、默认数据库路径、独立预编译与精确 EXE
`--list` 准备，执行硬限仍为 60 秒；报告的套件时间为 35.53 秒，V03 三个 100 卡事务
为 62.94／64.82／69.09 毫秒。原生 locked 编译、Rust 格式与准备器失败传播自检通过。
早先默认 worker 的 V03 失败、60 秒超时和受控运行的 103.338 毫秒失败完整保留，
不宣称默认 worker／冷启动稳定通过。命令、测量、迁移理由和 #236／#237 API 交接见
[证据说明](evidence/issue-234/README.md)。真实 Drive、UI／IPC 调度、多设备与其他平台
仍由 #236–#238 验收；替换前的完整音频备份及 worker 暂停由既有原生宿主负责。

## 原生 Google OAuth／Drive 适配器 S3a（#235，2026-12-01）

原生模块复用 `CredentialStore` 和 `RemoteSyncStore`，覆盖 PKCE S256、本机回调校验、
刷新／撤销、`drive.file`、数据集发现、预生成 ID 幂等上传、changes 游标及分页重扫。
按用户要求，桌面客户端配置仅从原生运行期环境变量指定的外部 JSON 读取；不嵌入构建。
33 项 OAuth／HTTP 模拟测试、四项 Windows 凭据测试、280 项后端测试及 226 项桌面库测试通过；
三项既有子进程入口忽略。locked release 预编译、Rust 格式检查通过，执行保留每批 60 秒硬限。
真实配置只做本机读取验证，实际客户端 ID／secret 未出现在 169 项源码、测试 EXE 与日志审计中。
接口、命令与限制见[证据说明](evidence/issue-235/README.md)。未执行真实授权或 Drive 写入；
真实云端、多设备、macOS 与 UI 验收仍由 #238 承接。

## 跨云文件协议 S0（#232，2026-12-01）

新增纯 Rust `lexique-sync`，覆盖 v1 类型化操作、完整检查点、确定性 JSON/JSONL、SHA-256、
流式大小与深度限制、重复键拒绝、路径边界、连续 frontier 和并发检查点选择。
16 项协议测试与包含本项的 280 项后端测试通过，Rust 格式检查通过。
测试全部使用内存与合成夹具，无 Google 凭据；协议与验收入口见
[协议说明](../crates/sync/README.md)。后端预编译及 60 秒测试执行器包含该 crate。
本项不建立 SQLite outbox、同步合并或真实 Drive/跨平台运行验收；后续范围由 #233–#238 承接。
## 三平台预发行与手动发布工作流（2026-12-06）

发布准备与取词修复通过 PR #243 合入 main，合并提交为 `21f40692dcd3f901e4a571179b12cbd3e9f94e1e`，包含已验收发布来源 `9b4dbb1`。原 Windows Full ZIP 与 Windows 语音 ZIP 保持原字节和校验值；本次补充 Windows Lite 及 macOS arm64／x64 的 Lite／Full、独立语音与校验文件。

| 检查 | 结果与证据 |
| --- | --- |
| Windows Lite 打包 | 55,295,150 字节；SHA-256 `18fcfc97ea10e79c7d000dbd1189b48314a330dfc6469b9030f032f1fa4cf215`；188 个文件归档回读通过，词典资源与已验收程序一致，不含用户数据 |
| Lite 原生下载 | `node e2e/native-speech-pack-check.mjs <Lite-resources> <accepted-binary> <fresh-fixture> online <fixed-speech-zip>` 通过生产匿名下载、固定校验、安装、法英 Ogg Opus 合成及重启状态保持；fixture 保留硬性 60 秒限制，host／worker／helper 清理通过 |
| macOS 原生构建 | [手动 CI](https://github.com/zardonc/lexique/actions/runs/47684903846)，来源 `92fe4812ba4d45d56722c4a5c64dfef052abe926`；arm64 与 Intel x64 原生构建、Lite／Full DMG、Full 语音资源逐文件清单及法语 CPU Ogg Opus 合成通过；产物附带 `.sha256` |
| 完整矩阵 | `python -B -X utf8 target/publish-v0.1.0-beta.1/verify_matrix.py` 校验六份应用包与三份语音包的全部 sidecar、三平台语音 ZIP CRC／清单、七个模型固定哈希、导入大小／路径／条目边界与 Mac Python 可执行位 |
| 发布工作流 | `release.yml` 仅 `workflow_dispatch`；`human_verified=false` 不执行发布。已有公开资产复用，新应用保持 Draft + Pre-release；语音先于应用发布，旧 ZIP 不覆盖，平台清单保留原条目后扩展 |
| 工作流回归 | `pnpm test:release`：10 项通过；覆盖首次 Mac 平台尚未发布、API 错误、完整矩阵、Draft、重复执行不覆盖、清单变更拒绝及手动触发约束。YAML 解析与人工验收门禁检查通过 |
| 本地清理 | 发布后按 `target/publish-v0.1.0-beta.1/final-cleanup-plan.json` 核查并清理测试 fixture、重复解包／下载暂存及过期诊断二进制；报告与结果保留于同目录。已验收 Full 及用户数据、独有和未提交的 Drive worktree、资源生成输入及源码保留 |

新增证据位于 `target/publish-v0.1.0-beta.1/`，含 `matrix-verification.json`、`windows-lite-provenance.json`、`verification/published-lite-online/` 与两份 Mac CPU 报告。
工程准备及预发行交付完成；macOS GUI 下载／本地导入、播放、取词／OCR 权限、干净机器、签名与公证仍未验收。原 PR 的 Windows x64 后端 CI 超过 60 秒硬限，本轮不放宽该限制；既有本地后端结果与 Mac 原生 CI 分别保留。Chrome 验收继续按用户要求跳过。

## Windows 发布资源导入验收（2026-12-06）

用户确认 Full 测试包无已知问题并授权发布。应用 ZIP 保持 215,197,177 字节及校验值 `1dcc00ddfc649270980ff2b3f0dc96d12c02fd7e8a273968d23d90587dddc758`。
固定语音 ZIP 为 161,779,218 字节，SHA-256 为 `f9c73562d83d3c75164ee2ba3fee740931b2309aa2807da585f1d359276c2032`，与验收程序的构建配置一致。

`node e2e/native-speech-pack-check.mjs <resources> <binary> <destination> local <archive>` 使用验收程序及隔离缺资源状态，真实文件选择器取消、损坏 ZIP 拒绝、正确 ZIP 导入、法英 Ogg Opus 合成及重启后的安装状态均通过；`target/selection-investigation/publish-speech-native-local-final.log`。
`online` 场景直接点击应用内下载按钮，从公开的 `speech-assets-v1` 地址匿名 HTTPS 下载，固定 ZIP 校验、安装、法英 Ogg Opus 合成与重启保持均通过；`target/selection-investigation/publish-speech-native-online-final.log`。
原生夹具保留硬性 60 秒执行限制；无父窗口的标准文件选择器仍按测试进程、程序路径和控件验证归属。两个最终 fixture 的 host、worker 和 helper 均已退出。本次只发布 Windows x64 Full 与 Windows 固定语音资源；macOS 实机、干净机器及签名仍未验收。

## Windows Full 测试包与核心词典一致性（2026-12-06）

交付为 `target/release-v0.1.0-beta.1-test-full/Lexique-0.1.0-beta.1-windows-x64-full.zip`，215,197,177 字节，包含词典、变位、词频、OCR 和离线语音；归档不含 `Lexique-data`。
程序内核心词典校验值为 `e1f5dd4064b6b595e883db278da6e876250b837a5d5d0ff80850d2c2f7ed06be`，与本次生成及打包的资源一致。此前旧包的核心词典校验值为 `9a65546c1a19107afe0763d5fd57bb046eda3e2f3071208d661506b220dbf55d`；两者的 4,084 条 SQLite 导出语句相同，文件字节不同。程序与资源整体打包，保留运行时完整性检查，并注入发布流程固定的语音包校验配置。

| 检查 | 结果与证据 |
| --- | --- |
| 混用资源的原生回归 | 新程序配旧核心词典时精确返回 `corrupt: Resource checksum mismatch`；`target/selection-investigation/full-checksum-red-02.log` |
| 构建及归档 | locked release 构建通过，启用 `tauri/custom-protocol`；四类资源报告及程序内校验值一致，1,250 个文件归档回读通过；`full-release-build.log`、`full-package-final.log` |
| Full 原生验收 | 三份词典的 9 次查询确认各自来源；变位、真实 CPU 法语 Ogg Opus 合成与播放、笔记复习、三主题、界面语言及快捷键跨重启保存通过；`full-native-release-final.log` |
| Full 复制取词 | Notepad++ 的 Alt+D、Ctrl+Alt+Shift+D 取词与剪贴板保留通过，无错误提示；`full-native-selection-final-03.log` |
| 打包与夹具回归 | 18 项打包、2 项原生夹具检查及 lint 通过；`package-regression.log`、`full-fixtures-final.log`、`full-lint.log` |
| 清理 | 删除旧应用包、ZIP、关联测试数据与原生验证副本；保留报告，不保留旧 `Lexique-data`。范围和结果记录于 `target/selection-investigation/full-package-cleanup.json` |

本节简写日志均位于 `target/selection-investigation/`。取词测试期间外部 Turbo 窗口抢焦点的失败日志保留；独立运行并记录焦点变化后两组快捷键通过，未取消来源焦点检查。
用户已确认 PromptOptimizer 与 Notepad++ 取词正常；本轮自动化复验覆盖 Notepad++。未重复未变更的后端全量测试，未验证 macOS、干净机器、整机离线或人工语音试听；测试包未签名。

## Windows 无 TextPattern 来源的复制取词（2026-12-06）

Windows 保留 UIA 读取；来源焦点控件及父链均没有 TextPattern 时，通过原生 Ctrl+C 获取新的剪贴板文字。复制成功后文字留在系统剪贴板，不恢复原内容。UIA 的空选区、密码拒读及来源校验失败继续直接返回。

| 检查 | 结果与证据 |
| --- | --- |
| Notepad++ 真实错误复现 | 文件版本 8.9.6.4，独立设置目录及只读测试文件；Scintilla 有选区但无 TextPattern，修复前生产 `Source::read` 无法读取。`target/selection-investigation/notepad-copy-red.log` |
| Notepad++ 原生复制回归 | 修复后连续三次读取 `bonjour`，29／32／29ms；其中一次 Ctrl／Shift／Alt 保持按下，复制后修饰键全部释放。`target/selection-investigation/notepad-copy-green.log` |
| 取消及剪贴板占用 | 已取消请求没有改变剪贴板；剪贴板占用时返回读取错误且不接受旧文字，同份原生日志 |
| Unicode 及按键批次 | 生产模块单元检查通过：重音／空白、补充平面字符、5,000 个 Unicode 标量限制、非法 UTF-16 和 Ctrl+C 按键释放 |
| 完整应用复制链路 | `node e2e/native-selection-copy-check.mjs <resources> <binary> <notepad> <destination>` 通过 Alt+D 与 Ctrl+Alt+Shift+D 的 Notepad++ → 翻译原文及剪贴板保留检查。`target/selection-investigation/native-copy-packaged.log` |
| 原有原生 UIA 回归 | Alt+D 下 7 项通过：焦点子控件文档选区、可编辑选区、Unicode 截断、密码拒读、空选区、RichEdit、Lexique 自身选区。`target/selection-investigation/native-uia.log` |
| Rust 与文档检查 | rustfmt、锁定 workspace check、发行构建、3 项选区单元测试、`pnpm rust:test:build` 后 267 项后端测试、lint 与文档检查通过；保留原有硬性 60 秒执行上限。日志位于 `target/selection-investigation/` |
| 发行资源加载及清理 | 首次直接 Cargo 构建的原生检查未进入断言，因没有启用发行资源协议而访问开发地址；启用 `tauri/custom-protocol` 重编译后上述检查通过。首次日志 `native-copy.log` 保留；两份原生 fixture 的 `cleanup.json` 均无剩余 host、worker 或 helper |

用户已确认 PromptOptimizer 2.17.2 与 Notepad++ 在修改后取词正常；自动化复验覆盖 Notepad++。没有选区接口的来源可能在未选中文字时复制整行，使用前须明确选中文字；剪贴板历史／系统同步可能记录模拟复制。这些限制见[取词规格](selection-input.md)。

## Windows 来源选区读取修复（2026-12-06）

Windows 焦点控件可能不提供 TextPattern，而选中文字位于它的文档父节点。
此前只查询焦点控件，把空 COM 返回值误显示为“操作成功完成 (0x00000000)”的读取错误。
现在沿 UI Automation 原始树查找最近的文字模式，确认节点属于捕获时的来源窗口后才读取选区；
密码拒读、来源焦点检查及 5,000 个 Unicode 字符上限继续保留。

取词请求先分配请求编号，读取完成后才发送结果和更新界面。
此前 Pending 事件会先清空原文框，导致 Lexique 自身选区消失；截图与 OCR 仍沿用原有 Pending 事件。

| 检查 | 结果与证据 |
| --- | --- |
| 原生错误复现 | `node e2e/native-selection-focused-child-check.mjs <resources> <binary> <destination>` 在按钮保持焦点、文档文字被选中的独立窗口稳定失败；两次记录见 `target/selection-focused-child-red{,-02}.log`，第二次包含用户报告的完整错误 |
| 应用内选区复现 | Alt+D 读取原文框选区失败；`target/selection-own-red.log`。该检查在读取前清空选区的实际原生事件路径上执行 |
| Full／Lite 原生取词回归 | 两包各 7 项通过：焦点子控件的文档选区、可编辑文本、Unicode 截断、密码拒读、空选区、Windows RichEdit、Lexique 自身选区。Full 使用 Ctrl+Alt+Shift+F11，Lite 使用 Alt+D，均为普通 WebView2 启动；`target/selection-candidate-{full,lite}-regression.log` |
| Full／Lite 原生发布检查 | 两包通过版本、词典、变位、笔记、复习、界面及快捷键真实注册／重启保存检查；Full 通过实际 CPU 法语 Ogg Opus 合成与播放，Lite 保留缺包状态；`target/selection-candidate-{full,lite}-release.log` |
| Rust 格式、编译与测试 | 原生发布构建与格式检查通过；`pnpm rust:test:build` 后 `pnpm test:rust` 通过 267 项；桌面库单独预编译后选区单元检查 1 项通过，运行器保持硬性 60 秒上限；`target/selection-fix-build-final.log`、`target/selection-rust-{format,precompile,tests}.log`、`target/selection-desktop-{precompile,tests}-final.log` |
| `pnpm lint`、`pnpm test:docs`、`git diff --check` | 通过；`target/selection-lint-final.log`、`target/selection-docs-final.log` |
| 原生进程清理 | 四组候选检查及两个取词来源窗口的 `cleanup.json` 均为 hosts、workers 空数组及 helpers=0；位于 `target/release-v0.1.0-beta.1/native-selection-{candidate,release}-{full,lite}/` |

当前人工验收候选位于 `target/release-v0.1.0-beta.1-selection-fix/`：

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `Lexique-0.1.0-beta.1-windows-x64-lite.zip` | 55,256,994 | `2a315d436ebc504de7c5dc0af35f694bb7cea1db94cc7807a4f45e94a9d84f75` |
| `Lexique-0.1.0-beta.1-windows-x64-full.zip` | 216,344,465 | `6cba81b16dc183d4adbdcd3cec1818211b5aeabba2c3b01ca361515f3f5f51bd` |

两包分别校验 188／1,250 个文件，独立语音包与旧交付保留。Chrome 按用户要求跳过；macOS 实机仍未验证。
完整旧取词保留集成脚本因所选发布演示库缺少复习进度而未到达行为断言，不计入通过结果；`target/selection-native-final.log`。
一次桌面库检查因重新链接触发运行器上限，完成独立预编译后的检查通过；`target/selection-desktop-tests.log`。
未推送、创建 Release 或触发发布工作流。

## 快捷键按键录入修复（2026-12-05）

设置中的「取词快捷键」「截图快捷键」共用 `SelectionSettings`。
原输入框仅监听文字 `onChange`，按下 Alt+S 后仍保持原值；现在使用只读输入框记录 `keydown`，
生成符合原生解析契约的 Ctrl／Alt／Shift／Super 组合，禁止直接文字输入。
单独修饰键、Shift 单键组合、输入法组合过程和长按重复事件不覆盖原值；Tab／Shift+Tab 保留焦点导航。
保存仍需明确点击按钮，原有冲突提示和注册失败保留旧配置的行为不变。

| 检查 | 结果与证据 |
| --- | --- |
| 错误复现 | `pnpm test:e2e shortcut-recording.spec.ts --workers=1` 在两个实际输入框按下 Alt+S，均未得到 `Alt+S`；取词最小用例重复两次结果一致；`target/shortcut-red.log`、`target/shortcut-red-minimal.log` |
| 键盘、保存冲突、OCR 与设置回归 | 44 项通过；`pnpm test:e2e shortcut-recording.spec.ts selection.spec.ts screen-capture.spec.ts settings-layout.spec.ts ui-followup.spec.ts --workers=3`；`target/shortcut-e2e-final.log` |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/shortcut-lint-final.log`、`target/shortcut-typecheck.log`、`target/shortcut-build.log` |
| Windows native release 与打包 | 通过；`target/shortcut-native-build.log`、`target/shortcut-{lite,full}-report.json`；两包检查 188／1,250 个文件，旧交付保留 |
| Full／Lite 原生包 | 键盘录入 Alt+S 与 Ctrl+Alt+Shift+F8，保存后真实系统注册成功，重启后仍注册且配置一致；词典、变位、笔记、复习及语音状态检查通过；`target/shortcut-native-{full,lite}.log` |
| 原生进程清理 | 两份 `target/release-v0.1.0-beta.1/native-shortcut-{full,lite}/cleanup.json` 均为 hosts、workers 空数组及 helpers=0 |

更新后的候选位于 `target/release-v0.1.0-beta.1-shortcut-fix/`，旧目录保留，不再作为此次修复的验收包：

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `Lexique-0.1.0-beta.1-windows-x64-lite.zip` | 55,265,688 | `2d6f400e6fff6e6b3703a4b3dc3955563660ca8281b06fac6b5dda2846d2bac2` |
| `Lexique-0.1.0-beta.1-windows-x64-full.zip` | 216,353,158 | `500be4cfc3847c716cf91ecc8bcf42f162e17167c462a67f6fb4c867ad8f229b` |

独立语音包复用原交付，校验值不变。未重复未变更的 Rust 全量测试；未验证 macOS 实机及系统拦截的保留组合键。
未推送分支、创建 Release 或触发发布工作流。

## v0.1.0-beta.1 发布候选准备（2026-12-05）

基于 `main` 的 `1abe4b51103bcff8b4750fbe3348992c36004414`，工作分支为 `release/v0.1.0-beta.1`。
Windows x64 候选已打包，macOS 构建与设备验收尚未执行。未触发发布 CI，未创建或发布 GitHub Release。

| 检查 | 结果与证据 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/release-lint-final.log`、`target/release-typecheck-final.log`、`target/release-native-build.log`；保留既有主 JS 块超过 500 KB 提示 |
| `pnpm test:e2e` 与受影响用例复跑 | 全量运行 633 项通过、11 项失败；禁用入口断言和清理后的音频夹具引用修正后，受影响的 16 项全部通过；`target/release-e2e.log`、`target/release-e2e-corrected.log` |
| Rust 格式、编译、预编译与 `pnpm test:rust` | 格式与编译通过；独立预编译后的隔离运行 267 项通过，保留硬 60 秒执行限制；`target/release-rust-{fmt,check,precompile}.log`、`target/release-rust-isolated.log` |
| `pnpm test:desktop:lib` | 全部分组通过，包含语音包原子安装与错误包回归、维护互斥、备份恢复及 Windows 原生路径；`target/release-desktop-lib-final.log`；3 个分组中的子进程入口按原设计忽略 |
| `pnpm test:tooling` 与 `pnpm test:release` | 现有工具检查与新增的 4 项发布检查通过；`target/release-tooling.log`、`target/release-tests-final.log`；发布检查已接入 tooling 与 Windows 手动发布工作流 |
| Windows Lite／Full 打包 | 两包逐文件资源校验通过，分别检查 188／1,250 个文件；`target/release-{lite,full}-report.json`；产物不包含学习数据 |
| Full 原生包 | 隔离数据下验证版本、词典、变位、禁用侧栏、CPU 法语 Ogg Opus 合成、实际 WebView 播放、笔记保存及两张复习卡生成；`target/release-native-full-final-complete.log` |
| Lite 原生包 | 词典、变位、笔记详情、已加载复习卡、三主题正常；未安装语音包时状态与原生错误明确；`target/release-native-lite-final-complete.log` |
| 三语 README 与真实截图 | 七张原生截图位于 `docs/screenshots/`，使用隔离演示数据，未读取个人学习数据 |
| 发布工作流 | YAML 解析及仅手动触发、人工作验门禁断言通过；macOS 固定来源锁与脚本测试通过；工作流未执行 |
| `pnpm test:docs`、`pnpm test:docs:validator` 与 `git diff --cached --check` | 通过；625 份文档、4,783 个本地链接，零问题；`target/release-docs-check.log`、`target/release-docs-validator.log`、`target/release-diff-check.log` |
| 清理 | 移除 400 个历史音频及 83 个 UI 原型文件，保留六个音频夹具；清理根目录与桌面目录的测试报告、`.uv-cache` 和 Python 字节码缓存；`target/release-cleanup-report.json`、`target/release-cache-cleanup.json` |

产物均位于 `target/release-v0.1.0-beta.1/`：

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `Lexique-0.1.0-beta.1-windows-x64-lite.zip` | 55,265,113 | `d9ba70d2e063da7ffa23076e3051ac5f3c368549f5adc359304a3924a2c8206a` |
| `Lexique-0.1.0-beta.1-windows-x64-full.zip` | 216,352,583 | `08b2434f6dbc2639e19b078f024dc5c04c480bfa045a877126426832280d765b` |
| `Lexique-speech-windows-x64-v1.zip` | 161,779,218 | `f9c73562d83d3c75164ee2ba3fee740931b2309aa2807da585f1d359276c2032` |

限制：首次并发后端执行超过 60 秒，隔离复跑通过；资源争用只是推测，原日志保存在 `target/release-rust-tests.log`。
补截截图时发生一次 WebView2 渲染器异常退出（`0xc0000005`），相同程序复查通过，原因未确认；保留 `target/release-v0.1.0-beta.1/native-full-02/lifecycle.jsonl`。
未执行干净机器、整机断网、人工试听、系统原生 ZIP 选择器导入、真实外部翻译服务及 macOS 两架构验收。
在线语音包下载须在独立资源发布后验证；候选程序未签名，需要已有 WebView2。
人工验收步骤见 [发布准备计划](release-prep-v0.1.0-beta.1.md#8-人工验收清单)。

## UI 重构审查修复（2026-12-05）

复合时态的重叠过去分词类别在 Python／Rust 中按类别键升序匹配，
`inclus`、`occlus`、`reclus`、`résolus` 稳定选择 `s`。生成资源重新核验，
变位数据库与原资源字节一致。翻译查词侧栏复用 `CoreSenseContent`，保留
CEFR、名词性别及加载失败／重试；变位页显示机器语音与 Supertonic 3 标识。
三主题内容区内边距一致，翻译工具栏与微操作至少 40px；已无引用的品牌、
旧搜索框、例句样式与 `ma-shan-zheng-heading.ttf` 已移除。

水墨底图保留 1536×1024 尺寸、构图与题字，WebP 为 178,970 字节，
满足 `< 180 KB`；字体保持已确认的 3.4 MB 预算。资产、采用台账、
`speech_preview.language` 和本地窗口权限用途已同步登记。
关／词尾／词根+词尾（`main`／`ending`／`verbal`）、鼠标着色按钮 30px／触控 44px、
暖纸色、径向阅读遮罩与移除统计提示均为已确认的界面调整，规格保持这些行为。
第三组词尾、打包资源校验及法／英语音属于已确认的配套修复。
重复导入界面结构与设置分组的类型细化保留为维护建议，本次未改模块边界。

检查结果：

- `pnpm lint`、`pnpm typecheck`、`pnpm build`、`git diff --check` 通过。
- `pnpm test:e2e --workers=2`：641 项全量通过；相关文件的聚焦回归 69 项通过。
  先前 CI 的 5 个失败已在本机复现，侧栏数据遗漏及失效断言已修正。
  新的分词优先顺序、主题内边距、40px 翻译热区和可见语音披露回归均先失败后通过。
- `pnpm rust:test:build` 后 `pnpm test:rust`：267 项通过，保留 60 秒执行硬限；
  `cargo check --locked --workspace`、`cargo fmt --all --check` 通过，使用 MSVC 与锁定工具链。
- `python -X utf8 -m unittest discover -s scripts -p test_conjugation_sample.py -v`：41 项通过。
- `pnpm test:docs` 通过；三主题 1180×800／360×600 截图检查通过，水墨图压缩后仍可读。
  Modern Web Guidance 的交互热区指导已核对；设计检测器保留既有匹配词形标记的单侧边线提示，
  该标记属于功能规格中的非颜色匹配提示。

本机日志为 `target/review242-{green-e2e,full-e2e,lint,typecheck,build,rust-build,rust-full,rust-check,python,docs}.log`，
图像压缩记录为 `target/review242-compression.json`；旧生成资源保留于 `target/review242-conjugation-before/`。
英文播放仍沿用法语声线 WPM 基准，尚未独立校准；本轮未重新人工听音、重打便携包或验收完整断网／其他平台 GUI。
主 JS 为 808.75 KB（gzip 252.56 KB），构建保留大于 500 KB 的 chunk 提示。

## 变位提示与查词附属信息（2026-12-04）

变位页移除动词／匹配单元格总数和着色偏好保存成功提示，保留加载、
无匹配、预览未保存和错误恢复提示。查词结果先显示词条、释义和例句，
再显示“词典原文”、词条记录数及可展开的词频数值与来源。
三语言、三主题及 360px 布局的 38 项相关浏览器检查通过；
`pnpm lint`、`pnpm typecheck`、`pnpm build` 和 Windows locked release 构建通过。
新包为 `target/portable-ui-details-20261204/`，1,250 个文件通过打包校验。
隔离副本的原生检查确认提示移除、附属信息位置、词频展开及重启偏好恢复，
学习记录为零，两个原生进程正常退出；报告为 `target/ui-details-native-20261204/report.json`。
本次仅调整界面文案与顺序，未重跑后端／资源测试，也未重新验收完整断网与其他平台。

## 第三组变位词尾与原型着色（2026-12-04）

Python 与 Rust 共用已准入的第三组简单式规则、`avoir/être` 例外，以及
392 个第三组原形的过去分词类别。配合词尾、原始变体、不变分词及词干末尾
辅音分别按[语言规则](evidence/issue-45/linguistic-rules.md)处理；不使用压缩
模型的公共前缀、cut 或 suffix 推断词尾。完整资源校验中，第三组 95,658 个
单元格有 95,415 个独立词尾；零词尾、源数据特殊形式及未确认词形保持原色。
第一、二组未确认词尾为零。资源格式和学习 schema 保持不变。

`j’ai eu` 的词尾模式仅显示带下划线的主题色 `u`；词根+词尾模式以淡绿色
标出 `ai e`，并将 `u` 单独着色。`tu as` 的 `a` 与 `s` 分开显示；
主语／代词保持原色，关闭模式没有着色。三主题均通过检查。

本轮相关浏览器回归累计 48 项通过，其中最终着色检查 12 项，覆盖
`avoir` 简单式／复合式、`être` 原型及第三组过去分词配合。
40 项完整 Python 资源测试、266 项预编译后端测试通过。
`pnpm lint`、`pnpm typecheck`、`pnpm build`、`cargo fmt --all --check`、
`pnpm test:docs` 及 Windows locked release 构建通过。
后端执行保留 60 秒硬上限；早期并行验证曾超时，独立复跑及最终独立运行通过，
超时原因未定位。日志为 `target/ui-avoir-*`。

新完整语音便携包为 `target/portable-ui-coloring-20261204/`，ZIP 为
216,280,175 字节，1,250 个文件通过打包校验，不包含学习数据。
隔离副本的 Windows WebView 检查通过 `avoir` 六个人称的现在时词尾、
复合式三模式、`faire/voir/acquérir/aller` 的过去分词、搜索及翻译单层主题
焦点边框和重启偏好恢复。测试学习记录为零，两个原生进程正常退出。
原生报告与截图位于 `target/ui-coloring-native-20261204/`。
旧生成资源分别保留于 `target/desktop-conjugation-v6-stats-before-avoir-20261204/`
及 `target/desktop-conjugation-v6-stats-before-third-participles-20261204/`；旧包保留。
背景生成按用户要求跳过，由用户另行生成。完整断网及其他平台未重新验收。

## 原型着色与单层输入焦点（2026-12-04）

顶部搜索框与翻译原文输入框移除外层焦点 outline，保留单层边线，
焦点边线使用当前主题主色。三主题的边线、outline 与阴影检查通过。
变位页左侧放置语式与时态区块顺序，右侧放置紧凑的“关／词尾／词根+词尾”。
三语标签同步缩短；鼠标控件为 30px，触控保留 44px 点击高度。
`être` 的 `j’ai été` 使用明确的过去分词词尾规则：词尾模式只标出 `é`，
词根+词尾模式以淡绿色背景标出 `ai ét`，并独立显示带下划线的主题色 `é`。
主语／代词保持原色，关闭模式没有词语着色。Python 与 Rust 采用同一词汇规则；
其他第三组词尾仍需明确规则，未确认部分保持原色。沿用持久偏好键，学习数据不迁移。
53 项相关浏览器检查分批通过，覆盖着色、输入焦点、原有查询、排序、导航与发音；
37 项 Python 资源检查、265 项预编译后端测试以及 Rust 格式检查通过。
`pnpm lint`、`pnpm typecheck`、`pnpm build` 与 Windows locked release 构建通过。
命令日志位于 `target/ui-prototype-*`，旧生成资源保留于
`target/desktop-conjugation-v6-stats-before-prototype-20261204/`。
新完整语音便携包位于 `target/portable-ui-prototype-20261204/`，ZIP 为
216,273,921 字节，1,250 个文件通过打包校验，不包含学习数据。
隔离副本的 Windows WebView 实际检查通过三种着色、正常关闭与重启偏好恢复、
搜索及翻译单层主题色焦点；测试学习记录为零，两个原生进程均正常退出。
原生报告与截图位于 `target/ui-prototype-native-20261204/`。
背景重绘服务返回 403（该分组未开启图片生成），现有背景与题字暂时保留。
完整断网与其他平台实机尚未重新验收。

## 搜索焦点、变位配色与背景题字（2026-12-04）

顶部搜索框点击和键盘焦点使用当前主题主色。变位表使用主题纸色与边线，
动词部分使用原型的竹青／灰色底与对应文字色；词尾着色仍使用主题主色。
相关词典候选缩为最多 240px，保留词头、音标及一行纯文本释义。
词典右侧每个实际词头只有一个变位入口，三语文字为「变位+↗」、
「Conjugation+↗」及「Conjugaison+↗」；多个变位身份仍在变位页明确选择。
水墨主题右下角以现有本地 Ma Shan Zheng 字体竖排「博观而约取」，不参与交互。

`pnpm lint`、`pnpm typecheck`、`pnpm build` 及相关浏览器回归 42 项通过。
最终主题与共用页面检查 15 项通过，覆盖三主题／三语言、多候选选择、
1366／820／720／360px 布局；相关紧凑布局与对比度检查通过。
Impeccable 检测仅报告现有匹配格侧线；该线对应原型的匹配标记，予以保留。
旧 UI 验证包与 22 个专属数据目录已按用户要求删除，清单保存在
`target/ui-old-packages-and-data-cleanup-20261204.json`。
Windows x64 验证包已从当前工作区重新构建，包含现有离线语音资源，位于
`target/portable-ui-theme-polish-20261204/`。ZIP 大小 216,273,662 字节，
1,250 个文件通过逐文件校验；ZIP 与解压目录的程序均与本轮 release 二进制一致，
不含 `Lexique-data/`。目录准入 2 项与便携打包测试 17 项通过。
本轮构建和交付日志为 `target/ui-validation-build-20261204.log`、
`target/ui-validation-package-20261204.log` 与 `target/ui-validation-delivery-check-20261204.json`。
未执行本轮原生界面／存储、其他平台或完整断网验收。

## 导航、紧凑变位与水墨标题（2026-12-03）

收起导航使用侧栏右下角的独立图标按钮，保持键盘操作及展开状态。
顶部查变位使用圆角矩形与内凹阴影；变位元数据并排排列，23 个时态区块保持全部表达、
匹配、排序及逐表达播放。相关词条的单候选与多候选均显示音标和两行摘要，
MDX 摘要通过原有 HTML 清理路径提取纯文本，完整正文继续在隔离 iframe 中打开。
共用播放按钮与听音卡重播均只显示 speaker 图标，保留焦点、播放状态和错误提示。

水墨主题的页面标题与品牌字样使用随包的 Ma Shan Zheng 标题子集（15,360 字节，SIL OFL 1.1）；
正文和按钮保留原字体，三主题使用相同标题行高。
资源和许可见[离线资产](../apps/desktop/src/assets/README.md)。

浏览器检查覆盖三主题文字／着色／启用控件的实际对比度（至少 4.5:1）、
1366／1180 与 360px 布局、主题切换几何、键盘导航、纯图标的透明背景／悬停／焦点、
词典往返、长 MDX 摘要及脚本移除、毛笔字体加载与本地资产请求。
`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm test:docs` 与 `git diff --check` 通过。
`pnpm test:e2e --workers=4` 执行 588 项，587 项通过；
三语言／三主题着色检查触发 30 秒总时限，未报告功能断言失败。
`pnpm test:e2e conjugation-coloring.spec.ts --workers=1` 单独复验 7 项全部通过，
其中该检查耗时 25.4 秒；未更改超时限制，全量超时原因尚未确定。
最终相关布局／导航检查 28 项通过。完整本机日志为
`target/ui-complete-e2e.log`、`target/ui-coloring-serial.log` 与 `target/ui-final-focused.log`。
新 Windows x64 含语音便携包已由本轮源码重新构建，输出到
`target/portable-ui-fixed-20261203/Lexique-0.1.0-windows-x64-portable-speech.zip`。
原生目录准入 2 项、便携打包 16 项及含完整固定语音资源的打包 3 项通过；
旧语音证据目录缺少模型的首次检查失败，改用清单哈希相同的完整暂存目录后通过。
ZIP 共 1,250 个文件，逐文件哈希与无学习数据检查通过，大小为 213,011,739 字节；
SHA-256 为 `23f1ab69f37235f4181505c098e88801cd2c6777f70581588a8e7a54aeab43fd`。
隔离新数据目录的 Windows 原生检查通过：导航收起／展开、查变位内凹样式、23 个区块、
真实相关词条摘要、三主题透明 speaker 按钮、本地毛笔字体加载与主题重启恢复。
本次启动的测试进程已停止，包内不含测试数据。记录为
`target/ui-package-native-build.log`、`target/ui-package-report.json`、
`target/ui-package-native-smoke.log` 与 `target/issue-24/ui-fixed-package-smoke-20261203/ui-fixed-smoke.json`。
本轮未重新验收真实语音合成／实播、整机离线和其他平台；既有记录保持原源码与验收身份。

## Windows x64 D2 便携候选验收（2026-11-29）

候选源码 `c8905bc8c800d09102a3a18effc4361d2c6e57a9`、资源 `core-162-v1+gender-2`（格式 2）
在 Windows 11 x64 `10.0.26300`／WebView2 `158.0.4370.45` 完成 79 项原生验证断言。
整机断网下的查询、保存、正常重启、完整目录搬移及 CEFR 叠层通过；核心目录缺失、
SQLite 损坏及恢复均显示真实状态并保留学习数据。44 个选定义项的应用字段与审核包一致。
详情、逐项记录及本机证据见[验收记录](evidence/d2-closeout/verification-2026-11-29.md)。
用户补充手动测试结果：真实学习者语义验收完成，Windows 选择器选文件与取消通过，
官方 FLELex 经官方路径下载并导入，CEFR 信息显示正常。本包未包含语音模型，发音验收跳过；
用户反馈语音已在前期验收通过。旧版升级按用户要求跳过，其他平台和正式发布未验收。
工单 #163／#164 及父项 #78 已关闭；[收尾记录](evidence/d2-closeout/closeout.md)保留工单结果与验证环境归档。

## 微软免凭据翻译（#257）

2026-12-13，微软翻译沿用 Google 的分片、语言锁定、法语回退、增量进度、取消和错误分类边界。
设置提供独立连接测试、固定主机与公开网页接口说明；翻译页显示 Microsoft 目的主机。
Bing 匿名参数和 Cookie 仅留在进程内存；GET 最多允许三次官方 HTTPS 域名跳转，
POST 固定到签发会话的同一主机，整次翻译共用一次过期／拒绝刷新额度，CAPTCHA 直接失败。
实现见 [Microsoft 适配器](../apps/desktop/src-tauri/src/translation_microsoft.rs)与[翻译输入](translation-inputs.md#微软翻译)。

Windows x64 环回 HTTP 的 19 项检查通过，覆盖参数、Cookie 作用域、跳转上限、会话复用、
刷新预算、5,000 字语言锁定与法语回退、部分失败、取消及 30 秒请求超时。
翻译 E2E 88 项通过，包含 Microsoft 三语、三种主题、360／1366px、独立连接测试、重试与迟到结果；
lint、typecheck、build 和 Rust 格式检查通过。
[存储偏好矩阵](../crates/storage/tests/translation_preferences.rs)保持默认未启用、学习快照排除和整库恢复保留，
不新增 schema、顶层偏好字段或凭据槽。

本片未执行 Microsoft 的 Windows WebView2 实际 IPC／重启／备份验收、配置后的 OS 代理实测、
旧版二进制降级或 macOS 实机检查；快捷切换与最终原生／集成验收分别由 #258、#259 继续完成。

## 在线翻译、查词与本地语音（#223–#226）

验证源码为 `3fc12e6aa0688b68b05f5823d7f1af03cb32655c`，平台为 Windows x64、真实 WebView2 与隔离合成学习数据。证据根目录为 `C:/Users/inthe/.t3/worktrees/lexique/codex-online-translatio-65ba996360d3899f/target/`；原生批次的 `run-metadata.json` 记录源码快照、平台、二进制与命令。

`pnpm lint`、`pnpm typecheck`、`pnpm build`、Rust 格式检查、`pnpm rust:check`、`pnpm rust:test:build`、`pnpm test:rust`、`pnpm test:docs` 与 `pnpm desktop:build --no-bundle` 通过。桌面库先用 `cargo test --locked --release -p lexique-desktop --lib --no-run` 预编译，再用 `node scripts/test-rust.mjs --desktop-lib translation_` 执行，21 项通过；专用 WebView2 宿主按独立原生入口执行。`pnpm --filter @lexique/desktop exec playwright test translation.spec.ts selection.spec.ts ocr.spec.ts --workers=2` 46 项通过。后端执行保留硬性 60 秒限制，首次编译在执行预算之外；日志为证据根下的 `translation-latest-*.log`。

回归覆盖自动语言未确定时的 `lang`／朗读状态、显式源语言在流式及不完整状态中的 `lang` 与独立朗读门控、分块和重复推理内容过滤、DeepL 非三语检测结果保留有效译文与 `auto`、HTTP 401／403／429／456／400、畸形／空 JSON 和大小上限、DeepL 回退共用总时限、OpenAI 首内容／空闲／总时限、出站文本／密钥校验与响应校验的不同错误提示、安全存储诊断、空白服务地址保存、三语界面、源／目标选区、复制与语言互换、取消、未保存笔记保护、浏览器原生能力提示及 Lite 语音不可用。

Windows 原生检查分为独立的 60 秒批次；从 `apps/desktop/` 执行 `pnpm exec node e2e/<脚本>`，资源为 `../../target/issue-223/speech-resources`，构建产物为 `../../target/release/lexique-desktop.exe`，每批使用新的隔离目标目录：

- `native-translation-check.mjs`：正式二进制的模拟 OpenAI SSE、连接主机与耗时、30 秒首内容超时、空白地址下的服务保存、流式显式法语 `lang`／朗读门控及 DPAPI 保存／重启／清除；证据为 `issue-223/latest-openai-02/`。
- `native-translation-deepl-check.mjs`：真实 WebView2／Tauri IPC 的 DeepL 模拟翻译、非三语检测结果、HTTP 401／403／429／456／400、30 秒总超时及连接测试；证据为 `issue-223/latest-deepl-03/`。先用 `cargo test --locked --release -p lexique-desktop --lib --features tauri/custom-protocol --no-run` 编译，以其输出的测试 EXE 替代普通二进制参数。回环端点仅在测试编译中可用，正式程序固定官方主机。两个批次的 `cleanup.json` 确认 host、worker 与辅助进程均为零。

以下原生证据的源码为 `babecc3cecf251a6ce17644eca558f81671fb8bb`，同为 Windows x64，日志为 `translation-delivery-*.log`：

- `native-translation-state-check.mjs`：网络翻译等待期间完成真实备份恢复、服务设置和密钥不进入学习备份、恢复保留当前设置与密钥、单槽不可解密恢复、整文件损坏的原始字节保留及重新配置；证据为 `issue-223/delivery-state/`。
- `native-translation-speech-check.mjs`：法语译文显式查询随包离线词典并实际调用本地 Supertonic 3 播放；证据为 `issue-223/delivery-speech/`。
- `native-selection-check.mjs` 与 `native-ocr-check.mjs`：真实系统／网页／长文本取词、多屏离线 OCR、语言切换、显式查词、未保存笔记保护、词典故障后恢复及学习数据／受保护音频的重启保留；分别 7 项和 8 项通过，证据为 `issue-223/delivery-selection/` 与 `issue-223/delivery-ocr/`。额外参数为 `../../target/release/conjugation`、`../../target/release/frequency` 和合成夹具 `../../target/issue-223/current-retention-01/Lexique-data`。
- 用户提供的私密凭据经原生 IPC 执行 OpenAI 兼容远端和 DeepL Free 的连接测试及真实翻译，两者通过；仅保存结果状态，密钥随后清除，证据为 `issue-223/delivery-real/`。各批次 `cleanup.json` 确认 host、worker 与辅助进程均为零。

源码 `65a76ac548c1142d36e2168fa421fe73b3931cbc` 的 Windows x64 构建通过 OpenAI 兼容远端连接测试与真实翻译，配置地址以 `/chat/completions/` 结尾；单个及多个尾斜杠均有端点回归覆盖。原生证据为 `issue-223/review-openai-rerun-01/`，连接耗时 1,987 ms，两次调用合计 8,624 ms，测试密钥已清除，host／worker／helper 均为零。重新构建的 `pnpm desktop:build --no-bundle`、locked workspace 编译、rustfmt 与 21 项桌面翻译测试通过；测试直接执行预编译 EXE，执行硬限仍为 60 秒。审查基线 `f7d7b42` 的 lint／typecheck／build、文档检查、46 项浏览器检查及 260 项后端测试通过，日志保留于 `C:/Users/inthe/IdeaProjects/lexique/target/review-222/`。标准桌面测试命令在断言前意外重编译并触发 60 秒限制，单独预编译后直接执行通过。

与 `main` 的 CEFR／名词性别功能集成后，源码 `43c9158e49c3ef5b87ca9d5e737abfbf84818236` 通过 lint／typecheck／build、rustfmt、locked workspace 编译、264 项后端测试、21 项桌面翻译测试及 64 项翻译／取词／OCR／CEFR／核心词典浏览器检查。后端与桌面测试均先预编译，再在 60 秒执行硬限内完成；文档检查通过，日志为上述审查证据根下的 `pr-merge-*.log`。

限制：DeepL 正式 API 成功证据仍对应 `babecc3`；未在端点修复源码上重跑完整原生组合场景，没有验证 macOS、ARM64、全机断网或正式发行。整份凭据文件损坏时，清除／替换会保留原始加密文件副本，但可能需要重新配置两个服务。

## LMY 名词复核准入

2026-11-27，LMY 批准全部 194 行的列选择规则：Lexique 非空时优先，否则 Candidate；
两列均空时省略。新增 193 条性别（92 `m`、41 `f`、60 `mf`），仅冻结行 253 `gens` 省略。
资源格式 2／`core-162-v1+gender-2` 覆盖 2,133／2,134 个名词义项。
37 行两列不同仍遵循 Lexique 优先；Lexique 与固定词头候选各自保留真实出处及 LMY 复核通知。
[完整复核表](evidence/noun-gender-residual-review.md)保留 187 行原始残差及七行新增例外。

307 条固定修订回读及复核重放通过；列值变化、缺失决定和与决定不一致的性别均明确拒绝。
四项捕获／策略检查、20 项资源检查、16 项打包检查及发行转换器独立启动检查通过。
4,062 义项的原有四字段、使用说明及原有出处与先前包逐项一致。
`pnpm rust:test:build` 后 `pnpm test:rust` 通过，执行保持硬 60 秒限制；
`pnpm lint`、`pnpm typecheck`、`pnpm rust:fmt`、`pnpm desktop:build --no-bundle` 通过。
SQLite 为 21,286,912 字节；既有学习摘要无需迁移或回填。日志保留在隔离工作树的 `target/lmy-*`。
独立名词复核已完成；真实学习者接受、整机断网、其他平台与正式发行门槛仍保留。

## CEFR 匹配、LF 证据与生词本修正

2026-11-27，目录测试确认十四项及官方 FLELex URL；固定名词证据按 UTF-8／LF 输出与校验，
兼容 Git 的 LF 检出。CEFR 按查询拼写、选定义项来源拼写、已核验别名的顺序逐项匹配，
保留词性及同拼写歧义边界；无须合并不同拼写的等级。未保存的收藏摘要也接收运行时适配器。

生词本按可见页汇总查询，遵循每次 200 项的现有 IPC 上限，失败只显示一条可重试提示；
Rust 使用已有 BTreeMap 的词头范围检索。五项回归、LF 捕获回读及资源准备通过，
工作区 Rust 262 项、原生目录／导入三项、完整相关浏览器 166 项通过。
源因、命令与证据范围见[修正记录](evidence/cefr-bug-fixes-20261127.md)。

## 自选 CEFR 与名词性别

2026-11-27，隔离分支 `codex/cefr-option2-and-core-gender-pilot` 基于 `136c43f`。
固定 `oldid` 词头补录覆盖全部 307 条需规范化行，坐标回读零失败；
[复核表](evidence/noun-gender-residual-review.md)完整列出 187 条原始残差及七条新增例外。
2,134 个名词中 1,940 条确定性性别进入资源，194 条待独立人工复核，值保持空缺。
资源格式 2／`core-162-v1+gender-1` 保留 4,062 个义项、25 个注记，SQLite 为 21,143,552 字节。

Rust 的可选性别与成对来源保持旧摘要读取兼容；新收藏、词典、生词本和卡片背面显示性别。
CEFR 使用用户本机导入的 TT-Beacco 文件与随包 MIT 对齐规则；设置提供官方下载、替换、移出，
严格校验后安装，失败保留原文件。学习记录、摘要、交换导出、备份及同步均不保存等级。
未导入不显示等级占位，识义正面保持词头。决策见 [ADR 0012](adr/0012-user-imported-cefr-grading-overlay.md)。

| 检查 | 结果与边界 |
| --- | --- |
| `uv run --offline --no-project python scripts/test_complete_core_genders.py` 与 `scripts/complete_core_genders.py --output target/core-gender-completion` | 三项回归通过；307 条固定词头回读通过，API 批次去重、修订编号、缺失响应与 LF 检出校验通过 |
| Python `test_cefr_gender_pilot.py`、`test_core_pilot.py`、`test_package_portable.py` | 分别 7／19／16 项通过；覆盖 TSV／映射、资源内容／来源及便携包材料 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；前端构建保留现有大 chunk 提示 |
| `pnpm rust:test:build` 后 `pnpm test:rust` | 通过；编译独立进行，执行保留硬 60 秒限制，含性别摘要兼容与 CEFR 解析／义项测试 |
| `cargo check --locked --workspace`、`cargo test --locked --release -p lexique-desktop --lib --no-run` | 通过；Windows x64、固定工具链与 MSVC 环境 |
| `node scripts/test-rust.mjs --desktop-lib cefr::tests:: --test-threads=1` | 一项通过；原生文件导入、拒绝无效替换、覆盖中断暂存、重新读取与移出 |
| `node --test scripts/test-native-d2-fixtures.mjs` | 两项通过；使用 uv 管理的 Python |
| `pnpm test:e2e`：`cefr-gender`、`core-pilot`、`core-contract`、`core-preservation`、`dictionary`、`dictionary-tabs`、`dictionary-resources`、`notebook`、`review`、`review-queue`、`selection`、`ocr`，`--workers=4` | 166 个适用用例在同次运行通过。含三语、缺省字段、未保存收藏、背面、提示隐藏、CEFR 失败显示、分页批量查询及替换／移出 |
| `cargo fmt --all --check`、`scripts/check-docs.ps1 -RepositoryRoot .`、`git diff --check` | 通过；596 个文档、4,602 个本地链接，无问题 |

完整命令输出保留在隔离工作树的 `target/`。原根工作树的既有修改保持原样；FLELex 文件与实际等级表
未进入版本控制，没有改写学习数据。完整浏览器套件未运行，本次选择与变更相关的 12 个 spec。

独立语义人工复核、原生 WebView2 设置／文件选择及显示流程、整机断网、其他平台和正式发行
尚未验证。自动化文件测试与模拟 IPC 的浏览器检查不扩大上述证据范围。

## 语法交换最终审查修正（#212）

单条语法 Markdown 保存选择器与 ZIP 共用已保存标题／交换身份的 Windows 安全命名规则，重名独立记录分别建议不同文件名。ZIP 写入生命周期、语法身份匹配及状态判定复用，格式位置诊断与原子提交语义保持；导出按钮移除常量可用性参数。新鲜 Windows x64 portable 的实际 Win32 文件名、语法 ZIP 往返、生词 CSV／Markdown／ZIP 检查通过；完整浏览器 488 项、后端 256 项、桌面库 167 项通过，两个既有子进程入口按用途忽略。准确测试源码、二进制、原生重试及证据归档见 [#212 审查验证](grammar-exchange-review-verification.md)。

## 语法 Markdown ZIP 交换（#217）

Windows x64 真实选择器、独立 SQLite 库往返、恢复重启、ZIP 错误与冲突、学习状态和失败回滚检查已执行；完整浏览器及 Rust 套件重新通过。准确源码、二进制、重试及平台限制见 [#217 验证记录](grammar-zip-verification.md)。

## 单条语法 Markdown 交换（#216）

Windows x64 已用真实文件选择器和独立 SQLite 验证单条语法 Markdown 导入、导出、身份匹配、原始文本、省略和清空字段、取消、失败回滚、暂停卡及重新打开；既有词汇 Markdown 导入导出也通过原生检查。后端、桌面库和相关浏览器检查通过。源码、命令、证据和验证限制见 [#216 验证记录](grammar-markdown-verification.md)；格式与使用方式见[模板说明](grammar-markdown-exchange.md)。

## 批量语法 CSV 导入（#215）

2026-11-23，Windows x64 从干净源码 `6cc059e2b88bea8acfbb4a6f240810bfcd89ff25` 构建的便携包完成 **13 个原生场景**：外部映射、选择与排除、学习状态保留、两种过期预览、第二次真实写入失败回滚、丢失提交响应重试、重启、独立同文行选择绑定，以及单条语法／已知身份／词汇／完整备份恢复兼容。新卡原子暂停；提交后逐卡开始，真实失败不撤销内容，也不影响另一张卡。256 项后端、159 项桌面库及 26 项相关浏览器检查通过；lint、typecheck、build、format、locked check、分别预编译与原有 60 秒硬限保持。最终 receipt 修复后的 Rust 与原生验证精确归属上述 SHA；未改变的前端检查保留 `e473df1` 来源。

原生首轮三次 WebView2 `0xc0000005` 的 dump 异常地址均在 `RTSSHooks64.dll + 0x1490af`；同一程序各自在新夹具重试通过，失败与通过证据均保留，未做禁用 RTSS 对照或完整根因分析。所属 host／worker／helper 清理均为零。命令、源码／二进制身份、T17–T27／T37–T40 证据及外部归档见 [#215 验证记录](grammar-batch-import-verification.md)。浏览器仅证明 UI；其他平台、干净机器、全机断网、完整浏览器套件及正式发行未验收。Markdown #216／ZIP #217 留给后续切片。

## 单条语法 CSV 导入（#214）

Windows x64 已完成单条规范 CSV 的原生预览、确认、真实 SQLite 写入、身份保留、重新打开、暂停卡队列排除、显式开始及正常评分。真实事务写入失败回滚完整导入；提交后的开始失败保留内容和暂停状态并显示错误。首次真实 IPC 提交响应被丢弃后，UI 使用相同操作重试，回执相同且 SQLite 无重复。十个打包原生场景通过，含既有词汇 CSV 和完整备份／恢复／受控重启；所属进程清理均为零。252 项后端、154 项桌面库及适用 UI 检查通过，预编译与原有 60 秒执行硬限分离。精确源码 SHA、首次失败、命令和归档路径见 [#214 验证记录](grammar-import-verification.md)。浏览器证据仅证明 UI／能力提示；其他平台、全机断网、干净机器安装和正式发行未验收。批量、映射与更新属于 #215。

## 语法 CSV 导出与交换身份（#213）

Windows x64 已用真实 SQLite、原生保存选择器及完整备份／恢复／重启验证语法 CSV 的全部、搜索和单条已保存范围，包含独立交换身份、原始问答、取消、旧库迁移及 v4 备份兼容。schema 21／快照 v5 的身份恢复、学习状态保护与既有词汇导出通过；实际文件写入失败由桌面 Rust 交换接口验证。命令、源码来源、最终原生结果及保留证据目录见 [#213 验证记录](grammar-export-verification.md)。浏览器仅证明 UI 和能力提示；其他平台、干净机器安装、全机断网及正式发行未验收。#212 的导入、Markdown 和 ZIP 后续切片不在本次交付内。

## CI 触发与 V03 计时

PR 更新运行 `scaffold checks`，`main` push 检查目标分支上的新提交，其他分支可手动运行。核对触发时记录事件、提交 SHA 和运行尝试次数。

排查失败时用 `V03` 样本区分事务／竞争写入性能断言（100／250 ms）与 Rust runner 的 60 秒执行硬限。GitHub Actions job 超时另查 job 的 conclusion。比较同一提交的运行时，同时记录平台和实际争用结果。V03 日志入口见 [README](development.md#检查与构建)。

## V03 后端 CI 计时（PR #208）

在[同一源码的对照运行](https://github.com/zardonc/lexique/actions/runs/45053860476)中，Ubuntu 24.04 和 26.04 的工作区磁盘共 96 次执行，4 次超过 V03 的建卡或竞争写入预算，或触发 SQLite 写锁超时。系统调用跟踪捕获到建卡日志单次 `fsync` 耗时 217.446 ms。另一个样本中，笔记和评分的六次 `fsync` 合计约 354 ms，竞争写入共耗时 434 ms。相同 runner 上的 `tmpfs` 定向测试 96 次全过，最高事务／竞争写入耗时为 21.0／36.9 ms。原始 CI 未记录系统调用，无法逐次归因。

Ubuntu backend 作业将 V03 计时数据库放在独立的 `/dev/shm` 目录，使用文件型 SQLite、两个连接及实际锁竞争，每次尝试均按 100／250 ms 判定，整个后端套件的执行硬限为 60 秒。其他数据库测试和未指定该目录的 V03 运行使用默认磁盘路径。Ubuntu CI 上的 V03 衡量事务和竞争写入，物理磁盘的持久化延迟由磁盘环境复核。

## 分类复习读取失败重试（PR #208）

整合已准入的最新 `main`（`7ba54109e55dcb068a23be688a0d478aa68832eb`／#209）后，从干净提交 `0f51ca974e448004f7823edaab51af263bb5fed2`（tree `cb3a2bcc75f359480dfe1375a0da3f8d05837d2a`）再次完成 lint、typecheck、build 和六项读取／保存失败回归。应用、浏览器夹具／spec 与 Rust 源码与下述 `1765757` 相同；资源与准入后的 `main` 字节一致。两套原生夹具保留双方目录白名单，验证记录也完整保留。匹配新资源的 locked 原生重构建通过（120.04 秒），新程序的真实 SQLite 写锁 `failure` 场景再次通过（34.61 秒），硬限不变，来源元数据为干净提交、SQLite 检查通过、所属进程清理为零。新原生根为相同 integration checkout 的 `target/ticket-201/read-retry/native-merged-failure`，日志以 `merged-` 开头。下述完整本地浏览器结果保留原始 SHA；最终整合 CI 在 PR 中记录。

2026-11-21，从干净提交 `17657572109e0285885a7b82239f46101ffa6b7e`（tree `c8ab6d0e6e9a4f2593f8a27a5f31676b3318e74f`）完成 Windows x64 验证：lint、typecheck、build 通过，bundled Chromium／`CI=true`／2 workers 的完整浏览器套件 **474 项通过**。新增范围读取和分类读取两项回归：首次成功加载后触发刷新读取失败，正确显示读取失败及重读按钮，重试发出新读取请求、恢复后清除错误，并断言不发送范围保存请求。既有首次读取失败、评分／跳过后的保存失败和仅保存重试回归也通过。

hook 向选择器保留已有 `saveError`，失败文案及按钮按实际保存错误选择保存路径，其余读取错误调用 `retryRead()`；不再以 `applied` 是否存在判断失败类型。没有修改 Rust、持久化、IPC 或原生测试 harness。相同干净源码重新完成 locked 原生构建（130.84 秒），新可执行文件的真实 SQLite 写锁 `failure` 场景通过（37.48 秒，60 秒硬限不变）：评分／保存失败保留输入，focus／review-change 后仍可仅保存重试，评分、进度和全局额度不重复；SQLite schema 20、完整性和外键检查通过，host／worker／helper 清理为零。

命令、来源身份及日志保留于 `integration/target/spec-195/read-retry`，真实原生夹具位于 `integration/target/ticket-201/read-retry/native-failure`，根目录为 `C:\Users\inthe\IdeaProjects\lexique-category-review-195`。构建脚本旧路径缓存和夹具目录准入的前置失败均保留，未到达原生断言；重新编译构建脚本时只刷新文件时间，不修改源码或放宽准入。其他原生 UI 场景、完整本地 Rust／speech-cache 套件及发行验收未重跑，下面旧证据保留其原始 SHA。精确整合提交的 CI 见 [PR #208](https://github.com/zardonc/lexique/pull/208)。

## 分类复习前端 CI 收尾（#195／PR #208）

2026-11-21，整合 `b1c39c07fa49826c7d591ecd7efcc23437bf7b44` 后，从干净测试修复提交 `03ef643bbc4cc8e116fd3a09b7f6ad24f4a9ab18`（tree `8c4201e8c36eb006efd655e6f4fcb6cce808cf67`）验证：lint、typecheck、build 通过，评分／跳过 T06 **2 项通过**，完整浏览器 **472 项通过（261.91 秒）**。Windows x64 `10.0.26300` 使用与失败 CI 相同的 Playwright `1.64.1`、bundled Chromium `156.0.8078.4`／revision `1248`、`CI=true` 与 **2 workers**，未设置浏览器可执行文件覆盖。CI trace 显示 focus 与 review-change 在 50 ms 队列刷新防抖内合并，而测试按每个事件排入旧范围回复，导致保存 Voyage 后仍返回旧范围并触发严格校验。暂停浏览器时钟后，两项回归先重现相同错误；修复让后续队列回复按实际保存范围生成，并确定性验证两次范围读取合并为一次队列刷新。保留失败可见性、待应用选择、完成卡边界、仅保存重试、无残余 alert／重复评分断言；未修改生产校验。

原始 b1 [PR run 44977549743 attempt 1](https://github.com/zardonc/lexique/actions/runs/44977549743/attempts/1) 的 [frontend 137070714276](https://github.com/zardonc/lexique/actions/runs/44977549743/job/137070714276) 与 [backend 137070714258](https://github.com/zardonc/lexique/actions/runs/44977549743/job/137070714258)，以及 [push run 44977547321](https://github.com/zardonc/lexique/actions/runs/44977547321) 的 [frontend 137070706549](https://github.com/zardonc/lexique/actions/runs/44977547321/job/137070706549) 与 [backend 137070706296](https://github.com/zardonc/lexique/actions/runs/44977547321/job/137070706296) 均失败：前端为两项 T06，后端为 V03 时间门限。后端负责人在相同 b1 的 Windows x64 Debug 检查中，focused V03 0.77 秒通过，默认线程的完整四项 preflight 0.81 秒通过；9 个计数样本均有竞争，transaction max 18.2263 ms／100 ms 门限、writer max 40.1496 ms／250 ms 门限，执行硬限仍为 60 秒。负责人确认 `ensure_review_cards`／`review_cards` 与 spec base `e4005d868880dac12c84c412773049eea737bc67` 字节等同，backend 源码／测试／runner 与通过的 `27624ed84b9b0b3e3e4bf6568ded579fe3fb1324` 不变。[PR attempt 2 backend 137079648762](https://github.com/zardonc/lexique/actions/runs/44977549743/job/137079648762) 在未修改的 b1 成功，所有限值保留；这仅证明恢复，原始 V03 变慢原因仍未解释，workflow aggregate 因 b1 前端失败仍为 failure。

本次仅修改浏览器 fixture 与文档；生产／原生 harness／backend 层及其测试均不变，因此不重复原生与后端验收，也不重标下面的旧结果。证据保留在本 worktree `target/ticket-201/ci-closeout`：精确 SHA／tree 与命令结果、先红后绿与完整浏览器日志／报告、两次原始 CI artifacts／raw 与 plain logs、V03 本地观察及 CI 恢复 snapshot；额外 `--` 导致参数未解析的两次 8-worker 完整通过也保留，但由正确 2-worker 检查替代。路径及详细命令见[验收记录](evidence/issue-195/README.md)。修复后 Ubuntu／最终 combined-head CI 尚未运行，由后续 PR CI 记录；原始失败证据保留。

## 分类复习整合验收（#195／#201）

2026-11-21，在 Windows x64 `10.0.26300`，从干净修复提交 `ee8d3efee2ab21dc7a2fde535faf72902e0993d4`（tree `45617fdffc28d2884fc213da0078026835bfa789`）完成更新源码验收：lint、typecheck、build 通过，完整 Playwright **472 项通过**（186.30 秒），同一源码的 Windows release 可执行文件重新完成构建。Spec P2 的评分／跳过后保存失败回归新增 focus 与 review-change：成功读取保留失败信息、待应用输入和仅保存重试，阻止下一卡及重复评分／额度影响；成功保存或修改／取消选择清除失败。原生真实写锁回归验证刷新后重试不改变评分、进度和全局额度；Standards P3 的原生分类变量改为 `voyageCategory`／`ecoleCategory`。

同一更新源码与新可执行文件的 **12 个原生场景通过**：真实 SQLite、合成音频播放／评分、单分类／并集／未分类／混合 All、待应用切换、实时分类修改、重启、共享额度、跨范围全局撤销、真实写锁失败和七种完整备份／恢复；每次执行保持 60 秒硬限。单分类、并集、明确选择备份各有一次 WebView2 access violation `0xc0000005`，dump 分别定位 `RTSSHooks64.dll + 0x1490AF`、`+0x3B1D0`、`+0x1490AF`，各自新目录重试通过。全部 15 次执行保留来源 SHA／tree、新二进制身份、SQLite、生命周期及清理记录；12 个通过场景另保留结果及各自实际验收的受保护音频、备份与快照。所属 host／worker／helper 与最终进程清单均为零。未全局关闭 RTSS，也未沿用 #192 的 owner exclusion；禁用对照仍未运行。

更新证据根为 `C:\Users\inthe\IdeaProjects\lexique-category-review-195\review-fixes\target\ticket-201`，包括 `verification-run.json`、`native-runs.json`、`acceptance-summary.json`、`focused-native-failure.json`、浏览器回归和三份新 dump 分析；原生根为 `native-ee8d3ef`。此前干净提交 `a42f21e8664887aa899498dea6ae6ecb6d8ec822`（tree `9d06c344b0d3f5e986f49094f238544319d38086`）的完整 storage **242 项通过**（44.06 秒）、desktop library **147 项通过**、speech cache **11 项通过**及 472 个浏览器／12 个原生场景，保留于相邻 `evidence\ticket-201`，原生 All 备份和探索性 undo 的 RTSS 失败证据也保留。更新未修改 backend／desktop／speech 层及其测试，因此未重跑这三套测试，也不将旧结果改标为更新源码结果。命令、T01–T19 边界、元数据路径映射与重复步骤见[验收记录](evidence/issue-195/README.md)；#196–#200 的证据保留各自版本。SQLite schema 仍为 20，旧 v1–v4 缺少范围时默认 All；旧 strict v4 reader 会拒绝整份新范围备份，回滚须使用受支持的旧备份并另行保留当前数据。其他平台、干净机器安装、全机断网、正式发行验收未运行；本次修复后的最终 combined-head CI 待后续运行。

## D2 冻结批次 #150–#159

`core-159-v1` 准入冻结行 3451–3950 的 **496 新组／1,984 字段**，累计 **3,927 组／15,708 字段**。所有者批准 `ya/NOM`、`cm/NOM`、`haver/VER` 和 `da/ONO` 四项零字段注记；身份、顺序、频率与 4,087 组／3,773 词头分母保持。160 组未准入，3,924 组日常完整、163 组日常未完整；原三项专业义单独计量，全核心有 23 注记／92 缺字段。原 3,431 组／13,724 字段、来源与复核数组、冻结清单和 SQLite payload 保持。

匹配 Windows x64 程序构建于 `5fcba9932f74e298d4a798e6eb195faad5f51507`。核心为 18,268,160 字节，现有 reader／转换报告上限同步为 20,000,000 字节。FranceTerme Licence Ouverte 1.0 原始 PDF 和 `audition` 的来源／日期通知随包保留；所有 Git 保存的材料与本机字节一致。18 项核心检查、75 项批次检查、16 项 portable 测试、lint、类型检查、生产构建、原生目录夹具、文档链接、Rust 格式／locked 编译、单独预编译和 242 项后端测试通过，后端执行硬限保持 60 秒。

十批原生场景核对全部准入内容的四字段和出处、可信保存与重启重开；从关闭的 `core-149-v1` 基线升级保持原引用、摘要、笔记、例句、FSRS 和音频关系。十一个场景均保留 60 秒硬限，SQLite 完整性通过，外部 WebView 请求与所属剩余进程均为零。实际程序／资源身份、各批结果、升级与保持记录见[综合证据](evidence/issues-150-159/README.md)及[验证记录](evidence/issues-150-159/verification-final.json)。升级与回退使用匹配程序／核心，保留学习数据目录与备份。[PR #219](https://github.com/zardonc/lexique/pull/219) 交付此批，#78 保持开放；学习者验收、整机离线、其他平台原生、完整 D2／CEFR 与正式发行仍未验证。

复核修正补充（提交 `66b12b514ed21cd1da4393b8c6465c57c7819e53`，基于 `3e3aa4c71c8277522919f2ac395ad1b04c867158`）：已清除第 153 批 49 条非 `vôtres` 组 IPA `modification` 误带说明（保留 3613 行与 `docs/evidence/issue-153/authored/*`），将 `LICENSE-FranceTerme.pdf`／Licence Ouverte 1.0 纳入 Rust `CORE_MATERIALS`、`core_pilot.py`、`package_portable.py` 与 README 校验，补记 Decision 15 各项体积（原始输入 180,797,580 字节、只读 SQLite 18,268,160 字节／SHA-256 `1240f403db18f130943000d37782857ca6695a92f60c0776466789a3ddbed2fc`、随包材料 180,896,776 字节、不含 `report.json` 安装贡献 199,164,936 字节、解压后 `dictionary/core-pilot-79/` 199,768,852 字节、解压后 portable 总安装体积 269,347,109 字节、ZIP 49,926,877 字节／SHA-256 `ed30cd6feac68c9085c479edc7d236a32659a6d67cf3afbdecfbb884a7295e6b`），并更新根 README 与 7 篇过时批次 README 及测试／脚本结构。修正后在 Windows x64（Visual Studio 2026 v18.0）重新验证：`core_pilot.py prepare`、18 项核心测试、76 项批次测试、3 项共享辅助测试、16 项 portable 测试、2 项原生目录夹具测试、lint、类型检查、前端构建、`cargo fmt`、`cargo check --locked --workspace`、单独预编译、242 项后端测试（23.65 秒，保持 60 秒硬限）、2 项 `dictionary_links` 单元测试、桌面端构建（`Lexique.exe` SHA-256 `3ffc6cc987cdd752f0d74ee1e018495ab1477501918366b8ad067c3f3f999d54`）、portable 打包、十批原生场景（`target/issue-150..159/core159-verified`）与 `core-149-v1` 升级场景（`target/issue-159/upgrade-from-core149-verified`）、文档链接检查及保持性比对全部通过，外部 WebView 请求与所属剩余进程均为零。

## D2 冻结批次 #140–#149

`core-149-v1` 准入冻结行 2951–3450 的 **499 新组／1,996 字段**，累计 **3,431 组／13,724 字段**。所有者批准精确行 3128 `pars/NOM` 的阳性高尔夫复数专业义（IPA `/paʁ/`），以及精确行 3098 `damoiseau/NOM` 的零字段注记。分母仍为 4,087 组／3,773 词头；656 组未准入，3,428 组日常完整、659 组日常未完整，三项专业义单独计量。全核心保留 19 注记／76 缺字段。原 2,932 组／11,728 字段、来源数组、SQLite payload、15 拼写关系、11 别名和冻结身份／顺序／频率均保持。

Windows x64 的匹配程序构建于 `906acc0a477e5d035bc2227e54245b7ae4255416`；15,966,208 字节核心符合原 16,000,000 字节限制。18 项核心检查、88 项批次检查及单独执行的 #142／#146 准入检查（11／10 项）、16 项 portable 测试、lint、类型检查、生产构建、原生目录夹具、Rust 格式检查、单独预编译及 242 项后端测试通过，后端运行硬限保持 60 秒。Git 保存的 LF 输入与本机转换生成相同 SQLite。

十批原生场景核对全部已准入组的四字段和出处，可信保存并重启重开。从关闭的 `core-139-v1` 基线升级通过，原引用、冻结摘要、笔记、例句、FSRS 与当前／受保护音频关系保持；升级夹具明确选择英语并保留原主题。升级夹具源码为 `25489e6c59ffd8b1bcbe4d6ec2dc9105eee59e6e`，应用运行时与资源和构建提交相同。十一个成功场景均保留 60 秒硬限，SQLite 完整性通过、外部 WebView 请求为零、所属剩余进程为零。

命令、结果、程序／资源身份及独立质量／所选表达权利复核见[综合证据](evidence/issues-140-149/README.md)与各批 `final-integration.json`。升级与回退须使用匹配程序／核心，保留学习数据目录与备份。[PR #211](https://github.com/zardonc/lexique/pull/211) 已于 2026-11-23 合并为 `03a27e42c261afda7ffd4a927a4d2810f8221e8a`，最终 head 为 `7d6eebba93fa9302685e67b13294e635e6a5119d`；其保留的检查快照包含一项 Windows ARM 原生失败，既有证据按所测提交保留。#78 保持开放。学习者验收、整机离线、其他平台原生、完整 D2／CEFR 和正式发行仍未验证。

## D2 冻结批次 #130–#139

`core-139-v1` 准入冻结行 2451–2950 的 **497 新组／1,988 字段**，累计 **2,932 组／11,728 字段**。三项批准注记为 `oublie/NOM`、`r/ADV`、`man/NOM`；词形、词性、顺序、频率与 4,087 组／3,773 词头分母保持，每项零准入／四缺失字段。全核心有 18 注记／72 缺字段；1,155 组未准入，2,930 组日常完整、1,157 组日常未完整。原两项专业义和全部 2,435 组原始记录、9,740 字段、来源／审定记录、SQLite payload、15 拼写关系及 11 别名均保持。

Windows 11 x64 验证使用构建 `d34efc046d3fd6e4d9e980253228830f42c6aea8` 与匹配的 13,656,064 字节核心。206 项核心／批次检查、16 项 portable 测试、lint、类型检查、生产构建、rustfmt、锁定 workspace 编译及单独预编译后的 218 项后端测试通过。十批原生场景核对所有已准入组的四字段和出处，可信保存后重启重开；从关闭的 `core-129-v2` 基线升级，原逻辑引用、冻结摘要、独立笔记、例句、FSRS、学习／音频关系与基线文件保持。十一个原生场景均保留硬性 60 秒上限、零外部 WebView 请求与零剩余所属进程。

命令、结果、程序／资源身份、原始提案和独立复核材料见[综合证据](evidence/issues-130-139/README.md)与各批最终准入记录。程序验证内嵌的资源身份，升级或回退须同时使用匹配的程序与核心，并保留学习数据目录及备份。整机离线、其他平台原生、学习者验收、完整 D2／CEFR 和正式发行仍未验证；[PR #209](https://github.com/zardonc/lexique/pull/209) 仅实现 #130–#139，#78 保持开放。

## 单条 Markdown 笔记交换（#188）

2026-11-20，按[交换设计](note-interchange-design.md)实现固定模板的单文件导入与单条已保存快照导出，并在入口提供[示例模板](examples/lexique-note-v1.md)。Windows x64 的真实文件／SQLite 检查覆盖逐字符空白、LF／CR／CRLF、长反引号、省略与清空、单侧例句、非法模板、保留元数据与来源、失效预览、写入失败和共享词典补充／明确继续。单独预编译后，原有 60 秒硬限 runner 执行 `node scripts/test-rust.mjs --desktop-lib note_ --test-threads=1`，39 项通过（含 9 项 Markdown，3.66 秒）；另行预编译的 `pnpm test:rust` 通过，保留 `RUST_TEST_NOCAPTURE=1` 与 V03 的 100／250 ms 限值。此前桌面分区尝试在 Cargo 重编译时触及 60 秒硬限，尚未开始测试；原日志保留。

相关导入／批次／词典／导出 Playwright 24 项通过（26.4 秒）；lint、类型检查、build、rustfmt、locked workspace 编译及 all-target Clippy 通过。完整日志与真实文件／数据库在本机 `target/issue-188/`，其中 `backend-tests.log`、`desktop-focused-final.log` 和 `browser-final.log` 记录最终执行。浏览器检查不证明原生文件对话框；T39 的 Windows 原生单文件导出→导入→重启验证明确合并至 #189，ZIP 组合验证也由该切片完成。

## D2 冻结批次 #120–#129

`core-129-v2` 准入冻结行 1951–2450 的 500 新组／2,000 字段，累计 **2,435 组／9,740 字段**。`épée/NOM` 的三个释义采用独立审定的普通剑义，不限定刀刃横截面或佩带装备；固定来源、IPA、署名及 CC BY-SA 4.0 改编义务保持。固定分母为 4,087 组／3,773 词头；1,652 组未准入，2,433 组日常完整、1,654 组日常未完整。其余 2,434 组原始记录及 SQLite payload、2,467 项来源、15 拼写关系／11 别名均保持，包括本批之前的 1,935 组；15 零字段注记／60 缺字段保持。

Windows 11 x64 的 v2 验证使用匹配重建的原生程序：17 项核心、44 项批次、16 项 portable 测试、类型／生产构建与锁定原生重建通过，实际 ZIP 的 183 个文件已核对。#120 的 50 组／200 字段准确查找，46 个词头可信保存并重启重开；旧资源升级保留原摘要、独立笔记、例句、FSRS 和受保护音频。两次原生场景均保持硬性 60 秒执行上限、零外部 WebView 请求和零剩余所属进程。只读资源为 11,350,016 字节；程序内嵌的资源哈希要求配套交付匹配的程序与核心。

十批最终准入记录的缺字段／待准入字段均为零；原提案与独立复核证据保留。源码基点／工作区差异、程序及资源摘要、命令和当前验收范围见[批次验证](evidence/issues-120-129/README.md#verification)。其余九个未改字段的批次保留 `core-129-v1` 的原生基线证据，没有在 v2 上重跑；既有完整后端、浏览器预检和其他基线结果归属于原构建。

整机离线、其他平台原生、学习者验收与正式发行尚未验证；完整 D2／CEFR 仍未完成。[PR #193](https://github.com/zardonc/lexique/pull/193) 实现 #120–#129，#78／#9 保持开放。

## D2 冻结批次 #110–#119

2026-11-20，`core-119-v1` 准入冻结行 1451–1950 的 500 组／2,000 字段，其中新增 499 组／1,996 字段，复用原 `côte/NOM` 第 1911 行及四字段。累计 1,935 组／7,740 字段；1,933 组日常完整，固定分母 4,087 组／3,773 词头，2,152 组未准入、2,154 组日常未完整。原 1,436 组原始记录及 SQLite payload、15 拼写关系／11 别名、15 零字段注记／60 缺字段保持。

Windows 11 x64 的生产构建为 `00ea06228926e1b9a4e8644a267bce46316f1a39`。lint／类型／build、16 项 portable、210 项后端、1 项浏览器预检及 13 项核心浏览器检查通过。已核对 183 文件的 portable 实际运行十个批次及旧资源升级；每个冻结组／字段查找匹配，所有词头保存重开，学习内容、FSRS、受保护 Opus 和原关闭基线文件保持。各原生场景保留硬性 60 秒执行上限、外部 WebView 请求为零、所属进程与 helper 清理为零。完整 SHA、资源大小／摘要、命令、检查覆盖范围和日志见[批次验证](evidence/issues-110-119/README.md#verification)。

最终准入记录的缺字段／待准入计数为零，新增 499 组／1,996 字段及复用组保持一致；原提案、独立复核身份与历史计数保留于原始快照。干净提交 `c0c09ff3137ab3064706e71d0819bfa93d556836` 的 90 项转换／批次测试、`pnpm test:docs` 和 `git diff --check` 通过，使用 uv Python 3.14.10、pnpm 11.25.0、PowerShell 7，证据所属目录为 `C:/Users/inthe/IdeaProjects/lexique-spec-110-119/target/final-review-fixes`。此次仅涉及准入元数据、批次断言及验证文档，原生／运行时／规范资源输入与 `00ea062` 相同，十一项原生证据仍归属于该构建。

整机离线、其他平台原生、学习者验收及正式发行尚未验证；D2 全目标仍未完成，CEFR 不在本批范围。[PR #191](https://github.com/zardonc/lexique/pull/191)合并关闭 #110–#119；#78／#9 保持开放。
## PR #174–#176 合并与 CI 恢复

2026-11-18，[PR #174](https://github.com/zardonc/lexique/pull/174)、[PR #175](https://github.com/zardonc/lexique/pull/175) 和 [PR #176](https://github.com/zardonc/lexique/pull/176) 的固定 head 各 22 项检查通过后合并，最终合并提交为 `42c720556fd1195cca39ba704761877d1c0df48a`，该提交的 [main CI](https://github.com/zardonc/lexique/actions/runs/44377907700) 11 项检查全部通过。队列 E2E 竞态修复在延迟请求对照中由 4／4 失败变为 4／4 通过，Windows x64／Edge 完整 391 项通过。Intel macOS 对照确认 COMMIT 锁竞争及其他等待，原始 V03 超时的具体原因仍未完全定位；事务／竞争写入预算保持 100／250 ms，后端执行硬限保持 60 秒。固定提交、原始失败、对照结果、ARM64 runner 恢复及合并后的 main CI 链接见 [CI 恢复记录](evidence/ci-174-176/README.md)。

## 语法笔记与共享分类

2026-11-19–20 UTC，按 [Q1–Q29 确认设计](grammar-notes-classification-design.md)实现独立语法笔记、共享多分类、文字问答卡和混合复习。审查基线为 `42c720556fd1195cca39ba704761877d1c0df48a`；原实现为 `77c98f6`，保存重试修正为 `a78b41e`，主线整合为 `2cba1bf`，批次历史修复为 `2c90170`，最终生产代码为 `e27ba23d73313ebb2d34df83146c7168a3737710`，WASM 版本验收为 `c6c85f4524247ad9403724cf7fc0892d5205b44d`。[PR #182](https://github.com/zardonc/lexique/pull/182)整合本功能与修复，下表分别记录各提交在 Windows x64 上的实际检查。

| 提交 | 检查 | 结果 | 证据 |
| --- | --- | --- | --- |
| `a78b41e` | 保存重试修正的 lint、类型检查、build 与语法 Playwright | 通过；语法 8 项通过 | [lint](../target/grammar-classification/review-20261119-user-fixes/user-fix-lint.log)、[类型](../target/grammar-classification/review-20261119-user-fixes/user-fix-typecheck.log)、[build](../target/grammar-classification/review-20261119-user-fixes/user-fix-build.log)、[语法](../target/grammar-classification/review-20261119-user-fixes/user-fix-grammar-e2e.log) |
| `2cba1bf` | 整合后的 lint、类型检查、build、浏览器预检与完整 Playwright | 通过；全量 409 项通过（298.5 秒） | [lint](../target/grammar-classification/review-20261119-user-fixes/integration-2cba1bf/lint.log)、[类型](../target/grammar-classification/review-20261119-user-fixes/integration-2cba1bf/typecheck.log)、[build](../target/grammar-classification/review-20261119-user-fixes/integration-2cba1bf/build.log)、[预检](../target/grammar-classification/review-20261119-user-fixes/integration-2cba1bf/browser-preflight.log)、[全量](../target/grammar-classification/review-20261119-user-fixes/integration-2cba1bf/e2e.log) |
| `2cba1bf` → `2c90170` | 删除语法记录与生词批次重放／分块恢复回归 | 修复前 2 项按预期失败，修复后 2 项通过；包含备份恢复后重放 | [红测](../target/grammar-classification/review-20261119-user-fixes/integration-2cba1bf/batch-history-red-results.json)、[绿测](../target/grammar-classification/review-20261119-user-fixes/final-review-fixes/batch-history-green-results.json) |
| `2cba1bf` | 原生备份比较的 schema 断言 | 实际 SQLite 复现 `19 != 18`；改为 19 后通过 | [失败](../target/grammar-classification/review-20261119-user-fixes/backup-schema-red.log)、[通过](../target/grammar-classification/review-20261119-user-fixes/backup-schema-green.log) |
| `e27ba23` | Rust 格式、预编译、后端执行与锁定编译 | 通过；210 项后端测试通过 | [格式](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/rust-fmt.log)、[预编译](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/rust-test-build.log)、[执行](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/rust-tests.log)、[编译](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/rust-check.log) |
| `1c7bd66` → `e27ba23` | `cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary --all-targets -- -D warnings` | 三处生产代码及三处测试诊断复现，全部修复后通过 | [原始诊断](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/clippy-red.log)、[后续测试诊断](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/clippy-after-first-three.log)、[通过](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/clippy-green.log) |
| `e27ba23` | `pnpm desktop:build --no-bundle`，含生产前端构建 | 通过；原生程序保存固定副本并核对哈希 | [构建](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/desktop-build.log)、[程序元数据](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/native-build-metadata.json) |
| `e27ba23` | 原生桌面库与缓存检查 | 预编译通过；库 97 项通过、2 项忽略；缓存 11 项通过、1 项忽略 | [预编译](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/desktop-tests-build.log)、[库](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/desktop-lib-tests.log)、[缓存](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/speech-cache-tests.log) |
| `e27ba23` | Windows x64 实际 SQLite／退出／重启／整份备份恢复 | 笔记与备份场景均通过；自有进程均已清理 | [原生场景](../apps/desktop/e2e/native-grammar-classification-check.mjs)、[笔记结果](../target/grammar-classification/native-notes-review-e27ba23/results.json)、[备份结果](../target/grammar-classification/native-backup-review-e27ba23/results.json) |
| `e27ba23` | 双轴审查及两次修复补审 | Standards 的 2 项 P2 与重复验证异味均修复；Standards／Spec 各 0 项未处理 | [最终审查](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/review-final.md)、[前次审查](../target/grammar-classification/review-20261119-user-fixes/final-review-fixes/review-final.md) |
| `c6c85f4` | `pnpm wasm:build`、`node scripts/check-wasm.mjs`、`pnpm scheduling:build`、`pnpm test:scheduling` | 通过；实际 WASM 导出 schema 19，74 组固定与 4,096 组校准向量的日期／阶段完全一致，浮点最大绝对／相对误差均为 0 | [版本失败](../target/grammar-classification/review-20261119-user-fixes/ci-wasm-schema-repair/check-wasm-before.log)、[版本通过](../target/grammar-classification/review-20261119-user-fixes/ci-wasm-schema-repair/check-wasm-after.log)、[排程](../target/grammar-classification/review-20261119-user-fixes/ci-wasm-schema-repair/scheduling-conformance.json)、[元数据](../target/grammar-classification/review-20261119-user-fixes/ci-wasm-schema-repair/validation.json) |

Rust 预编译与执行分开；后端、桌面库各组、缓存及每个原生场景均保留执行阶段硬性 60 秒上限。桌面库与缓存以 `cargo test --locked --release -p lexique-desktop --lib --test speech_cache --no-run` 预编译，库分八组运行。三个忽略项为既有专用子进程夹具。最终命令、完整提交、平台、程序哈希及日志归属见[审查验收元数据](../target/grammar-classification/review-20261119-user-fixes/ci-clippy-repair/validation.json)。`2c90170` 的前次验收保留于[历史元数据](../target/grammar-classification/review-20261119-user-fixes/final-review-fixes/validation.json)。原实现 `77c98f6` 的 208 项后端、404 项浏览器、48 项最终相关 UI，以及 74 组固定／4,096 组校准排程对照，保留于[原验收元数据](../target/grammar-classification/validation-final.json)。

保留验收失败：整合首轮 V03 的 size 100／repeat 1 超过事务与竞争写入阈值，随后同代码的[独立 V03](../target/grammar-classification/review-20261119-user-fixes/integration-2cba1bf/v03-focused.json)及最终代码全套后端通过；`e27ba23` 的九个 V03 样本均实际争用，最大事务 15.0798 ms、竞争写入 37.7745 ms。`2c90170` 的首次[原生备份](../target/grammar-classification/review-20261119-user-fixes/final-review-fixes/native-backup.log)在文件选择阶段发生 WebView2 `ProcessFailed`（-1073741819），同一程序与固定资源在新目录[隔离复测通过](../target/grammar-classification/review-20261119-user-fixes/final-review-fixes/native-backup-r2.log)；两次波动原因仍未确定。首次发布提交 `1c7bd66` 的[后端 CI](../target/grammar-classification/review-20261119-user-fixes/final-review-fixes/ci-backend-135992307609.log)在严格 Clippy 阶段失败，诊断与完整复测已按上表保留。

本次仅使用自有测试目录及夹具，不触及真实学习库；主工作区和单词资源开发工作区保持。schema 19 与学习快照 v3 保存语法、分类、归属、问答、进度、评分、队列、暂停、两类排序、删除后保留额度、失效保存操作编号和撤销状态；旧 v1／v2 备份的新集合为空，整份恢复保留当前库的删除重试保护。应用回退要求升级前 v1／v2 备份及旧版独立数据目录，旧应用不能读取 schema 19／快照 v3，当前新库及其备份继续保留。

其他平台实机、安装包、干净机器首装、正式发行、浏览器持久学习、分类层级、按分类复习、同步及通用导入导出不在本次验收范围。

## D2 核心内容第三批五十组（#83）

2026-11-18 UTC，[#83](https://github.com/zardonc/lexique/issues/83) 的冻结行 0101–0150 全部完成，接受 50 组／200 字段，无复用组：49 组现代日常义，加上项目所有者批准的行 128 `par/NOM` 高尔夫专业义例外。该名词仅表示完成单个球洞的标准击球次数，保留原词头、词性、冻结行和分母。全部 200 字段、50 项用法及 37 份固定来源捕获通过独立质量与来源权利审核，实际署名、选定片段、修改说明和再分发材料随包保留。

资源版本 `core-83-v1`，共 154 组／616 字段；固定分母为 4,087 组／3,773 词头，154 组已接受、3,933 组未接受。日常义覆盖单列为 152 组齐备、3,935 组未齐备，两个专业义例外为 `ça/NOM` 和 `par/NOM`。行 87 `quoi/ADJ` 保留原未齐备记录和零已准入字段，#82 的注释例外不增加内容。原 104 组、416 字段及出处、80 个来源记录、审核顺序、拼写关系和六个查询别名保持；全部 104 个原 SQLite 义项载荷逐字节相同。

Windows x64 新构建便携包原生检查通过：全部已审定组可查，`bon` 的形容词／副词／名词／感叹词经可信保存路径收藏并正常重启恢复字段与出处；`bon`、`petit` 和 `par` 的构式／领域限制可读。冻结 `ONO` 已由核心与前端验证器接受，英语、法语、中文标签通过，预览显示当前 154 组。独立升级以关闭的 #82 测试资料库副本为基线，保留 65 条原收藏的引用／摘要、笔记、例句、卡片／FSRS、已提交保存重放及两项有效 Opus 音频版本关系；缓存字节可读，新 `bon` 使用新版核心，最终 66 条记录。原资料库保持不变，两次原生运行均无外部 WebView 请求，自有进程已清理，原有 60 秒硬限保持。

完整浏览器 391 项、后端 194 项、转换 11 项、工具检查、lint、typecheck、前端／原生构建、Rust 格式／编译及文档链接／diff 检查通过；后端先独立预编译。完整浏览器通过结果来自构建及原生进程已停止的运行，超时限制未改。只读 SQLite 为 741,376 字节，新构建可执行文件为 29,781,504 字节；portable ZIP 为 35,348,257 字节，解压目录为 183 个文件／71,545,085 字节，逐文件包验证通过。包内限制说明及输入校验和与当前选编一致，SQLite 和可执行文件保持原生验证时的相同身份。准入内容、产物身份、命令、浏览器额外执行记录及原生证据见 [#83 证据](evidence/issue-83/README.md)。学习者验收、CEFR、完整 D2 发行、整机断网和其他平台实机产品流程保持未验证。

## D2 核心内容第二批五十组（#82）

2026-11-17 UTC，[#82](https://github.com/zardonc/lexique/issues/82) 的冻结行 0051–0100 保留全部 50 个目标，接受 49 组／196 字段：47 组新增，两组 `bien` 复用原内容。行 87 `quoi/ADJ` 为零已准入字段，无已准入的形容词义。47 个新组、188 字段、47 项用法和三项拼写关系均通过独立质量及选定来源权利审核，原始 Académie 署名、固定版本／片段与完整再分发材料保留。资源版本 `core-82-v1`，共 104 组／416 字段；原 57 组、228 字段及来源和 45 个来源记录完全保持。固定分母仍为 4,087 组／3,773 词头，104 组已接受、3,983 组未接受；日常义覆盖单列为 103 组齐备、3,984 组未齐备，保留 #81 的唯一专业义例外。

Windows x64 portable 原生检查通过：全部已审定内容可查、经可信路径收藏及正常重启恢复；`pour` 的名词／介词字段与逐字段来源保持，`mon/ADJ:pos` 的英语、法语、中文标签与字段可读。独立升级检查以关闭的 `core-81-v1` 测试资料库为启动前基线，保留覆盖全部 57 个原有组的 32 条收藏、引用／摘要、笔记、例句、进度、保存操作及两项缓存音频关系，原资料库未改动；原创建请求可重放，缓存音频可读，新 `pour` 使用新版核心保存。两次原生运行均无外部 WebView 请求，全部自有进程已清理，执行仍受原有 60 秒硬限约束。

完整浏览器 391 项、后端 194 项、转换 10 项、工具检查、lint、typecheck、前端／原生构建与 Rust 格式检查通过；后端测试先独立预编译。只读 SQLite 为 512,000 字节，portable ZIP 为 35,285,129 字节，183 个文件验证通过。准入内容、产物身份、命令及留存日志见 [#82 证据](evidence/issue-82/README.md)。

[PR #171](https://github.com/zardonc/lexique/pull/171) 已合并为 `7864cde9b32a2ad8d3e296a847b0539206e9162a`。同一 head `a5a33c766dde409dc18ee33d4d6462eb345a7840` 的 [PR CI](https://github.com/zardonc/lexique/actions/runs/44195770556) 与 [push CI](https://github.com/zardonc/lexique/actions/runs/44195759779) 各 11 项通过，两次 Windows ARM64 存储争用检查均通过；[main CI](https://github.com/zardonc/lexique/actions/runs/44199943502) 在合并 SHA 上 11 项通过，包含四目标原生编译及自动化测试。V03 事务／竞争写入预算保持 100／250 ms，后端执行硬限保持 60 秒。

2026-11-18 UTC，项目所有者批准第 87 行的[注释例外](evidence/issue-82/quoi-adj-research.md#approved-scope-amendment)：保留原词头、词性、冻结行和 4,087 组分母，零已准入字段，单列一项例外。#82 按 49 组内容加一项例外完成，内容齐备率仍为 49/50；该行仍计入未接受及日常义未齐备统计。学习者验收、CEFR、完整 D2 发行、整机断网和其他平台实机产品流程保持未验证。

## D2 核心内容首批五十组（#81）

2026-11-16（America/Vancouver），[#81](https://github.com/zardonc/lexique/issues/81) 的 50 个冻结组按批准范围完成词义审核：49 个现代日常组与固定行 34 `ça/NOM` 的唯一专业义例外。该名词保留精神分析“本我”、阳性、仅单数及不可数限制；日常指示代词独立保留。原批次 200 字段的独立质量、来源权利与 Windows x64 原生查词、可信收藏及正常重启恢复证据继续适用。五组复用试点，开发资源共 57 组、228 项已审定字段：57／4,087 组已接受、4,030 组未接受；日常义覆盖单独保持 56 组齐备、4,031 组未齐备。版本 `core-81-v1`，固定成员、字段与来源保留。`le` 的冠词／代词内容和逐字段来源与审定输入一致，原笔记、例句、卡片及 FSRS 状态保持。原生运行无外部 WebView 请求，全部自有进程已清理。#81 保持开放，待本变更合并后收尾。

原批次的完整浏览器 391 项、后端 194 项、转换 5 项、工具检查、lint、typecheck、前端／原生构建、Rust 格式／编译和文档链接检查通过。准入字段、实际许可／通知、产物与命令见 [#81 证据](evidence/issue-81/README.md)；专业义与权利依据见 [ça/NOM 调查](d2-ca-nom-research.md)。学习者验收、CEFR、完整 D2 发行、整机断网和其他平台门槛保持开放。

专业义例外检查使用 Windows x64／Python 3.14.10：8 项转换测试、仓库及独立目录重建、文档链接与 `git diff --check` 通过；缺失、未批准、无说明或绑定错误的例外不能产出资源。全部 17 份准备文件可逐字节重现，286,720 字节的 SQLite 与保留的变更前产物逐字节相同。原生与浏览器套件未重新执行，其证据仍归属原批次。当前命令、源码基点与留存日志见 [#81 专业义例外检查](evidence/issue-81/README.md#approved-specialist-exception)。

2026-11-17 UTC，[PR #168](https://github.com/zardonc/lexique/pull/168) 已合并：最终分支提交 `bbd7568326ce3f3782f7c6ab58ebe303522d900c`，合并提交 `7de4b213298c219bf812562faea79c6621631025`。PR 的 22 项检查全部通过；该合并提交的 [main CI](https://github.com/zardonc/lexique/actions/runs/44021843125) 11／11 job 通过。

## D2 数据保持与长内容／备份验证（#80）

2026-11-16 UTC，[#80](https://github.com/zardonc/lexique/issues/80) 的十四项 Windows x64 原生检查通过：缺失、损坏、正确绑定的更高资源格式、来源升级、201 项／4 MiB 上限、完整长内容、v2 导出／恢复、真实既有 v1 恢复，以及三类无效备份。独立 SQLite 前后读取保持记录 ID、引用、原摘要数组／索引、例句及逐句出处、笔记、提交操作、卡片、FSRS／历史与选定／受保护音频；资源缺失后的提交重放及笔记编辑通过。重复保存保持原记录，其他来源可通过标签继续查询，新版来源与冻结内容明确区分。

法语定义、英语／中文译义、使用限制及出处跨度各 20,000 个 Unicode 标量完整显示于原生结果、资源缺失详情及双卡背面；浏览器还检查迟到响应、导航与未保存笔记保持。最大成功长响应为 171,039 字节，沿用 200 项／4,194,304 字节响应及 16,000,000 字节资源预算；超限明确失败。v2 备份为 235,810 字节，完整内容、来源、目录身份、进度／历史、操作及当前／先前音频恢复后保持；确认取消与无效备份失败保留当前内容和原文件。

完整浏览器 390 项、后端 194 项、桌面库八分区 96 项及缓存 11 项通过，既有子进程忽略入口保留；lint、typecheck、前端构建、Rust 格式／编译及独立预编译通过。每次后端／原生执行的 60 秒硬限保持，原生最长 29.89 秒，全部自有宿主／worker／helper 与外部 WebView 请求均为零。源码／二进制身份、完整矩阵、测量与日志见 [#80 证据](evidence/issue-80/README.md)。本次为 Windows x64 保持验证；12／4,087 组覆盖、完整资源准入、整机断网、其他平台与 M5 门槛保持原边界，CI 状态见 [PR #166](https://github.com/zardonc/lexique/pull/166)。数量／字节预算夹具以两次事务写入 240 行；后端 194 项检查在本机 32.52 秒内通过。

## D2 十二组核心词典试点（#79）

2026-11-16 UTC，[#79](https://github.com/zardonc/lexique/issues/79) 的 Windows x64 原生开发包通过十二组／48 字段查询、显式来源保存、三种界面语言、笔记／例句关联、评分与正常重启、两种复习卡背面及真实语音缓存检查。新安装核心词典优先；升级保持旧顺序与两个 FreeDict 身份，15 个实际 MDX 导入及 18 项目录容量通过。缺失、损坏和更高格式资源明确失败，已保存摘要、提交重试及笔记编辑保持可用。

原生 ZIP v1／逻辑快照 v2 导出、预览、整份恢复与重启保留全部四字段／出处；真实既有 v1 包的单译义、例句、操作、卡片、评分与缓存音频可读，恢复后编辑和新核心保存通过。三类更高版本、版本不一致及缺失核心字段的无效备份均拒绝且保留当前学习内容。独立资源审查与实际两种打包交付通过；完整浏览器 387／387、相关 Rust／构建检查通过。核心 SQLite 为 77,824 字节，默认／语音便携 ZIP 分别为 35,133,135／196,231,723 字节。新版本夹具保持旧摘要／进度／音频与提交重试；201 项真实结果上限拒绝新保存且保持既有内容可读。全部 15 项成功运行保持 60 秒硬限，结束时自有宿主／worker／helper 均为零。

共享网络边界在原生启动与恢复重启后保持相同的本地主机准入及外部请求记录。最终 runner `e4d9e73a0ade0cde7d8be744b7900107797315b2` 的新隔离 v2 预览／恢复检查通过，全部四字段及出处保持，60 秒硬限不变，外部请求和剩余自有进程均为零。

桌面库提交 `3e5337b0c30fd959948d4e72ab940bf2a1d8e658` 经独立 locked 预编译后，`pnpm test:desktop:lib` 的八个原有分区全部通过，共 96 项测试；两项既有忽略入口由父测试作为子进程实际调用。备份操作／MDX 恢复聚焦检查分别通过 10／1 项。夹具使用实际导出快照版本、稳定 MDX 身份及包含核心词典的完整顺序；生产校验、真实 v1 兼容测试和每次 60 秒硬限保持。完整命令与日志保留在 #79 本机证据的 `automated/ci-fixtures/`。

准确源码／可执行文件身份、资源许可、原生矩阵、查询大小／延迟及完整本机日志见 [#79 证据](evidence/issue-79/README.md)。覆盖为 12／4,087 组，4,075 组仍不完整；[父票 #78](https://github.com/zardonc/lexique/issues/78)、CEFR、学习者验收、整机断网、其他平台及 M5 发行门槛保持开放。一项文件选择器运行记录 WebView2 renderer 访问违例，新的隔离导出运行通过；原始错误与清理日志保留。

## 整份备份／恢复合并验证（PR #76）

2026-11-15 UTC，[PR #76](https://github.com/zardonc/lexique/pull/76) 已合并，#68–#75 已关闭。最终 head 的 PR／push CI 共 22 项检查通过；合并提交的 main CI 全部 11 个 job 通过。准确提交身份、运行链接、Unicode 等价词头导入回归和延迟中断子进程回归见 [#68／#75 合并验证](evidence/issue-68/README.md#合并与最终提交验证)。Rust runner 的硬性 60 秒执行上限保持。

## Windows 整份备份／恢复原生验收（#68／#75）

2026-11-15 UTC，21 个原生隔离夹具通过：实际保存／打开选择器、完整 A／B 读回与保留 B 再覆盖已恢复的 populated A、正常关闭／重开与缓存听力卡播放、MDX 的精确／缺失／不同／未知内容关联、14 类无效包拒绝、原缺失／损坏音频、导出采集失败与取消、损坏／更高 schema／迁移失败的原始文件恢复以及恢复页面关闭。恢复后新评分、保存的结果和最近撤销身份经正常重开保持；原始文件与待确认字符串的完整保留和清理确认经独立读回核实。

启动状态与关闭协调离开 GUI 线程执行，恢复清理使用已有关闭保留权串行初始化；就绪页面的未保存编辑保护保持。全部原生夹具保持硬性 60 秒计时至清理结束，最终自有 host／worker／helper 均为零。该原生验收构建的 lint、typecheck、build、Rust 格式与 locked workspace 编译通过；独立预编译后 185 项后端、92 项桌面库及 11 项缓存测试通过，49 项恢复／启动／进度浏览器检查通过。当时的桌面库八分区各自显式单线程并保持 60 秒硬限，94 个条目各选一次，包含两个由中断父测试显式启动的忽略入口。

同日，当前构建的 MDX 迁移与已有损坏恢复日志的原生恢复夹具通过。预览按实际验证的目标文件内容报告可用词典，不修改目标库；损坏源恢复跳过原学习库。原始文件保留包含既有 `.lexique-restore.json` 的完整字节，正常恢复的未完成回滚也可重新确认已验证备份；之前的保留数据库、音频、逻辑备份、决策与 staging 均保持。日志复制失败阻止发布新恢复决策。实际 Windows 进程环境检查确认，即使预期临时目录不可创建，portable 的 `TEMP`／`TMP` 仍指向 `Lexique-data/temp`。

同日，原始恢复成功回退后继续保留活动恢复决定，受支持的可读数据库也保持恢复门禁，成功的新恢复提交和清理后才恢复就绪。真实 SQLite 专项回归覆盖不可读／未完成记录、准备与切换失败、两次后续普通启动、原字节／待确认字符串保持及成功重试。独立 release 预编译后，当前 Windows 八分区 95 个条目恰好各选一次：93 通过、两个中断子进程入口按用途忽略；原有 94 项全部保留，仅新增门禁回归。Rust 格式、locked workspace 编译及文档／差异检查通过，每次桌面执行仍保持 60,000 ms 硬限。完整名单、实际命令和来源见下述 #68 记录的 `target/rollback-gate68/` 证据。

源包／构建来源、原生矩阵、评分同时间排序／撤销／额度、新评分重开、保存／评分／音频替换身份冲突及真实文件／中断证明的精确位置见 [#68／#75 验收记录](evidence/issue-68/README.md)。证据的集成归档位置为 `target/issue-68-archive/native-75/`，完整源路径和封存路径保留在清单中。Windows x64 本机验收不扩展 ARM／macOS GUI、物理跨 OS 迁移、整机断网、正式发行／首装／签名与资源准入边界。

## 损坏学习数据的独立恢复（#74）

2026-11-14，SQLite 损坏、当前更高 schema、完整性／迁移失败以及不可用的数据／临时目录进入 `recovery_required`，保留真实错误与预期数据路径。独立恢复入口不依赖正常数据库、运行状态、词典缓存或后台 worker；学习与旧待确认重试保持关闭，已验证备份可预览、确认恢复，并保留键盘与关闭／退出入口。

正式恢复在切换前将原数据库、存在的 WAL／SHM／rollback journal、音频、应用托管 MDX 与可读的已知 WebView 待确认字符串完整保存为原始文件保留副本。副本显示实际类型、目录与大小，保留损坏或格式错误的原值，不进入逻辑备份导入或清理。读取、复制、同步或目录写入失败停止替换并显示保留位置；恢复复用 #73 的持久阶段、回退与清理确认。目标设备设置独立配置，资源缺口继续按实际能力显示。

最终 lint、typecheck、build、Rust 格式及 locked workspace 编译通过。独立预编译后，185 项后端、88 项桌面库及 11 项语音缓存测试通过；桌面库两个中断子进程入口及缓存一项既有崩溃夹具按用途忽略。五个公开桌面测试分区各自显式单线程且保持 60 秒执行硬限，90 个条目恰好各选一次，任一分区失败停止后续执行。真实 Windows 文件／共享锁和生产启动入口验证原始字节、sidecar、重复启动、故障与中断回退；当前恢复／启动浏览器检查 49/49 通过。命令、分区结果及完整日志见 [#74 证据](evidence/issue-74/README.md)。

集成提交 `ca7d31eb8caa475ac806427f5e199b0daec3b5f0` 的 [PR CI](https://github.com/zardonc/lexique/actions/runs/43654344670) 与 [push CI](https://github.com/zardonc/lexique/actions/runs/43654340882) 共 22 项检查通过；[完整前端 job](https://github.com/zardonc/lexique/actions/runs/43654344670/job/132629480751) 明确记录 375/375 浏览器测试通过（3.2 min），包含 lint、typecheck、build；[文档 job](https://github.com/zardonc/lexique/actions/runs/43654344670/job/132629480747) 通过。浏览器使用严格 IPC 替身；实际 Windows GUI、选择器、受控重启、播放及独立目录迁移结果见 [#68／#75 原生验收](evidence/issue-68/README.md)。其他 OS／架构、物理跨系统迁移、正式发行／首装／断网／签名门槛保持。

## 整份恢复与持久启动恢复（#73）

2026-11-14，正式确认消费已验证预览身份，先保存当前状态 B 的可恢复逻辑备份和原数据库／音频，再通过持久 `prepared`／`swapping`／`committed` 决定完成整份 A 切换。普通启动在 SQLite 初始化和 worker 之前处理恢复；未提交状态回退完整 B，已提交状态保留 A。已提交启动先登记并核实已知评分／撤销／批量待确认键清理，再初始化学习。失败、迟到回调和相同身份重复请求保持原操作及学习入口状态；恢复窗口可显示保留副本位置并关闭／退出。便携偏好、目标设备快捷键、实际 MDX 关联、完整历史和音频需求由独立领域夹具验证，恢复前备份也实际恢复 B。

最终合并源码的 lint、typecheck、build、Rust 格式／locked workspace 编译和七项原生命令／生成权限／本地主窗口准入通过。核心／存储／词典严格 Clippy 通过；独立预编译后，185 项后端、73 项桌面库和 11 项语音缓存测试通过。桌面库的中断子进程入口及缓存原有崩溃夹具各一项按用途忽略；中断父测试明确调用前者，45 次实际终止自有子进程覆盖真实 Windows SQLite 主库／WAL／SHM／rollback journal、音频、回退及提交清理边界。39 项恢复检查及 365 项完整浏览器 E2E 通过，使用严格 IPC 替身；源码对应、命令和完整日志见 [#73 证据](evidence/issue-73/README.md)。所有 Rust runner 的硬性 60 秒执行上限保持，初次编译单独完成。

原生补充 Clippy 的严格检查仍失败，保留 14 项规格前 main 诊断；#70／#71 引入的两项已作行为保持的修正，最终没有新诊断。逐行来源与原始报告保留供以 `3efdb390bf73269943e4ec9170fe4f272893f4a9` 为基点的 #68 最终审查。本票自动化使用合成学习数据、隔离文件、生产普通启动协调和合法资源夹具。损坏来源恢复准备见上方 #74 记录；原生 GUI／选择器／实际重启／播放与整份 Windows 操作见 [#68／#75 原生验收](evidence/issue-68/README.md)。其他 OS／架构、物理跨系统迁移、正式发行／首装／断网／签名继续遵守既有门槛。

## 隔离备份校验与预览（#72）

2026-11-13，设置页选择备份后，原生完整校验 ZIP／ZIP64、严格 JSON、关系和全部音频，再将所有 v1 学习集合导入应用自有隔离 SQLite 与托管音频，独立核实领域读取、完整性、外键及音频字节后返回就绪预览。当前学习库与草稿保留；缺失／损坏／排除的个别音频引用保持无文件，原始可空元数据、验证／封存状态、提交顺序、需求预算与绝对保护期限保持。操作身份绑定不可变暂存；取消终态与后台清理租约分别保持，后续正式恢复只可取得一次暂存对象及关闭保留权。

存储 `c74d708` 的核心／存储／词典 Clippy 通过，独立预编译后 185 项后端测试通过，包含六项导入及真实 SQLite 容量失败回滚／目标拒绝检查。前端 `bc2b19c` 的 lint、typecheck、build、44 项预览、40 项导出和 326 项完整浏览器 E2E 通过，使用严格 IPC 替身。原生 `c1bc882` 独立 release 预编译后，48 项桌面库与 11 项缓存检查通过，原有缓存崩溃夹具一项忽略；最终格式／locked workspace 编译和四项命令／权限／事件准入检查通过。原生与 TypeScript 命令、事件、字段和状态协议一致，文档差异与仓库链接检查通过；匹配源码及完整日志见 [#72 证据](evidence/issue-72/README.md)。既有 Rust runner 硬性 60 秒执行上限保持。

原生补充 Clippy 保留 16 项既有诊断：14 项来自规格前 main，2 项来自 #70／#71，逐行来源与完整日志供 #68 最终审查。本票自动化检查使用合成学习数据、隔离文件和合法资源夹具；正式替换／持久 journal、启动恢复、原生 GUI／重启／实际音频播放与整份 Windows 恢复由 #73–#75 验收。其他 OS／架构、物理跨系统迁移及发行／首装／断网／签名继续遵守既有门槛。

## 手动备份与完整学习快照（#71）

2026-11-13，设置页手动导出 v1 ZIP／ZIP64 备份，完整保留学习历史、双卡进度、原始保存／评分／撤销／批量状态、已确认语音需求、可迁移偏好和逻辑词典清单。采集排空已接受写入与回调，暂停并排空合成及独立 GC／对账，再一致读取 SQLite 与复制受保护音频；采集完成即恢复使用，打包可取消且不覆盖已有目标。待确认评分／撤销／批量和未保存草稿先由界面处理，验证封存但尚未发布的音频状态仍保留为 unpublished。

合并前端后的 lint、typecheck、build、工具回归、Rust 格式／锁定编译通过。独立预编译后，179 项核心／存储／词典测试（含 19 项完整快照验收夹具）、38 项桌面库测试（含 15 项备份边界测试）、11 项语音缓存测试通过；缓存崩溃子进程专用夹具一项按既有规则忽略，runner 硬性 60 秒执行上限保持。40 项备份浏览器测试和 282 项完整 E2E 通过，使用严格 IPC 替身。文档差异、链接和 13 项验证器检查通过。命令、真实文件／worker 边界与日志见 [#71 证据](evidence/issue-71/README.md)。

本次使用隔离合成学习库和合法资源夹具。原生 GUI 保存选择器、系统实际音频播放、macOS／Windows ARM64 执行、物理跨系统迁移、整份恢复、发行包、首装／断网／签名验收尚未执行；#72–#75 与既有发行门槛继续分别验证。

## 自定义词典身份与 MDX 补齐（#70）

2026-11-13，逻辑词典清单与本机文件关联分开保存。缺文件保留身份与顺序；相同内容直接补齐，不同或未知内容需明确确认。新导入避开保留文件及冻结出处的编号；旧文件、摘要、笔记与例句出处保持。

合入界面偏好集成后，lint、typecheck、build、Rust 格式／锁定检查、独立预编译后的 157 项核心／存储／词典测试、21 项桌面库测试、9 项 MDX 探针测试和 242 项完整浏览器 E2E 通过。原生模块使用隔离 SQLite 与合法／损坏 MDX，覆盖内容匹配、恢复清单、预留编号、确认内容变化和发布／登记失败回滚。浏览器覆盖补齐、不同内容确认／取消、未知内容满容量补齐及错误可见；这些界面检查使用 IPC 替身。命令与边界见 [#70 证据](evidence/issue-70/README.md)。原生 GUI／重启、跨平台、组合备份恢复与发行验收由 #75 继续验证。

## 例句朗读与逐句出处摘录（#64–#66）

2026-11-11，生词详情／草稿及两类卡背接入主例句和更多例句的手动离线朗读；仅朗读副本整理 NFC／空白并限制为 200 个 Unicode 标量，保存原文不变。词典摘录通过用户粘贴进入同一编辑草稿，空主例句优先、否则追加，法文／中文／出处均相同时定位已有例句；只有明确保存才持久化。schema 18 增量保存逐句出处，旧例句保持未知，不从收藏来源追认。

lint、typecheck、build、Rust 格式／锁定编译、独立预编译后的 Rust 测试、225 项完整浏览器 E2E 通过。规格与标准两路审查无待修复问题。Windows x64 新构建原生检查通过：例句缺缓存合成与真实播放、正常退出重启及隐藏模型后的缓存播放、缺模型真实错误；摘录覆盖 schema 17 升级、两词典来源、明确保存与重复定位、伪造出处拒绝、修订冲突、旧操作重放、资源移除后的编辑和多次重启回读。真实 SQLite 的双卡、评分历史、进度及选定单词音频保持，原生 runner 的 60 秒硬限不变。

待加入草稿的摘录会在离开对话框禁用「保存后离开」并显示处理提示；继续编辑保留输入，加入草稿后可正常保存离开。包含此恢复路径的完整 E2E 为 226 passed；词典测试 schema 断言与版本 18 一致，独立预编译后的桌面库测试 15 passed。

命令、结果与适用范围见 [#65 证据](evidence/issue-65/README.md)和 [#66 证据](evidence/issue-66/README.md)。WebView offline 与本地语音链路已经检查；整机禁网、其他平台实机、人工音质和正式发行未在本次执行。#9 其余 C2、D2／CEFR 及独立发行门槛继续保留。

## 法英补充 MDX 与自选资源链接

2026-11-11，Windows x64 开发包接入一份 FreeDict 法英 0.4.1 补充 MDX：原内容 2018-08-11，273,758 字节、8,505 条、8,417 个键，GPL-2.0-or-later。原始源、作者、许可和转换说明随包保留；从固定 TEI 重建与随包文件逐字节一致。设置提供八类、12 项自选链接，目录／导入保留 15 份自定义 MDX 容量；两项内置词典的注册受保护，schema 保持 17。

lint、typecheck、前端构建、Rust 格式、预编译后 152 项核心／存储测试、Windows 15 项／macOS 13 项桌面库测试、Playwright 无头 Chromium 的 211 项完整界面用例（含 9 项词典目录／标签用例）、12 项打包与两项构建入口回归通过。真实 Windows WebView2／IPC 检查覆盖随包首次查询、HTML 与 GPL 来源、收藏、旧目录重启升级、资源失败恢复及用户 MDX／独立笔记／FSRS／选定音频保持，宿主正常退出。真实目录 ID 启动 Microsoft Edge 的 Larousse 页面通过，用户确认 URL 与正常加载，学习数据保持。测试中拦截外部 WebView 请求，未观察到外部 WebView 请求；整机断网按用户选择暂缓，干净机器首装未测。

[验证提交 e97a77f](https://github.com/zardonc/lexique/commit/e97a77f588c7d7b562251fe7d9d07b9b6fe8dd8b) 的[远端 CI](https://github.com/zardonc/lexique/actions/runs/43085339848) 11 项任务全部通过。Windows x64／ARM64 与 macOS Intel／Apple Silicon 均实际执行 152 项核心／词典／存储测试，桌面库分别为 Windows 15 项、macOS 13 项；后端执行步骤为 17／40／28／28 秒，硬性 60 秒上限不变。固定重复时钟的测试目录隔离回归通过；Windows 缓存 11 项通过，崩溃子进程专用夹具一项忽略。三系统语音打包检查各两项缺少专用夹具而跳过，完整语音包沿用既有验收边界。

本机便携开发包为 33,998,493 字节、151 个文件，归档逐项回读通过，仅含这一份法语 MDX，不含用户数据或其他候选词典。同一提交的 CI 便携包为 34,006,635 字节、151 个文件，唯一 MDX、对应源码／许可及已发布校验值回读通过。完整命令、原生结果与边界见[接入证据](evidence/d2-mdx/README.md)。WikDict 授权、完整 D2／CEFR、MDD、macOS／Windows ARM64 GUI 及 M5 正式发行门槛继续保留。

## #56–#59 与 #9 D1／D3 的合并验收

2026-11-09，[PR #61](https://github.com/zardonc/lexique/pull/61) 已合并至 `main`，合并提交为 [1d5934d](https://github.com/zardonc/lexique/commit/1d5934d34c182a3edebebc96d83196a5a0ff5c55)。[共用 WPM](evidence/issue-56/README.md)、[词频标记](evidence/issue-57/README.md)、[系统取词](evidence/issue-58/README.md)与[屏幕／图片 OCR](evidence/issue-59/README.md)已交付并关闭 #56–#59；[D1／D3 证据](evidence/issue-9/README.md)记录最终包的多 MDX、已有动词原形及实际 IPC 验收。

合并前提交 `0c537de` 的 [push](https://github.com/zardonc/lexique/actions/runs/42724245839)／[PR](https://github.com/zardonc/lexique/actions/runs/42724252432) 两轮 22 项检查全部通过，合并后的 [main CI](https://github.com/zardonc/lexique/actions/runs/42725581958) 也通过。合并树与该验收提交相同，包含四目标原生编译、前端、后端、资源、文档与 Windows 便携包检查。

#9 保持开放：D1 与 D3 的[已批准范围](lookup-enhancement-slices.md)完成，D4 的 #21／#22 完成状态保持；D2 完整词典／CEFR、C1–C4、其他平台实机及 M5 正式发行门槛继续保留。各项原生证据的适用范围不因编译或 CI 通过扩大。

## 多 MDX 与已有动词原形（issue #9 D1／D3）

2026-11-09，用户批准的两片已完成 Windows x64 产品验收。MDX 导入与顺序保存、按需标签、独立错误及隔离正文接入真实原生 IPC；词形关联复用已有普通／代词式动词资源，候选须在当前词典核对并明确选择。文件与学习库分开管理，移出列表保留文件；收藏复查来源，操作重放及旧内置引用保持兼容，schema 仍为 17。

完整浏览器 208 项、查词／变位／缓存生命周期回归 25 项、预编译后的后端 151 项和桌面库 10 项、打包回归 10 项通过；lint、typecheck 与 Rust 格式通过。标签四项、原形三项原生检查从最终包运行，覆盖来源升级、重启、笔记保护、重复收藏与 FSRS／选定音频保持，宿主正常退出。三份真实 MDX 各 21 次原生 IPC 查询通过首次 1,500 ms／缓存 250 ms 预算；首查 9.1–74.0 ms，缓存最大 3.9 ms，使用冷解析器和热文件系统缓存。

`pnpm desktop:build --no-bundle` 的最终 Tauri 发行构建及语音便携打包通过。ZIP 为 194,776,143 字节，展开文件合计 305,550,286 字节，共 1,206 个文件；归档回读、发行程序逐字节一致及 10 份 MDX 通知保持通过，不含运行数据。1980 年以前的源文件日期仅在 ZIP 元数据内调整，源文件内容及日期保留。

两轴独立审查均无剩余问题。命令、公开截图、来源及产品边界见 [#9 证据](evidence/issue-9/README.md)。D2 完整词典／CEFR、MDD 媒体／跳转及其他屈折来源仍保留准入门槛；其他平台实际执行按用户要求暂缓。

## 屏幕区域与图片 OCR（issue #59）

2026-11-09，独立可保存的截图快捷键默认 `Ctrl+Alt+Shift+O`；系统框选自动启动本地法语 OCR 并保留预览，PNG／JPEG 导入和粘贴可主动识别。结果进入翻译原文，保留前 5,000 个 Unicode 字符，词典查询须明确触发。运行库与完整法语数据由程序提供，图片／区域在原生入口验证，取消和迟到结果不会覆盖当前输入。

Windows x64 的 125% 主屏与 175% 负坐标副屏均通过实际全局键、物理框选、禁网 OCR 和明确查词；法文按钮、英文／法文全局键及原生标题、默认／自定义键、冲突、Escape、未保存笔记及确认关闭／重启的八项原生矩阵通过。视口改变期间的起点和端点按截图像素保存，鼠标、键盘、空选区及缩放回归通过。生词、两卡进度／历史、选定音频及保护关系保持，schema 17 不变。

lint、typecheck、Windows x64 release、Rust 格式、预编译后的 148 项后端和 8 项桌面库、9 项打包回归通过；完整浏览器 198 项通过。含语音的新开发 ZIP 为 194,456,669 字节、解压逻辑总量 304,886,238 字节，1,196 个文件回读通过；OCR 来源与原生／浏览器法律原文随包，运行库和模型没有重复副本。命令、双屏截图及数据保持见 [#59 证据](evidence/issue-59/README.md)。

窗口关闭、菜单／Cmd+Q 与 `RunEvent::ExitRequested` 共用保存保护；框选期间关闭会取消所有截图窗口、显示并聚焦主窗口。确认关闭才允许系统退出，关闭失败恢复保护；Rust 回归和 Windows 原生矩阵通过。macOS 专属执行按[退出清单](macos-m1-blockers.md)暂缓，其他平台和 M5 正式发行门槛保留。

## 系统取词与翻译输入（issue #58）

2026-11-08，设置页新增可持久保存的“取词快捷键”，默认 `Ctrl+Alt+Shift+D`，已有自定义键保留，冲突可见。Windows UI Automation 在激活应用前读取选择，结果进入翻译原文，不自动查词或导航至词典。输入和取词均保留前 5,000 个 Unicode 字符，多余部分截断，完整保留末尾字符。

Windows x64 原生七项检查、完整界面 188 项、核心／存储／词典 148 项及桌面库 5 项通过，后端执行保留 60 秒硬限。真实默认／自定义全局键、长选区、非空学习数据保持、词典恢复、保存保护及正常重启已验证。WebView2 PDF 的已选文字没有暴露可读选择 API，应用返回明确不支持；其他平台执行暂缓。命令、矩阵与限制见 [#58 证据](evidence/issue-58/README.md)。

## 生词词频标记（issue #57）

2026-11-08，完整 Lexique 3.83 已转换为独立只读 SQLite，生词列表／详情显示词频标签、字幕数值、词性和来源。142,694 行保留为 46,947 词元／51,126 词性组，数据库 10,424,320 字节；八个缺词性词元的原值与未知原因保留。原始样本独立核对去重、跨词性合计、重音和可靠／歧义词形。

Windows x64 原生值、100 词批次、列表／详情、资源缺失／损坏／恢复和正常重启检查通过；SQLite 回读证明笔记、两卡进度／历史、选定音频与保护关系保持，schema 仍为 17。前端整套 171 项／55.9 秒、三语／三主题与 4.5:1 对比度、lint／typecheck／release build、预编译后的 Rust 和工具回归通过。普通及含语音 portable 分别为 23,737,627／184,834,656 字节，66／1,128 个文件回读通过，均保留完整源、CC BY-SA 4.0 法律原文、署名与转换器。命令、截图、原生结果及限制见 [#57 证据](evidence/issue-57/README.md)。

## 共用朗读 WPM（issue #56）

2026-11-08，语音偏好改为 80–240 WPM、步长 20，默认女声／180，提供 100／180／240 预设与短句试听。单词、听音卡和逐表达变位共用保存偏好及录制声线基准；当前播放不随保存跳速。旧 normal／slow 读取为 180／100，读取不改写记录，失败保存保留待保存选择与旧持久设置。

Windows x64 的十项原生播放、真实 SQLite 旧格式／非法值／写入失败及重启恢复检查通过，保留生词、摘要、笔记、两卡进度、当前作答、选定音频与保护关系。前端整套 154 项、核心／存储／词典 145 项、桌面库 3 项、缓存 10 项通过；缓存的既有独立 crash fixture 按其要求保持 ignored，执行的 Rust runner 保留 60 秒硬限。完整命令和限制见 [#56 证据](evidence/issue-56/README.md)。

两声线基准来自三条法语句子的 53 个书写词和完整音频时长。六个端点播放器的速率、时间推进及音高保持开关通过自动检查；2026-11-08 用户确认[人工试听](evidence/issue-56/listen.html)中的女声／男声在 80／180／240 WPM 均清晰、音高自然。2026-11-08 用户报告干净系统测试通过，其他平台测试按用户要求暂缓；正式发行包仍按各自门槛验收。

## 选词、OCR、词频及 WPM 需求更新（2026-11-08）

用户确认首期支持其他应用选词和屏幕区域 OCR；WPM 表示朗读语速，由单词、例句与变位共用。[新增计划](lookup-notes-speech-plan.md)按 WPM → 词频颜色 → 系统选词 → 屏幕 OCR → 其余离线核心推进。四项已完成 Windows x64 检查，见上述验收；其他平台按[输入规格](translation-inputs.md)另验，例句朗读另行接入。

[词频来源调查](evidence/french-word-frequency/README.md)保留 Lexique 3.83 数据 CC BY-SA 4.0、原始列和样本依据；全量转换、完整通知与随包结果见 [#57](evidence/issue-57/README.md)。[WPM](speech-preferences.md)的声线基准、端点试听及用户干净系统报告见 [#56](evidence/issue-56/README.md)。其他平台测试按用户要求暂缓，正式发行按各自门槛执行。

#56–#59 的当前实现及 Windows x64 证据已备齐；四票均为 #1 原生子票，#59 原生依赖 #58。各票保留自己的资源、功能和平台验收边界。

## 后续语音基线（2026-11-08）

用户决定继续使用现有 Supertonic 3，停止替代 TTS 模型测试，见 [ADR 0009](adr/0009-continue-with-supertonic-3.md)。#5 保留独立可行性证据，#6 保持“Tested and does not meet requirements”，#7 按未测试、取消计划处理。现有 CPU、声线／播放速度和音频版本规则继续适用；下一步见[开发路线](roadmap.md)。停止比较不豁免 Supertonic 3 的许可、其他平台实机、干净机器、完整版／Lite 与 M5 正式发行验收。

本次为文档与后续规划更新：`pwsh -NoProfile -File scripts/check-docs.ps1` 通过 133 份文档与 961 个本地链接，73 个本地材料目标按检查器规则跳过；`pwsh -NoProfile -File scripts/test-docs.ps1` 的 13 项检查通过，`git diff --cached --check` 通过。两条 PowerShell 命令分别是 `pnpm test:docs`／`pnpm test:docs:validator` 的现有脚本入口。未运行新的模型生成／试听或应用、前端、Rust、E2E 检查；下述原生及历史 E2E 结果保持各自边界。

## Kokoro 法语独立验证（issue #6）

2026-11-07（America/Vancouver），Kokoro v1.0 int8 / `ff_siwis`、kokoro-onnx 0.6.1、phonemizer 3.4.0、eSpeak NG 1.52.0、ORT 1.31.0 与官方 CPython 3.12.10，在 Windows x64 AppContainer 禁网进程中完成八条 `fr-common-v1` 独立输入的生成、WAV 回读及同步 `PlaySound` 调用。前后四次公网连接均返回 WinError 10013，八个 WAV 为非空、非静音的 24 kHz 单声道 16-bit PCM。CPU provider 显式固定为 CPU，intra-op 2 / inter-op 1 线程。六项 CLI 检查通过；官方 `ff_siwis.pt` 与运行 BIN 中的声线张量逐字节一致。

同 #5 硬件测得模型加载 1.4001283 秒、含 import / 前端的完整加载 4.3235254 秒；首条完整音频数组 0.8693316 秒，八条纯合成共 3.1157273 秒、音频共 6.72 秒，峰值工作集 266,145,792 字节。#5 使用不同 Python 版本及首个 PCM 回调边界，不能将首音数字当作相同 API 测量。完整材料获取 215,446,330 字节，已报告超过 200 MB；完整来源 / 运行 ZIP 184,562,539 字节、安装逻辑体积 300,798,267 字节。获取哈希、依赖版本、WAV、清单及 ZIP 校验通过，见 [#6 方法与证据](evidence/issue-6/README.md)。

[八条样本](evidence/issue-6/samples/listen.html)已于 2026-11-08 经用户试听；用户判定 Kokoro 音频质量低于当前模型，结论为“已测试，不满足要求（Tested and does not meet requirements）”，停止进一步测试并关闭 #6。Obscura 核对八个 HTTP 音频链接及 PCM 头，原生播放证据来自探针。转换与 wheel 构建来源、最终再分发义务、其他三目标及干净机器首装未验收；应用随包语音继续使用现有 Supertonic 3。

2026-11-08 检查：lint、typecheck、build、文档 / 链接及 13 项文档验证器检查通过；标准 Python 全套 103 通过、10 项资源前提不足而跳过，独立禁网 Kokoro 六项通过。测量脚本的已有输出保留、缺失及同长度损坏材料五项检查通过。使用固定 Rust 1.99.1 先 `pnpm rust:test:build`，再 `pnpm test:rust`，143 项通过，60 秒运行硬限保持不变。两次完整 browser E2E 均为 145 通过、1 项在 `automatic-queue.spec.ts:37` 的 Playwright `clock.pauseAt` 设置阶段失败（`Cannot fast-forward to the past`）；该 T01 单独执行通过，完整并行套件仍未全绿。命令与结果见 [#6 检查记录](evidence/issue-6/README.md#检查记录)。

## Sherpa / Piper 法语独立验证（issue #5）

2026-11-08 标准检查入口：[check_sherpa.py](../scripts/check_sherpa.py)提供 `pnpm test:sherpa` 完整九项与 `pnpm test:sherpa:smoke` 五项资源无关检查。完整入口先要求四个资源变量，任何选中检查跳过均失败；在固定 v7 资源及禁网 Windows 沙箱中，九项通过（21.556 秒，无跳过）。Smoke 五项通过（0.908 秒），入口资源预检与选择的两项回归通过；每个测试子进程保持 `-B` 与 60 秒硬限。`pnpm test:tooling`通过，其中既有 `test_speech_package_contains_resources_and_licenses` 因未配置原包夹具跳过，原包验收继续沿用既有证据。现有 Windows CI 已接 smoke 入口，远端执行本轮待验证；其他平台实机与干净机器首装继续延期。

2026-11-07，固定 Sherpa-ONNX 2.0.1、Piper Tom medium / 单说话人 0、piper-tts 1.8.0 外部 eSpeak NG 1.52.0.1 与官方 CPython 3.14.10，在 Windows x64 AppContainer 禁网进程生成、回读并同步调用播放八个有效、非静音的 44,100 Hz PCM WAV。前后对两个公网 IP 的四次连接均返回 WinError 10013。统一输入 `fr-common-v1` 原样保留；完整音素路径使用 `GenerationConfig.phoneme_codepoints`，并以 `silence_scale=1.0` 保留安静词尾的完整波形。

九项禁网 CLI 检查全部通过（25.777 秒，无跳过）：五项音频 / 输入回归与四项来源交付检查，覆盖完整归档 / 原模型 / 双配置、同长度损坏输入、缺失材料与已有目录 / ZIP / 报告保护，保留完整模型步幅与固定句子识别回归。`pnpm typecheck` 与 `pnpm test:docs` 通过；测试子进程使用 `-B` 且保持 60 秒硬限。ONNX 1.23.2 两次生成相同模型 / 配置 / token 哈希并确认序列化图未变。v7 包内八条禁网生成与同步播放、完整测试后的运行目录 inventory 和 ZIP 校验通过。运行打包缺失来源 ZIP、测量时来源报告哈希不符的失败检查通过，均未创建输出。运行 ZIP 为 170,714,070 字节、安装逻辑体积 279,806,634 字节；来源 ZIP 为 122,375,208 字节、展开 128,126,232 字节；总获取 255,435,808 字节，两 ZIP 共 293,089,278 字节，已报告超过 200 MB。ASR 缓存不进入语音包。完整方法见 [#5 证据与测量](evidence/issue-5/README.md)。

用户确认最终八条[Tom 样本](evidence/issue-5/samples-tom-v2/listen.html)法语正确，école 清楚保留词尾 /l/；[通过记录](evidence/issue-5/samples-tom-v2/quality.json)固定对应文件。原 [MLS 否决](evidence/issue-5/samples/quality.json)与 [Tom 部分通过](evidence/issue-5/samples-tom/quality.json)单独保留。试听界面使用通用合成语音标签。完整 Piper / eSpeak / ucd-tools / Sonic 源集、原始模型与本项目构建 / 转换脚本进入独立来源包；[61 个原生文件导入](evidence/issue-5/native-dependencies.json)已核验，包外依赖为 Windows API 与两项 VC 前提。Tom 的 AGPL §1 首选修改形式尚未从公开材料中确定，公开再分发该模型继续单独验收；静态依赖 / 上游精确构建来源及源码重建未验证。干净机器安装和其他三目标按用户要求延期。人工结论只适用于保存样本。

2026-11-07，#5 的八项 Windows x64 独立可行性要求已完成。应用随包语音沿用现有 Supertonic 3；其 OpenRAIL-M 商业再分发许可与现有打包通知路径已核验，见[候选比较](evidence/issue-5/redistributable-french-models.md)。模型下游条款、完整版／Lite 正式交付、其他目标及干净机器首装继续作为 M5 发行门槛。

2026-11-08 语音文件核对：`git ls-tree -r -l HEAD` 的提交树没有模型权重／归档、Python 字节码或编译产物。检查 [#49 实际 ZIP 与清单](evidence/issue-49/package-inventory.json)的 1,119 个成员，语音资源恰为 [worker 的七项 ASSETS](../apps/desktop/src-tauri/speech_worker.py)：四个 Supertonic int8 图、`tts.json`、`unicode_indexer.bin` 和 `voice.bin`；Python 包只有 NumPy、Sherpa-ONNX 及其 core。Piper／Kokoro／MLS 资源或运行包未进入应用，独立探针和来源／许可材料按其复验用途保留。MLS 原实验生成器的[历史源码](https://github.com/zardonc/lexique/blob/6e5f364db42ad9655fd457f7b1c975bcd569da37/docs/evidence/issue-14/probe_mls.py)及本机 `.tooling/issue-14/retired-20261108/` 副本保留，当前树不含该无引用脚本。原 `a`／`à` 波形相同，对应两条不同输入的相同音素，属于配对证据。

## 自定义 MDX/MDD 独立兼容验证（issue #3）

2026-11-07，#3 的六项独立兼容验收条件已完成，范围为 Windows x64。独立 `mdictlib 0.2.8 + lzo` 探针通过 12 个真实 MDX（1,124,587 条物理记录、43,024 条重复记录）与两个同名 MDD（362／64 项媒体）的读取。新增验证前核对 Heliknight 原文件 SHA-256，18,085 条记录与既有查询结果保持一致。六组项目 MIT 原创配对覆盖 v1/v2、UTF-8／UTF-16、无压缩／zlib 和加密索引；正文引用的 CSS、PNG、WAV 实际字节与原始文件一致。

`pnpm mdict:test:build` 后 `pnpm test:mdict` 的九项公开回归通过，覆盖重复键、重音／撇号／œ、正文及媒体缺项、MDX／MDD 的截断与错误头部／记录校验和、文件与解压块上限及不支持的 v3 头部。新入口复用现有硬性 60 秒执行限制，初次编译独立进行。独立 workspace 格式、Clippy／锁定 release 编译，以及 `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check` 均通过。`pnpm rust:test:build` 使用 uv 管理的 Python 3.14 与新鲜资源通过，旧生成缓存完整保留；随后 `pnpm test:rust` 的 143 项通过，执行仍受 60 秒硬限。

`pnpm test:docs` 的 127 份文档及暂存差异检查通过；相对 `cb2fb9c` 的 Standards 与 Spec 审查均无发现。来源、哈希、支持矩阵、授权状态及 #9 的接入约束见 [#3 证据](evidence/issue-3/README.md)。第三方原文件／未经授权正文未提交，也未准入新的默认资源。此验证未接入生产导入、跳转链或 HTML 渲染，未验收实际媒体播放及正式发行；其他 OS／架构测试与远端 CI 本轮暂缓，浏览器／原生窗口流程未重跑；用户学习数据未改动。

2026-11-07 #38 收尾：#39 的六项准入条件已逐项核对并关闭，#39–#49 的 Windows x64 变位范围完成验收。56 条用户故事与来源、完整生成、紧凑存储、显示偏好、语音、导航和学习数据保持分别对应既有公开 CLI／实际原生证据，见 [#38 收尾报告](evidence/issue-38/README.md)。#49 用户断网通过及其已验收原包保持不变；英语为部分覆盖，其他 M3 模块、其他平台实机和 M5 正式发行继续单独验收。

本次重新运行既有元数据公开 CLI 个案，八个独立期待词元通过（46.340 秒）；core／storage／dictionary 的 locked 全目标 strict Clippy 通过。后端 CI 准备路径与当前 `target/desktop-conjugation-v6-stats/`、原生构建、打包及测试夹具一致。构建器使用事务内回滚页计量，支持没有可选 SQLite `dbstat` 表的环境；最终资源格式／数据和原生查询逻辑不变，原生成物与用户已验收 ZIP 保留。完整执行与审查结果见 #38 收尾。

2026-11-07 #49 验收与 CLI 延迟：用户已报告所准备的 Windows x64 完整语音包断网验收通过，已验收 ZIP 和原交付目录保持不变；机器／WebView2 版本、禁网方法和逐项日志未提供，按用户报告归档，见 [验收结果](evidence/issue-49/offline-acceptance.md)。此前原生综合证据继续覆盖同一包的完整表达生成／播放、着色／排序恢复、双向导航及学习数据保持。

CLI 校验在既有单次加载缓存内复用已排序形态槽，每条释义解析一次，保留全部来源／数据库／释义验证。句法排序由 19,782 次减至 125 次；新准备目录 `target/desktop-conjugation-v6-cli/` 与已验收包的 11,005,952 字节格式 6 数据库逐字节相同，旧目录保留。原基线首进程 3,871.2 ms、暖中位 1,206.2 ms；最终六进程首项 1,100.1 ms、暖中位 936.2 ms、暖最大 1,096.7 ms，全部通过原有 1,700 ms 预算。预算工具在任一项超限时返回失败并保存全部样本；未清除 OS 缓存。

36 项公开 CLI、143 项单独预编译的后端、Rust 格式／locked workspace 编译、生产前端及匹配资源的 Windows x64 reader 构建、2 项构建参数和 8 项便携包检查通过。正面 TTS 打包及失败输入共 3 项无跳过，使用短任务 TEMP；较深临时路径触发 Windows 路径长度限制的结果单独保留。原浏览器／原生、lint／typecheck 和独立词典证据保留，本次未重跑这些未修改的行为。命令、样本及边界见 [CLI 延迟验证](evidence/issue-49/cli-latency.md)；其他平台、缺 WebView2 首装机器及 M5 正式发行仍未验收。

2026-11-07 #49：已准备匹配格式 6 的 Windows x64 重建 reader 和完整已准入 TTS 资源，ZIP 为 177,115,811 字节、1,119 个文件逐项校验，不含学习数据；交付原目录和 ZIP 未运行，原生检查使用独立解压副本。包内八份 MIT 转换器、LGPL-LR 词尾规则及原始许可／来源可在独立工作区重建逐字节相同的 11,005,952 字节数据库。170 个模型、24,307 个词干引用、1,451,539 格、10,781 个身份及全资源 23 区块覆盖已核对；英文覆盖独立为 1,493 个可用身份、9,288 个暂缺身份和 2,089 个义项。#42 和 #43 已先核对原实施证据、更新并关闭。

lint／typecheck／生产前端和 Windows reader 构建、Rust 格式／locked workspace 编译、独立预编译后的 143 项后端及 3 项桌面库、36 项变位 CLI、7 项词典资源、146 项浏览器及 2＋8＋3 项工具检查通过，正面 TTS 打包无跳过。独立解压资源另通过七项既有公开 CLI 断言；真实 Windows 新数据首次启动、八项完整表达备选生成实播、男声慢速／正常复用、导航／未保存修改／资源恢复、三模式／重排／重置重启及选定音频的识义／听音预览通过。六份既有合成记录、十二张卡片与进度及七份音频保留；导航的一份额外明确保存记录只修改预期笔记和修订。新数据浏览和播放不收藏或建卡，后端及原生执行保持 60 秒硬限。

首次启动到原生 IPC 可用为 1,068.3 ms；原生查询首项 52.4 ms、暖中位 53.2 ms。独立六次 CLI 进程首项 1,790.1 ms、暖中位 1,377.7 ms、暖最大 2,811.9 ms，首项和最大项超过 1,700 ms 证据预算；未清除 OS 缓存。Windows 11 Home 10.0.26300／WebView2 157.0.4341.42 的两个原生 WebView2 访问异常经转储定位至 RTSSHooks64.dll＋0x1490af，既有 RTSS 兼容性限制未解决。完整包、命令、结果及限制见 [#49 准备证据](evidence/issue-49/README.md)；[新包断网验收](evidence/issue-49/offline-acceptance.md)仍待用户执行，#49 保持开放，其他平台、缺运行依赖机器及 M5 正式发行未验收。

2026-11-06 #48：每个显示的完整变位表达和备选均可独立播放，主语、反身代词及动词部分按原文送入现有离线语音入口，不截断或发送斜杠并列。沿用 CPU 主管、女／男声和正常／0.6 倍慢速、临时内容绝对期限及真实错误；机器语音与模型标识可见，法语表达和界面控制分别使用正确语言。选择另一表达、切换词元、重新查询或离开页面释放音频并忽略迟到响应，保留已提交共享合成及并发词典播放的既有生命周期；着色和排序不变。

13 项逐表达浏览器检查和既有单词播放回归通过；完整 146 项浏览器套件、lint／typecheck／生产前端及匹配格式 6 的 Windows x64 reader 按 [#48 证据](evidence/issue-48/README.md)记录。实际 Windows 生成并解码／播放拼写、性数及代词式备选，选择上项之后播放另一表达会停止旧音频，男声同一音频在慢速／正常播放复用；语音资源缺失时可见失败，恢复并正常重启后同项成功。检查 1,458 个显示表达均在 200 字符输入边界内，11 个临时版本自生成完成后保留七天。六份既有合成记录、来源与笔记、十二张卡片及进度、选定当前／上一版音频、原语音偏好、着色／排序及七份既有文件不变。执行保留 60 秒硬限，没有新增后端、资源、IPC 或 schema；不重跑未修改的后端／资源／CLI／语音包套件。组合新包断网验收仍为 #49，其他平台、额外人工音质准入及正式发行未验证。

2026-11-06 #47：明确动词词条与专用变位入口共用同一表，保留原查询、所选普通／代词式身份及其他候选；返回要求对应词典动词，缺项／歧义不代选。既有精确词典查询、标准词头及独立笔记规则不变，直／弯撇号候选保留各自词条和学习记录身份。所有入口沿用未保存修改保护，键盘焦点到达对应标题，三语和主题可用，#45 着色与 #46 排序继续独立恢复。

15 项导航浏览器检查、完整 133 项浏览器、lint、typecheck、生产前端及匹配格式 6 的 Windows x64 release 构建通过。实际 Windows 导航／缺项／歧义、资源缺失和损坏后的恢复、保存失败／放弃／保存后离开、原生重复及冲突结果、正常关闭和重启通过，执行保留 60 秒硬限。六份既有合成记录、十二张卡片及进度、来源、语音偏好、选定音频和七份音频文件不变；额外明确保存的一份非复习动词记录只在明确编辑保存时改变笔记及修订。完整命令和结果见 [#47 证据](evidence/issue-47/README.md)。本轮未修改后端、资源／语言规则或打包器，不重跑这些单元／CLI／语音包套件。组合新包断网验收仍为 #49，变位逐形式播放仍为 #48，其他平台及正式发行未验证。

2026-11-06 #46：全部 23 区块可通过选择框及键盘可用的前移／后移按钮重排，跨动词保留，缺陷动词的不适用区块仍展示。重置恢复约定的七个重点时态及其余区块的准确默认顺序；重点身份、全部匹配和 #45 着色保持独立。顺序使用现有 `app_metadata` 的独立 JSON 键，严格拒绝缺项、重复、未知及错误类型，schema 17 不变，不迁移学习数据。读写、损坏及不可用设置明确报错并可重读恢复。

118 项浏览器、143 项预编译后端、lint／typecheck／生产前端及 Windows release 构建／Rust 格式／locked 编译／严格 storage Clippy 全部通过。正面 TTS 打包与既有工具检查 2＋8＋3 项无跳过，使用匹配格式 6 的最终重建 reader。实际 Windows 验证自定义顺序在三个正常重启中随三种独立着色设置保留，重置后的默认顺序经第四次正常重启恢复；六份合成记录、十二张卡片和进度、语音偏好及七份音频不变。Obscura 预览确认排序可见且明确不保存。本轮资源／语言规则／CLI 未修改，不重跑完整 CLI 套件；完整命令、原生结果及限制见 [#46 证据](evidence/issue-46/README.md)。组合新包断网验收仍为 #49，其他平台及正式发行未重测。

2026-11-06 #45：三种直接着色模式默认选词尾，`nous avions lavé` 分别标出 `avions lavé`／`lavé`／`é`，`lavais` 标出 `ais`。Python／Rust 使用独立语言规则，不把存储 cut／suffix 当词尾；全资源未解决的规则项为零，95,658 个第三组单元格的词尾全部为空。原始源、性数／拼写备选和七个重点／匹配标记保留，斜体提供独立非颜色线索。模式存入现有 `app_metadata`，schema 17 不变；读取、写入、损坏及不可用偏好存储的错误明确显示并可恢复。

36 项公开 CLI、143 项预编译后端、114 项浏览器、3 项桌面库及 lint／typecheck／构建／Rust 格式／locked 编译／严格 dictionary 和 storage Clippy 全部通过。匹配最终重建 reader 的正面 TTS 打包及既有工具检查无跳过。实际 Windows 验证全部三种模式经正常重启恢复，六份合成记录、十二张卡片和进度、语音偏好及七份音频字节不变。格式 6 新准备目录为 `target/desktop-conjugation-v6-color/`，11,005,952 字节（10.50 MiB），旧目录保留。六次新 CLI 进程首次 1,436.5 ms、后五次中位 1,381.9 ms，均低于 1,700 ms 证据预算；原生 IPC 首次 26.5 ms、暖中位 28.4 ms，未清除 OS 缓存。#41 已核对证据、更新并关闭；规则、完整命令、原生结果与限制见 [#45 证据](evidence/issue-45/README.md)。本轮未施加禁网、未重测其他平台或正式发行；组合新包断网验收仍由 #49 承担。

2026-11-06 #44：公开 CLI、原生查询与前端匹配均接受 NFC 等价编码、大小写、直／弯撇号及 Unicode 空白差异，保留重音、完整表达、源拼写、全部身份和稳定解释顺序。格式 6 新准备目录为 `target/desktop-conjugation-v6-query/`，数据库与已验证存储基线逐字节相同；旧资源保留。34 项资源 CLI、143 项预编译后端、107 项浏览器及 lint／typecheck／Rust 格式／locked 编译／严格 dictionary Clippy／Windows release 构建通过。工具检查 2＋8＋3 项全部通过，包含匹配重建 reader 的正面 TTS 打包检查。Windows 原生查询、逐表达高亮、输入保留、无结果／非法输入／资源错误及正常重启通过，六份合成记录、十二张卡片和七份音频保持不变。原生 IPC 首次 23.1 ms、后五次暖中位 21.3 ms，无 OS 缓存清除。#40 已核对全部验收证据并关闭；完整命令与实际结果见 [#44 证据](evidence/issue-44/README.md)。本轮未施加禁网、未重测其他平台或正式发行；#49 仍负责组合新包离线验收。

2026-11-06 变位存储：格式 6 使用 170 个共享简单变位模型及词干反查，运行时构造复合／代词式表达。新构建的全部 1,451,539 格、10,781 个身份及元数据与保留的格式 5 原物在 Python 和原生运行时等价；数据库由 239.04 MiB 缩为 10.46 MiB。31 项公开 CLI、142 项后端及 Windows 原生查询／重启／数据保留检查通过；公开预编译入口及 backend CI 均先准备两种资源，后端执行仍保持 60 秒硬限。

新的 Windows x64 TTS 开发包由对应格式 6 的重建 reader 生成，压缩包 177,043,746 字节、1,117 文件逐项通过校验，不含学习数据。三项语音打包检查包含正面资源验收，真实原生六词生成／解码／播放与正常退出／重启恢复通过；变位浏览保持六份合成记录、十二张卡片及七份音频完全不变。原生 IPC 首次 33.8 ms、暖中位 33.3 ms；CLI 首进程 1730.9 ms 超过既有 1,700 ms 预算，后五次暖中位 1457.5 ms。一次原生语音执行出现 WebView2 访问异常，另一个新目录执行通过；本轮原生脚本未施加禁网，用户已报告该新包离线测试通过，未提供测试机器／版本及逐项观察。浏览器整套、本轮其他 OS／架构及正式发行未重跑。完整命令、reader／资源身份和限制见[存储验证](evidence/conjugation-storage/README.md)。

2026-11-05 #40：桌面变位页已通过现有运行时适配器读取真实 Lefff / Grammalecte 资源，支持简单词形精确反查、全部候选选择、23 个独立区块、七个重点时态排序及全部匹配格的非颜色标识。104 项浏览器测试、资源 CLI、Rust 与隔离打包检查通过；真实 Windows x64 检查验证缺失／损坏／操作失败、正常重启和已有记录／两张卡／选定音频保留。原始异常词形、缺少形式与未验证构造仍明确标注未确认。完整 M3 生成、变位朗读、全套禁网包及其他平台仍待对应工单；详见 [#40 证据](evidence/issue-40/README.md)。

2026-11-05 #39：独立变位 CLI 已接入固定 Grammalecte 2.3.0 的传统组别、普通助动词与用法元数据，保留原始标记、纠正依据及未知／不适用状态。7,826 个 Lefff 词元和 397,413 格不变；传统组别 6,573 项获支持、1,253 项未确认，普通助动词 1,310 项获支持、6,361 项未确认、155 项不适用。格式 2 的许可、源材料、覆盖、真实输出、查询计量及失败／重建检查见 [#39 证据](evidence/issue-39/README.md)。桌面接入与完整 M3 生成准入仍待后续，不以本次元数据验证宣称完成。

2026-11-05 #4：固定 Lefff 3.4 原始形态数据、双 SHA-256 与 LGPL-LR，独立离线 CLI 已验证 `sommes` → sommer / être、全部匹配格标记、代表性源表及损坏／缺失失败路径。342,771 源动词记录转换为 397,413 格，SQLite 33,095,680 bytes，反查索引 7,942,144 bytes。语式／时态矩阵、未确认的复合／代词式和原始异常项见 [#4 证据](evidence/issue-4/README.md)。此结果不代表桌面变位已接入或 M3 完整范围获批。

2026-11-05 M2 合并前检查：`cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary --all-targets -- -D warnings`、`pnpm rust:fmt` 和 `pnpm rust:check` 通过。音频发布边界将 hash、字节数及生成时间归入 `AudioPublicationContent`，全部调用点保持原值；既有事务、选择、验证及错误规则不变。`pnpm rust:test:build` 后 `pnpm test:rust` 138 项通过，执行保持硬 60 秒限制。`git merge-tree --write-tree origin/main HEAD` 无冲突；本轮未重新执行干净系统离线或其他平台实机验收。

2026-11-05 CI 检查补齐：Windows portable job 使用 `cargo test --locked --release -p lexique-desktop --test speech_cache --lib --no-run` 预编译后分别运行缓存和桌面库测试，各保持 60 秒硬限。本机 `pnpm test:desktop:lib` 3 项、`pnpm test:speech:cache` 10 项通过；崩溃子进程 fixture 仍为显式 ignored。`pnpm rust:test:build` 后 `pnpm test:rust` 138 项通过。独立文档 job 运行 `pnpm test:docs:validator` 和 `pnpm test:docs`：13 项隔离 Git 回归、95 份项目 Markdown 通过，覆盖格式、跟踪文件链接及本机证据分类；#24 设计验证的 50 用例／12 优先回归／R、V、T、F 追踪仍通过。`node --check scripts/test-rust.mjs` 与 `git diff --check` 通过。GitHub Actions 运行结果待推送后确认；产品验收沿用 #24 已登记的执行身份。

2026-11-05 #24 最终复核：以 `c1acaeb` 比较，Standards／Spec 均通过且剩余 findings 为零。lint／typecheck／build、Rust 格式／locked 编译、138 项后端、101 项浏览器、10 项 Windows 缓存及 3 项桌面库通过；74 固定＋4,096 原生／实际 WASM 调度输入零差异。固定生产二进制的十种不支持持久规格拒绝、合法合成、选定内容／预算重启保留、六词真实生成实播及原规格修复均通过；10k 健康热窗口 100 次无失败，p95 83.5ms，结构及增量预算保持。命令、二进制身份及原始结果见[最终复核](evidence/issue-24/final-review-2026-11-05.md)。新二进制未重做干净系统离线、九断点及长时／其它平台检查；此前用户离线报告与专项按各自执行身份保留。

2026-11-05 #24：Windows x64本期实现与验收完成，用户确认干净系统离线测试通过。schema17有界窗口／delta、选定音频／后继执行、共享保护／维护、一致SQLite快照及批量初始位置分配均有实际验证；共享核心使用IANA2026f。138项后端、100项浏览器、10项Windows缓存、74固定调度向量与4096原生／实际WASM校准通过；独立识义／音频参考、九个进程kill断点、原生启动／执行超时恢复通过。最终健康10k热窗口p95为92.7ms；50k词／100k卡／100k历史的100次评分逐次仅加载1行metadata／解析1项progress、0重建。资源增长、性能分片、二进制身份和便携测试交付见[实施记录](evidence/issue-24/continuation-2026-11-04.md)与[82项覆盖](evidence/issue-24/acceptance-matrix-2026-11-05.md)。干净系统结果依据用户报告；小时级／物理故障、其它硬件／平台及正式发行边界集中记录。

2026-11-04 #24 队列快照与位置边界：真实双连接回归先复现音频可用性检查期间阻止写者提交，现短快照先释放、必要位置事务单独提交，并按 `data_version` 最多重读三次；近 i64 上限的 UNIQUE 失败先复现，现安全重编号且提交失败完整回滚。桌面音频候选改为批读，文件 worker 不再逐词／资产查询。101 项后端、2 项原生 desktop lib、87 项浏览器测试及 lint／typecheck／build／rustfmt／locked check 通过；重建固定二进制的双额度零 21 次与万词 21 次 native IPC 检查通过。仍是 #26 部分交付，不代表 #24 完成；版本／窗口／保留和完整验收仍待后续票。命令、原始路径、hash 和限制见[本轮诊断记录](evidence/issue-24/queue-diagnosis-2026-11-04.md)。

2026-11-04 #24 桌面检查进度批读：音频检查 worker 改用每批至多100个卡片ID的 LEFT JOIN 读取进度，移除逐卡 `review_progress` 调用。真实 SQLite SQL-count 回归先在相同逐卡实现上得到2次单卡查询失败，再由批读通过；空progress、输入顺序、跨批重复ID、未知卡与损坏JSON检查通过。预编译后97项Rust测试、2项Windows desktop lib测试、locked workspace check、rustfmt及diff check通过。desktop检查覆盖真实文件、缺失／腐坏、未来到期、跳过和另一连接持写锁；fixture不是实播音频。仍有逐词key／asset查询、全候选文件扫描及跨阶段快照缺口，不宣称#26或#24完成；未运行新原生应用验收／性能矩阵，RTSS兼容性排除。

2026-11-04 #24 legacy 登记无变化快路径：真实 SQLite trace 回归证明相同 hash 批次改前仍执行 1 次 BEGIN，改后为 0；先按至多 100 个身份批量读登记，仅有变化时进入原立即事务并重新检查。替换提交失败保留旧 hash、成功更新及非法 hash 拒绝均通过。预编译后 96 项 Rust 测试、locked workspace check、rustfmt 及 diff check 通过。此改动减少热刷新写者争用，但未将 legacy 迁移移出队列路径，未实现选定版本、有界文件窗口或新的保留协议，也未作新原生验收；#24 仍未完成，RTSS兼容性排除。

2026-11-04 #24 存储队列锁竞争修复：新增真实文件 SQLite 回归，另一连接持有 `BEGIN IMMEDIATE` 时，已有当天位置的稳定队列刷新改前报 `database is locked`，改后成功且顺序一致。队列事务由 Immediate 改为 Deferred，稳定读不预占写者；首次位置／日切仍在同一事务写入，竞争升级失败保持可见。预编译后 96 项 Rust 测试、locked workspace check、rustfmt 和 diff check 通过；未运行新原生验收。桌面 legacy 登记仍写库，完整短快照／条件修订、有界窗口及版本保留协议仍待实现，不将本次修复计为 #24 完成。RTSS 兼容性继续排除。

2026-11-04 #24 队列查询部分优化：存储队列以一次 LEFT JOIN 读取卡片及 progress，并复用已读取的 position map；新卡缺 progress 仍按 New 处理。真实 SQLite 热队列 trace 回归在两卡输入上改前分别观察到 2 次逐卡 progress 查询及 2 次逐卡 position 查询，改后均为 0；`cargo fmt --all --check`、`cargo check --locked --workspace`、`pnpm rust:test:build` 和 `pnpm test:rust`（95 项）通过。桌面音频检查仍逐卡／词读取并扫描文件，热刷新仍取写事务；窗口、选定版本及保留协议未完成，未作原生性能或完整 #24 验收。用户决定 RTSS 兼容性不纳入 #24 验收，不再检查，历史异常不因此成为已修复。

2026-11-04 #24 双额度零修复：原生隔离 fixture 的 `native-s0-baseline.mjs ... gap-red` 改前 21 次均仅返回识义卡 `[1]`（exit 1），重建后 21 次均返回 `[1,2]`（exit 0）。原因是桌面层在两项额度为零时跳过听音校验，现交由存储层按日内学习资格裁决；校验仍使用既有全量路径。`pnpm rust:fmt`、`pnpm rust:check`、`pnpm desktop:build --no-bundle`、`pnpm rust:test:build` 和 `pnpm test:rust`（94 项）通过。此 fixture 使用仅含 Ogg 头的合成文件，不证明解码或播放；有界窗口、批量快照、选定音频版本及保留协议仍未完成，#24 不能据此关闭。

2026-11-04 #25 审查修复及最终复核：补齐固定基点的源码补丁与 16 文件校验清单，隔离 checkout 的 `--build-only` 通过，九个观察源码 hash 与历史一致；资源 CLI／实际合成入口的新目录保护和 60 秒子进程边界通过。最终独立 Standards 通过（0 项规范违反、1 项 P3 维护建议），Spec 通过（0 项可执行发现），S0 可闭票。干净修复快照重新通过 20 项 S0 回归和语法／格式检查；执行及冻结输入 hash 一致后，核对并复用此前冻结源码的 94 项后端测试、三组规模各 100 次热请求、100 次固定操作、六任务发布阶段及旧／新布局各 145 份完整解码证据。模型 2／4 后台相对延迟仍超过冻结预算，完整历史矩阵、50k 执行、其他平台及正式发行未重验；命令、原始失败及限制见 [审查修复记录](evidence/issue-25/fix-review.md)和[结果](evidence/issue-25/fix-results.json)。

2026-11-03 #25 S0：新增隔离观察程序、独立 raw-state oracle、竞争控制及冻结预算，产品行为未改。当前双额度零漏听音卡和热刷新写事务已复现；用户关闭 RTSS／切性能模式后重测万词原生 100 次热请求，p95 895 ms，未来 100 ms 目标未达。模型 2 后台＋1 交互的三次对照通过冻结预算，实际笔记／评分／缓存相对退化仍未通过。当前 Actor／resident／安全发布分段已补测；完整边界、命令、审查及后续负责票见 [S0 证据](evidence/issue-25/README.md)。这不代表 #24 新协议、其他平台、禁网新包或正式发行已验收。

2026-11-03 #24 万词取卡与 WebView2 跟进：最终固定 release 在 RTSS 关闭时，一万词全到期三次为 1,684.9／768.3／691.7 ms，通过本轮 2,000 ms 预算；同条件起始 HEAD 旧版为 15,821.2／7,478.0／4,561.1 ms，超标。采用有界并行完整音频检查及缓冲预分配，并修复满语音积压回滚建卡和腐坏缓存终止 supervisor。多个隔离转储把 WebView2 访问异常定位到 RTSSHooks64.dll + 0x1490af；环境变量及 bootstrap 绕过失败且已移除，RTSS 开启兼容性未解决。最终 94 后端、8 安全缓存、2 desktop 单元、87 浏览器及4原生清理检查通过；固定候选的15次启动、三轮真实合成／解码／播放和生命周期／迁移／定向重试均通过，测试后恢复 RTSS 且无任务进程残留。独立最终 Standards／Spec 审查受模型速率限制未完成，不能继承历史审查通过；其他硬件／平台、64 KiB／历史混合、长时及新包断网仍未测。详见[跟进报告](evidence/issue-24/followup-results.md)及[精简结果](evidence/issue-24/followup-results.json)。下方记录保留为历史证据。

2026-11-02 #24 桌面实施：V01–V05 开发前验证后，接入自动队列、分页批次、持久有界 CPU 任务及语义音频缓存／归属／GC 恢复。审查后补上当前卡播放失败重新生成、就绪音频重新核验、单词定向重试和单项建卡错误传播。最终 87 项浏览器回归、93 项后端测试及 Windows 安全缓存检查通过；新 release 的真实合成／完整解码／播放、取消／杀 worker／退出／重启和旧音频迁移证据分别记录。新二进制没有继承旧包断网／干净系统结论；长时休眠、其他平台和未来 F01–F05 保留未测／deferred。具体命令、失败修正和逐项边界见 [本轮报告](evidence/issue-24/desktop-results.md)及 [开发前结果](evidence/issue-24/preflight-results.md)。

2026-11-01 #24 性能测量与方案：使用新建合成SQLite及Windows缓存目录，对100/1,000/10,000生词、缓存有效/缺失/损坏、到期/额度/暂停/跳过作队列对照，并补测批量建卡和真实TTS模型复用。候选仅在隔离证据程序中执行，产品实现和用户数据未改。lint/typecheck/build、Rust格式/编译、预编译后70项后端测试及72项浏览器回归通过；逐词10,000词建卡触发60秒执行硬限并终止。其他硬件/平台性能未测，资格筛选部分探索时间受并发TTS影响，保留完整读取量及独立目录复用对照。具体推荐、实施步骤、逐次结果与边界见 [#24性能方案](evidence/issue-24/README.md)。

2026-11-01 PR #23 后续验证：用户指定基点 `210f8a3`，独立规范审查发现并发生成检查退化为有效缓存复用，已在并发调用前重新制造坏缓存并补测通过；规格审查无问题，复审后未解决发现为 0。此次前端 lint / typecheck / build、22 项生词本回归、预编译后 70 项后端测试及真实 Windows x64 缓存修复 / 并发生成 / 实播 / 重启恢复通过。同一 `39fa8a5` 的 PR / push CI 共 20 项通过；文件 symlink 因权限跳过，未重跑断网验收及完整平台实机检查。详见 [后续独立验证](evidence/pr-23/README.md#2026-11-01-后续独立验证)。

2026-11-01T18:06:02Z 按用户明确选择关闭 PR #23，未合并；远端分支保留，main 未变。本次测试补强与验证记录尚未提交或推送。

2026-11-01 PR #23 复核：修复批量加入复习被坏语音缓存阻断的问题，复用原生生成命令的校验、有效缓存复用及损坏替换。新增回归先失败后通过；22 项生词本测试、72 项完整浏览器回归、70 项后端测试、重建后 71+4,096 原生 / 实际 WASM 对照与 Windows x64 原生批量修复 / 实播 / 重启检查通过。原生快照确认进度与暂停状态保持；普通权限下执行，未施加网络限制。原 HEAD 的 PR / push CI 各 10 项通过，含四目标编译；实机与正式发行门槛保持。详见 [PR 复核](evidence/pr-23/README.md)。

2026-11-01 #22 收尾：用户确认 macOS 验收留待后续执行，暂不阻塞继续开发；复核受审源码未变，没有发现其他阻塞问题，Windows x64 / 实际 WASM 的 M2 验收完成，按用户授权关闭 #22。macOS 两目标编译及实机仍未测，既有 macOS M1 blocked 清单和 M5 四目标正式发行门槛继续保留。完整验证和用户实测范围见 [收尾报告](evidence/issue-22/review-2026-11-01.md)。

2026-11-01 完整验证 #22：用户本轮确认应用在断网、全新安装的 Windows 中可用且功能正常，已纳入用户实测证据。两个独立代码审查未发现确定的新增缺陷；本轮前后端、71 项浏览器 E2E、70 项后端测试、真实资源打包、实际原生/WASM 的 71+4,096 向量、Windows ARM64 编译，以及重新完成 Tauri 构建后的原生综合/语音/排序均通过。缓存 junction 和四项原生清理检查通过；新包工作进程在禁网下生成音频。新包自动化未限制网络，macOS 两目标编译与其他架构实机仍未测，macOS M1 与 M5 门槛保持；失败尝试、修正、包哈希和完整边界见 [本轮完整报告](evidence/issue-22/review-2026-11-01.md)。下方较早记录保留为历史证据。

用户确认此前 `issue-22-anki-limits` 包在干净 Windows 离线环境通过听音卡评分、失败后重试和移动后队列及额度恢复。原包哈希与体积、用户报告范围和剩余平台限制见 [#22 证据](evidence/issue-22/README.md)。下方保留历史记录，不代表用户实测尚未发生。

后续播放状态修复通过 lint、typecheck、build、严格 Clippy、71 项浏览器 E2E 和新 Windows x64 包的原生综合及语音检查；浏览器使用模拟 IPC，原生检查未限制网络，文件符号链接检查因权限跳过。新包本身尚未在干净系统断网复测，包信息见 [#22 证据](evidence/issue-22/README.md)。

后续错误提示修复后，完整浏览器回归 70 项通过；真实语音资源打包测试、预编译后的 60 秒后端测试、实际 WASM 的 71 + 4,096 向量、Windows ARM64 编译及新包原生隔离检查通过。新包与用户实测包只有主程序不同，新包尚未断网或在干净系统复测；其具体哈希、体积和平台边界见 [#22 证据](evidence/issue-22/README.md)。

闪卡每日限额更新：`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build` 和 `pnpm test:rust` 通过，后端仍使用 60 秒硬超时。存储测试覆盖新卡和复习上限、跨日学习优先、日内重复、开关、失败回滚、重启和撤销。设置页的两项浏览器测试通过；完整浏览器回归 69 项通过、1 项失败：音频失败测试期待模拟错误 `speaker unavailable`，实际界面显示通用“播放失败”，单独重跑仍失败。

Windows x64 完整语音 portable 包通过隔离原生评分、播放、失败重试、设置开关、重启、移动和撤销检查，使用合成数据库副本；本轮未限制网络或在干净系统测试。包为 `target/issue-22-anki-limits/Lexique-0.1.0-windows-x64-portable-speech.zip`，SHA-256 `da10581a345fdefc802b41e6747fd0cb48f3dcbe924c933229a4c0684e8d6f92`。#22 保持开放。

2026-10-31：闪卡队列改为统一直接显示和连续复习；新卡按首次成功评分逐卡计入额度，超额卡片在后续学习日保留。后端完整测试及 Windows x64 最终候选的隔离原生检查通过，包含双卡连续评分、额度和音频失败；未限制网络，也未在干净系统复测。包及验证细节见 [#22 证据](evidence/issue-22/README.md)；该范围不代表已实现 Anki 全部队列行为。

2026-10-31：按用户复测决定取消同词评分后的暂缓；两卡继续独立排程并分别计入额度。后端完整测试通过，包括同日双卡评分及暂停、重启和撤销；Windows x64 新候选原生隔离检查确认识义评分后听音卡出现并播放。该检查未限制网络，干净系统复测仍待完成；候选包及范围见 [#22 证据](evidence/issue-22/README.md)。下文保留此前同词暂缓规则的历史验证。

2026-10-31：词典及生词详情新增单词测试播放按钮。`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check`、预编译后的 `pnpm test:rust` 和 `speech-button.spec.ts` 通过；真实 Windows x64 便携包在普通权限下验证了两个页面的合成与播放结束、非法输入拒绝、词典播放不创建生词，以及既有复习回归。第一次原生重跑 WebView 会话在合成中意外关闭，原因未确定；第二次完整通过。新包回读 1,072 文件，ZIP SHA-256 `701016cac4d6a5fef4a3469ed2bf48c6f4f4cf027b1c8439068d45095bd907da`。本轮未验证禁网或干净系统，不改变 #22 状态。

## M2 集成验收（issue #22，未完成）

2026-10-30：Windows x64 原生组合、真实语音及实际 WASM 等检查和包体计量见 [#22 证据](evidence/issue-22/README.md)。后续诊断在禁网 AppContainer 的实际 `speech_generate` 中确认错误发生于缓存硬链接发布。新文件现通过从锁定目录句柄取得的路径执行不覆盖移动；禁网原生诊断构建成功生成并回读 9,555 字节 Ogg，再次调用成功，隔离数据库表内容不变。普通权限七项缓存回归通过，受限环境六项通过、junction 创建项因权限跳过；重解析点、防目录重定位、并发不覆盖和替换失败保留旧音频见 [修复记录](evidence/issue-22/cache-fix.md)。禁网播放全流程、完整离线系统依赖体积、macOS 编译和其他目标运行仍缺证据，完整 M2 尚未通过。

同轮移除诊断标记并重新构建后，普通权限下的原生播放、慢速重播、生成失败保留旧音频、重新生成及重启恢复通过。没有将普通权限实播等同于禁网实播。

## M2 下次复习时间排序（issue #21）

2026-10-30：生词本按已学习卡最早原始到期时间排序，已加入但未学习的记录随后，未加入的记录最后，同组按词头稳定排序。评分和加入复习后刷新列表；排序偏好保存并恢复。来源为 [#9 的 D4](https://github.com/zardonc/lexique/issues/9)。

- `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build` 后 `pnpm test:rust`：通过，后端执行保留 60 秒限制。SQLite 测试覆盖双卡不同到期、同时间、未学习、暂停、搜索及数据库重开。
- `pnpm test:e2e`：Edge 66 项通过，包括评分后列表刷新和新排序选项。首次并行测试期间修改源文件触发热重载，4 项失败；代码稳定后完整重跑通过。
- `pnpm desktop:build --no-bundle` 和 `node apps/desktop/e2e/native-review-sort-check.mjs target/issue-20-sense-20261030 target/release/lexique-desktop.exe target/issue-21-native-20261030-b`：Windows x64 隔离新数据库中两个单词真实评分后按不同到期时间重排，重启恢复通过；测试进程已停止。

2026-10-30 补验：SQLite 测试通过公开评分接口生成隔离数据库，两个单词的识义卡同一时间到期；其中一个单词的听音卡较晚到期，另一个已学习单词的到期时间位于两者之间。暂停双卡并将两项额度设为 0 后，原生窗口仍按 `avion`、`zèbre`、`bonjour` 排序，未学习和未加入记录随后；搜索筛出两个同时间记录后和重启后顺序一致。先以 `LEXIQUE_NATIVE_REVIEW_SORT_FIXTURE` 指向不存在的新文件运行 `cargo test --locked -p lexique-storage --test vocabulary review_due_sort_uses_earliest_card_and_survives_reopen_and_pause -- --exact`，再运行 `node apps/desktop/e2e/native-review-sort-check.mjs target/issue-20-sense-20261030 target/release/lexique-desktop.exe target/issue-21-native-fixture-20261030-c target/issue-21-review-sort-fixture-20261030-c.sqlite3`。脚本读取两卡真实进度并断言到期关系，测试进程已停止，未使用用户数据。

其他平台留待后续，不阻塞本票；撤销、暂停及批量选择的最终组合由 #22 补验。浏览器测试使用原生接口 fixture，不证明原生持久化。

## M2 批量管理与暂停（issue #19）

2026-10-29 独立验收：审查 `18feb64...058c18e`，未发现确定的规格缺陷或规范违规；双卡创建在自动加入和手动加入处重复，属于维护性风险。补充公开存储测试验证暂停后恢复仍遵守新卡额度、听音不可用过滤及同词暂缓。复跑 `pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build` 后 `pnpm test:rust`（57 项，执行硬 60 秒限制）及 Edge `pnpm test:e2e`（57 项）均通过。Windows x64 release 重新构建后，以先前创建的合成数据库副本运行 `native-management-check.mjs`，设置、暂停、队列过滤、重启、恢复和新收藏自动建卡通过。

2026-10-29：schema 7 增量保存单词级暂停；自动加入偏好默认关闭，仅在新建生词事务中建卡。批量操作逐词报告结果；卡片已创建但语音失败与建卡失败分开显示。暂停和恢复不修改进度，评分入口与队列均检查暂停，撤销评分不改变后续暂停状态。

- `pnpm lint`、`pnpm typecheck`、`cargo fmt --all --check`、`cargo check --locked --workspace`、`pnpm desktop:build --no-bundle`：通过。构建使用仓库 pnpm 缓存及本机 Python 3.12；保留既有 Rollup 注释和 Rust 硬链接回退警告。
- `pnpm rust:test:build` 后 `pnpm test:rust`：通过，执行保留硬 60 秒限制。真实 SQLite 测试覆盖默认偏好、新建与重复收藏、暂停后撤销及重开、拒绝暂停评分和恢复。
- `pnpm test:e2e`：Edge 57 项通过，覆盖批量选择、排序和搜索、逐词失败重试、保存与语音失败的独立反馈、暂停音频重试及评分资格刷新；界面测试使用原生接口 fixture，不证明原生存储。
- `node apps/desktop/e2e/native-management-check.mjs`：Windows x64 release 和隔离数据库副本验证原生设置、暂停、队列过滤、重启、恢复，以及新收藏自动建卡和重复保存。测试未触碰用户库，进程已停止。

原生脚本未验证模型实际生成或播放音频、禁网、真实批量部分失败及其他目标平台；语音失败与批量部分失败由浏览器 fixture 覆盖。旧库迁移测试使用构造的 schema，不能代替历史版本二进制升级测试。完整 M2 与发行验收仍属于 #22 和后续里程碑。

## M2 评分撤销（issue #18）

2026-10-29 独立复核：以用户确认的 `75ba287...59620bb` 为基点分别执行规范与规格审查，未发现确定的实现缺陷；补齐规格审查发现的测试缺口。公开存储检查现在验证评分后保存的完整笔记记录与设置在撤销后保留，以及两个 SQLite 连接中的旧撤销目标拒绝覆盖后续评分。界面新增新卡 / 分钟卡 / 长期卡撤销后继续评分，以及重载后保留撤销重试身份。检查与限制见 [复核记录](evidence/issue-18/closeout-2026-10-29.md)。例句编辑尚属 #20，本票不声称已验证其撤销交互。

补测提交前复验：后端预编译后 53 项通过，保留硬 60 秒执行限制；Edge 完整 49 项通过。lint、typecheck、build、Rust 格式和 locked workspace 编译及文档本地链接检查通过。

2026-10-29：隔离 Windows x64 原生窗口通过评分、重启、撤销和继续评分；检查使用合成数据库副本，不触及用户库。存储回归覆盖新卡、分钟步骤、长期评分、重启、提交失败、重复撤销、跨学习日及 UTC 到东京的额度归属。Edge 45 项通过，包含响应丢失和明确拒绝后的重试；浏览器替身不证明原生持久化。lint、typecheck、build、Rust 格式与 workspace 编译通过；后端先预编译再执行全套测试，保留 60 秒超时。Windows 原生无 bundle 构建及隔离演示通过。

旧版本评分可能只保存队列数字位置，无法可靠重建已变化的原顺序。用户同意此时撤销进度和额度、按当前规则重建队列，并提示顺序可能变化；构造的 schema 5 文件升级、跨日撤销及重启重试通过。该旧库不是由历史二进制生成，原生旧快照、跨时区失败路径及其他目标平台尚未实机验收；不据此宣称 M2 或发行就绪。

## M2 每日设置与复习队列（issue #17）

2026-10-29 验收复核：规范和规格审查发现队列检查延长未播放音频的缓存寿命，以及评分前的数值位置不足以支持后续撤销恢复。修复后，Windows 原生隔离测试确认队列检查不更新访问时间、实际音频读取会更新访问时间，设置和两张队列卡重启恢复；存储回归确认评分事务保存评分前的卡片顺序。此前两项检查均先复现失败。复核后 `pnpm lint`、`pnpm typecheck`、`pnpm build`、`cargo fmt --all --check`、`cargo check --locked --workspace`、`pnpm desktop:build --no-bundle`、预编译后 `pnpm test:rust`（43 项）通过；Edge 42 项在修复前通过，修复未改前端行为。真实撤销及保留后续编辑仍由 #18 验证。完整队列快照随评分次数和队列长度增长，尚未测量大词库成本。

2026-10-29：schema 5 增量保存每日设置及队列顺序；分钟卡优先，新旧卡按实际额度穿插，并在评分事务中保存队列上下文。音频不可用的听音卡不阻塞识义卡；播放失败可跳过而不评分。

- `pnpm lint`、`pnpm typecheck`、`pnpm build`、`cargo fmt --all --check`、`cargo check --locked --workspace` 和 `pnpm desktop:build --no-bundle`：通过。构建保留既有 Zod / Rollup 注释警告和 Rust 增量缓存硬链接回退警告。
- `pnpm rust:test:build` 后 `pnpm test:rust`：43 项通过，包含固定时间下的额度、等待、同词暂缓、混排、上调额度及数据库重启恢复；测试执行保留 60 秒上限。
- `pnpm test:e2e`：Edge 42 项通过，包含设置保存失败和听音播放失败后跳过；浏览器使用原生接口 fixture，不证明原生持久化。
- `pnpm wasm:build` 后 `node scripts/check-wasm.mjs`：WASM ABI 实际执行通过，不作为排程一致性验收。
- `node apps/desktop/e2e/native-queue-check.mjs`：Windows x64 release 在隔离合成数据库副本上启动真实窗口；通过原生 IPC 保存设置，重启后设置及一张队列卡保持一致。测试进程已停止，未修改用户学习数据。

本次原生检查未覆盖多卡混排、原生播放失败或禁网；多卡顺序由 SQLite 测试覆盖。跨重启撤销属于后续 #18，其他平台和发行验收尚未验证。构建使用 Node.js 24.22.1 和 Python 3.14.10；资源准备输出中的 Python 3.12.13 是既有缓存清单的生成版本，不代表本次执行版本。

## M2 单卡评分与事务恢复（issue #16）

2026-10-29：schema 4 增量保存卡片进度、评分前状态、排程结果和评分上下文。识义卡翻面及听音卡成功播放并翻面后可评分；同词暂缓、每日额度、到期和时钟倒退在资格查询及评分事务内检查。失败保留操作身份以便重试，明确拒绝可刷新状态。此前 #15 尚无复习队列，完整队列及撤销分别由后续工单实现。

- `pnpm lint`、`pnpm typecheck`、`pnpm desktop:build --no-bundle`、`cargo check --locked --workspace`、`cargo fmt --all --check`：通过。
- `pnpm rust:test:build`、`pnpm test:rust`：通过，包括事务失败回滚、重试、时区变化、额度和同词暂缓测试；测试执行沿用 60 秒上限。
- `pnpm scheduling:build`、`pnpm test:scheduling`、`node scripts/check-wasm.mjs`：通过；71 个固定向量及 4096 个校准向量的原生与 WASM 结果一致。
- `pnpm test:e2e`：Edge 37 项通过；浏览器测试模拟原生接口，不证明原生持久化。
- `node apps/desktop/e2e/native-rating-check.mjs`：Windows x64 release 隔离副本中，真实窗口翻面并评分，重启后显示未到期；原生 IPC 回读进度、同操作重试及同词卡暂缓均通过。使用 #15 测试数据库副本，未修改用户学习数据，测试进程已停止。

原生界面本轮仅实测识义卡的“记得”路径；其他评分、听音门槛及失败路径由自动化测试覆盖。其他平台、完整复习队列、撤销和发行验收不在本次验证范围。

## M2 单个生词双卡与原生语音（issue #15）

2026-10-29 人工验收补记：用户确认交付音频无问题，新生成 `école` 的听感通过。下文“待用户确认”保留为技术验收时的记录；完整桌面禁网、连续 24 小时及其他平台等限制不因此改变。实现提交为 `e544dd9`，下一条主线为 #16 的四档评分、真实排程与事务恢复。

2026-10-29：#15 的实现及 Windows x64 技术验收已完成。schema 3 增量保留真实 schema 2 生词记录的完整公开内容，不批量建卡；加入复习通过立即事务创建两卡，重复及重启重试保持身份。听音卡接入真实 Supertonic 3 / 目标 48 kbit/s Ogg Opus，缺失和失败可重试，识义卡不受语音失败影响。卡面、机器合成标识、0.6 倍重播、播放请求取消、七天缓存清理和持久诊断已接入。

| 检查 | 结果 |
| --- | --- |
| `pnpm lint` / `pnpm typecheck` / `pnpm build` | 通过；保留 Vite 对依赖 PURE 注释的警告 |
| `pnpm test:e2e`，已安装 Edge | 28 项通过，其中复习界面 10 项；包含关闭后重开取消旧播放、成功重播后再次加入复用音频 |
| `pnpm rust:test:build` 后 `pnpm test:rust` | 29 项通过；预编译独立，执行阶段硬 60 秒超时保持不变 |
| `cargo fmt --all --check`、锁定离线全 workspace Clippy / 编译、`pnpm desktop:build --no-bundle` | 通过；保留增量缓存硬链接回退复制警告 |
| `pnpm wasm:build` 后 `node scripts/check-wasm.mjs` | 实际 WASM ABI 运行通过，schema 版本为 3；不当作新增 FSRS 验收 |
| `pnpm test:resources` / `pnpm test:tooling`，配置真实语音输入 | 7 项资源及 12 项工具检查通过，语音打包集成项未跳过 |
| `pnpm test:speech:cleanup`，配置最新 release | 4 项 Windows 原生检查通过：启动清理、占用 / 无关 / 非规范名保留、目录联接保护、锁协调、无 stderr 的持久诊断及重启重试 |
| `node apps/desktop/e2e/native-speech-check.mjs …` | 真实 WebView2 播放、正面隐藏、翻面不重播、0.6 倍重播、跳过及两卡 / 生词 / 音频重启恢复通过；损坏缓存、并发生成及失败 / 成功替换通过 |
| 便携包及独立音频解码 | 新语音开发 ZIP 165,205,335 字节，逐项校验 1,072 个文件；新 `école` 音频经 opusinfo / opusdec 确认有效，留给用户试听 |

测试使用隔离的合成生词库，没有修改用户学习数据；任务启动的测试进程已关闭。规范与规格两项代码审查未发现剩余缺陷，之前的播放失败标志、持久日志和废弃临时文件问题已修复并通过回归。命令、哈希、截图与试听文件见 [#15 完整证据](evidence/issue-15/README.md)。

限制：新音频的主观听感由用户确认；本轮原生窗口未施加网络限制，不能把实播结果描述为完整桌面禁网验收，既有 #14 禁网证据单独保留。缓存文件符号链接实测因权限跳过，目录联接保护已通过；连续运行 24 小时触发、跨进程同时生成、长时间播放清理及不支持硬链接的文件系统未测。其他平台、干净机器及 M5 完整版 / Lite 发行仍待后续；评分 / 排程持久化属于 #16。

### #15 实施过程（2026-10-28，历史）

以下“未完成”和“待验证”描述保留为当时的过程记录，当前结论以上节为准。

本轮补充 Windows x64 语音开发包入口：固定资源和编码器校验后打包，归档内容、许可、CRC 及不含 `Lexique-data` 的集成检查通过；损坏清单会失败并保留已有文件，原无语音打包测试 7 项通过。复习界面新增播放失败后再次加入的重新生成路径，浏览器完整测试 26 项、`pnpm lint`、`pnpm typecheck`、`cargo fmt --all --check`、桌面 `cargo check` / Clippy 和 Rust 测试通过。Windows 原生清理测试单独运行 3 项通过；并行运行时两项因 WebView2 临时日志尚未释放导致测试目录清理报错。

开发包隔离副本通过真实桌面 IPC 验证：损坏缓存可重新生成，同一进程内并发生成返回一致结果，禁用运行库后重新生成失败且旧文件不变，恢复运行库后可替换。测试使用独立测试数据库并保留音频供用户试听。现读取完成即释放音频文件句柄，播放使用内存中的副本；跨进程同时生成及长时间播放期间的清理仍需原生验证，24 小时定时触发尚未实测。开发包不是正式发行验收，实际音质由用户试听确认。

识义卡和听音卡翻面共用摘要、缺例句提示及按需展开的笔记和来源；听音卡缺少展开内容的回归测试先失败，修复后 `e2e/review.spec.ts` 的 5 项通过。`pnpm typecheck`、`pnpm lint` 和 `pnpm desktop:build --no-bundle` 通过；release 构建保留 Vite 对依赖注释的警告。

后续缓存恢复切片：界面调用 `speech_cached` 恢复音频，重复加入时复用已有音频；Edge fixture 的复习卡 6 项通过，`pnpm typecheck` 与离线 `cargo check --locked --workspace` 通过。缓存原生重启、并发、重解析点和不支持硬链接的文件系统尚未验收；目前无七天清理，不得视为 #15 完成。

本次接入 Windows 启动及每 24 小时的七天清理，并保留已读取音频的文件句柄直至进程退出。Windows release 的隔离启动测试 2 项通过：过期音频删除，新文件、占用文件及无关文件保留；语音目录指向目录联接时不清理目标。`cargo fmt --all --check`、`cargo check --locked --offline --workspace` 和 `pnpm desktop:build --no-bundle` 通过；编译保留缓存硬链接回退警告。24 小时周期、清理失败重试、生成 / 播放过程中的并发和完整发行资源仍未验收。

随后新增隔离失败路径：语音目录不可用时应用仍初始化，错误写入标准错误；修复目录后重启可清理过期文件。Windows 原生清理测试共 3 项通过；`pnpm rust:test:build` 后 `pnpm test:rust` 的 29 项测试通过，执行阶段保留 60 秒硬超时。24 小时周期、实际生成 / 播放期间并发和完整发行资源仍未验收。

继续补充缓存缺失后的恢复测试：已有两卡且音频缺失时，再次加入触发语音生成并显示可用，识义卡仍可见。Edge 中 `e2e/review.spec.ts` 7 项通过，`pnpm lint`、`pnpm typecheck` 通过；此测试模拟原生接口，不证明清理或真实播放。

Windows release 使用 `.tooling/issue-15-cleanup-retry-20261028/` 中独立测试库和开发暂存资源：启动时删除预置的过期音频，原生界面保留识义卡并显示听音卡待生成；再次加入后重新生成 6,709 字节的 Ogg，界面显示可用，数据库回读仍为原识义卡和听音卡 ID。打开听音卡后将测试文件访问时间设为八天前，第二个实例启动清理后文件仍在；测试进程已关闭。这不证明实际声音输出、禁网或标准发行包。

隔离目录 `.tooling/issue-15-native-cache-check/` 的 Windows x64 release 实测：打开既有测试词条并重新加入复习后，界面显示语音已生成，专用目录出现 9,311 字节的 `1.ogg`。关闭并保持启动会话存活后重启，不再次生成即可显示语音已生成；本次未测实际声音输出或断网行为。测试进程已关闭。

Windows x64 在 `.tooling/issue-15-native-check-20261028/` 使用独立数据目录启动 release 样例：首次窗口持续黑屏；以 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--disable-gpu` 重启后界面正常。通过真实原生接口查找并保存 `école`、创建两卡、生成语音；听音正面未显示词头，打开后未显示播放错误，翻面显示释义、缺例句提示和笔记来源入口。未测量实际音频输出，也未限制网络，不能据此声称原生实播或离线验收通过。测试进程已关闭，黑屏根因尚未确定。浏览器测试使用原生接口 fixture，不证明实际播放。音频缓存及重启恢复、七天清理、正式资源集成及发行许可仍未完成；本票不能验收或视为完成。

本文件保留各阶段历史结果；较早记录中“待验收”或“未完成”的描述以当时为准。#13 后续独立规格审查及 #14 最终准入决定分别见[收尾记录](evidence/issue-13/closeout-2026-10-28.md)和[语音证据](evidence/issue-14/README.md)。

## Windows ARM64 开发样例交叉构建

2026-10-26：在 Windows x64 主机交叉构建 `aarch64-pc-windows-msvc` release 成功；构建前端时 TypeScript 和 Vite 构建通过。使用 `scripts/package_portable.py --architecture arm64` 生成开发样例并校验 10 个包内文件，ZIP 为 4,904,286 字节，SHA-256 `afcc8733be720dc66c35b8b964dc913e970e84b3c0522650ce2f7967dab1af8b`；包含现有词典小样，不含 TTS 或个人运行数据。七项隔离打包测试和两项构建参数测试通过。实际 ARM64 启动、WebView2、词典与语音均未验收，该包不是正式发行或 Lite 版。

2026-10-28 收尾复验：`pnpm test:tooling` 的两项构建参数及七项隔离打包测试通过；回读已有 ZIP 的 SHA-256、CRC 和清单中九个文件哈希均匹配。未重新构建或在 ARM64 设备上执行该样例。

日期：2026-10-24。此文件只记录本仓库骨架检查，不继承历史原型的通过结论。

## 可重复检查

| 范围 | 命令 / 证据 |
| --- | --- |
| 前端约束 | `pnpm lint` / `pnpm typecheck` / `pnpm build` |
| 浏览器 | `pnpm test:e2e`；三语、导航、主题、收纳、手机宽度、页面错误；报告与截图输出到忽略目录 |
| SQLite | `pnpm rust:test:build` 后 `pnpm test:rust`；重复初始化保留数据、高版本拒绝、迁移失败回滚 |
| Rust | `pnpm rust:fmt` / `pnpm rust:check`，CI 额外运行 Clippy |
| WASM | `pnpm wasm:build` 后 `node scripts/check-wasm.mjs`，实际装载并调用编译产物 |
| 原生目标 | CI 的 Windows / macOS × x64 / ARM64 `cargo check` |

## 早先骨架检查结果

本机 Windows 验证：`pnpm lint`、`pnpm typecheck`、`pnpm build`、Rustfmt、WASM release 编译与实际执行检查均通过。使用已安装的 Microsoft Edge 运行 2 项完整浏览器 E2E，通过；检查产生桌面与手机截图，结束后测试服务已停止。

SQLite 集成测试的本机预编译未通过：环境缺少 MSVC `link.exe`，因此没有执行后端测试，也没有宣称原生桌面已启动或已构建成功。对应集成测试与四目标原生编译将在 GitHub Actions 中运行，实际状态以该提交的检查结果为准。

构建显示 Zod 依赖的两条 Rollup 注释解析警告；构建退出码为 0，未关闭或降级警告。pnpm 11 构建脚本白名单已使用 `allowBuilds`，只放行 esbuild。

## Node.js 安全升级后的环境复核

复核日期：2026-10-24。

- 现有 nvm-windows 1.2.2 将 Node.js v24.15.0 升级并切换至 v24.22.1 x64；`nvm current`、`node --version` 和 `C:\Program Files\nodejs` 链接均确认生效。该版本为 [2026-10-21 官方安全更新](https://nodejs.org/en/blog/release/v24.22.1)，修复高危 DNS / TLS / Brotli 等问题；旧版本仍留在 nvm 中，不再是当前版本。
- 新 `node.exe` SHA-256 为 `d702daa815eabbff763c7d3808e235cf031cf2ca70211b56847bc72f51e240e5`，与官方发布值一致；Authenticode 显示 OpenJS Foundation 签名有效。
- npm 11.19.1、Corepack 和仓库锁定的 pnpm 11.25.0 可用。`pnpm install --frozen-lockfile`、`pnpm lint`、`pnpm typecheck`、`pnpm build` 均退出 0；锁文件未改变。构建仍有上述两条 Zod / Rollup 注释警告。
- 使用已安装 Edge 执行 `pnpm test:e2e`，2 项通过；仅验证界面骨架与浏览器开发服务。
- `tauri info` 确认 WebView2 155.0.4283.62；未检测到 MSVC / Windows SDK，PATH 中没有 Rust / Cargo / rustup。在用户 `.rustup` 中直接执行遗留二进制得到 Rust / Cargo 1.91.1，未满足项目锁定的 1.99.1，且该工具链没有 WASM 目标。因此未运行当前原生构建、SQLite 后端测试或 WASM 重建。
- 正常权限下 npm、Rust 1.99.1 manifest 和 crates.io 官方端点均返回 HTTP 200。受限工具环境会出现 DNS 错误，不能据此判定主机断网。

上述缺项已在下面的原生环境补齐中处理；保留此段检查时的结果，以区分升级前后证据。

## 原生开发环境补齐与实测

日期：2026-10-24。使用官方安装器，rustup 安装器 SHA-256 与官方值一致，Build Tools 安装器 Microsoft 签名有效。Build Tools 安装退出码为 0，无需重启。

| 工具 | 已安装版本 / 组件 |
| --- | --- |
| rustup / Rust / Cargo | 1.29.2 / 1.99.1 / 1.99.1；项目工具链自动生效，用户 PATH 已加入 `.cargo/bin` |
| Rust 组件 | rustfmt、Clippy；`wasm32-unknown-unknown`、`x86_64-pc-windows-msvc`、`aarch64-pc-windows-msvc` |
| Microsoft Build Tools | Visual Studio 2022 Build Tools 17.14.42；MSVC 14.44.35207，包含 x64 / x86 和 ARM64 工具 |
| Windows SDK | 10.0.26100.0 目标头文件、库及资源编译器 |
| 既有运行环境 | Node.js 24.22.1、pnpm 11.25.0、WebView2 155.0.4283.62 |

实测通过：

- `pnpm rust:fmt`。
- `cargo clippy --locked -p lexique-core -p lexique-storage --all-targets -- -D warnings`。
- `pnpm rust:test:build` 与 `pnpm test:rust`：3 项存储集成测试通过；0 项单元 / 文档测试不计作额外测试通过。
- `pnpm wasm:build` 与 `node scripts/check-wasm.mjs`：实际编译、装载并调用当前版本 ABI；不代表 FSRS 验收。
- `pnpm rust:check`：普通终端环境无需手动加载 VS Developer Shell 即可通过；当前旧会话临时补入新安装的 Cargo PATH。
- `cargo check --locked --workspace --target aarch64-pc-windows-msvc`：Windows ARM64 编译检查通过，未在 ARM64 硬件运行。
- `pnpm --filter @lexique/desktop exec tauri build --debug --no-bundle`：x64 调试程序成功构建，包含前端生产构建；仍有前述两条 Zod / Rollup 注释警告。
- 实际启动 `target/debug/lexique-desktop.exe`，原生窗口加载 `http://tauri.localhost/`，显示“本地存储已就绪”；用户应用数据目录创建 12,288 字节的 `lexique.sqlite3`，文件头检查通过，标准错误日志为空。测试窗口正常关闭，数据库保留；这不代表笔记业务的重启恢复验收。
- `tauri info` 的环境项全部通过；`vswhere` 确认 x64、ARM64、SDK 组件已注册，安装完整。

重新打开终端后会读取持久化的 Rust PATH；旧终端或继承旧环境的 Codex 进程可能需要重启。开发命令仍为 `pnpm desktop`。本轮不修改应用业务代码或锁文件；安装器与临时日志位于已忽略的 `.tooling/`。

## M0 资源小样探查

日期：2026-10-24。详情与来源见[资源小样调查](resource-feasibility.md)。这是独立资源探查，没有新增应用业务接口，也没有改变工程依赖或项目锁文件。

- 从用户指定的 mdx.mdict.org 获取 328,668 字节的 MDX 1.2 样本；头部长度 / ADLER32 校验通过。隔离 Cargo 工具固定 `mdictlib = 0.2.8` 并启用 LZO，编译退出 0；逐条解码 18,085 条正文并完成真实查询，执行退出 0。原始 HTML 未被执行。内容再分发许可尚未核实，不能默认随包发行。
- FreeDict 法英 0.4.1、法中 2025.11.23 的 Dictd 包下载成功，本地 SHA-256 已记录。标准库脚本只读取归档、不提取执行；全部索引行的偏移 / 长度检查及正文 UTF-8 解码通过，分别得到 8,505 / 10,947 条词条记录。未对照官方发布校验值，未完成结构化转换或准入。
- Python 首次输出受终端 GBK 对 `œ` 的显示限制失败；显式 `-X utf8` 后重跑成功，源文件没有改写。完整脚本、断言、源包和日志保存在忽略目录中。
- 已读取 FreeMdict 指定目录及两个子目录，尚未下载其大型全集或 MDD。TTS 仅核验官方文档和模型元数据，没有下载权重、生成 / 播放音频或接受 Pocket 的访问条件。
- 用户确认 TTS 拆为三票后，七份任务模板、父规格引用及依赖检查通过。已发布为 [#1](https://github.com/zardonc/lexique/issues/1) 的七张原生子任务 #2–#8，均为 open / ready-for-agent；GitHub 逐张回读正文与本地批准稿一致，父规格正文未变。原生依赖仅为 #8 blocked by #2，父页面显示七张子任务且只有 #8 为 blocked。页面凭证已保存；本轮没有执行这些任务的功能实现。

## 未包含的验收

应用尚未接入真实词典、完整变位、TTS、FSRS、第三方接口、Google 授权、Sheets 同步或浏览器学习流程；没有验证完整离线资源包、签名安装器、四架构安装或生产运行。独立资源解码和 CI 原生编译检查也不能替代这些验收。

## M0 默认词典小样准入（issue #2）

日期：2026-10-24。本票新增独立资源构建 / 查询入口，不改变上述应用接入边界。完整来源、原始许可、覆盖缺项、查询契约、体积和重建步骤见 [FreeDict 法中小样](../resources/freedict-fra-zho-2025.11.23/README.md)。

- 已从 FreeDict 官方获取法中 2025.11.23 原始 TEI 源包及发布 SHA-512，实算一致；保留未改动源包、包内 CC BY-SA 3.0 正文、Karl Bartel / FreeDict / WikDict / Wiktionary / DBnary 归属与转换、再分发说明。源码 MIT 不覆盖词典数据。
- Python 3.12.13 / SQLite 3.50.4 将全部 10,947 条记录转换为只读查询的 SQLite，保留 10,777 个原始键、同键记录及完整原始词条片段。先前 Dictd 的 10,589 个不同规范化索引键不等于原始词头数。`vacances` 存在；`sommes`、`yeux`、`chevaux` 等缺项未补造；弯撇号不改写为 ASCII。
- `pnpm test:resources`：6 项通过；包含经公开查询逐条比对所有源记录的元素 / 属性 / 文本、真实重音 / 撇号 / œ / 中文、多记录、无结果、错误 / 损坏 / 篡改资源、校验失败、保留既有输出和用户库、查询前后资源不变、连续两次生成逐字节一致。此前每条新增行为均先观察对应检查失败，再实现通过。
- `python -X utf8 scripts/dictionary_sample.py build .tooling/dictionary-admission/result`：通过；公开查询已实际读取生成库。构建及查询只使用本地输入，不调用网络。源包 464,676 字节、TEI 4,346,160、SQLite 5,062,656、完整压缩资源载荷 1,341,112、安装载荷逻辑字节 5,551,649；详细 SHA-256、计量组成和环境限制在小样记录 / `report.json`。
- `pnpm lint`、`pnpm typecheck`、`pnpm build`：全部通过；保留既有两条 Zod / Rollup 注释警告。没有新增应用依赖或改变锁文件。
- `pnpm rust:test:build` 后 `pnpm test:rust`：3 项存储集成测试通过，原有硬性 60 秒执行限制不变。受限环境报告增量缓存硬链接失败后复制的警告，未抑制；本票未修改 Rust 源码。
- `pnpm test:e2e`：受限环境中首次运行卡住，已明确终止本次 Playwright 及其 Vite 子进程树，未当作通过；正常权限下使用 Edge 重跑，2 项通过，Playwright 管理的开发服务已停止。这验证既有界面回归，不证明原生词典集成。
- 本票源码 / 文档差异和本地 Markdown 链接检查通过。上游 `COPYING` 保持字节原样；`git diff --check` 对其第 2 行 `=======` 标题误报冲突标记，另报告原始结尾空行。这两项作为保留第三方许可原文的已知例外，其余本票差异检查通过。
- 独立规范审查与规格审查各 0 项问题。新增 Windows / Linux / macOS 资源测试 CI 配置，远端尚未运行；本机只验证 Windows x64。未新增或重建 CodeGraph 索引。

本次准入限于该固定开发小样及其附带分发义务，不表示完整默认词典、桌面查词 #8、原生 / 四架构运行、首装断网安装或正式发行已验收；未更改用户学习数据库，也未冻结全部后续资源格式。

## M0–M1 原生小样离线查词（issue #8）

日期：2026-10-25。此节更新上述“应用尚未接入真实词典”的历史边界：现在仅固定 FreeDict 法中小样已接入原生窗口；完整默认词典、笔记、变位、TTS 与发行验收仍未完成。系统、版本、资源 / 可执行文件哈希、禁网方法、逐项观察与原生截图见 [Windows 验证证据](evidence/issue-8/README.md)。

- `pnpm lint`、`pnpm typecheck`、`pnpm build`：通过；保留既有两条 Zod / Rollup 注释警告。
- `pnpm test:e2e`：4 项通过，包含浏览器明确边界、平台 IPC 响应校验、真实来源字段、无结果 / 缺失 / 损坏 / 查询失败清除旧结果，以及既有三语、主题、导航与手机宽度回归。IPC 替身仅用于浏览器边界检查，不作为原生成功证据。
- `pnpm test:resources`：7 项通过；新增重复准备仅复用已验证生成物、损坏时失败且保留原件的检查。源包、内容与转换的既有完整比对仍通过。
- `pnpm rust:fmt`、`pnpm rust:check`、`cargo clippy --offline --locked -p lexique-core -p lexique-storage -p lexique-dictionary --all-targets -- -D warnings`：通过。受限文件系统的缓存硬链接警告仍可能出现，未抑制。
- `pnpm rust:test:build` 预编译后 `pnpm test:rust`：2 项词典集成测试与 3 项存储集成测试通过；执行约 1.5 秒，既有硬性 60 秒执行限制保留。覆盖真实 SQLite / 原始拼写 / 多记录 / 无匹配 / 注入字符串 / 无效输入 / 缺失 / 损坏 / 读取失败 / 替换恢复；逐字节确认资源和既有用户库不变且没有 SQLite sidecar。
- `pnpm desktop:build --debug --no-bundle`：通过。原生窗口在无互联网能力的 AppContainer 中首次启动并完成真实查词，应用和 WebView 后代令牌已核查；正常关闭退出 0 后在同等禁网环境重启，查询相同词条成功。原生资源错误分支已实际替换本次生成副本验证，结束后恢复原哈希，用户库哈希不变。
- TDD 记录：公开 Rust 查询入口先编译失败，准备入口先导入失败，页面先因查词输入缺失失败；实现后通过。损坏资源带匹配测试哈希的回归先得到错误分类，补充 SQLite 文件头校验后通过。浏览器 IPC 测试曾因缺少实际 `isTauri` 标志进入预览，修正测试的系统边界后通过。
- 独立规范审查 0 项、规格审查 0 项；差异及本次 Markdown 本地链接检查通过。验证启动的应用均已退出，Playwright 管理的服务已停止；既有未提交调查文档保留且未纳入本次提交。

这次只证明本机 Windows x64 开发构建的小样查询；没有重跑其他平台运行、完整词库 / 三语覆盖、WASM、安装器、缺 WebView2 的离线依赖安装、笔记恢复或正式发行。原生查词不接受用户资源路径、不执行原始 HTML；仅新增本地 main 窗口的查词命令，没有开放文件、shell、HTTP 插件或远程窗口权限。CI 已为资源准备与 Rust 词典测试补齐配置，本票提交尚未在远端执行。

## Windows portable 交付（issue #8 补充）

日期：2026-10-25。本节补充前述 debug 验收：Windows release 现按用户要求构建免安装 portable ZIP，运行数据、WebView profile、临时文件及框架配置 / 缓存 / 日志均定位到 `.exe` 同级 `Lexique-data/`。来源、尺寸、最终二进制与 ZIP 哈希、截图及逐项观察见 [portable 交付证据](evidence/issue-8/README.md#windows-portable-交付补充)。

- `pnpm desktop:portable`：通过；locked release 构建，无安装器，10 个交付文件逐项回读校验，ZIP 为 4,972,902 字节。重复打包和只遗留 `.zip.sha256` 均明确拒绝覆盖；旧交付保留。
- `pnpm lint`、`pnpm typecheck`、构建中的 `pnpm build`：通过；`pnpm test:resources` 7 项、`pnpm test:e2e` 4 项通过。保留原有 Zod / Rollup 注释与终端颜色环境警告。
- `pnpm rust:fmt`、`pnpm rust:check`、`cargo clippy --offline --locked --workspace --all-targets -- -D warnings`：通过；入口修正后再次通过格式与全 workspace Clippy。保留受限文件系统缓存硬链接复制警告。
- `pnpm rust:test:build` 后 `pnpm test:rust`：2 项词典与 3 项存储测试通过，执行仍受硬性 60 秒限制。
- 原生回归先确认旧构建不生成 exe 同级数据库；最终 ZIP 在带中文 / 空格路径、不同工作目录、外部 WebView 环境变量覆盖条件下禁网启动并查询成功。关闭退出 0 后整目录移动、同等禁网重启仍可查词并退出 0；实际应用及两轮各六个 WebView 后代令牌已检查。无法创建便携目录时退出 101，不改旧库、不回退；旧用户库哈希和旧 WebView 文件元数据保持不变。
- 独立规范审查发现校验 sidecar 可被覆盖，规格审查发现继承的 WebView 数据目录可逸出；两项已修复并以公开打包入口 / 实际 native 进程验证，独立复查各剩余 0 项。差异、链接与远端 CI 结果在交付时另行核对；原有未提交的资源调查文档保持原样。

这仅交付 Windows 11 x64 小样 portable，不证明签名、缺 WebView2 的干净机器、四目标发行、完整资源、笔记或同步。操作系统自己的诊断 / 安全记录不受应用目录配置控制；程序不写系统安装目录，不自动迁移旧 AppData。验证启动的原生进程和 Playwright 服务均已关闭。CI 已新增 `windows-x64-portable` ZIP 产物；远端结果见 issue #8 最终交付记录。

## M1 生词记录与独立笔记（issue #10）

日期：2026-10-25。此节更新上述笔记未实现的历史边界：Windows x64 开发构建现已完成三层记录、显式保存、幂等重试、版本冲突、搜索排序与重启恢复。完整命令、哈希、故障观察及截图见 [M1 验证证据](evidence/issue-10/README.md)。

- `pnpm lint`、`pnpm typecheck`、`pnpm build`，Rust 格式 / workspace 编译 / Clippy，以及 WASM 编译与实际装载均通过；既有警告保留。
- `pnpm rust:test:build` 后 `pnpm test:rust`：15 项通过，包含真实文件库重开、并发 / 幂等 / 冲突、写入与提交失败、增量迁移；执行硬限仍为 60 秒。资源检查 7 项、Edge E2E 13 项通过。
- 最终 locked debug 构建在 AppContainer 禁网环境真实重启，身份、来源、摘要、换行多语言笔记和排序偏好恢复。原生关闭三种选择及保存失败不退出均实测；词典缺失 / 校验失败时仍可编辑保存笔记，摘要不变。测试仅使用隔离副本，原始资源和已有学习数据保留。
- 独立审查的未确认保存保护与 macOS 菜单 Quit / Cmd+Q 问题已修复并复查。macOS Dock Quit 仍可能绕过未保存提示，须在该平台验收前处理；macOS 专属代码未在本机编译或运行。

本轮仅 Windows x64 开发构建验收；其他架构 / 平台、远端 CI、release portable 重打及正式发行未验证。没有新增草稿、删除、FSRS、同步、TTS 或服务。验证进程均已关闭；本轮开始前的文档编辑未纳入本次实现提交。

## M1 Windows 复盘修复与 macOS 阻塞

日期：2026-10-25。Windows 可执行的复盘项已修复：公开原生构建入口默认 locked，portable 复用同一入口；独立打包测试与构建参数测试接入 CI，交付说明更新 M1 笔记能力。新包输出到隔离目录，旧交付与既有学习数据保留。详见 [Windows 后续证据](evidence/issue-10/windows-follow-up.md)。

- 工具测试 7 项、资源检查 7 项、Edge E2E 13 项、预编译后的 Rust 测试 15 项通过；lint / typecheck 与 release 内嵌前端生产构建通过。后端执行硬限仍为 60 秒。
- Windows x64 locked release portable 成功生成并逐项校验；真实禁网窗口验证 Alt+F4、标题栏关闭、继续编辑、保存失败不退出、恢复数据库后重试，以及多语言笔记与排序的重启恢复。Windows ARM64 workspace 编译通过，但无该架构实机运行证据。
- macOS 专属编译、菜单 Quit / Cmd+Q / Dock Quit 及原生数据恢复集中标记为 **blocked — 等待 macOS 执行环境**。退出矩阵、已知 Dock Quit 缺陷与解除阻塞条件见 [macOS 清单](macos-m1-blockers.md)。Windows 结果不替代其验收。

本轮未推送、未运行远端 CI；没有验证 macOS / Windows ARM64 实机、缺 WebView2 干净机器、签名或正式发行。验证仅使用隔离合成数据，原有未提交文档修改保持原样。

## M2 固定 FSRS 与原生 / 实际 WASM（issue #13）

日期：2026-10-26。共享核心候选使用固定 `fsrs-rs 6.6.2` 官方默认参数执行四档评分、初学 / 重学步骤与日历排程，不含优化或间隔扰动。Windows x64 原生 CLI 和无宿主导入的实际 WASM 通过同一公开入口执行，最终一致性准入 **blocked**：两个合法反例出现一天排程差异。来源、许可、完整命令、输入契约、误差与产物体积见 [#13 证据](evidence/issue-13/README.md)。

- 首轮 69 个固定向量及 4,096 个固定种子校准向量通过；独立审查扩大输入后发现浮点误差跨过取整边界。反例已加入固定集，最终 71+4,096 对照有 2 项严格排程不一致，`pnpm test:scheduling` 退出 1 并保留完整报告；没有放宽日期 / 整数间隔比较或将失败改为通过。
- 5 项核心集成测试、既有 15 项 Rust 测试通过；先 `pnpm rust:test:build`，再执行 `pnpm test:rust`，硬限仍为 60 秒。lint / typecheck / build、Rust 格式、workspace check / Clippy、资源 7 项、工具 7 项及 Edge E2E 13 项均通过。
- Windows ARM64 workspace 编译通过，尚无实机运行证据。本机 Python Store 别名失效导致首次资源准备 / workspace check 失败；仅在验证进程中将已有 Python 3.12.13 目录加入 PATH 后重跑通过，没有修改全局设置。首次 WASM 构建暴露上游随机数依赖限制，最终使用其明确报错的 unsupported 后端；实际产物没有宿主导入。

未接入学习数据存储、评分 UI 或 TTS，未更改数据库 schema。#13 保持未通过，依赖它的后续集成继续阻塞；没有换库、补丁替换上游算法或改变已确认取整规则。TTS 仍由 #14 单独准入，生成后需人工试听校验。macOS 实机、Windows ARM64 实机、远端 CI、完整离线资源及发行仍未验证；本次不据此关闭 M2 或解除其他里程碑门槛。

### Issue #13 数学兼容修复

日期：2026-10-26。本节更新上段历史阻塞结论。优先检查依赖与开发环境后，以零第三方依赖的最小程序确认 Windows / WASM 的标准 `exp` / `powf` 相差 1 ULP；固定包哈希、隔离 target 重建、Debug / Release 及 Rust 1.91.1 交叉检查没有发现应用代码、缓存或配置导致偏差的证据。完整假设、探针与原失败结果见 [诊断](evidence/issue-13/math-diagnosis.md)。

保留 FSRS 6.6.2 原公式与官方参数，显式 vendored 补丁只将标量调度路径的数学函数统一为固定 libm 0.2.16，关闭其默认 features；源码审计仅 manifest / model.rs 与官方包不同。模型标识为 `fsrs-rs/6.6.2+libm-0.2.16`，新增回归拒绝未打补丁的历史版本。当前 Windows x64 release 原生 / 实际 WASM 的 71+4,096 向量通过、记忆差为零，原两条反例继续要求整数排程严格相等。Rust 格式、workspace Clippy、预编译后 21 项 Rust 测试和 Windows ARM64 workspace 编译通过。

本次未改 UI，未重跑前端 / E2E 或重打 portable；macOS / ARM64 实机、远端 CI 仍未运行。没有修改用户数据、迁移存储或集成 TTS；#14 的语音准入及人工试听仍独立保留，不能据此宣称完整 M2 通过。上游标准数学的独立诊断命令仍在本机退出 1，这是刻意保留的原因复现，正式 `pnpm test:scheduling` 已通过。

### Issue #13 验收收尾

2026-10-28：五项技术验收通过。重新构建 Windows x64 原生 / 实际 WASM，71 + 4,096 条向量排程严格一致、记忆差为零，产物哈希与既有机器报告相同。锁定安装、lint / typecheck / build、Rust 格式 / workspace check / Clippy、预编译后 24 项 Rust、7 项资源、9 项工具和当前工作区 18 项 Edge E2E 通过；runner 硬 60 秒限制不变，Windows ARM64 仅编译通过。

独立规范审查无需处理问题；独立规格子审查三次限流失败，由主代理完成逐项规格复核，未冒称独立审查通过。完整来源 / 依赖回读、命令与限制见[收尾记录](evidence/issue-13/closeout-2026-10-28.md)。本次只提交 #13 文档，保留已有 #14 编辑；不改用户库、不启动后续实现。远端 CI、macOS / ARM64 实机及发行验收仍未运行，当前分支未推送。Playwright 服务已停止。

## M2 单词离线语音探针（issue #14）

2026-10-27：历史语音验证包固定的 Python 3.12.10 缺少后续安全修复，已将 Supertonic 准备脚本和 CI 改为 Python 3.14.10；旧包仅留作历史证据。v7 六项打包检查及三项失败路径检查通过，受限进程实际生成并调用播放 38 条音频；远端 CI 与干净机器未验证。版本及限制见[试验记录](evidence/issue-14/supertonic-trial.md)。

本机使用 v7 的 Python 3.14.10 另运行 `test_dictionary_sample.py` 和 `test_package_portable.py`，各七项通过；这不代替 CI 的其他系统运行。旧 Kokoro 探针的历史资源清单仍指向 Python 3.12.10，不应作为当前安全发行材料。

同日从 v7 ZIP 解压副本在受限 Windows x86-64 进程新生成 38 条 WAV 并调用播放，逐文件哈希匹配，前后联网探测均被拒绝。Eigen 5.0.1 官方源码归档哈希与上游声明一致，但实际 wheel 使用的 Eigen 版本及分发义务仍未确认；见[试验记录](evidence/issue-14/supertonic-trial.md)和[许可说明](evidence/issue-14/supertonic-licenses/ATTRIBUTION.md)。

2026-10-27 用户反馈试听 v7 生成音频，男女声均正常；未逐项说明文件、设备或速度，不能据此宣称全部 38 条逐条验收或干净机器已验证。

同日核验 Eigen 3.4.0 官方源码归档 SHA-256 与上游声明相同；该归档包含 LGPL 文件，并提供 `EIGEN_MPL2_ONLY` 编译限制。实际 wheel 采用的版本、源码范围和编译选项尚未证明，不能据此认定其发行义务已闭合。

2026-10-27：补充固定 CPython 3.14.10 官方许可文档中的 Expat 和 Unicode 通知，v7 缺失该文档的回归检查失败，v8 六项打包检查通过。NumPy wheel 元数据所列 17 项许可文件在 v7 中均存在；CPython 的 `libtommath.dll`、OpenSSL 归属以及 sherpa-onnx wheel 的实际构建依赖仍需核查，v8 尚未实播。详见[许可说明](evidence/issue-14/supertonic-licenses/ATTRIBUTION.md)。

同日 v8 准备目录在受限进程重新生成并调用播放 38 条 WAV，前后联网探测均被拒绝；没有从 ZIP 解压运行，也未人工试听 v8 样本。

2026-10-27 用户反馈 v8 生成音频的男女声均正常；未逐项说明试听文件、设备或播放速度。

同日复核 `libtommath.dll`：CPython 配置将其关联 Tcl/Tk，但嵌入包中未发现 Tcl/Tk DLL 或根目录 PE 文件的直接导入。官方 `cpython-bin-deps` 的同名 DLL 与嵌入包的 DLL 大小及 Git blob 均不同，不能按相同二进制认定；动态加载及确切来源仍未排除或确认。详见[许可说明](evidence/issue-14/supertonic-licenses/ATTRIBUTION.md)。

后续复核证实上述文件差异来自官方 Authenticode 签名：验证签名有效，去除证书表并还原 PE 相关字段后与 CPython 上游二进制 Git blob 一致。Tcl 源码的 LibTomMath 许可加入 v9，新增检查在 v8 失败、v9 六项通过；该记录不证明动态加载情况或全部运行库义务。后续 v9 准备目录的生成与播放见下方当前状态。

日期：2026-10-26。Kokoro v1.0 int8 / ff_siwis、kokoro-onnx 0.6.1、eSpeak NG 1.52.0
组合在 Windows x64 的受限禁网进程中完成 17 个准确输入的真实生成、有效 WAV 回读及同步
Windows 播放调用。完整独立 Python 运行包也重跑通过，不借用开发虚拟环境或预生成音频。
模型、声线、前端、运行库、对应源码、许可与下载校验清单、可试听音频和性能报告见
[#14 证据](evidence/issue-14/README.md)。

准入仍 **blocked — 待修正后的完整样本试听验收**。用户认可声音可继续评估，并要求先修复
孤立 y；已将其词汇读音显式修正为 /i/，保留原前端音素、修正标记与前后音频。
播放 API 成功不证明声学输出
或法语质量，未知词 G2P 推断也不代表正确发音。首轮两项短句因前端分隔符被严格拒绝，
已保留失败证据并显式处理；其他未知音素继续报错，不静默丢弃。

完整压缩 / 安装量及依赖明细见该票 measurements；单独语音包不使用 WebView2，不能据其体积
推断正式桌面首装总量。缺 VC++ 的干净机器、其他三个目标、产品语音 IPC / UI 及 M5 未验收。
18 项 Python、lint / typecheck / build、21 项 Rust、71+4,096 调度向量、工具与 13 项 Edge E2E
回归通过，具体命令和环境失败重跑见 [检查记录](evidence/issue-14/checks.md)。未改用户库或产品依赖。

## Piper 语音偏好设置

2026-10-26：新增三语设置页，选择法语女声／男声、正常／慢速，默认女声／正常；通过受限桌面 IPC 保存到现有 SQLite 元数据。不存在的配置使用默认值，非法配置保持错误。无 schema 迁移、新依赖、学习数据重写或音频删除。规则见[语音偏好](speech-preferences.md)。

- `pnpm lint`、`pnpm typecheck`、`pnpm build`：通过。首次 lint 发现测试夹具复杂度超限，提取默认回复后复验通过。
- `pnpm rust:test:build` 后 `pnpm test:rust`：23 项通过，执行保持硬性 60 秒上限；新增 2 项覆盖默认值、数据库重开恢复、其他偏好保留、非法字段和损坏配置。
- `cargo fmt --all --check`、`cargo check --locked --workspace`：通过，包含 Windows x64 桌面命令与权限生成。
- `pnpm test:e2e`（本机 Edge）：17 项通过，新增 4 项覆盖保存／重新进入、失败重试、非法响应／重新读取和三语手机布局；桌面与手机截图已检查。
- 首次受限环境浏览器检查无法连接本机服务，已停止并在允许回环连接的环境重跑。初版顺序回复夹具被 React 严格模式的重复读取消耗；改为持有保存值的夹具后通过。没有据此修改生产读取行为。

浏览器测试模拟 IPC，不证明原生窗口完整端到端链路；Rust 测试证明实际 SQLite 文件的重开恢复。未重打 portable 或做原生窗口交互、其他平台运行、TTS 合成／播放／缓存、慢速倍率听感校准。偏好设置可用不表示模型已获默认包再分发准入或完整 M2 已通过。


## Piper MLS 双说话人准入与偏好兼容

2026-10-26：替代模型选择 `fr_FR-mls-medium`，源说话人 `3698/F` → 推理编号 `1`、`1840/M` → `0`。依据固定官方模型许可指引、从零训练模型卡及 MLS 来源，按 CC BY 4.0 路径继续准入；[补查记录](evidence/issue-14/replacement-admission.md)明确许可解释边界，[原始材料](evidence/issue-14/mls-licenses/ATTRIBUTION.md)保留来源、署名、全文和哈希。不是完整引擎 GPL 分发义务或正式发行验收。

设置保存稳定的 `female`／`male`，兼容旧 `siwis`／`tom` 对应的男女声及原语速；没有数据迁移或音频删除。新增回归先复现旧模型标识泄漏（断言失败），再加入 Rust 反序列化别名并通过。

- `pnpm lint`、`pnpm typecheck`、`pnpm build`：通过。
- `pnpm rust:test:build` 后 `pnpm test:rust`：24 项通过；硬性 60 秒执行超时保持，首次编译独立。
- `cargo fmt --all --check`、`cargo check --locked --workspace`：通过；仅文件系统硬链接缓存回退复制警告。
- `pnpm test:e2e`（本机 Edge）：17 项通过；设置页的选择、保存失败、重新进入和响应校验沿用既定边界。
- 原始许可归档 SHA-256、模型权重／配置哈希与上游固定快照校验通过。

独立合成探针及四组合结果见[试听页](evidence/issue-14/mls-samples/listen.html)。正常时长系数 `1.0`、慢速 `1.3`，两档均保留模型声学噪声 `0.333`、将时长扰动 `noise_w_scale` 固定为 `0`。校准后 72 个 WAV 有效，36 对样本逐条慢速更长；女声／男声总时长倍率为 `1.276`／`1.275`。同一受限进程前后各两次联网探测返回 WinError 10013，72 次同步 Windows PlaySound 调用完成。首轮及校准轮合计生成播放 144 次；不把播放调用完成当作人工听感验收。首轮默认时长噪声产生部分慢速样本反而更短，不能据总时长断言通过速度验收；保留原始报告作校准对照。裸文本 `y` 仍为字母名，另有显式 `[[i]]` 音素对照，不能把该对照当作未改文本的正确合成。

未接入产品 TTS 合成／播放／缓存，浏览器 IPC 模拟不等于原生完整链路；未重打 portable、计量最终整包或运行其他三个目标。双声线音质、慢速清晰度及显式 /i/ 听感仍待人工验收。


### MLS 人工验收失败

2026-10-26：用户实际试听上述四组合，确认全部不是正确法语词读音，而是混乱人声且音质不佳。撤回 MLS 候选，不认定 TTS 质量准入或 #14 完成。72 个有效 WAV、36 对时长检查及播放成功只是容器／调用证据，未覆盖真实可懂度；后续替换需重新试听。原始失败样本和报告保留，不以调速校准通过覆盖人工否决。


### Supertonic 3 替代小批筛查

2026-10-26：MLS 已因人工试听失败撤回。Supertonic 3 int8 / F1 女声、M1 男声 × 正常 1.0／慢速 0.8，在禁网受限 Windows x64 进程生成、回读并调用播放 26 个 WAV；前后联网探测均为 WinError 10013。12 对法语样本逐条慢速更长；不认定声音质量或完整 #14 验收通过。固定资源哈希、原始许可证、模型／代码许可区分见[执行记录](evidence/issue-14/supertonic-trial.md)。

语言参数原生绑定 getter 返回副本：CLI 断言先复现失败，再改完整字典赋值、保留断言并重跑通过。Whisper tiny 本地对 28 个样本作识别对照，支持 MLS 目标句偏离严重及新组合例句有所改善；短词、y／i 识别不稳定，不代替人工。ASR 归一化的重音／œ 自检先失败后修复，最终全量对照通过运行。仅本地试验环境新增两个 sherpa-onnx 包，未改产品依赖。

本轮未再改前端／Rust 源码；沿用本轮此前 lint、typecheck、build、24 项 Rust 及 17 项 Edge E2E 通过记录。独立脚本校验、音频哈希与浏览器试听页另行检查。未重打 portable、未通过完整包体／四平台／实际产品音频链路；短词与 y 的质量及人工试听仍是明确门槛。

补充检查：26 个试听控件在浏览器均可加载有效时长且没有自动播放；独立逐文件哈希、PCM、12 对时长、许可证原始字节及本地链接检查通过。手写改动通过 Git 空白检查；逐字归档的 CC BY 全文与 Piper VOICES 原件各自带末尾空行，保持上游字节及哈希，不为消除该提示修改原文。

### 慢速与字母名试听候选

用户确认原英语与法语音频可用，要求慢速更慢，并倾向单独字母 `y` 使用字母名。本轮通过 `probe_supertonic.py` 在 Windows x64 受限进程生成并回读 32 个 WAV，包含男女声、正常 `1.0`、候选慢速 `0.6`、英语及 `i grec`；32 次同步播放调用完成，前后两次网络探测均为 WinError 10013。逐文件 SHA-256 核对通过；16 对相同输入的慢速时长均大于正常速度，试听页 17 个本地引用均存在，`git diff --check` 通过。[报告与试听](evidence/issue-14/supertonic-slower/listen.html)记录本轮结果。

`0.6` 和 `i grec` 的听感尚待用户确认；此试验没有实现产品 TTS、字母语境识别或音频缓存，也没有完成原 #14 全量样本和跨平台验收。

后续用户要求播放时变速：试听页常速和慢速使用同一个正常生成的音频，慢速播放倍率设为 `0.6`。设置保存原有 `normal`／`slow` 值并明确显示倍率；这不表示应用已经具备语音生成或播放能力。前述 `speed=0.6` 合成样本仅作历史记录保留。

验证：`pnpm run lint`、`pnpm run typecheck`、`pnpm run build` 通过；Windows Edge 下 `pnpm --filter @lexique/desktop exec playwright test e2e/speech.spec.ts e2e/speech-playback.spec.ts` 的 5 项通过，覆盖设置保存恢复、失败处理及试听页同文件的实际播放倍率。试听探针的 Python 语法检查通过；未为调速重新生成音频。

用户随后确认 `0.6` 倍播放清晰自然，`i grec` 可作为单独字母 `y` 的读音；该确认不扩展为完整单词集、产品合成与播放或发行验收。

完整输入补测：Windows x64 禁网受限进程下运行探针，原定 17 项、英语和字母名分别由男女声以正常速度生成并同步调用播放，共 38 个 WAV；网络探测前后各两次均为 WinError 10013，峰值工作集 314,765,312 字节。逐文件 SHA-256、原始输入顺序及倍率核对通过，削波计数均为零。浏览器检查[试听页](evidence/issue-14/supertonic-full/listen.html)的 38 个控件，切换慢速后播放倍率均为 0.6，资源未报缺失。CLI 对缺失资源及已有输出目录均非零退出，已有输出被保留。完整样本的读音仍需人工试听；独立候选的完整发行包、其他平台及产品链路仍未验收。

用户随后确认完整音频样本没有问题。使用现有 FFmpeg 7.1 将 38 个常速 WAV 分别编码为 Ogg Opus 24 和 48 kbit/s（libopus、voip），共 76 个文件。原始文件共 5,467,662 字节，两种 Opus 分别共 145,852 和 286,705 字节，节省 97.33% 和 94.76%。所有文件均解码为非静音 PCM，重采样回 44.1 kHz 的帧数与源文件相差 0 至 1 帧。浏览器逐个加载 76 个 Opus 文件并成功以 0.6 倍播放一个 24 kbit/s 文件；[试听对照](evidence/issue-14/supertonic-opus/listen.html)供人工比较音质。未验证其他平台的播放器，也未将编解码接入产品或确认 FFmpeg 随产品分发的许可。

用户最初确认上述 Opus 24 和 48 kbit/s 的音质可接受。2026-10-27 进一步复听后，用户明确指出 24 kbit/s 在同一句内声音时轻时响，48 kbit/s 没有这一问题，并确定应用新生成语音默认采用 Ogg Opus 48 kbit/s；此前优先评估 24 kbit/s 的建议不再适用。新设备试听常速 / 0.6 倍慢速播放正常，但产品编码与其他目标平台兼容性、发行许可仍未验证。

追加 CLI 回归：4 项通过，包括在受限 Windows x64 进程重新生成并播放 38 个音频，以及缺失资源、损坏资源和既有输出的失败检查。运行库 wheel 已按 PyPI 摘要核对；六个候选原始下载文件合计 196,958,331 字节，但完整桌面包及许可尚未核算，详见[追加记录](evidence/issue-14/supertonic-trial.md)。

### Supertonic 独立验证包

2026-10-27 当前状态：v9 准备目录在受限 Windows x86-64 进程生成并调用播放 38 条音频，用户确认 v9 声音正确；反馈未逐项列出试听文件、设备或播放速度。v9 补充 LibTomMath 许可，六项打包检查通过，ZIP 为 159,650,967 字节，解压逻辑大小为 240,989,324 字节；并非从 ZIP 解压后执行。本票剩余的来源和再分发准入缺口见[当前准入决定](evidence/issue-14/README.md#当前准入决定)。完整桌面包体和其他三个目标实机验证留待后续发行验收，不因其未完成阻塞 #14。

后续在不生成音频的前提下增加 hclust 许可及版权说明，并构建 v11 验证包。v11 与 v9 的模型及运行时逐文件哈希一致，包 CRC、六项打包检查及四项无音频探针检查通过；真实合成测试按用户要求跳过。v11 ZIP 为 159,653,525 字节，解压逻辑大小 240,995,571 字节，哈希及差异见[试验记录](evidence/issue-14/supertonic-trial.md)。上游 wheel 的实际构建依赖、选项和量化发布物的完整转换来源仍未证实，不能据此宣称 #14 通过。

进一步补充 Darts 和 ThreadPool 上游通知及模型静态对照后，v15 ZIP 为 159,665,936 字节、解压逻辑大小 241,018,108 字节，1,048 个文件的清单及 CRC 检查通过；与已试听的 v9 有 1,016 个模型和运行时文件哈希一致。六项打包检查、四项无音频探针检查及五项模型比较测试通过，真实合成项按用户要求跳过。比较仅支持部分同名权重具有数值关系，未证明完整模型转换及 wheel 的实际构建依赖；详见[试验记录](evidence/issue-14/supertonic-trial.md)及[静态对照](evidence/issue-14/supertonic-static-comparison.md)。#14 的资源准入仍未完成。

2026-10-28：按用户提供的研究资料补充 Eigen 5.0.1 上游源码归档中的 MPL、BSD 及许可概览原文，并将其加入资源来源清单；归档和 24 项许可材料的 SHA-256 校验通过。打包失败路径测试四项通过，两个需要现成包的检查本次跳过；未重建 v15、未生成或播放音频。源码许可证据不能证明 wheel 使用的 Eigen 版本或其完整依赖，资源准入仍待核实。

同日补齐 Eigen 两版候选许可，构建 v16：ZIP 159,715,206 字节，解压逻辑大小 241,154,340 字节，1,060 文件；CRC 和六项打包检查通过，1,016 个模型 / 运行时文件与 v9 哈希一致。四项无音频探针检查、五项静态比较测试通过；真实合成按用户要求跳过。OpenSSL 两个 DLL 与固定 CPython 二进制依赖逐字节相同；其全部第三方通知和 sherpa-onnx wheel 实际依赖仍未完整审计，见[许可记录](evidence/issue-14/supertonic-licenses/ATTRIBUTION.md)。

同日固定提交的独立源码 checkout 完成 Windows x64 Release C API 构建；编译日志保留 C4804、C4068 警告。新 DLL 的 `.text` 哈希和 `.rdata` 长度与 v9 不同，不能作为已试听 wheel 的构建证明，亦未执行该新 DLL 的音频验证。构建依赖和日志见[受控构建记录](evidence/issue-14/controlled-build-20261028.md)；v16 不含该后续记录。

用户随后确认：接受 v9 wheel 构建证明缺失及量化校准过程未独立复现为 #14 已知限制，按候选依赖保守归档通知，并将 OpenRAIL-M 协议及机器合成披露纳入 M2 / M5 验收。v16-revised 包 159,725,647 字节、解压 241,177,527 字节、1,067 文件，六项打包、四项无音频探针及五项静态比较通过，1,016 个模型 / 运行库文件与 v9 一致；未再次合成音频。项目准入决定不等同完整依赖证明或正式发行法律批准。详见[准入记录](evidence/issue-14/README.md)。

2026-10-26：精简重复运行库后的 Windows x64 v2 ZIP 为 158,381,008 字节，解压文件逻辑总量 238,534,083 字节；1,026 项文件哈希及 ZIP CRC 通过。解压副本在受限进程重生成 38 条并调用播放，前后联网探测返回 WinError 10013；五项打包检查通过。完整产品体积、干净机器、其他平台及全部传递依赖许可仍未验收，详见[执行记录](evidence/issue-14/supertonic-trial.md)。

ONNX Runtime 1.28.2 DLL 与上游 MT Release 版本逐字节哈希一致，已收录其许可及第三方通知。加入许可材料的 v3 ZIP 为 158,414,965 字节、解压文件逻辑总量 238,868,060 字节，1,028 项清单哈希与 ZIP CRC 通过；v3 未重跑解压播放。其他依赖的许可仍需确认。

固定模型、运行时与许可材料的独立 Windows x64 验证包已构建：压缩 166,691,207 字节、文件逻辑总量 261,179,033 字节；ZIP CRC 和 1,031 项文件哈希通过。包内运行时在受限进程重生成 38 条并完成同步播放调用，前后联网探测均被拒绝。打包失败路径测试 4 项通过。命令、摘要和局限见[执行记录](evidence/issue-14/supertonic-trial.md)。

这不是完整桌面包，不包括系统 VC++、WebView2、词典或应用；未验证 ZIP 解压到干净机器、其他架构、完整传递许可及产品集成。完整版 / Lite 分发和 Lite 模型下载均尚未实现，#14 不宣称完成。

2026-10-27：补充 KissFFT 固定上游版权声明和 BSD-3-Clause 文本；Windows x86-64 v5 验证包 ZIP CRC、1,034 项清单哈希与五项打包测试通过，新增许可检查在 v4 先失败。v5 尚未实播，源码依赖声明不等于 wheel 的实际链接清单；详细数据见[执行记录](evidence/issue-14/supertonic-trial.md)。

2026-10-27：补充固定 kaldifst 和 OpenFST 许可、版权及作者文件；Windows x86-64 v6 验证包五项打包测试通过，新增文件检查在 v5 先失败。v6 未实播，实际二进制依赖与完整分发义务仍待核验；详细数据见[执行记录](evidence/issue-14/supertonic-trial.md)。

同日复测 v6 ZIP 解压副本：受限 Windows x86-64 进程新生成 38 条 WAV 并完成同步播放调用，音频哈希均匹配，生成前后两地址联网探测均为 WinError 10013。v6 新生成音频未获人工试听验收，实际二进制依赖和其他平台仍未核验；详见[执行记录](evidence/issue-14/supertonic-trial.md)。

同日用户确认 Windows ARM64、macOS x86-64 和 macOS ARM64 留待后续验证，不阻塞 #14；正式桌面发行仍须满足四目标要求。v6 Python 扩展及 C API DLL 自报同一 `2.0.1` 版本与 `af2d8d81` 源码提交前缀；完整依赖和发行许可不能由自报版本代替，详见[来源记录](evidence/issue-14/supertonic-licenses/ATTRIBUTION.md)。

2026-10-27：新增 portable 语音临时目录与定期清理的产品要求及后续接入验收项；当前没有产品语音生成或清理实现，本次不声称已验证文件存放、过期清理或移动后重试。macOS portable 路径与四架构实机验证仍待落实。

## 共享例句（issue #20）

2026-10-29：`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build` 和 `pnpm test:rust` 通过。存储测试覆盖例句保存、冲突、重试、历史操作兼容和请求字段校验。Windows x64 使用 `pnpm desktop:build --no-bundle` 构建后，通过 `apps/desktop/e2e/native-examples-check.mjs` 在合成数据库副本中编辑两条例句并重启，确认例句与复习卡进度恢复。

Obscura MCP 使用模拟桌面接口检查了识义卡展示；这不是原生卡片全流程验证。新增 Playwright 浏览器测试尚未运行，本机缺少对应的 Playwright 浏览器；未验证其他平台、完整 portable 包或真实音频播放。

2026-10-30 补充：例句组现可明确关联收藏时摘要中的一个释义；旧记录保持未指定，不推断原意。`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build`、`pnpm test:rust` 通过；使用项目 `target/playwright-browsers` 中的 Playwright Chromium、固定 UTC 时区运行 `pnpm test:e2e -- --workers=2`，63 项通过，覆盖两类卡的多义词选择。Windows x64 release 原生检查使用合成数据库副本，验证所选释义、两条例句及复习进度重启恢复。未验证其他平台、完整 portable 包或真实音频播放；浏览器测试使用模拟 IPC，原生重启检查不覆盖完整原生复习流程。

同日审查修复：新增或修改非空例句须选择释义，未关联的旧例句可原样保留并单独编辑笔记；冲突面板显示当前保存的例句释义。`pnpm lint`、`pnpm typecheck`、`pnpm build`、`pnpm rust:fmt`、`pnpm rust:check`、`pnpm rust:test:build` 和 `pnpm test:rust` 通过；固定 UTC 的 `pnpm test:e2e -- --workers=2` 64 项通过。浏览器测试使用模拟 IPC；本轮未重跑原生窗口、其他平台或真实音频播放。

后续修复：两类卡默认展示按顺序首个非空例句，并按该例句标记缺项；其余非空例句仍可展开。`pnpm lint`、`pnpm typecheck`、`pnpm build` 和固定 UTC 的 `pnpm test:e2e -- --workers=2` 通过（65 项）。浏览器测试使用模拟 IPC，本轮未重跑原生窗口或真实音频播放。

## TTS 模型生成的独立优化实验

2026-11-01：按用户要求脱离具体业务场景，使用现有 Supertonic 3 int8 / sherpa-onnx 2.0.1 / ONNX Runtime 1.28.2，在 Windows x64 / Ryzen 9 8945HS / 32 GB RAM 比较模型复用、推理线程、空转、共享并发、独立进程及合成步数。12 个性能目录、137 次配置轮次均在各自 60 秒硬限内完成；2,574 个 Ogg Opus 的身份、大小及元数据检查，2,538 个 PCM 的实际哈希及数值回读通过。2,124 个固定种子输出匹配可用串行参考（包括参考本身）；当前随机输出不作相等断言。7 项输入 / 坏资源失败检查通过，请求 CUDA 的现有包明确回退 CPU。

持续生成推荐一个常驻模型、2 推理线程、最多 12 路共享调用、关闭空转、保留 8 步。规范审查先复现并修正存活进程内存读取失败被忽略的问题，6 项回归通过；原始 122 轮保留历史采样限制，新增 15 轮使用失败即拒绝的采样确认。后者固定 24 词三轮中位数为 23.35 → 5.58 秒；完整进程为 25.85 → 9.84 秒，启动 / 预热收益单独解释。推荐组采样私有提交 / 工作集峰值分别为 1,220.2 / 600.9 MiB，提交量不等于驻留 RAM。12 路并非所有负载都严格最快，八进程本次热批量略快但私有提交约为共享推荐组的五倍；单条延迟优先的已测推荐是 4 线程串行。4 / 2 步分别有 1 / 11 个输入的 PCM 峰值超过满幅，人工音质未确认；没有采纳减少步数。

命令、逐轮时间、CPU / 同时采样内存、实际编码试听和限制见[模型生成实验](evidence/tts-generation/README.md)。本轮没有改应用 / IPC / 缓存 / 学习数据、增加依赖或替换运行库；没有重新运行 TS、Rust、产品原生 UI 或四平台发行验收，不扩大 #24 原有多硬件证据或既有离线 / 播放验收。

2026-11-01 追加单词缓存与 GPU 独立验证：公开词典 8,047 个合格单词中均匀抽取 128 个，男女声各生成一份，实际平均约 8.8 KB Ogg / 11.1 KB 本机文件分配量；单声线 1 万词约 88 MB 文件内容 / 111 MB 文件分配，两声线约 222 MB 文件分配，不含模型和文件系统元数据。应用仍只缓存单词，例句语音未实现，现有七天未访问清理策略未改。

隔离副本换入官方 sherpa-onnx 2.0.1 / ORT 1.28.2 CUDA 13 DLL 并提供固定 NVIDIA 运行库；RTX 4060 Laptop / 驱动 621.01 上四个子模型 profile 均出现真实 CUDA 节点，仍有 CPU 量化运算和复制。24 词、三轮交叉对照中，串行 CPU 28.19 → CUDA 12.85 秒，完整子进程 30.85 → 16.20 秒；12 路 CPU / CUDA 热批量均约 5.65 秒，GPU 没有稳定的额外批量吞吐收益，额外卷积参数亦无稳定优势。GPU 时间有波动，输出与 CPU 数值不同，人工音质未验收；实验 DLL 全量净增约 1.89 GB，不是最小产品依赖或最终包体。

38 个成功试验、893 个计量和 306 个预热 Ogg / PCM 的回读核验、504 个确认输出的重复一致性、CUDA 共享 / 串行对应哈希、发布归档和 NVIDIA 文件摘要通过；CPU-only runtime 请求 CUDA 的合法音频被 runner 明确拒绝为 GPU 成功，父 CLI 按预期退出 1。新增脚本自检及既有 6 项内存采样回归通过。完整记录见 [GPU 与缓存实测](evidence/tts-generation/gpu-cache.md)。本轮只新增实验脚本 / 证据并复用现有试验入口，未改变产品依赖、GPU 选择、缓存、学习数据或准入；TS、Rust、产品 UI、其他硬件 / 平台、首条冷启动 GPU 和正式发行未重跑。

## 普通主动式变位表达（#41）

2026-11-06：#41 后续补齐固定 Lefff 句法、助动词／代词专用准入、h/y 省音及有独立引用的罕见／历史词形。全部 7,826 个身份的 23 区块报告无缺失或未确认项：7,687 个普通动词准入，139 个仅保留源词形；过去复合时 7,681 个支持、145 个明确不可用。来源政策与不可用清单保留，不把单一词典遗漏视为语法缺陷。

22 项公开 CLI 测试、前端检查、锁定 Rust 编译／预编译后的 60 秒硬限后端执行、资源及工具测试通过。修正 `ayons chu` 多解释的测试选择器并补充罕见词形后，最终浏览器整套 105 项全部通过（54.9 秒）。Windows x64 发布构建及真实原生查找、23 区块、歧义高亮、性数备选、罕见／历史标签、明确不可用、资源失败与正常重启通过；学习数据、语音设置和选定音频字节保留。

完整来源、独立期待、命令和测量见 [#41 证据](evidence/issue-41/README.md)。数据库 123,875,328 字节仍低于 128 MiB 硬限；反查索引 17,252,352 字节超过旧 16 MiB 证据预算，完成资源使用显式 18 MiB 预算。最终首进程 CLI 1,737 ms 超过原 1,700 ms 预算，热测中位 1,453 ms；前版实测首进程曾达 3,297 ms，原测量一并保留；不将其标为全部延迟通过。依用户要求，本轮跳过新鲜离线包及其他 OS／架构验证，不宣布正式离线发行就绪。

## 离线英语释义（issue #42）

2026-11-06：FreeDict French-English 0.4.1 的实际固定来源、完整原文与 GPL-2.0-or-later 通知接入独立释义字段；动词标题与歧义候选均显示英语释义。7,826 个身份中 1,377 个有释义，共 1,953 义项；其余 6,449 个明确不可用，不影响变位表。普通／代词用法及来源义项独立保留，英语覆盖与 23 区块覆盖分别统计。

lint、类型检查、Windows x64 release／前端构建、Rust 格式／编译及预编译后的 138 项后端测试通过；后端执行保留 60 秒硬限。整套浏览器 105 项通过（50.6 秒），词典资源 7 项及构建／portable 工具检查通过；缺少独立验收的语音输入时跳过一项语音包集成检查。真实 Windows 原生窗口验证候选／标题释义、不可用状态、计数／导航、资源失败和正常重启，保留合成学习记录、进度、语音设置与选定音频字节。

24 项公开 CLI 测试通过（295.716 秒）；Git 暂存字节独立重建得到相同数据库。来源、结果及成本见 [#42 证据](evidence/issue-42/README.md)。数据库 124,735,488 字节低于 128 MiB 硬限；六次独立 CLI 进程均低于 1,700 ms 证据预算，首进程 1,642 ms，热测中位 1,645 ms，文件系统为热缓存。英语为部分覆盖。依用户要求跳过新鲜离线包及其他 OS／架构验收，不宣布正式离线发行就绪。

## 代词式表达与配合（issue #43）

2026-11-06：固定来源准入 2,955 个独立代词式身份，覆盖 2,954 个原形；7,826 个普通身份保留。适用 23 区块、人称限制和逐项排除报告无缺失／未确认项。主语配合、依宾语语境配合与不变分词分别展示；性数、vous／集合 on、en 和命令式备选可单独匹配。英语为独立部分覆盖：10,781 个身份中 1,493 个有释义，共 2,089 义项。

lint、类型检查、Windows x64 release／生产前端构建、Rust 格式／锁定编译及预编译后的 138 项后端测试通过；后端执行保留 60 秒硬限。整套浏览器 106 项通过（43.9 秒），词典资源 7 项及工具检查通过；一项需要独立语音资源的包集成检查跳过。真实 Windows 原生窗口验证普通／代词身份、语境标签、配合备选、23 区块、精确高亮、资源失败与正常重启，保留合成学习记录、两卡进度、语音偏好与三份音频字节。

30 项公开 CLI 测试通过（612.479 秒），Git 暂存字节导出 42 个输入独立重建得到相同数据库。数据库 250,650,624 字节低于 256 MiB 原生快照上限，反查索引 35,909,632 字节低于显式 36 MiB 证据预算；增加的存储成本来自可单独反查的完整代词式备选。来源、公开 CLI 结果及原有 1,700 ms 延迟预算实测见 [#43 证据](evidence/issue-43/README.md)。依用户要求跳过新鲜离线包及其他 OS／架构验收，不宣布正式离线发行就绪。

六次独立 CLI 进程均超过原 1,700 ms 预算：首进程 10,333 ms，后五次中位 2,485 ms、最大 2,546 ms。文件系统为热缓存，计时包含 CLI 的完整资源校验，不代表原生 IPC 延迟；此预算未通过，单独保留为性能限制。

## D2 content batches #84–#89 (2026-11-18–19 UTC)

`core-89-v1` admits 450 groups / 1,800 fields, including 448 everyday groups and
two existing specialist senses. The 4,087-group / 3,773-headword denominator and
all previous 154 compiled groups / 616 fields remain unchanged. Row 305
`dont/PRO:int` is the owner-approved zero-field annotation exception; modern
relative `dont` is provided through row 306.

Windows x64 locked native compilation, frontend lint/typecheck/build, 194
separately precompiled backend tests within the existing hard 60-second limit,
13 converter tests, 19 focused batch tests and 16 packaging checks passed.
The full browser suite passed all 393 tests in 2.9 minutes. All six native
batches saved/reopened their audited fields and provenance; the old-profile
upgrade preserved digests, notes, examples, source associations, review history
and protected audio, then saved the new `ADJ:int` and `PRO:pos` subclasses.
Native runs recorded zero external WebView requests and empty owned-process
cleanup. The portable ZIP is 35,857,718 bytes, with 183 verified files.

Tested source/build commit: `571d221f7fbe9e28be58bd22a24ced3578b9a9b2`;
packaging/browser commit: `291b254c70246ecaa8ccb8448230ecd3d9d0968e`.
Commands, per-batch counts, source rights and retained logs are linked from the
[combined evidence](evidence/issue-84-89/README.md).

Resource rollback requires a matching application/resource pair because the
desktop binary validates the resource against its build-fixed checksum. Saved
digests remain frozen when resource content changes. Older application readers
reject saved records with `ADJ:int` or `PRO:pos`; rejection can fail an entire
notebook/card/import response. Application downgrade requires a compatible
backup or continued use of the new reader. Whole-machine offline,
other-platform hands-on, human learner acceptance, complete D2/CEFR and formal
release gates remain unverified.

## D2 content batches #90–#99

`core-99-v1` admits **944 groups / 3,776 fields**, including 942 everyday
groups and the two existing approved specialist senses. Seven approved
annotations retain 28 missing fields separately. The fixed denominator remains
4,087 groups / 3,773 headwords; 3,143 groups remain unaccepted and 3,145 lack
everyday completeness. These ten batches add 494 groups / 1,976 fields and
reuse row 483 unchanged. The 450 previously compiled payloads and eight prior
aliases remain exact; the 4,435,968-byte SQLite resource reconstructs identically.

Windows x64 frontend lint/typecheck/build, 43 core checks, 16 packaging checks,
the 393-test browser suite and 194 separately precompiled backend tests passed.
The backend retains its hard 60-second limit and all checksum assertions; only
the existing SHA-256 dependency receives test-profile optimization. All ten
native batches return audited content, save/reopen their distinct headwords and
preserve provenance and learning state. The closed-profile resource upgrade
preserves references, frozen digests, notes, examples, source associations,
review history and protected audio. Eleven native runs use the matching binary,
record zero external WebView requests and leave no owned processes.

The native build/package source is `8b08a1adc45f05809dc16027c1533e25b6d88d7e`;
the harness is `bc711b6802f5bfbd0e8f58979c2d4d993d11450a`. The portable ZIP is
37,008,688 bytes with 183 verified files. Per-batch source acceptance, exact
commands, failed attempts and passing execution evidence are in the
[combined report](evidence/issue-90-99/README.md).

Resource rollback requires the matching application/resource pair; learner
digests remain frozen. Whole-machine offline, other-platform hands-on, learner
acceptance, whole-core D2 coverage and formal release gates remain unverified.
Per-word CEFR grading is deferred outside this frozen target.

## D2 content batches #100–#109

2026-11-19: `core-109-v1` admits 1,436 groups / 5,744 fields after independently reviewing frozen rows 951–1450. The ten batches add 492 groups / 1,968 fields; eight new owner-approved zero-field annotations join seven preserved annotations, retaining 60 missing fields. The 4,087-group / 3,773-headword denominator remains fixed. Everyday coverage is 1,434 complete groups, with two existing specialist senses counted separately; 2,651 groups remain unaccepted and 2,653 everyday-incomplete. All 944 prior SQLite payloads and 11 aliases are byte-preserved, with no aliases added.

63 converter/cohort, 16 package, 194 backend and 13 applicable browser tests pass, along with lint, typecheck, build, rustfmt and locked Rust precompilation. Backend execution retains its hard 60-second limit. Windows x64 final build/harness `090b10c2384a68ebb9a5ea0cb9346a7c1765dafa` passes all ten native batches and the saved-state upgrade, including new poisson/camarade saves, frozen digests, notes, examples, progress, committed replay and protected audio. All eleven runs verify the same binary, zero external WebView requests and zero owned processes. The 261-file closed baseline copy remains byte-identical after execution.

The SQLite resource is 6,721,536 bytes; the final portable ZIP is 38,547,297 bytes with 183 verified files. Separate Standards and Spec reviews have zero remaining findings; one minor test duplication was resolved in a fresh implementer. Exact commits, content/source decisions, owner approvals, artifact identities, commands, retained failures and platform limits are in [the cohort evidence](evidence/issues-100-109/README.md) and [final review](evidence/issues-100-109/final-review.md). [PR #180](https://github.com/zardonc/lexique/pull/180) closes #100–#109 when merged; #78 remains open. Documentation closeout and exact-head CI are recorded in the aggregate evidence.

Whole-machine offline execution, other-platform native flows, learner acceptance and full D2 release readiness remain unverified.

## 生词笔记 CSV 导出（#185）

2026-11-20：生词本与单条已保存记录提供 CSV 导出。全部／当前搜索与分类范围／单条的词头、笔记、有序例句、记录及文件行数来自同一 SQLite 读取快照；当前搜索不受分页限制，沿用生词本全部七种排序。文件使用 `csv` 1.4.0、UTF-8 BOM 和固定四列，保留文本空白、中文、重音、引用内换行、单侧及重复例句；没有非空例句时仍输出一行。原生文件选择与写入使用受限平台命令。

[存储测试](../crates/storage/tests/note_export.rs)覆盖保存读取、完整查询范围、分类筛选、排序、非法范围及并发保存时的内容／数量／到期顺序一致性。[真实文件测试](../apps/desktop/src-tauri/src/note_export_tests.rs)通过真实 SQLite 与 CSV reader 逐字段核对三种范围，验证空例句、写入失败和重开后学习数据保持。[浏览器测试](../apps/desktop/e2e/note-export.spec.ts)的五项流程通过，覆盖范围、空结果、取消、失败重试及未保存草稿；使用独立 1485 端口。前端 lint／typecheck／build、locked workspace 编译、分别预编译后的后端测试及 rustfmt 通过，后端执行保留 60 秒硬限。

实际 Windows 文件选择与重新构建的组合原生执行现已由 #189 验证，包括 #184 未关联词典的外部记录经过相同导出链路。浏览器 fixture 只证明 UI，开发程序编译不证明实际原生、其他平台、整机离线或正式发行就绪。

## CSV／Markdown／ZIP 组合验收（#183／#189）

2026-11-20：Markdown ZIP 批量导出／导入已完成。真实 ZIP／SQLite 覆盖同快照范围与命名、同词去重／整组冲突、无效条目／损坏容器、原子失败、修订复验、响应丢失重放及 101／102 例句边界。共享读文件边界已修复，超过 32 MiB 的合法应用 CSV 导出可以重新导入，字段限制与错误上下文保持。

前端 lint／typecheck／build、locked workspace 编译、后端检查、exact shared all-target Clippy、rustfmt、分别预编译后的八段桌面测试与 27 项浏览器交换检查通过。使用本切片代码重新构建并打包的 Windows x64 程序通过七类真实原生场景：分号 CSV／手动映射、混合保存／排除、单 Markdown、全部／搜索 ZIP、资源错误明确继续、主动单条／批量双卡、完整备份恢复与重启。既有丰富／空词典信息、普通／语法笔记、分类、进度、暂停与选定音频通过实际回读保持；导入未自动新增卡或音频任务。

与 main 的 #110–#119 已准入核心数据合并后，来源 `64961c9` 重新构建并打包；原有七类真实 Windows 场景与保留设备文件名的独立回归均通过，保持 60 秒硬限与零遗留原生进程。Standards／Spec 两项审查问题已解决：批量 fixture 使用单事务，带点及大小写设备词头生成 Windows 可保存文件名且保留正文身份。[PR #192](https://github.com/zardonc/lexique/pull/192)已合并为 `501211152d9d135699c1421e7f3f3f89f32c8ba1`，#183–#189 全部关闭。

最终头 `f2cced1` 的 PR／push 两次 CI 各十一项首次运行通过，PR CI 与该头的源码树一致，包含 436 项浏览器测试与 144 项 Windows x64 桌面测试。[合并后 main CI](https://github.com/zardonc/lexique/actions/runs/44859507861)在 `5012111` 通过。

精确来源树、二进制 SHA-256、命令、原生链路、失败与恢复证据、快照降级限制见[组合验收记录](note-interchange-verification.md)。`native-green-01` 与 `post-main-01-device-names` 两份转储均定位到 `RTSSHooks64.dll + 0x1490AF`；按用户确认作为 RTSS 注入相关环境失败排除出 #192 阻塞项，见[转储归因](note-interchange-verification.md#rtss-crash-attribution)。未执行关闭 RTSS 的对照测试；其他历史 renderer 失败和 V03 偶发超时未据此归因。其他平台原生、干净机器安装与整机离线验收未执行，发行门槛仍保留。


## D2 冻结终批（#160–#162）

2026-11-26：`core-162-v1` 覆盖最后冻结行 3951–4087，新增 **135 组／540 字段**，累计 **4,062 组／16,248 字段**。独立审查与所有者决策保留 `rex/NOM`（3953 行）和 `ais/NOM`（4057 行）为零字段注记；全核心 25 注记／100 缺字段，三项既有专业义分别计量，固定分母仍为 4,087 组／3,773 词头。原 3,927 组／15,708 字段、来源与复核数组、冻结清单和 SQLite payload 逐项比较保持。

源码 `14212a3d16e06758caf38b7d6bd9af4b5ee10020` 的 Windows x64 新便携包通过三批实际原生查找／保存／重开；审查后的 FR／IPA／EN／ZH 与用途、出处均逐组核对，注记没有纳入义项。另从已关闭的 `core-159-v1`／schema 20 数据目录升级到 schema 21，旧 `être`／`lâche` 笔记、摘要、例句、FSRS 和现有音频保持，新增终批首尾词成功保存。四场景保留 60 秒硬限，外部 WebView 请求与遗留 host／worker／helper 均为零。

实际 SQLite 为 **18,894,848 字节**，现有 20,000,000 字节上限保持；原始输入 188,037,047 字节，随包材料 188,097,945 字节，不含报告的核心安装贡献 206,992,793 字节，完整核心目录 207,619,409 字节，便携包总安装体积 277,304,673 字节，ZIP 50,515,415 字节。二进制／数据库／ZIP 摘要、命令、截图、检查与原始证据位置见[综合记录](evidence/issues-160-162/README.md)、[验证收据](evidence/issues-160-162/verification.json)及[当前交付收据](evidence/issues-160-162/delivery-verification.json)。

学习者验收、其他平台原生、干净机器／整机离线与正式发行未运行；CEFR 未知。#78 保持开放，这些 Windows 开发构件检查不替代剩余发行门槛。

2026-11-30：独立分支将应用法语语音切换为 KittenTTS 2 Pico，原速生成、播放时变速，旧音频与学习数据保留。前端检查、Rust 格式／预编译／60 秒硬限测试、Windows release 构建、独立断网运行时及 10 项原生实播通过；八组合 Demo 和含语音便携测试包已提供，见 [Pico 交付记录](evidence/tts-generation/kitten-pico-integration-2026-11-30.md)。人工听感、其他平台、干净机器与公开发行许可门槛仍待验收。

同日人工复核发现大量错音；真实三线程调用复现了共享 eSpeak 前端音素串扰。前端加锁后 600 次转换一致、24 次实际生成的音素／声线输入正确；缓存身份已更新，旧选定音频和学习数据保留。修复版 Rust、Windows 构建、离线运行时、ZIP 和 10 项原生播放回归通过，见[并发修复与新版测试包](evidence/tts-generation/pico-concurrency-fix-2026-11-30.md)。听感与发音仍需复核。

后续用户确认孤立单词仍读错，而句内发音正确，WAV 与 Ogg 结果一致。该反馈保留孤立词发音未通过的状态；新增原词、句号、句子长度声线向量和完整句子四项对照，24 条 WAV 参数与数值检查通过，见[短词条件复核](evidence/tts-generation/pico-shortword-review-2026-11-30.md)。候选未接入，尚无新增应用包。

用户确认原词、句号和声线长度候选均无改善；句内截词虽正确完整，但保留句内读法，不满足独立词音要求。截词方案不接入，Pico 全面替换保持未通过人工验收；句子朗读获认可不代表词典单词朗读合格，详见[短词验收结论](evidence/tts-generation/pico-shortword-review-2026-11-30.md)。

2026-12-01：用户确认 Pico FP32 原始孤立词仍读错，排除仅 INT8 量化或封装后处理因素；暂不考虑 KittenTTS 与 Supertonic 3 混用。补充使用 KittenTTS 2 Mini（ONNX int8 CPU，快照 `8e89ae2a718e`）生成 12 条独立词（Camille／Louis）与 24 条女声声线及句号对照（Camille／Chloe／Manon × 裸词／加句号），数值、回读与压缩包校验通过。人工听审确认 Mini 读音正确、男声基本通过，但女声中 `Chloe` 略有上扬（相对另两个较好），`Camille` 与 `Manon` 始终声调上扬且与句号无关。用户决定暂时不替换语音模型，保留本分支验证结论与文档，见[Mini 独立词试听记录](evidence/tts-generation/mini-shortword-demo-2026-12-01.md)。


## Google Drive v1 集成回归与 Windows x64 验收准备（#238）

运行时代码 `6b8316a89ac628791486d1c83bda6b3dd46ee2c5` 保留完整大 CSV 本地导入与
事务 outbox，发布仍执行 1 MiB JSON 行上限并保留失败的待发数据。严格 CI Clippy、
Rust 格式／locked workspace、338 项后端、237 项原生（3 项有意忽略的辅助入口）及
551 项浏览器检查通过；原生九分区保持每次单线程与 60 秒硬限。

固定 Windows x64 ZIP 53,096,966 字节，188 个文件经打包器回读验证。真实原生 A 的
查询／保存、强制终止后重启、独立 B 初始化、复制 C 的副本轮换与原 pending 来源保留
通过；关闭至 WebView 退出 A／B／C 分别为 62／56／51 ms，随后确认本次进程均退出。
实际客户端 ID／秘密的原值扫描无匹配，未打印或持久化原值。

该源版本的包仅完成本机样例检查，没有取得令牌或写入云文件。后续真实 Google Drive
结果见 [real-drive.md](evidence/issue-238/real-drive.md)，各次包的源身份见
[current-package.md](evidence/issue-238/current-package.md)。当前包不含语音模型／运行时。

完整命令、日志、原生截图／SQLite 回读、固定构建身份和恢复步骤见
[#238 验收准备](evidence/issue-238/README.md)。macOS 实机、Google 生产 OAuth 审核、
v1.1 GC／退役、OneDrive、M6 浏览器持久化与同步、干净机器及正式发行均仍未验；
各平台及发行结果按其实际构建身份分别记录。

## Backend execution runner (#239)

2026-12-08: The [backend runner](../scripts/test-rust.mjs) executes locked Cargo
tests for core, storage, dictionary and sync under one hard 60-second deadline,
with process-tree termination on timeout. `pnpm rust:test:build` precompiles tests
separately. Native CI uses test optimization level 1 and one test thread.

Windows x64 validation with those settings passes 362 tests across 42 executables
and all four doctest packages. Bulk sync-threshold fixtures commit their setup
in a single transaction. All nine V03 samples observe contention and pass the
existing timing budgets. Logs and source identity are retained under
`target/remaining-sync-review/`; other-platform CI remains required.

## Google Drive review corrections (#239)

2026-12-02：检查点冲突校验、首次合并的旧数据／历史发布、断开后跨数据集绑定、
空目录等待、原生维护与隔离状态、Drive Changes 游标和 BYO 重启行为的修复与回归见
[#239 验证记录](evidence/issue-239-review-fixes/README.md)。完整后端 353 项、严格 Clippy、
同步界面 8 项、lint／类型检查／前端构建通过。新构建的真实网盘、跨电脑和完整音频验收
按其自身构建身份继续记录，不沿用旧版本的通过结论。

源码 `6690bde` 的新双设备 ZIP 有 188 个核验文件，53,407,937 字节。
独立 A/B 原生保存／识义评分、重启后的完整同步表与历史保留、评分幂等重试和 B 空库隔离
通过，三个测试进程正常退出。实际旧 A/B/C 访问／刷新令牌审计零命中；外部客户端原值
因私有配置不可用未比对，构建未提供 OAuth 配置。包及专项复验步骤见
[6690bde 双设备测试包](evidence/issue-238/current-package.md#dual-device-package-at-6690bde)。

## Google Drive re-verification (#239)

2026-12-02：不可读 BYO 凭据的本地启动与恢复、错误上下文、定期／显式 Drive 重扫、
首次合并默认选项、已恢复待评分及删除历史／额度、检查点问答／暂停／删除及多操作裁决
的回归见 [专项记录](evidence/issue-239-review-fixes/README.md)。完整后端 358 项、
四个后端 crate 的严格 Clippy、格式检查，以及最终 lint／类型检查／构建和同步界面 8 项
通过。Windows 原生库分区测试 248 项通过，含真实损坏 DPAPI 客户端的学习数据及其他
凭据保留；三个子进程入口由父测试调用。

复习卡创建和查询复用现有 SQLite 语句缓存。Windows V03 九个样本均满足原定
100 ms 锁持有／250 ms 竞争写入预算，最大 48.78／62.77 ms。`7d193fb` 的
macOS Intel 重跑在 126.86 ms 锁预算断言失败；新提交的远端恢复仍待 CI 确认。
60 秒后端执行限制与各性能预算均保持不变。

最终源码 `e7d01f8` 的原生 release 预编译及同步运行时 14 项通过。
[新双设备包](evidence/issue-238/current-package.md#dual-device-package-at-e7d01f8)
含 188 个核验文件、53,408,043 字节；打包程序的 A 保存／评分／重启／幂等重试和
B 空库隔离通过，三个测试进程退出码均为 0 且已停止。实际旧 A/B/C 令牌审计零命中，
外部客户端原值因配置不可用未比对。新源码的真实跨电脑 Drive、完整音频及远端 CI
结果仍需按各自身份确认。

2026-12-03：默认 Desktop OAuth 客户端支持私有构建输入并只嵌入原生二进制；
运行时外部配置及 BYO 保留。使用提供的真实测试配置预编译后，取消运行时配置的
默认解析检查 1 项通过，Google Drive 39 项与同步运行时 14 项通过。
断开授权的不可读／损坏凭据及读取和清理同时失败均返回可见错误并尝试本地清理。
构建参数及私有临时别名 3 项、lint／类型检查／前端构建通过，详见
[验证记录](evidence/issue-239-review-fixes/README.md#default-oauth-and-disconnect-verification)。
`1085d9f` 的 11 项 CI 均通过，含 macOS Intel；后续源码需要独立确认。

源码 `6a39012` 的[默认客户端双设备包](evidence/issue-238/current-package.md#dual-device-package-with-native-default-oauth-at-6a39012)
含 188 个核验文件、53,402,023 字节。打包程序的本地保存／评分／重启／幂等检查通过；
独立复制的 A/B 测试库清除 BYO 后，不设置运行时配置，以包内默认客户端实际刷新
过期凭据并访问 Google Drive。A 的词条／例句／评分在 B 保留，两端待上传和冲突为零，
A 重启后评分幂等，三个进程退出码均为 0。真实客户端原值仅命中原生程序，旧及刷新后
令牌对包／前端／SQLite／日志／证据零命中。此项复用了旧授权；全新授权页面、
跨电脑及完整音频等验收仍待执行。
## UI 重构 Batch 1 开发验证（2026-12-02）

[Batch 1](ui-rebuild-plan.md) 在 `feat/ui-rebuild-md3e` 实现 Tailwind 3.4／shadcn 基础组件、三主题及默认 `neo_ink`、本地字体与水墨 WebP、可折叠分组导航、全局词典／变位查询和七组设置壳层。Tailwind 3 保留既有 Safari 15 构建目标；不代表已完成 Safari 实机验收。设置首次打开分组时读取数据，切换分组保留已打开面板的草稿；备份组件持续挂载，检查进度仍可在学习页面显示。全局查询沿用词典顺序、可见错误、离开保护与迟到响应隔离。

| 命令／检查 | 本轮结果 |
| --- | --- |
| `pnpm install --frozen-lockfile` | 通过，pnpm 11.25.0 |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；构建仍提示主 JS 块超过 500 KB |
| `pnpm rust:fmt`、`pnpm rust:check` | 通过；桌面编译保留现有未使用代码警告 |
| `pnpm rust:test:build` → `pnpm test:rust` | 先独立预编译，再执行 264 项测试，全部通过，保留 60 秒硬限 |
| 桌面库 release 预编译 → `node scripts/test-rust.mjs --desktop-lib dictionaries::restore_domain_tests:: --test-threads=1` | 7 项真实存储／恢复测试通过，执行 10.81 秒，保留 60 秒硬限 |
| `pnpm test:e2e --workers=4 --max-failures=8` | 535 项全量测试通过，5.0 分钟 |
| 12 个原生／共享验收脚本 `node --check` | 语法通过；旧主题及顶部设置入口已适配，未运行原生验收脚本 |
| `pnpm test:docs` | 通过；日志 `target/ui-background/docs-deprecation.log` |
| `Test-Documentation` 检查本批 6 份修改文档 | 通过，无本批断链 |
| `git diff --check` | 通过 |

浏览器检查使用本机 Edge，覆盖三主题在 `1180×800`／`360×600` 的相同几何布局、零横向溢出、本地字体和零外部 HTTP 请求，以及键盘页签、窄屏导航、减少动效和减少透明度。字体四份 WOFF2 共 72,740 字节，Batch 1 当时的 WebP 为 9,456 字节；现用用户原图压缩的 171,050 字节 WebP，均低于冻结预算；固定来源与分发许可见[资产记录](../apps/desktop/src/assets/README.md)。检查日志保留在忽略目录 `target/ui-batch1/`。

旧 `white`／`sepia`／`dark` 偏好及包含这些主题值的备份会显式校验失败；不自动转换、重置或重写学习数据，也未新增损坏主题的重置界面。真实原生窗口、本轮整机断网、macOS、干净机器与发行验收未执行。Batch 2–4 的页面、设置控件与弹窗重构继续按原计划验收。

### 中式水墨背景替换（2026-12-02）

按用户要求，`neo_ink` 背景替换为其提供并声明无版权限制的 `Misty Song Dynasty Mountain Landscape.png`。
原始 PNG 保留于[资产目录](../apps/desktop/src/assets/README.md)，维持 1536×1024 构图、题字、宋代画风笔触与宣纸纹理；
仅以 Pillow quality 81／method 6 编码为 171,050 字节 WebP，低于 180,000 字节预算。
原始附件与仓库 PNG 的 SHA-256 一致；WebP 解码与尺寸检查通过，生产构建输出同样为 171,050 字节。
这张图的权限记录依据用户声明，未标记为项目原创或重新授予 MIT 许可；先前 9,456 字节 SVG 导出图已停用。

本轮 `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过；`pnpm test:e2e shell.spec.ts --workers=2` 的 6 项测试通过（10.0 秒），
覆盖两种窗口尺寸下三主题布局、零外部请求、键盘操作及减少动效／透明度。已检查 1180×800 的实际应用截图。
本批 7 份文档链接专项检查与 `git diff --check` 通过；文档全检通过。
日志及截图保留在 `target/ui-background/`。背景替换批次未重跑全量 535 项或 Rust 测试，未执行原生窗口与整机断网验收；随后继续实施 Batch 2，见下节。

## UI 重构 Batch 2 开发验证（2026-12-02）

[Batch 2](ui-rebuild-plan.md) 在 `feat/ui-rebuild-md3e` 完成词典主阅读区／辅助侧栏、独立译义行、来源弹窗与多源活动指示条；朗读按钮保留完整标签及 44px 热区，微脉冲只随实际播放状态出现。变位沿用既有偏好与排序持久化，接入分段控制和响应式 23 区块网格，保留非颜色匹配标识与逐表达发音。翻译接入原文／服务与译文双栏，移除图片上传和粘贴图片入口，保留截图 OCR、原文编辑、取消／重试、选词查词与 5,000 字截断。

来源弹窗复用共享 Radix Dialog。词典 iframe 沙箱、原生图片／IPC 校验、学习数据与在线翻译逻辑沿用现有实现。电子墨水主题的活动页签和朗读按钮使用容器对应前景色，黑底白字／白图标回归通过。

| 命令／检查 | 本轮结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；构建保留主 JS 块超过 500 KB 的提示 |
| `pnpm test:e2e 'dictionary.*spec.ts' 'core-.*spec.ts' 'example-.*spec.ts' 'conjugation.*spec.ts' translation.spec.ts ocr.spec.ts selection.spec.ts screen-capture.spec.ts 'speech.*spec.ts' lookup-layout.spec.ts --workers=4 --max-failures=8` | 最终 177 项通过，2.6 分钟，使用本机 Edge；日志 `target/ui-batch2/acceptance.log` |
| `lookup-layout.spec.ts` | 8 项通过：三主题 × 桌面／360px 布局及无横向溢出，来源弹窗焦点循环／Esc／返回焦点，键盘页签指示条与减少动效，真实音频播放／暂停脉冲 |
| `pnpm test:e2e ocr.spec.ts selection.spec.ts screen-capture.spec.ts --workers=3 --max-failures=3` | 27 项通过，15.5 秒；日志 `target/ui-batch2/input-final.log` |
| 原生词典、变位、OCR 验收脚本 `node --check` | 语法通过；入口与标签已适配，未执行原生验收脚本 |
| `pnpm test:docs`、`git diff --check` | 通过 |

自动化覆盖真实本地 OCR、损坏／缺失资源、错误／重试、取消与迟到响应、翻译不完整结果、词典沙箱隔离与输入截断。截图位于 `target/ui-batch2/`，已抽查桌面词典／翻译、电子墨水词典及窄窗变位；静态设计检测仅提示既有变位匹配边线，该边线作为非颜色标识保留。

本批未改 Rust，未重跑后端测试或全部应用 E2E；Batch 1 的后端结果保留。真实原生窗口、整机断网、macOS、干净机器与发行验收未执行。随后完成 Batch 3，见下节；完整重构已提交至 PR #242。

## UI 重构 Batch 3 开发验证（2026-12-02）

[Batch 3](ui-rebuild-plan.md) 在 `feat/ui-rebuild-md3e` 完成生词／语法笔记双栏与窄窗列表往返。列表保留选择框、词头／标题、词频／CEFR、本地保存状态和时间；正文保留在详情中。草稿往返保留并恢复编辑焦点，生词保存操作置于编辑器顶部；显式取消仍触发未保存保护。分类、批量操作、编辑冲突与语法笔记／问答卡独立保存沿用现有实现。

导入预览、映射与导出统一使用共享 Radix Dialog 与焦点循环。Tab／Shift+Tab 在弹窗内循环，Escape 调用现有取消逻辑，取消失败保留预览，成功关闭恢复格式触发器焦点；预览内保留替换文件入口。复习采用居中舞台、transform／opacity 答案揭示与评分按压反馈；1–4 快捷键忽略编辑控件、修饰键和重复键，同步提交锁防止重复评分，下一张卡恢复揭示按钮焦点。听音卡只有一个主播放按钮，词头、IPA 与释义在揭示前不挂载。

| 命令／检查 | 本轮结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；主 JS 749.25 KB，保留超过 500 KB 的构建提示；日志 `target/ui-batch3-{lint,typecheck,build}.log` |
| `pnpm test:e2e '(notebook\|notes-classification\|grammar-.*\|note-.*\|review.*\|queue-.*\|automatic-queue\|learning-layout\|example-speech\|frequency\|core-preservation)[.]spec[.]ts' --workers=3` | 264 项最终全部通过；主体运行 263 项通过（3.8 分钟），词频专题复跑 17 项全部通过（16.3 秒）；日志 `target/ui-batch3-regression.log`、`target/ui-batch3-frequency.log` |
| `learning-layout.spec.ts` | 9 项通过：三主题 × `1180×800`／`360×600` 布局、零横向溢出与零外部 HTTP 请求、草稿／取消保护、连续键盘评分与重复提交隔离、听音隐词／减少动效、导入焦点循环／取消失败恢复 |
| `pnpm test:docs`、`git diff --check` | 通过 |

浏览器检查使用本机 Edge 和既有原生适配器 fixture、本地 Opus 音频；覆盖导入提交与失败、保存冲突、分类、队列额度／到期／撤销、音频恢复及学习数据保持。截图保留于 `target/ui-batch3/{notebook,grammar,review}-{theme}-{1180,360}.png`，已抽查桌面笔记、窄窗语法与电子墨水复习。布局参考 Modern Web Guidance 的响应式设计／CSS 布局指导；实现复用已有组件、浏览器弹窗与主题 token，未新增依赖、持久化或 IPC 变更。

本批未改 Rust，未重跑后端测试或全部应用 E2E；真实原生窗口、整机断网、macOS、干净机器与发行验收未执行。随后完成 Batch 4，见下节；完整重构已提交至 PR #242。

## UI 重构 Batch 4 综合验证（2026-12-02）

[Batch 4](ui-rebuild-plan.md) 在 `feat/ui-rebuild-md3e` 完成七组设置与全局模态流程。界面语言／主题使用原生单选卡片，选择仍在保存成功后确认；语音接入 80–240、步长 20 的 WPM 滑块，保留预设、当前选择试听与显式保存。复用 Button／Input，统一词典、资源、复习、快捷键、服务与备份表单；服务密钥继续使用密码输入，切换分组保留草稿。启动／恢复视图和运行状态沿用现有状态机。

来源、导入导出、离开保护、恢复确认、词典重连、语法／分类删除与手动复习弹窗统一接入 `shadcn/ui`／Radix Dialog。公共 Portal 位于应用主题根下，保持主题继承并避开阅读卡片的磨砂层；Radix 提供焦点约束，受控关闭继续调用原有取消／保存逻辑，忙碌时保留弹窗。离开与恢复确认初始焦点落在继续编辑／取消操作；恢复勾选在重新打开时重置。听音播放仍使用同一音频实例及迟到响应隔离，关闭弹窗停止播放。弹窗仅使用 transform／opacity 过渡，沿用减少动效规则。

Dialog／Slider 参考固定 `shadcn/ui` 提交，并接入 MIT 的 `@radix-ui/react-dialog` 1.3.1／`@radix-ui/react-slider` 1.6.1；[采用台账](ui-rebuild-plan.md#第三方组件与动效采用台账实施期填写)与[随包许可](../apps/desktop/public/notices/ui/README.md)已更新。布局和焦点处理参考 Modern Web Guidance；本批未改变存储、IPC、凭据保存或调度实现。

| 命令／检查 | 本轮结果 |
| --- | --- |
| `pnpm install --frozen-lockfile` | 通过，pnpm 11.25.0 |
| `pnpm lint`、`pnpm typecheck`、生产前端构建 | 通过；Windows 构建包含前端构建，主 JS 788.67 KB（gzip 247.67 KB），保留超过 500 KB 的提示 |
| `pnpm rust:fmt`、`pnpm rust:check` | 通过；保留既有 3 项桌面库未使用代码警告 |
| `pnpm rust:test:build` → `pnpm test:rust` | 独立预编译后，264 项测试全部通过，保留执行硬 60 秒限时 |
| `pnpm test:e2e --workers=4 --max-failures=8` | 560 项全部通过，6.0 分钟；日志 `target/ui-batch4-full-e2e-acceptance.log` |
| `settings-layout.spec.ts` | 8 项通过：三主题 × `1180×800`／`360×600` 的七组设置、零横向溢出、服务草稿与密钥脱敏、恢复焦点循环／Esc／勾选重置、离开保存失败与减少动效 |
| `pnpm desktop:build --no-bundle` | Windows release 构建通过；二进制 `target/release/lexique-desktop.exe`，Rust release 编译 2 分 28 秒 |
| [原生 UI 验收脚本](../apps/desktop/e2e/native-ui-rebuild-check.mjs) | 3 组检查通过：UI 保存 WPM／语言／主题；离开 Escape 保持原数据、显式保存写入真实 SQLite；正常关闭与重启后偏好及完整记录保持一致；两次正常退出均为 0 |
| 原生脚本清理 | `target/issue-75/ui-batch4-native-20261202-final/cleanup.json` 确认 hosts／workers／helpers 均为空；脚本沿用已有 60 秒硬限与独立目录保护 |
| 新设置样式与 Dialog／Slider／界面偏好的静态设计检测 | 通过，0 项；日志 `target/ui-batch4-design-detect.json` |
| `pnpm test:docs`、`git diff --check`、`git diff --cached --check` | 通过；新增原生验收脚本已登记到 Git |

三主题 × 两种尺寸的七组设置截图保留于 `target/ui-batch4/{group}-{theme}-{width}.png`，已抽查桌面界面偏好与窄窗电子墨水服务设置。原生执行命令为 `node e2e/native-ui-rebuild-check.mjs ../../target/acceptance-20261128/Lexique-0.1.0-windows-x64-portable ../../target/release/lexique-desktop.exe ../../target/issue-75/ui-batch4-native-20261202-final`，工作目录 `apps/desktop`；资源沿用既有包，使用本轮新构建的二进制与新建独立数据目录。原生结果、截图与生命周期记录位于该目录，汇总日志为 `target/ui-batch4-native-acceptance-final.log`。全部命令日志位于 `target/ui-batch4-*.log`。

断网验收按用户要求暂缓；未执行整机网络阻断。原生检查覆盖偏好保存、离开保护和重启持久化，未重新执行全部原生导入／备份／音频验收场景；其他平台、干净机器、签名安装与发行验收仍未执行。

## UI 重构交付检查（2026-12-02）

Batch 1–4 按 [UI 规格](ui-rebuild-spec.md) 完成。交付检查修正复习评分快捷键的模态边界：在例句原文的来源弹窗中按 1–4 不再评分后台卡片，关闭弹窗后恢复评分；手动复习弹窗内的评分仍可使用快捷键。实现沿用公共 Dialog 的焦点边界，无新增依赖或持久化改动。

| 命令／检查 | 结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；主 JS 788.78 KB（gzip 247.71 KB），保留既有包体提示 |
| `pnpm test:e2e learning-layout.spec.ts settings-layout.spec.ts review.spec.ts --workers=4` | 90 项通过，覆盖模态边界、手动双卡、听音取消、设置与草稿；日志 `target/ui-wrap-focused.log` |
| `pnpm test:e2e learning-layout.spec.ts --grep 'source dialog\|keyboard ratings' --workers=1` | 最终代码的 2 项快捷键检查通过；日志 `target/ui-wrap-shortcuts-final.log` |
| `pnpm desktop:build --no-bundle` | 最终 Windows x64 release 构建通过；日志 `target/ui-wrap-native-build.log` |
| 原生 UI 验收脚本 | 最终二进制的 3 组保存／离开保护／重启检查通过，两次正常退出为 0；结果与清理记录位于 `target/issue-75/ui-wrap-native-20261202/`，日志 `target/ui-wrap-native-acceptance.log` |
| `pnpm test:docs`、`git diff --check`、`git diff --cached --check` | 通过，638 份文档、4,768 个本地链接无问题；日志 `target/ui-wrap-docs.log` |

既有 560 项全量浏览器回归、264 项后端测试与 Batch 4 原生持久化结果保留在上节。断网验证继续按用户要求暂缓。三主题使用新枚举；旧主题偏好及包含旧主题值的快照按规格拒绝，不做隐式转换。旧版本不接受新主题值，回退应用须使用与旧版本匹配的既有备份；本次未执行数据迁移。

## UI 验证缺陷与 CI 修复（2026-12-02）

PR #242 的 `0f75eb2` 已通过全部 11 项 GitHub CI 检查，包含全量前端 E2E 和四目标原生检查。
窄窗法语标签可内部换行，笔记日期按存储毫秒解析，来源／例句原文保持整行布局；语音设置采用窄窗堆叠 Grid，预设按钮标明当前选项。
非活动备份面板不暴露 tabpanel 语义或进入键盘顺序，后台检查进度仍可见；空白全局查询不提交，电子墨水 Dialog 不位移或缩放，常规按钮与 Select 至少 40px。
词典主阅读卡复用词频与 CEFR，来源和变位入口位于侧栏；收藏、保存与复制采用共享通知，收藏提示明确为未保存草稿。

| 命令／检查 | 最终结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；保留主 JS 块体积提示 |
| `pnpm test:e2e ui-regressions.spec.ts backup-preview.spec.ts --workers=4` | 57 项通过（26.1 秒）；`target/ui-bugs-accessibility-final.log` |
| 四组受影响 E2E | 85 项通过（53.8 秒）；`target/ui-bugs-affected-final.log` |
| `pnpm desktop:build --no-bundle` | Windows x64 构建通过；`target/ui-bugs-native-build-final.log` |
| 原生 UI 保存／离开保护／重启检查 | 3 组通过，两次退出为 0；`target/issue-75/ui-bugs-native-20261202-final/results.json` 为 passed，`cleanup.json` 的 hosts／workers 为空、helpers 为 0；`target/ui-bugs-native-acceptance-final.log` |
| `pnpm test:docs`、`git diff --cached --check` | 通过；638 份文档、4,779 个本地链接 |

截图测试使用 Playwright `testInfo.outputPath` 保留 CI 产物，本地证据保留于 `target/ui-bugs-*`。
停用 SVG 与原生 dialog 专属 CSS 已清理，用户 PNG 原图保留。
Dialog 运行依赖许可和 tslib 0BSD／版权通知完整；react-remove-scroll-bar 2.3.8 的源码归档来源限制见[随包通知](../apps/desktop/public/notices/ui/README.md)。

限制：macOS Intel 曾在同一提交超过 Rust 60 秒执行硬限，重跑通过，原慢速原因尚未确认。本轮不改 Rust、存储或 IPC；断网验收按用户要求跳过，其他平台 GUI、干净机器及正式发行未验收。

## UI 二次验证修正与清理（2026-12-02）

词典释义摘要在查询结果变化时更新，输入下一次查询不会重复读取当前 CEFR 或闪烁等级。
零匹配结果保留来源侧栏与归属弹窗；360px 词典页签保持单行横向滚动，活动指示条对齐。
词频标记使用自然高度，语法标题复用 40px Input。

语音、复习、取词、截图、翻译服务、词典及界面设置复用成功 Toast，保存后离开在实际保存成功后提示。
失败、待确认和浏览器临时偏好不显示保存成功；翻译保存不可用时保留密钥输入和错误。
通知不抢焦点，聚焦时暂停，失焦后重新保留完整 4 秒；返回设置不会重复提示旧的保存结果。
无调用的笔记保存状态、原生 dialog 与侧栏样式已删除，采用台账补齐自编 Toast。

| 命令／检查 | 最终结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck` | 通过；`target/ui-second-{lint,typecheck}-final.log` |
| `pnpm test:e2e conjugation-speech.spec.ts ui-followup.spec.ts ui-regressions.spec.ts interface-preferences.spec.ts dictionary-relink.spec.ts grammar-notes.spec.ts --workers=4 --max-failures=3` | 69 项通过（1.0 分钟）；`target/ui-second-affected-final.log` |
| `pnpm test:e2e --workers=4 --max-failures=3` | 全量 586 项通过（6.7 分钟）；`target/ui-second-full-final.log` |
| `pnpm desktop:build --no-bundle` | 前端与 Windows x64 release 构建通过；主 JS 791.59 KB（gzip 248.54 KB），保留体积提示和既有 3 项 Rust 未使用代码警告；`target/ui-second-native-build-final.log` |
| 从 `apps/desktop` 执行 `node e2e/native-ui-rebuild-check.mjs ../../target/acceptance-20261128/Lexique-0.1.0-windows-x64-portable ../../target/release/lexique-desktop.exe ../../target/issue-75/ui-second-native-20261202-final` | 3 组真实保存／离开保护／重启检查通过，两次退出为 0；结果为 passed，自有 hosts／workers 为空、helpers 为 0；`target/ui-second-native-acceptance-final.log` |
| `pnpm test:docs`、`git diff --cached --check` | 通过；638 份文档、4,780 个本地链接；`target/ui-second-docs-final.log` |

限制：本轮未改 Rust、数据库、IPC 或凭据存储，后端测试沿用既有证据。断网验收按用户要求跳过；Safari 15.4 的 CSS `@layer`／`:has()` 支持边界仍需确认，其他平台 GUI、干净机器和正式发行未验收。间接运行依赖源码归档来源限制仍见[随包通知](../apps/desktop/public/notices/ui/README.md)。

## 页面非功能文案清理（2026-12-02）

中英法界面保留各页功能标题，移除学习口号、重复页面介绍、装饰编号、品牌副标题、开发预览徽标、查询示例及笔记详情占位说明。
复习按键提示由按钮内的数字与可访问快捷键表达；发音按钮保留机器语音标识，正文不重复显示引擎说明。
翻译输入仅提示 5,000 字上限；状态、错误、评分含义、来源许可和保存／恢复影响说明保留。
对应未使用文案、介绍组件和样式已清理，页面内容区关联到现有功能标题。

| 命令／检查 | 结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/ui-copy-{lint,typecheck,build}.log`；保留主 JS 块体积提示 |
| `pnpm test:docs`、`git diff --cached --check` | 通过；638 份文档、4,780 个本地链接；`target/ui-copy-docs.log` |
| `pnpm test:e2e --workers=4 --max-failures=3` | 全量 584 项通过（6.3 分钟）；`target/ui-copy-e2e-acceptance.log`；覆盖三主题／窄窗、三语字段、来源、保存保护、复习、设置和翻译 |

限制：本轮仅改界面文案及其呈现，未重跑 Rust、Windows 原生和发行验收；既有存储与原生证据保留。断网验收继续按用户要求跳过。

## 界面布局与阅读样式修正（2026-12-03）

应用标题与导航开关位于顶栏最左侧，词典和变位复用顶部搜索；页面及搜索区域外层透明，导航右侧保留细分隔线。变位操作区包含三种高亮、默认全部的语式筛选、可折叠的上下移动列表与恢复默认顺序；移动后其他区块补位，保存失败保持原顺序。翻译查词后仅一个变位按钮，词典入口保留为链接。新中式主题选项排在第一项，中英法标签与保存值一致。

按本轮用户补充修正，手写字体仅点缀标题和导航菜单；词典词头、释义、变位词形、翻译正文及输入／操作按钮保留易读字体。变位表采用白底、按行等高；完整／主要动词以淡色背景高亮，词尾以主题主色及下划线标记，保留原有着色范围。浅米白背景减轻黄色，淡淡山水继续可见。字体本地随包，中文／数字与法语变音符号字形已核对；运行时字体共 3,396,968 字节。

| 命令／检查 | 结果 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/ui-refinement/{lint,typecheck,build}-reading-final.log`，保留既有主 JS 块大于 500 KB 的体积提示 |
| `pnpm test:e2e --workers=6` | 字体点缀／白底／背景调淡补充前，全量 599 项通过（4.6 分钟）；`target/ui-refinement/e2e-frozen-final.log` |
| `pnpm test:e2e conjugation-compact.spec.ts conjugation-coloring.spec.ts shell.spec.ts ui-refinement.spec.ts lookup-layout.spec.ts --workers=4` | 最终补充修正后 36 项通过（33.2 秒）；覆盖三主题、三语着色与主题标签、8 个页面、1366／820／360px 布局、字体边界、白底、文字对比度、共享搜索及翻译跳转；`target/ui-refinement/reading-verified.log` |
| 截图检查 | 已检查填充内容的词典／变位及窄窗设置；截图在 `apps/desktop/test-results/`，先前全量证据保留在 `target/ui-refinement/full-e2e-results/` |

过程结果：第一次全量为 598 通过、1 项点击超时，日志同时记录页面重新加载，发生于修改主题文案期间；停止源码编辑后全量通过。阅读样式检查初次为 35 通过、1 项失败，原因是旧测试仍要求斜体；按原型直立高亮调整断言后 36 项通过。

限制：本轮未改 Rust、存储、IPC 或凭据；未重跑 Windows 原生窗口框架、真实存储、其他平台 GUI、干净机器和发行验收。字体加载后断网切页检查仅证明浏览器字体可继续使用，不代表完整离线发行验收。最后一轮补充后执行受影响页面检查，未重复全量 599 项。

## UI 修正版便携验证包（2026-12-03）

用户要求创建新验证包后，当前未提交界面修改已重新构建为 Windows x64 release，并使用固定清单一致的语音资源副本打包。独立输出为 `target/portable-ui-refinement-20261203/Lexique-0.1.0-windows-x64-portable-speech.zip`；旧交付和学习数据保留。

| 命令／检查 | 结果 |
| --- | --- |
| 初始化 MSVC x64、固定 Cargo／Python 后 `pnpm desktop:build --no-bundle` | 通过；`target/ui-refinement/native-build.log`，保留既有 JS 体积提示及 3 项 Rust 未使用代码警告 |
| `pnpm test:native:fixtures` | 2 项通过；`target/ui-refinement/package-fixtures-verified.log`。首次命中 Windows Store Python 别名失败，改用已有 Python 3.12 后通过 |
| `scripts/package_portable.py`，固定语音资源／编码器／源码参数及独立输出目录 | ZIP 215,142,681 字节，解压文件 529,197,527 字节，1,250 个文件通过逐项／归档校验；ZIP SHA-256 `2e4efffeb7799207d54eede9427654faf8cf342cd99cd8c74e8f9740b5265e1b`，旁附 `.zip.sha256`；详情 `target/ui-refinement/package.json` |
| 从 `apps/desktop` 执行 `node e2e/native-ui-rebuild-check.mjs`，资源与可执行文件均来自新包，目标为独立 `target/issue-75/ui-refinement-native-20261203` | 3 组原生保存／离开保护／重启检查通过，两次退出为 0；`results.json` 为 passed，清理结果记录于 `cleanup.json`；日志 `target/ui-refinement/native-acceptance.log` |

包内 `Lexique.exe` 与本轮 release 二进制 SHA-256 均为 `97ddaf227a7a184e2e92f5e40d07b2f6209ea04d6b8312cfb0e7b1de2f230b50`。原语音证据目录缺少模型文件，改用已有 `speech-stage` 完整副本；固定 inventory 和逐文件校验保持一致，未改模型。

限制：这是未签名的 Windows x64 验证包，需已有 WebView2；本轮未进行干净机器、其他平台 GUI、完整离线与发行验收，未重复后端全量测试。原生检查使用隔离学习库，不触及用户现有数据。

## 一体式标题栏与更新验证包（2026-12-04）

按用户截图移除主窗口独立系统标题栏，应用自绘标题栏与主体共用连续背景、无分隔边框，导航收纳按钮置于 Lexique 标题左侧。启动／恢复界面保留相同窗口控制；浏览器隐藏原生窗口按钮。标准窗口操作通过既有 RuntimeAdapter 的可选原生窗口能力提供，权限限定在 main 窗口；关闭继续触发既有原生协调及未保存编辑保护。

| 命令／检查 | 结果 |
| --- | --- |
| 标题栏回归复现 | 修改前，按钮位于标题右侧的几何断言失败；`target/ui-refinement/titlebar-baseline.log` |
| `pnpm test:e2e titlebar.spec.ts shell.spec.ts ui-refinement.spec.ts --workers=4` | 21 项通过；三主题、8 页面、1366／820／360px 布局、窗口状态及失败提示；`target/ui-refinement/titlebar-focused-verified.log` |
| `pnpm test:e2e backup-restore.spec.ts conjugation-coloring.spec.ts --workers=2` | 10 项通过；启动／恢复断言保留领域写入门槛，允许窗口状态读取；`target/ui-refinement/titlebar-recovery-verified.log` |
| `pnpm test:e2e --workers=6` | 最终完整回归 603 项通过（4.4 分钟）；`target/ui-refinement/titlebar-full-verified.log` |
| `pnpm lint`、`pnpm typecheck` | 最终通过；`target/ui-refinement/titlebar-{lint,types}-final.log` |
| `pnpm desktop:build --no-bundle` | 当前标题栏及权限配置的 Windows x64 release 构建通过（4 分 15 秒）；`target/ui-refinement/titlebar-native-build.log`，保留既有 JS 体积提示及 3 项 Rust 未使用代码警告 |
| `node e2e/native-ui-rebuild-check.mjs`，使用新包资源和二进制、隔离目标 `target/issue-75/titlebar-native-20261204` | 6 组原生检查通过：系统装饰已关闭、按钮几何顺序、最大化／还原、标题栏原生双击、关闭保存保护、设置保存、重启保持及最小化；两次退出为 0，清理结果 hosts／workers 为空、helpers 为 0；`target/ui-refinement/titlebar-native-acceptance.log` |

新交付为 `target/portable-titlebar-20261204/Lexique-0.1.0-windows-x64-portable-speech.zip`，包含既有语音资源：215,119,546 字节，1,250 个文件通过内容／归档校验；ZIP SHA-256 为 `e264f5dd7c7fad9f3071a5cb65a3578c0a35ac70bc3271c823e634e507841956`，旁附校验文件。包内二进制 SHA-256 为 `8dbf43218720b92b3cbfb6200ef3c3692a7077b3bb7e4f2af8c977740f971b54`；详情 `target/ui-refinement/titlebar-package.json`。旧交付和用户数据保留。

已查看真实包内程序的 `target/issue-75/titlebar-native-20261204/native-titlebar.png`；浏览器预览窗口与开发服务均已关闭。窗口拖动及双击使用已安装 Tauri 2.12.5 的原生 drag-region 实现，按钮区域保持可交互；布局检查参考 Modern Web Guidance 的跨尺寸及交互目标要求。

过程结果：第一次全量 600 项通过、3 项失败；两项启动保护测试仍把窗口状态查询当作领域调用，修正断言后通过。另一项多语言变位流程达到 30 秒超时，单独复验及最终全量通过，原超时原因未确定。测试替身的窗口响应移到调用边界后满足既有复杂度限制，行为保持一致。

限制：macOS／Linux 的自绘标题栏、干净机器、完整离线及发行验收未执行；包未签名，仍需系统已有 WebView2。本轮不改 Rust 业务逻辑、存储格式或用户数据，未重复后端全量测试。

## 新中式背景与随包核心词典修复（2026-12-04）

新中式主题采用原型的多层阅读遮罩：浅米白底色、纵向渐变和正文中央的径向遮罩。山水仍可见，正文区域的图案更淡；易读正文、点缀手写标题和白底变位区块保持一致。

隔离运行此前标题栏包后，`avoir`、`être`、`école` 的核心词典查询均返回 `corrupt: Resource checksum mismatch`，另外两份随包词典成功。该程序嵌入核心校验值 `e1f5dd40…`，而随包资源及其报告为 `9a65546c…`；当前 Python 3.12.13／SQLite 3.50.4 重建同一来源得到前者。构建脚本现在跟踪四类资源的生成报告；打包复用现有资源校验值检查二进制中的编译常量，拒绝程序与资源不配套的交付，不修改学习数据或放宽运行时校验。

| 检查 | 结果与证据 |
| --- | --- |
| 旧包实际查询、旧程序打包拦截 | 复现核心 `corrupt`；旧程序在生成交付目录前被拒绝；`target/ui-refinement/dictionary-red2.log`、`package-real-red.log` |
| Python 打包回归 | 17 项通过，包含四类旧编译校验值的拒绝路径；`target/ui-refinement/package-verified.log` |
| lint、typecheck、Rust 格式检查 | 通过；`target/ui-refinement/background-lint-final.log`、`background-typecheck.log`、`resource-format.log`；新增原生检查脚本另经 ESLint 检查 |
| `pnpm desktop:build --no-bundle` | Windows x64 release 及前端构建通过（2 分 12 秒）；`target/ui-refinement/background-resource-build.log`；保留既有构建体积提示和未使用代码警告 |
| 四组界面 E2E | 30 项通过，覆盖三主题、360／820／1366 像素及各页面，含白底表格、正文字体和标题栏；`target/ui-refinement/background-ui.log` |
| `node e2e/native-dictionary-resource-check.mjs` | 使用新包及独立数据目录；三份词典对三个词的 9 次查询成功，核心结果通过真实 UI 展示，`avoir` 的 23 个变位区块正常且表格白底；`target/ui-refinement/dictionary-native-acceptance.log` |

新完整验证包为 `target/portable-background-dictionary-20261204/Lexique-0.1.0-windows-x64-portable-speech.zip`：215,119,445 字节，1,250 个文件经归档内容检查；ZIP SHA-256 为 `4633f2b287489c984416a1376ff0e5cc9cbd9b684d75b924d44fdee8c4f517ea`，二进制 SHA-256 为 `03bbdb521445cf51c7894a01d8a7df22eaac483025b49e8702c7b98beae9198e`。包内程序与四类资源校验值配套；详情 `target/ui-refinement/background-dictionary-package.json`。

已查看真实原生词典与变位截图；最终隔离证据在 `target/issue-75/dictionary-background-acceptance-20261204/`。浏览器预览和本轮开发服务已关闭，原生测试退出并清理所有自有进程；现有交付及用户学习数据保留。

过程检查：最初原生脚本的输入定位不匹配，随后正确复现底层错误。打包回归首次运行发现局部变量覆盖包名，修正后 17 项通过。原生检查初次只复制词典、语音资源，补齐变位与词频资源后继续；白底断言改为实际的 `.conjugation-block`，最终通过。浏览器首次连接时 E2E 服务已退出，独立预览服务上检查完成且未见脚本错误。

限制：本轮未重复未变更的后端全量测试；其他平台、干净机器、完整离线及正式发行验收未执行。包未签名，Windows 仍需已有 WebView2。

## 新中式暖纸遮罩测试包（2026-12-04）

Windows x64 测试包包含用户提供的山水渔舟背景与暖黄色纸面，单层阅读遮罩不透明度为中央 96%、过渡 94%、边缘 90%。
交付为 `target/portable-ink-reading-20261204/Lexique-0.1.0-windows-x64-portable-speech.zip`，216,337,263 字节，包含语音资源；
打包器核对 1,250 个文件及程序与四类资源的配套校验值，ZIP SHA-256 为 `28b6ce2609f02b7c9c233e8134cbf96dc35c8c3c7c5a69690e1c94cea58e809e`。

`pnpm desktop:build --no-bundle`、2 项原生夹具检查、17 项便携打包回归、3 项语音打包检查通过；
命令与结果保存在 `target/build-ink-test-package.ps1`、`target/ink-package-build.log` 和 `target/ink-package-report.json`。
使用包内 EXE 和独立空白数据目录进行原生检查，三份随包词典对 `avoir`、`être`、`école` 的 9 次查询成功，
`avoir` 变位资源正常；WebView2 解码新背景并显示加深遮罩，重启保留新中式主题，学习记录为 0，程序正常退出。
报告、原生截图及进程清理记录保存在 `target/ink-package-evidence/`，执行记录为 `target/ink-package-native-smoke.log`。

根据用户明确删除旧测试包及数据的要求，已删除 4 个旧 UI 交付目录和 3 个原生验证副本，包含对应的 7 个 `Lexique-data`；
旧截图、报告与源码状态记录保留在 `target/ink-package-evidence/`，删除清单为 `target/ink-package-cleanup.json`。
新交付不包含运行数据；本轮生成的隔离验证副本及数据已清理。

限制：未重复未变更的后端全量测试，未进行语音试听、其他平台、干净机器或整机离线验收；测试包未签名，运行仍需已有 WebView2。

## 翻译画布与统一工具栏（2026-12-05）

新中式、电子墨水和灰色墨水共享顶部语言／截图／翻译工具栏、上下原文与译文画布和 340px 查词卡。
工作区收窄时查词卡移至下方；编辑区宽度不超过 560px 时，截图和复制操作仅显示图标并保留无障碍名称。
长译文在工作区滚动，顶部工具栏保持可见；原文朗读、清空和字数统计以及译文朗读、复制与对应文本相邻。
查词及查词卡的变位操作统一显示为 `变位↗`，查词卡仅对动词显示该操作。
原文与译文均保留语音操作；中文文本点击后提示“暂不支持中文语音。”，不发起合成请求。
法语与英语使用已有朗读按钮及长度限制；中文点击显示不支持提示，自动检测原文在语言确认后允许朗读。

| 检查 | 结果与证据 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/translation-speech-{lint,typecheck,build}.log`；保留既有主 JS 块超过 500 KB 的构建提示 |
| 翻译与布局 E2E | 40 项通过，覆盖三主题、360／720／1024／1366px、语言切换、OCR 后翻译、取消和错误提示、复制、名词／动词查词卡、长译文滚动及中文原文／译文朗读提示；中文点击未调用语音合成；`target/translation-speech-e2e.log` |
| 主题截图检查 | 三主题桌面与窄屏已查看；截图保存在 `target/translation-layout-evidence/` |
| Impeccable 变更检测 | 无机械检测项；`target/translation-impeccable-detect.json` |

浏览器验证使用模拟 IPC；原生 Windows 包验收见下节，真实外部翻译服务和语音试听仍未执行。

## 翻译界面 Windows 测试包（2026-12-05）

交付为 `target/portable-translation-ui-20261205/Lexique-0.1.0-windows-x64-portable-speech.zip`，216,341,631 字节，包含最新三主题翻译布局、文本语音按钮、中文语音提示及随包语音资源。
打包器检查 1,250 个文件和程序／资源配套校验值，新交付不包含 `Lexique-data`。

| 检查 | 结果与证据 |
| --- | --- |
| 原生夹具与打包回归 | 2 项原生夹具、17 项便携打包和 3 项语音打包检查通过；`target/translation-ui-package-{fixtures,tests,speech-tests}.log` |
| Windows x64 release 构建与打包 | 通过；`target/build-translation-ui-package.ps1`、`target/translation-ui-package-build.log`、`target/translation-ui-package-report.json` |
| 包内程序原生验收 | 三份词典的 9 次查询、`avoir` 变位和三主题查词卡通过；使用本地 HTTP 测试服务完成 3 次真实原生翻译调用，中文语音提示正常；重启保留新中式主题，学习记录为 0；`target/translation-ui-package-native-smoke.log` |
| 原生截图及清理 | 截图、报告及进程退出记录保存于 `target/translation-ui-package-evidence/`；删除 1 个旧 UI 包及其 1 个旧数据目录，同时清理本轮原生验证副本与数据；`target/translation-ui-package-cleanup.json` |

此前 `portable-ink-reading-20261204` 包及对应测试记录、设置已删除。源码、历史验证证据和无关学习数据保留。
限制：未重复未变更的后端全量测试，未验证真实外部翻译服务、语音试听、其他平台、干净机器或整机离线；测试包未签名，运行需要已有 WebView2。

## 法英模型语音与文件按钮主题（2026-12-05）

原文与译文支持法语、英语模型朗读，仅中文显示不支持提示；自动检测原文在确认语言前不显示朗读按钮。
英语语言参数通过 IPC、语音任务和驻留模型传递，使用现有语音缓存的语言字段区分法英音频；既有法语调用保持默认语言。
设置中的原生文件选择按钮使用主题颜色、圆角、悬停与禁用样式，覆盖 MDX 导入、重新关联和 CEFR 文件选择。

| 检查 | 结果与证据 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/speech-file-{lint,typecheck,build}.log`；保留既有主 JS 块超过 500 KB 的提示 |
| 语音入口与翻译 E2E | 62 项通过；`target/speech-file-final-e2e.log`，涵盖词典、例句、变位、翻译原文及译文的既有调用 |
| 三主题布局及语言状态 E2E | 23 项通过；`target/speech-file-final-layout.log`，覆盖法英朗读、中文提示、自动检测、文件按钮颜色、导入与窄屏；已查看三主题截图 |
| Rust 格式、workspace 编译及语音单元测试 | 通过；3 项语音测试覆盖法英规格、缓存键隔离、帧验证及既有缓存恢复；`target/speech-file-rust-{fmt,check}.log`、`target/speech-file-native-tests.log` |
| `pnpm rust:test:build`、`pnpm test:rust` | 通过；`target/speech-file-storage-{precompile,tests}.log`；预编译独立于执行，保留硬 60 秒执行限制 |
| Python 语音协议与工具回归 | 4 项协议及 9 项基线工具检查通过；`scripts/test_speech_protocol.py`、`target/speech-file-tooling.log` |
| 真实模型合成 | Windows x64 CPU 驻留模型分别生成法语、英语 Ogg 音频，16,760／17,728 字节；`target/speech-file-model.log`、`target/speech-file-{fr,en}.ogg` |
| Impeccable 变更检测 | 无机械检测项；`target/speech-file-impeccable.json` |

本次未重新打包、人工试听、验证其他平台或干净机器。英语播放速度沿用现有法语 WPM 基准，尚未进行英语速度标定。

## Google Drive 连接状态、模块边界与备份（2026-12-08）

Windows x64 验证覆盖 PR #239 的本节行为。完整任务差异保留于
`target/remaining-sync-review/implementation.patch`，被测源码身份、精确差异命令与
执行证据见 `target/remaining-sync-review/RESULTS.md`。
本地 outbox 写入后，数据库读取与后台状态刷新均显示待上传数量，包括仅手动模式；
授权、离线、隔离及连接中的状态保持可见。手动立即同步允许上传，自动上传仍遵守
防抖及最小间隔。空设备选择已有数据集先在隔离库核验完整检查点与增量，再只拉取，
不发布设置操作或额外检查点；不完整增量保留原空库。完成拉取后持久保存状态与时间。
两个阈值夹具在单个事务批量准备合法操作，并在封存／同步前提交。

非空库首次 Merge 发布失败后，账号、已合并学习与待上传操作保留，目录仍未绑定，
重启显示首次连接入口。已绑定设备的纯拉取记录成功时间及准确的待上传状态；
空库完整引导记录成功状态。状态和客户端模式使用枚举，已有 IPC 字符串契约保持，
错误在格式化前按类型分类，附加持久化失败保留原始原因。原生入口、状态、凭据、
连接、命令、Drive 持久化和调度各自拥有实现；两种下载路径及构建／运行时 OAuth
配置共用校验。便携 v6 与冲突／历史计数纳入 PR #239，完整保留稳定身份、冲突备选
及已选／未选复习历史。CI 保持优化级别 1、单线程与串行 Cargo 执行。

| 检查 | 结果与证据 |
| --- | --- |
| `pnpm rust:test:build` | 通过；独立预编译 42 个可执行文件；`target/remaining-sync-review/publication-backend-build.log` |
| `pnpm test:rust` | 362 项通过，42 个可执行文件及四个 doctest 包完成，保留硬 60 秒执行限制；`target/remaining-sync-review/publication-backend-tests.log` |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` | 通过；`target/remaining-sync-review/publication-native-build.log` |
| `node scripts/test-rust.mjs --desktop-lib sync_runtime::tests:: --test-threads=1` | 17 项通过，包含首次 Merge 失败／旧状态重启恢复、状态刷新与完整／异常空库引导；`target/remaining-sync-review/publication-native-runtime-tests.log` |
| `node scripts/test-rust.mjs --desktop-lib sync_schedule::tests:: --test-threads=1` | 3 项通过，覆盖手动、自动、防抖与重启计时；`target/remaining-sync-review/publication-native-schedule-tests.log` |
| `node scripts/test-rust.mjs --desktop-lib google_drive:: --test-threads=1` | 39 项通过；私有编译期 OAuth 验收测试忽略；`target/remaining-sync-review/publication-native-google-tests.log` |
| 严格后端 Clippy | 通过；`target/remaining-sync-review/publication-backend-clippy.log` |
| Playwright 同步相关九份测试文件，`--workers=2` | `fa7f2032` 的 47 项 renderer fixture 证据保留于 `target/review-diagnosis/sync-e2e.log`；本次前端文件未变更 |
| Rust 格式、文档及差异检查 | 结果与完整命令见 `target/remaining-sync-review/RESULTS.md` |

本次验证限于本机存储、原生单元测试与 renderer fixture。真实 Google Drive 完整矩阵、
跨计算机、其他平台及正式发行验收保留在 #231／#238；PR #239 保持草稿。

## 首次连接数据集发现与窄屏同步操作（2026-12-08）

首次连接弹窗从已保留的原生账号重新发现缺失的数据集列表，完整预览后允许合并或备份替换。
单目录自动选中，多目录保留用户选择；发现失败可重试，状态事件和弹窗关闭后的迟到响应
不覆盖已选择目录或触发连接。冲突比较按钮限制在面板宽度内，法语文字可换行。
备份 v6 与冲突／历史计数属于 PR #239 已确认的范围。

| 检查 | 结果与证据 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/restart-sync-review/{lint,typecheck,build}.log` |
| Playwright 同步相关九份测试文件，`--workers=2` | 51 项通过，包含单／多目录重启恢复、发现失败重试、关闭后的迟到响应，以及三语言／三主题 344 px 窄屏；`target/restart-sync-review/sync-e2e.log` |
| `pnpm test:rust` | Windows x64 的 362 项通过；复用 `87ed853c` 的独立预编译，原生与后端源码未变更，保留硬 60 秒执行限制；`target/restart-sync-review/publication-backend-tests.log` |
| 文档与差异检查 | 完整命令、提交身份及结果见 `target/restart-sync-review/RESULTS.md` |

### 验证限制

本节 UI 证据来自 Windows x64 renderer fixture。`87ed853c` 的已完成 CI 中，Windows ARM
在 storage doctest 前、macOS Intel 在 `sync_remote` 执行中触发累计 60 秒上限；编译已在独立
预编译阶段完成。这两个平台的后端执行尚未通过，新提交的 CI 结果单独记录。
真实 Google Drive 完整矩阵、跨计算机及正式发行验收仍在 #231／#238，PR #239 保持草稿。

## 同步复制通知、删除裁决与评分检查点（2026-12-08）

便携目录复制后，主界面自动提示新副本身份，同一运行中按 replica 去重，设置页保留静态说明。
语法与卡片删除冲突只允许确认删除，两种分支顺序均保留编辑／评分内容供比较，合并入口关闭。
裁决错误保留实际原因，只有分支变化显示重载提示。检查点接受 `Quota::None`，与增量同步共用
本地额度投影，原始额度与完整评分历史保留在同步记录中。数据集元数据、身份别名和 tombstone
读取共用；冲突处理独立成模块，原生状态回复、连接重置及周期完成处理复用既有边界。

| 检查 | 结果与证据 |
| --- | --- |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/sync-final-review/{lint,typecheck,build}.log` |
| Playwright 同步相关九份测试文件，`--workers=2` | 56 项通过，包含复制通知去重、语法／卡片删除两种分支顺序、重启连接、替换保留、三语言／三主题；`target/sync-final-review/sync-e2e.log` |
| `pnpm rust:test:build`、`pnpm test:rust` | 独立预编译后 363 项通过，保留硬 60 秒执行上限；`target/sync-final-review/publication-backend-{build,tests}.log` |
| 原生 release 预编译、同步运行时和调度测试 | 18 项运行时与 3 项调度测试通过，覆盖连接重置失败回滚及学习／outbox 保留；`target/sync-final-review/publication-native-{build,runtime-tests,schedule-tests}.log` |
| 严格后端 Clippy、Rust 格式及文档检查 | 命令、提交身份、完整补丁及结果见 `target/sync-final-review/RESULTS.md` |

### 验证限制

本节为 Windows x64 本机存储、原生单元测试与 renderer fixture 证据。真实 Google Drive 完整矩阵、
跨计算机及其他平台未在本节执行，#231／#238 的正式验收仍开放，PR #239 保持草稿。
保留既有前端主 JS 块超过 500 KB 的构建提示；便携备份 v6 与冲突／历史计数属于已确认范围。

## 同步启动通知语言就绪（2026-12-08）

复制目录的身份提示在界面偏好就绪后使用保存的语言显示，同一 replica 的状态更新不重复通知。
原生连接复用统一状态回复；冲突编辑器仅公开实际使用的操作能力。

| 检查 | 结果与证据 |
| --- | --- |
| Playwright 同步相关九份测试文件，`--workers=2` | 58 项通过，包含同步状态先于英语／法语偏好返回、加载期间无通知、就绪后正确语言及去重；`target/sync-locale-review/frontend-{tests,additional-tests}.log` |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；`target/sync-locale-review/{lint,typecheck,build}.log` |
| 原生 release 独立预编译、同步运行时测试 | 命令、提交身份及结果见 `target/sync-locale-review/RESULTS.md` |
| Rust 格式、文档与差异检查 | 命令及完整补丁见 `target/sync-locale-review/RESULTS.md` |

### 验证限制

本节为 Windows x64 renderer fixture 与原生单元测试证据。真实 Google Drive、跨计算机及其他平台
验收仍在 #231／#238；PR #239 保持草稿，发布提交的 CI 结果单独验收。

## Google OAuth 设置内配置（2026-12-10）

设置页支持同时填写 Client ID 和 Client Secret，通过现有原生加密凭据存储保存。
旧的仅 ID 配置缺少密钥时在打开浏览器前报配置缺失；授权码交换和令牌刷新都携带密钥。
完整操作和安全边界见 [配置说明](evidence/issue-239/oauth-settings-2026-12-10.md)。

| 检查 | 结果与证据 |
| --- | --- |
| 修复前回归 | 密钥输入框断言失败；`target/oauth-settings-red.log` |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过；保留既有大于 500 KB 的 chunk 提示 |
| Playwright，`--workers=3` | 705 项通过；`target/oauth-settings-sync-e2e.log` |
| 原生 release 独立预编译 | 通过；`target/oauth-settings-native-build.log` |
| 原生 Google Drive／运行时测试 | 分别 39／19 项通过，使用既有硬 60 秒 runner；`target/oauth-settings-{google,runtime}-tests.log` |
| `pnpm rust:test:build` | 通过；`target/oauth-settings-rust-precompile.log` |
| `pnpm test:rust` | 未通过：首次 V03 事务 142.168 ms 超过 100 ms；`target/oauth-settings-rust-tests.log`。构建与浏览器测试结束后再次运行，在 sync_engine 阶段触发累计 60 秒上限；`target/oauth-settings-rust-tests-isolated.log`。未放宽阈值或超时，原因尚未确定 |
| Windows x64 Lite 包及真实原生 UI | 打包成功并校验 188 个文件；实际包保存合成配置、检查加密文件、正常退出／重启及恢复默认通过；`target/review-fixes/oauth-settings-native-20261210/sync-ui-results.json`，夹具清理后无所属进程 |

新包位于主仓库 `target/pr239-oauth-settings-20261210/package/`，私人 OAuth 配置未内置。
旧 `target/pr239-multidevice-6b9aae5/` 内测试包和本地测试数据已清空，清除 3 个对应的
本机安装标记；空目录因其他进程占用保留，未终止无关进程。清理记录见新交付目录的 `cleanup.json`。
本轮没有真实 Client Secret，真实 Google 登录、Drive 读写、跨计算机同步及其他平台仍待验收。

### OAuth 配置审查修复（2026-12-10）

`4955bb7` 上的本地修改补齐持久化 JSON 密钥校验、保存失败回退、配置错误分类、
保存后状态清理及授权等待中断；凭据形状和学习库 schema 不变。
前端 lint／typecheck／build、705 项完整浏览器回归、原生 release 预编译、23 项运行时
及 40 项 Google Drive 测试通过；1 项私有编译期配置测试跳过。
`pnpm rust:test:build` 通过；`pnpm test:rust` 在复习测试阶段触发累计硬 60 秒上限，
未完成全套执行，超时前未见失败断言。未放宽阈值，超时原因未确定。
复现、命令与完整执行边界见 [修复记录](evidence/issue-239/oauth-review-fixes-2026-12-10.md)。
此前 Lite 包未包含本轮修改；真实 Google／跨电脑和 macOS 验收仍待完成。

### 同步恢复、确认交互与后端预算

Windows x64 的 364 项后端测试在约 43 秒内通过，包含 42 个测试程序和四个包的 doctest。
V03 独占，其余程序最多三个并发，全部测试共用原有硬 60 秒截止时间。5 项 runner 回归
覆盖并发、失败传播及超时进程树终止。

重新授权保留匹配的原数据集，账号切换解除旧绑定并保留学习／outbox；仅手动模式不自动
拉取，空库的多数据集选择须确认，分类重命名与同名创建在两端收敛。未知协议／加密使用
三语升级提示和持久化阻断状态。

25 项原生运行时、4 项调度、40 项 Google Drive 和 63 项同步浏览器测试通过；1 项私有
编译期配置验收跳过。lint、typecheck、build、严格后端 Clippy 和 Rust 格式检查通过。
变位布局另在 PR #246 的独立工作区通过 89 项相关浏览器测试。范围、命令和日志见
[同步验证记录](evidence/issue-239/sync-review-validation.md)。真实 Google／跨电脑、
其他平台和发布提交的 CI 继续分别验收。

### 数据集恢复与分类连续修改

重新授权或账号切换时，缺失数据集不自动创建或上传本地整库；仅首次连接的空库可自动
创建空数据集。显式新建使用本机副本身份，取消或未完成重登保持重新连接状态与同步阻断。
合并分类后连续重命名在两端及检查点恢复副本上收敛，真正并发重命名仍保留冲突。
未绑定客户端关闭不兼容预览后可重新打开选择列表。POSIX 超时清理继续处理剩余进程组，
忽略已退出组的 `ESRCH` 并保留其他清理错误。

Windows x64 独立预编译通过；364 项后端测试命令墙钟 51.19 秒，执行共用硬 60 秒上限。
29 项原生运行时、41 项 Google Drive、5 项 runner 与 64 项同步浏览器测试通过；
1 项私有编译期配置验收忽略。lint、typecheck、build、严格后端 Clippy 和 Rust 格式通过。
源码与日志见[同步验证记录](evidence/issue-239/sync-review-validation.md#数据集恢复与分类连续修改)。
真实 Google／跨电脑、POSIX 平台执行和发布提交 CI 继续单独验收。

### 同名分类创建的检查点恢复

同名分类创建合并保留分类身份及别名，检查点与学习备份以创建态作为共享基线，
实际改名保留内容头。归属增删保留分类内容头，已保存的归属头沿操作链投影到名称版本。
合并前后检查点恢复均支持连续改名，真正并发改名保留双方名称并支持裁决。
沿用已有可空父操作字段；导出不修改本地身份，协议、库结构及备份格式保持一致。
首次连接合并保留检查点的实际分类内容头与本地待上传操作，创建态保持可空父操作。
合并后的检查点与完整 v6 备份恢复副本可继续接收改名，同名合并与真正并发改名
保留本地内容头、身份别名与冲突分支。

Windows x64 的 371 项后端测试通过，命令墙钟 30.85 秒，共用原有硬 60 秒截止时间。
独立预编译、33 项同步引擎测试、Rust 格式、文档及差异检查通过，包含首次连接合并后
的检查点／v6 备份恢复、本地内容头与 outbox 保留、归属增删及并发改名裁决。
源码与日志见[同步验证记录](evidence/issue-239/sync-review-validation.md#同名分类创建的检查点恢复)。
本轮未重跑原生 UI、浏览器、真实 Google／跨电脑及 POSIX 平台执行，未重新制包。
同一源码的 V03 事务检查另有 774.1242 ms 的失败样本，原因未确定，日志保留在上述记录中。

### 检查点对账的内容版本保留（2026-12-11）

创建态检查点保留已有生词、语法与分类的本地版本，新增记录不保存占位内容头。
共享检查点版本不生成新的本地内容操作；缺少完整 journal 的检查点／v6 备份副本
仍按已知父操作识别祖先，保留本地后继、内容头和待上传操作，真实并发修改继续保留分支。
协议、SQLite schema 与备份形状保持一致。

Windows x64 六项针对性回归及全部 39 项同步引擎测试通过。独立预编译与 377 项后端测试、
42 个测试程序及四个包的 doctest 通过，执行保留共用硬 60 秒截止时间。
源码及命令日志见[同步验证记录](evidence/issue-239/sync-review-validation.md#检查点对账的内容版本保留2026-12-11)。
本轮未执行原生 UI、浏览器、真实 Google／跨电脑及 POSIX 平台验收，未重新制包；
上述历史 V03 失败样本的原因仍未确定。

### PR #247 审查修复（2026-12-11）

检查点按评分与撤销 ancestry 接收顺序后继、保留本地后续进度与真实并发分支，
更新已保存历史的生效状态及额度；解除已共享暂停时保留未覆盖的本机暂停操作。
已删除 owner 的首次建卡、迟到评分与撤销沿用删除屏障和保留额度；
检查点删除经现有冲突引擎保留未见编辑，包括编辑后的暂停。
原生 OAuth 配置、解码密钥、构建序列化 JSON 与响应缓冲在释放时清零。
原生验收脚本适配未登录界面的隐藏控件与既有同步 IPC。
协议、学习 schema 和备份格式保持一致。

Windows x64 独立预编译、389 项后端测试（含 51 项同步引擎测试、12 项新增回归）
通过；正式后端命令墙钟 46.79 秒，保留硬 60 秒执行上限。
279 项桌面库测试通过、4 项按既有规则忽略。新构建的原生同步验收通过，
覆盖凭据加密、同步频率 IPC、三主题导航和正常重启，清理后无测试进程遗留。
lint、typecheck、build、Rust 格式、CI 范围的严格后端 Clippy、工作区编译和文档检查通过。
额外的全工作区严格 Clippy 因桌面模块的 39 项既有诊断未通过。
真实 Google／跨电脑、服务配额和 macOS 实机仍待验收；
原有 macOS Intel V03 超时样本的原因及恢复未确认，计时阈值保持一致。

命令、源码、执行证据及平台限制见 [PR #247 修复记录](evidence/issue-239/pr247-review-fixes-2026-12-11.md)。

### Google 免凭据翻译（#256，2026-12-13）

Google 翻译可在设置中独立测试、启用并用于翻译页。共享分片在首片检测后锁定语言，
必要时先回退译向法语再发送增量；中途失败保留已译内容。桌面 HTTP 客户端启用系统
代理支持，固定公开接口拒绝重定向，并限制响应大小、请求时长及整体时长。
翻译偏好仍只保存在本机，学习快照排除这些设置，整库恢复保留当前 Google 偏好。

Windows x64 的 8 项 Google HTTP／分片／时限回归、31 项桌面翻译测试、3 项存储偏好
测试、64 项翻译浏览器测试及原生 fixture 检查通过。lint、typecheck、build、Rust 格式及工作区编译
通过；构建仍有既有 bundle 大小与桌面未使用代码警告。原生 WebView2 实际 IPC 验证
翻译界面、5,000 字符增量、错误分类、取消、15 秒连接期限、重启持久化及整库恢复，
未创建凭据文件。独立预编译通过；首轮完整后端执行触发原有硬 60 秒截止时间，
超时前未见失败断言。隔离重跑的 418 项后端测试与四个包的 doctest 通过，命令墙钟
54.05 秒，未放宽硬 60 秒时限；恢复不说明首轮超时的原因。

真实 Google 连接测试通过，`Bonjour` 译为 `早上好`，耗时 189 ms。测试机器没有启用
OS／环境代理，因此该结果不证明已配置的系统代理路由。降级前切回旧枚举的路径已
检查，旧应用二进制未实际运行；macOS 实机与集成提交 CI 仍待各自验收。
完整命令、红绿回归、截图和原生数据保存在本工作区的 `target/issue-256/`。

### v0.1.0-beta.4 预发行（2026-12-14）

从 `main` 使用原手动发布工作流交付免凭据微软／Google 翻译。用户选择先公开 Windows
x64 与 macOS x64 的 Lite／Full 四个应用包；macOS arm64 在构建成功后补充。
首轮 [发布构建](https://github.com/zardonc/lexique/actions/runs/49348875052) 的 Windows
与 macOS x64 打包通过，arm64 因 GitHub hosted runner 容量不足取消。
[恢复构建](https://github.com/zardonc/lexique/actions/runs/49363182739) 固定使用 macOS 15
arm64 runner，复用已有包，并在完整矩阵通过后向同一 Release 追加缺少资产。

四个应用包和两份现有语音 ZIP 下载后的 SHA256 校验通过。应用及打包源码与首轮
构建提交 `cc32d07` 一致；后续 `6a4f86e`／`4d09a70` 只调整发布 runner、草稿查询、
回归测试及说明。`pnpm lint`、`pnpm typecheck`、`pnpm build`、14 项发布测试和文档
链接检查通过；草稿查询回归先复现失败，修复后实际读取八个已有应用资产通过。
完整日志与恢复制品保存在本工作区 `target/release-beta4/`。

本版 [pre-release](https://github.com/zardonc/lexique/releases/tag/v0.1.0-beta.4) 的
Windows 原生翻译和实网证据归属于 [#259 功能源码](evidence/issue-259/edge-2026-12-13.md)。
macOS 实机、干净机器、签名、公证及正式发行门槛仍待验收。

## continue/NOM 8606 读取边界补充（2027-01-01，整合第 0030 批前）

在 `feat/304-content-0030` 将 `continue / NOM` 追加为冻结行位 8,606，
`pending_pos` 保留 `NOM`，权威源仍为 5,450 个已准入义项；第 0030 批 56 个词头和
全部 135 批词头范围不变。新 POS 仍待内容编写与审核。旧 `continue / ADJ` 的
`b119-1908-continue-adj-selected`、行位 1,908、字段、来源、等级和绑定保持。

源校验、manifest/tasks 一致性、18 项核心源测试、19 项批次测试和 3 项前端 schema
测试通过。Rust `CoreSense` / portable snapshot 路径接受 8,606 的 NOM 并拒绝 8,607；
前端 schema、pnpm lint、typecheck、build 和 rustfmt 检查通过。完整日志及结构保持比较
位于 `target/issue-304-execution/continue-nom8606-boundary-implementation/`。

生成 manifest 保留第 0030 批词头集合，新增 POS 后为 65 个工作单元，按原 64 单元上限
拆成 63 和 2 单元分部。未编写新增义项内容，未构建新版 SQLite 核心资源，未运行完整
backend 预编译／测试或 CI；学习数据库未改动。

## batch 0030 supplemental POS boundary (2027-01-01)

The approved source now appends `contre / ADV` at row 8,607,
`contradictoire / NOM` at 8,608, and `cool / NOM` at 8,609. The existing
`concernant / ADJ` 8,605 and `continue / NOM` 8,606 bindings remain. The source
contains 5,638 admitted senses and 3,488 pending POS groups. Batch 0030 now
contains 207 senses and 229 examples, including one `contre / ADV` sense, three
`contradictoire / NOM` senses and one `cool / NOM` sense. The `contradictoire`
gender remains unresolved and omitted; headword grades remain `contre` A2,
`contradictoire` B2 and `cool` unknown (`null`). Existing source identities,
fields, sources and bindings are retained.

Rust, portable snapshot, source builder, frontend schema, and integration
boundary are updated through row 8,609 with 8,610 as the rejection boundary.
Post-integration source and schema checks passed. A reader capped at 8,606
rejects responses containing rows 8,607–8,609; restoring the old application also
requires restoring its matching core resource. This update changes no learning
database and requires no SQLite capacity change.

The generated manifest retains all 135 batch headword memberships and 544
tasks. Across the first 30 batches, 1,588 headwords have 2,464 senses and 2,496
examples, with 1,576 newly added senses. The content integration receipt records
19 preserved senses and 188 new senses. The approved source and reader boundary
are at row 8,609; an 8,606 reader rejects rows 8,607–8,609, so rollback requires
restoring its matching core resource with the older application. Learning
databases and SQLite capacity limits are unchanged. The regenerated SQLite
resource is 35,639,296 bytes. Source and manifest checks, frontend lint,
typecheck and build, Rust formatting, separate backend precompilation and
full tests, and documentation checks passed on Windows x64. Backend test
execution completed in 52.81 seconds with the hard 60-second limit retained.
Complete commands and results are retained in
`target/issue-304-execution/batch-0030-final-delivery-checks.json`.
CI remains pending manual verification.
