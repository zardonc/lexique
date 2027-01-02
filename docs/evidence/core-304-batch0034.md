# 第 0034 批核心内容验证

[#358](https://github.com/zardonc/lexique/issues/358) 的冻结范围为 `culpabilité` 至 `degré`，
共 51 个词头。在既有冻结绑定内新增 299 个义项，保留 36 个原义项，
共 335 个已准入义项和 394 条法英中例句；每个义项均有一至三条例句。

## 来源与保持性

编辑与独立审核由不同执行者承担。各片内容、补充词性及例句出处审核完成，
419 个唯一固定来源键均有明确决定。字段和例句保留版本、许可、署名、原作链接、
原文位置及真实修改说明；原创教育例句与词义参考来源分别标明。
208 条原创例句补齐出处，69 条已有例句保留原作者、许可、版本和原文，
只补充准确的词义上下文链接。全部 277 条与原编辑输入逐值核对一致。
新来源段落可以映射至原核心；原核心继续保留其已审核的版本、语言和行号，
例句词义上下文采用该核心的字段出处。

`cérébral / NOM`、`dame / ONO` 和 `de / DET:ART` 的冻结绑定均补齐内容。
`de / ART:def` 保留冻结绑定与原词元记录，按有证据的源标签错误排除；
部分冠词义采用广义冠词 `DET:ART`，`des` 的前置形容词词形继续保留来源决定。
四个既有来源键追加补充核心目标，原映射目标保持。
全部原核心、例句、出处、身份、等级、行位、绑定及批次外内容保持。
135 个冻结批次不变，读取边界保持 8,609；资源更新不回写学习数据。

## Windows x64 验证

2027-01-02，在基线 `89f2bcb48daa96ed3b999dc24255208096e855d5` 与本批变更上完成：

| 检查 | 结果 |
| --- | --- |
| `pnpm lint` | 通过 |
| `pnpm typecheck` | 通过 |
| `pnpm build` | 通过 |
| `pnpm --filter @lexique/desktop exec playwright test core-article.spec.ts core-contract.spec.ts core-pilot.spec.ts --workers=4 --reporter=line` | 通过 |
| `pnpm test:core:scope` | 通过 |
| `pnpm test:core:content` | 通过 |
| `pnpm core:scope:validate` | 通过 |
| `python -B -X utf8 scripts/core_batches.py resources/core-source-304/source.json resources/core-source-304 --validate-content-batch content-304-0034` | 通过 |
| `cargo fmt --all -- --check` | 通过 |
| `pnpm rust:test:build` | 通过 |
| `pnpm test:rust` | 通过 |
| `python -B -X utf8 target/issue-304-execution/batch-0034-final-preparation-v1/verify_runtime.py` | 通过 |
| 权威源、运行 JSON 与 SQLite 保持性比对 | 全部核心与内容一致，前 34 批完整 |
| SQLite `quick_check` | 通过 |

前端检查包含 lint、typecheck、build 和 24 项核心相关 Playwright 测试，
覆盖冠词三语查询、加入草稿、摘要保持、显式摘录和保存。
Python 核心范围 39 项、Node 核心 schema 5 项及核心内容 2 项通过。
Rust 单独预编译后运行完整共享后端测试，保留 60 秒硬执行超时。
SQLite 为 49,745,920 字节；资源容量准入继续单独验收。
当前权威源含 7,220 个已准入义项、3,359 个待建设词性组。
前 34 批累计覆盖 1,801 个词头、4,172 个已准入义项与
4,285 条三语例句，其中新增 3,158 个义项。
完整本地日志和保持性记录位于 `target/issue-304-execution/batch-0034-final-preparation-v1/`。

## 读取与回退边界

`DET:ART` 由 Python、Rust 和前端共同支持，界面使用“冠词／Article”。
字段结构、资源格式、SQLite schema 与学习快照版本保持。
旧读取器会拒绝含该值的查词结果、生词摘要或快照；单条不支持的记录
可使整份响应或导入失败。回退应用时同时恢复旧词典资源，保留已摘录的新摘要
及新备份，读取或恢复这些记录须使用支持该值的读取器。

本轮验证限于 Windows x64 开发环境、资源和自动化界面检查；未运行原生 GUI
实机流程或其他平台验证。额外词性候选、全量内容及正式 R1/R2/R3 继续分别验收，
#358 保持开放。CI 由用户处理。范围见[固定契约](../core-scope-304.md)。
