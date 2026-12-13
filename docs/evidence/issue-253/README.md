# Windows 近似查词与最近记录验收（#253）

## 当前版本验收（2026-12-13）

运行时代码与原生验收驱动为 `d31b9a71234fb3eff52fa0a83634af314f0ce5e0`，
tree `13f4137e5607e1d2174e0a300ecfe68f28f6c061`。本节的 Windows release 程序、便携包、
浏览器回归与原生行为均基于该源码。后续交付提交仅更新验收文档和标量结果，
运行时代码、测试驱动及资源与最终交付树一致。

证据拥有者为 `C:\Users\inthe\IdeaProjects\lexique`，根目录 `target/issue-253/`。
平台为 Windows 11 Home x64 `10.0.26300`，现有 WebView2。
完整命令、源码、退出状态和数据保持结果见 [当前检查记录](final-checks.json)；
完整性能标量见 [当前 MDX 样本](final-native-latency.json)。

- 原生程序 `target/release/lexique-desktop.exe`，SHA-256
  `5ab9ee5d156cd7da19899f4663ee052ed4ae474546957a7968dafb54981ac617`。
- 便携包 `target/issue-253/review-final-package/Lexique-0.1.0-beta.2-windows-x64-lite.zip`，
  57,107,816 字节，188 文件校验通过，SHA-256
  `896c0b4eb31c3812f813525ded5f3d0792e43af9ac58f6fae272ab368e5aa1c5`。
- 原生行为、整包恢复与性能分别位于 `review-native-behavior/`、
  `review-native-backup/`、`review-native-latency/`；每个目录含
  `run-metadata.json`、`lifecycle.jsonl` 和 `cleanup.json`。
  三个场景均正常退出，所属 host、worker 和 helper 均无残留。
- 学习快照与同步检查点位于 `review-snapshot-checkpoint/`；
  日志为同一证据根内的 `review-*.log`。

近期历史回归覆盖：首次读取未结束时快速提交新词、切换近似候选和离开查词页，
已显示的词头仍按顺序提交写入。三个场景及相关界面共 **41 项 E2E 通过**。
MDX 公共接口的 **12 项测试通过**：NFC 和 NFD 查询均精确读取以 NFD 存储的
两个重复物理记录，保留源键拼写及 ordinal；大小写或去重音差异仍不能越过严格边界。
原生 IPC 另外覆盖该 NFD 自定义 MDX 的交互与严格读取。

真实原生 UI 保持候选、提示、标签缓存、独立笔记离开保护、变位标记与 D3 跳转。
12 次成功查询后历史为 `école, onze, dix, neuf, huit, sept, six, cinq, quatre, trois`，
原生重启后仍保持 10 条。五个标准词头、两卡与一评分保持，未经严格核实的
`ETRE` 收藏被拒绝。真实文件选择器完成备份导出、预览、整包恢复与重启，
目标历史 `être, école`、原笔记、标准词头、记录 ID 和保存操作重放保持。

实际原生数据库另导出／导入 **61,294 字节**学习快照，
编码／验证／替换 **39,028 字节、14 条记录**检查点。
五条学习记录、两卡、一评分及原笔记保持；恢复与检查点替换分别保留目标本机历史
`local-restored-history` 和 `local-checkpoint-history`，历史不进入学习快照或云端记录。
保存操作重放及导入后的公开编辑保留身份。

实际 Larousse 与 Robert 的输入、导入和计时方法沿用下述来源记录及
[原生延迟入口](../../../apps/desktop/e2e/native-dictionary-latency.mjs)。
冷样本为新进程／解析器／索引，未清空 OS 文件缓存；时钟覆盖 IPC 发出至响应完成，
导入、页面就绪及内存读取位于计时外。三来源轮换覆盖两解析器缓存的淘汰与重载。

| 来源与阶段 | 首次 IPC（ms） | 20 次缓存最大值（ms） | 严格正文（ms） |
| --- | ---: | ---: | ---: |
| FreeDict，新进程 | 18.1 | 4.9 | 3.9 |
| Larousse，新进程 | 227.7 | 7.1 | 5.2 |
| Robert，新进程 | 112.2 | 7.3 | 6.0 |
| Larousse，轮换 | 234.9 | 6.4 | 5.1 |
| FreeDict，轮换 | 16.5 | 6.7 | 4.2 |
| Robert，淘汰重载 | 139.7 | 8.8 | 7.1 |

**126 次近似 IPC、6 次严格正文读取全部通过**，保持首次 1,500 ms、缓存 250 ms、
200 条记录和 4 MiB 正文边界。原生 host 工作集峰值 **66.18 MiB**，
私有提交峰值 **40.79 MiB**；实测增长符合两份 reader／索引的 512 MiB 合计预算，
不包含 WebView2 子进程。第三方文件与正文未加入仓库或随包资源。

前端 lint／typecheck／build、Rust 格式／锁定 workspace 编译、
CI 范围的严格 Clippy 均通过。独立预编译后 **417 项后端测试通过**，
四包 doctest 完成，执行仍受共用硬 60 秒上限约束。
9 个实际争用 V03 样本中最大事务 **40.89 ms**、竞争写入 **66.10 ms**，
原 100／250 ms 断言保持。原生 release 构建与便携资源校验通过。

验收范围为现有 Windows x64 与 WebView2；macOS／ARM64 实机 GUI、干净机器、
整机离线、云端双设备、语音模型及正式发行仍未验证，便携验收包未发布。

## 早期版本验收（2026-12-12）

2026-12-12；对应[规格](../../approximate-lookup-recent-history-spec.md)、
[分片计划](../../approximate-lookup-recent-history-plan.md)与
[#253](https://github.com/zardonc/lexique/issues/253)。Windows 11 Home x64
`10.0.26300`，现有 WebView2；使用实际 Windows release 程序与便携资源，
用户应用、RTSS、个人数据库和其他开发服务保持。

### 源码与证据位置

集成基线 `68822a1ab0ea90f80b314dac18a0228374bfdb76`，包含 #249–#252。
运行时代码与验收驱动提交 `4c9a7886b9254391448d28b66829341b08c1904e`，
tree `3d5624fa12be1d6d0f09396aa36960dc0b82c669`。
原生程序在提交前由同一基线加本提交的 `restore.rs` 修复构建；随后只改测试驱动和文档，
原生运行时代码及资源与该提交一致。编译、执行与文档收尾分别记录。
原生提示驱动源码为
`002aba5731ecbf56aef109718251fc9ec58c7d2e`，tree
`f69be70594b7f50ea33a539d9388a2022aa7a3c3`；与运行时提交的差别为验收驱动和文档。
最终浏览器检查源码为 `e2dd5c01d4a074e43af41ddbc063bc5abed1462a`，tree
`e813a7157e99f7b306ed9a5ae3495ca8a18d3173`；现有端到端夹具明确返回精确匹配类型，
shell／learning-layout 外部请求检查使用测试配置的 `baseURL`。
导航断言验证严格原形自动选择、独立身份与显式切换，时限保持。
完整 Rust 检查源码为 `47ea27e218b0e4ee7099f1ddd805a67c3490c421`；
至最终浏览器源码仅改端到端测试，运行时代码、Rust 与资源保持。

拥有证据的工作树为
`C:\Users\inthe\.t3\worktrees\lexique\t3-bcf6f167-4064bd5e113df6b2`，
证据根为 `target/issue-253/`。完整日志、原生数据库、截图、备份和崩溃 dump
留在此工作树；其他审查工作树应从此路径读取。

- 程序：`target/release/lexique-desktop.exe`，SHA-256
  `95d5168c09673e4bcfe1b4c3d4f4169c0994014188704fc9b6e67fe365cf6a7c`。
- 便携 ZIP：`target/issue-253/package-fixed/Lexique-0.1.0-beta.2-windows-x64-portable.zip`，
  57,105,325 字节，SHA-256
  `f0e0999897e6183e916c48029b8121cd61e90ecb40d5723499ad96eddf921a58`。
  解压 293,446,983 字节，188 个文件通过打包器校验。
- 原生行为：`target/issue-253/native-behavior-08/`；
  原生整包恢复：`target/issue-253/native-backup-green/`；
  性能：`target/issue-253/native-latency-05/`；
  实际学习快照与检查点：`target/issue-253/snapshot-checkpoint/`。
- 执行日志：`target/issue-253/evidence/`，每个原生目录另含
  `run-metadata.json`、`lifecycle.jsonl`、结果和 `cleanup.json`。

### 原生行为与学习数据

[原生验收驱动](../../../apps/desktop/e2e/native-approximate-check.mjs)
复用既有 native24、设置和 Windows 文件选择器入口。`behavior` 模式通过
真实 IPC 验证核心、法中、随包法英与实际导入自定义 MDX 的精确优先、近似回退和
严格关闭开关；真实 UI 验证全局提示、标签恢复、多候选切换保留输入、历史更新、
未保存笔记离开保护、变位近似格与 D3 原形／变位关联。`j'ai` 保持撇号等价的精确结果。
未提交的输入编辑保持当前提示；离开查词页、返回空态与无匹配查询隐藏提示，
重新提交近似查询后显示提示。

收藏拒绝未经严格词典核实的 `ETRE`；`a`、`à`、`été`、`être`、`école`
保持五个标准词头，NFD 输入仍读取 NFC `été`。真实加入复习后保留两卡与一条评分。
12 次查询后历史为 `école, onze, dix, neuf, huit, sept, six, cinq, quatre, trois`，
最多 10 条、去重、排序、无结果排除和原生重启均通过；主窗口实际命令调用通过权限清单。

`backup` 模式通过真实文件选择器创建、预览、整包恢复和重启。
学习备份不包含本机历史；目标历史 `être, école`、标准词头、原笔记、记录 ID
和保存操作重放保持。整包恢复在 staging 中按原顺序保留目标历史，
对应[既有恢复回归](../../../apps/desktop/src-tauri/src/restore_domain_tests.rs)。

[公开存储验收入口](../../../crates/storage/examples/recent_lookup_acceptance.rs)
读取已经停止的原生行为数据库，实际导出／读取／导入 61,118 字节学习快照，
并编码／验证／替换 39,028 字节、14 条记录的同步检查点。
五条记录、两卡、一评分、笔记、保存操作与标准词头身份保持；快照后的公开编辑保持 ID，
源数据库不变，目标本机历史分别保持 `local-restored-history` 和
`local-checkpoint-history`，均不进入快照或云端记录。

### 实际 MDX IPC 延迟与内存

使用仓库外的实际文件：
`C:\Users\inthe\.t3\scratch\lexique-spec-248\corpora\larousse.mdx`
（21,564,863 字节）与同目录 `robert.mdx`（56,125,853 字节）。
原始文件名、固定来源 URL、大小和实际匹配摘要见 [corpora.json](corpora.json)，
对应既有 [#3 来源记录](../issue-3/samples.json)。第三方文件和正文未加入仓库或随包资源。

[延迟入口](../../../apps/desktop/e2e/native-dictionary-latency.mjs)
通过实际设置 UI 导入两文件，用原生 IPC 查询 `ETRE`；每个来源重新启动进程，
确认页面就绪后测量首次 parser／折叠索引查询和 20 次缓存查询。
时钟覆盖 `invoke` 发出至响应完成；文件导入、页面就绪与取进程内存均在计时外。
未清空操作系统文件缓存，冷样本指进程／解析器／索引冷启动。

| 来源与阶段 | 首次 IPC（ms） | 20 次缓存最大值（ms） | 缓存标准词头正文（ms） |
| --- | ---: | ---: | ---: |
| 随包 FreeDict，新进程 | 18.7 | 4.3 | 3.8 |
| Larousse，新进程 | 233.5 | 9.7 | 5.6 |
| Robert，新进程 | 111.9 | 8.4 | 6.2 |
| Larousse，三来源轮换 | 228.4 | 8.3 | 5.3 |
| FreeDict，三来源轮换 | 20.8 | 7.3 | 5.2 |
| Robert，淘汰后重载 | 155.1 | 8.4 | 7.5 |

126 次近似查询及 6 次严格标准词头正文读取均通过；每次执行继续约束首次
≤ 1,500 ms、缓存 ≤ 250 ms、≤ 200 条记录／4 MiB 正文响应。
Larousse 的首候选 `Etre` 为 15 字节重定向，同时实读 `être` 的 2,354 字节正文；
Robert 实读 78,026 字节正文。未匹配正文不解码与响应边界由既有公开 MDX 回归覆盖。

三来源顺序 `[Larousse, FreeDict, Robert]` 超过现有两解析器缓存，实际覆盖淘汰和重载。
所属原生 host 最大工作集 66.49 MiB、最大私有提交峰值 40.60 MiB；
实测增长低于两份 reader／折叠索引的 512 MiB 合计预算
（每份 reader 192 MiB、索引 64 MiB）。此内存数字不包含 WebView2 子进程。
每次原生运行保持既有 60 秒硬限，正常退出并清理所属进程。
全部标量样本见 [native-latency.json](native-latency.json)。

### 检查命令

使用 PowerShell 7、仓库固定 pnpm／Rust、MSVC 初始化与 `--locked`。
完整命令、退出状态、执行时间和数量见 [检查记录](checks.json)。

| 检查 | 结果 | 所属日志／结果 |
| --- | --- | --- |
| `pnpm lint`／`pnpm typecheck`／`pnpm build` | 通过 | `evidence/lint-closeout.log`／`typecheck-closeout.log`／`build-closeout.log` |
| `pnpm rust:fmt`／`pnpm rust:check` | 通过 | `evidence/rust-fmt.log`／`rust-check.log` |
| `pnpm rust:test:build` | 独立预编译通过，61.60 秒 | `evidence/rust-test-build.log` |
| `RUST_TEST_NOCAPTURE=1 pnpm test:rust` | 412 通过，零忽略，四包 doctest 通过（0 项） | `evidence/rust-full-isolated.log` |
| `pnpm --filter @lexique/desktop exec playwright test --config ../../target/issue-253/playwright.config.mjs` | 完整 780 通过，零失败／跳过／重试，10.6 分钟 | `evidence/e2e-report.json`／`e2e-full.log` |
| `pnpm test:desktop:lib` | 九分区，291 通过，4 按用途忽略；含预编译 263.05 秒 | `evidence/test-desktop-lib.log` |
| `pnpm test:native:fixtures` | 2 通过，零跳过 | `evidence/fixture-green.log` |
| `pnpm desktop:build --no-bundle` | Windows x64 release 构建通过，Rust 编译 1 分 47 秒 | `evidence/native-build-fixed.log` |
| `python -B -X utf8 scripts/package_portable.py --output-dir target/issue-253/package-fixed` | 实际便携 ZIP 及 188 文件校验通过 | `evidence/portable-fixed.log` |
| 原生行为／整包备份／MDX 延迟入口 | 全部通过 | `native-behavior-08/`／`native-backup-green/`／`native-latency-05/` |
| `cargo run --locked --release -p lexique-storage --example recent_lookup_acceptance -- target/issue-253/native-behavior-06/Lexique-data/data/lexique.sqlite3 target/issue-253/snapshot-checkpoint` | 实际学习快照与检查点替换通过 | `evidence/snapshot-checkpoint.log` |

完整 Rust 执行前已停止所属原生应用、Playwright 浏览器及其 1445 服务。
pnpm 命令墙钟 60.11 秒包含启动与测试程序清单读取；runner 在清单读取后开始原硬
60 秒执行期限，全部测试与 doctest 通过，未增加时间或排除 V03。
九个 V03 样本均实际争用，最大事务 60.47 ms、最大竞争写入 94.91 ms。
桌面四个忽略项分别为私有编译 OAuth 配置、独立原生翻译 host 与两个中断子进程入口。
浏览器配置使用已核实的 Edge、3 workers、独占 1445 和 `reuseExistingServer: false`；
最终运行前 learning-layout 与严格原形选择的 smoke 两项通过，超时保持。
完整浏览器结束后 1445 无所属监听者；三个最终原生场景的 cleanup 均无所属残留进程。
文档检查与 diff 检查记录在 `evidence/docs-final.log` 和交付 receipt；
文档收尾不改变最终验收源码的运行时代码或测试。

### 验收限制

使用现有 Windows x64／WebView2 环境，未验证 macOS、ARM64、干净机器、
整机离线、云端双设备同步、语音模型或正式发行；此包未发布。
大 MDX 的 Playwright instrumentation 曾触发 WebView2 access violation：
`0xC0000005`，异常地址 `0x1801490AF` 位于 `RTSSHooks64.dll + 0x1490AF`。
所属 dump 与诊断保留在证据目录；用户 RTSS 进程及设置保持。
实际大文件通过原始 CDP 导入／IPC 验收，此结果不证明其他 instrumentation 的稳定性，
也不沿用旧报告的排除决定。后台计时和 renderer 失败分别记录。
