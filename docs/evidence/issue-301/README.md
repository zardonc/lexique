# 第一阶段工具链与公共缓存交付（#301）

2026-12-29，工单 [#301](https://github.com/zardonc/lexique/issues/301)，
父规格 [#296](https://github.com/zardonc/lexique/issues/296)。验证源码基线为
`ed37c17990083f78fd6cdcdd2f4603e540f07e6e`；本票只清理已确认的公共区旧编译缓存
并记录交付，不修改业务源码、依赖锁文件或用户学习数据。

完整清单、执行脚本、日志与收据保留在本机
`C:\Users\inthe\IdeaProjects\cargo-build-cache\evidence\issue-301`。

## 后续开发基线

| 项目 | 固定约定 |
| --- | --- |
| 工具链 | `rust-toolchain.toml` 固定 Rust/Cargo 1.101.0；从 checkout 根执行 `rustup which cargo`，将其工具链目录放在 PATH 首位，Windows 初始化 MSVC |
| 公共根 | `C:\Users\inthe\IdeaProjects\cargo-build-cache` |
| 中间产物 | `.cargo/config.toml` 的 `../cargo-build-cache/{workspace-path-hash}`；当前 checkout 为公共根下 `75\2a4aa884731324` |
| 最终产物 | `../cargo-build-cache/targets/lexique`；以 pinned Cargo 的 `metadata --locked --offline --no-deps --format-version 1` 返回的 `target_directory` 为准 |
| 独立 checkout | 中间目录按工作区隔离；并行 checkout 使用公共根下各自独有的 `CARGO_TARGET_DIR`；其他父目录的 checkout 还须显式设置独立的 `CARGO_BUILD_BUILD_DIR` |
| 产物消费 | Web/WASM 准备、桌面构建、原生测试、Windows/macOS 打包和 CI 按已适配的 Cargo 元数据／编译 JSON 读取实际产物，不假定 `./target` |
| 资源与证据 | 原有资源准备目录、包、规划和验收材料继续保留在 `lexique\target`；新日志与证据使用公共最终目录的专用子目录或公共根下任务证据目录 |

直接跨工作区共享中间目录仍不满足相同包身份的产物隔离要求，
`shared_mode=limited`。工作区隔离是本阶段采用的布局，不将集中管理称为完全共享。
完整配置、环境覆盖优先级及命令见[开发说明](../../development.md#公共-cargo-中间缓存300)。
本机 `LOCAL-DEV-ENV.md` 提供相同约定，保持本地忽略状态；其他 checkout 以本交付及
已跟踪的开发说明为准。

## 清理范围与保留项

清理前记录了 9 个工作树、8 份 stash、活动进程与全部文件路径／长度。
未发现 Cargo、rustc、rust-analyzer 或 Lexique 活动进程；其他 Node 和 WebView
进程保持运行。旧 profile 的 `.cargo-build-lock` 以独占方式打开，核对 Lexique
fingerprint、实际文件数／长度及目录归属后才执行删除。

仅删除公共根下以下四个旧 profile 各自的 `.fingerprint`、`build`、`deps`、
`examples` 和 `incremental`，共 20 个目录。profile 本身、锁文件及目标标记保留。

| 旧 profile（相对公共根） | 保留的其他内容 |
| --- | --- |
| `debug` | profile 锁文件 |
| `release` | profile 锁文件 |
| `wasm32-unknown-unknown\wasm` | profile 锁文件、上层 `CACHEDIR.TAG` |
| `x86_64-pc-windows-msvc\release` | `dictionary`、`conjugation`、`frequency`、`backup-notices`、profile 锁文件和上层目标标记 |

公共根的 `wasm` 仅含宿主依赖，没有独立的 Lexique fingerprint，归属未确认，保留。
`75` 中当前工作区缓存、`targets` 中最终产物、`target` 中历史包、`probes`、
`evidence` 及其他项目内容均不在删除清单内。未执行项目级 `cargo clean`，
未清理公共根、仓库原 `target`、工作树、stash 或任何用户数据目录。

| 计量 | 结果 |
| --- | --- |
| 删除文件 | 12,035 个，8,179,176,514 字节（约 8.18 GB／7.62 GiB） |
| 清理后保留的原公共区文件 | 38,455 个，21,431,600,577 字节；新增验证缓存与交付包另计 |
| 仓库原 target | 清理前 45,087 个文件、30,320,314,844 字节；全部文件仍在 |
| 验证结束的公共区占用 | 40,199 个文件、22,250,258,184 字节；包含本次新增探针、包、原生夹具与证据 |
| 验证结束的仓库 target 占用 | 45,113 个文件、30,329,197,832 字节；保留原文件并包含构建新增内容 |
| 字节对照 | 旧 Cargo WASM 与旧 Windows Release 程序与留存副本逐字节相同 |
| 公共区保护项 | 当前编译／最终目录之外的 1,586 个保留文件均仍在且长度一致，包括资源、旧包与既有证据 |

空间按已删除文件的逻辑长度计量；未将并发系统活动中的卷空闲差值当作清理收益。
`cleanup-plan.json`、`cleanup-receipt.json`、`public-preservation.json`、
`legacy-target-before.json` 和 `preservation-after.json` 记录具体范围及结果。
文件存在性复核覆盖 Windows 长路径。`disk-after.json` 记录结束时的占用快照；
相较清理前公共区的 29,610,777,091 字节，包含新增验证内容后净减少约 7.36 GB。

## 冷／暖构建与隔离

清理前在有效新布局完成 `cargo build --locked --offline --release -p lexique-core
--example schedule`。清理后的探针采用本次独立冷缓存、相同源码／工具链与同一设备，
报告为 `cache-probes/run-9flmyo2i/report.json`。

| 样本 | 冷构建 | 暖构建 |
| --- | --- | --- |
| 独立 A（相同包身份、独立中间目录） | 1.974 s | 0.046 s |
| 独立 B（相同包身份、独立中间目录） | 1.912 s | 0.045 s |

直接共享探针的首次依赖构建为 2.675 s，第二工作区 0.595 s，后续暖构建 0.042 s。
不同包名的同名程序、六类 miss 与并行等待均通过；相同包身份的直接共享样本仍误复用。
独立目录冷／暖样本均输出各自正确内容；临时 A 的清理不影响 B 的程序、资源和证据。
这些是小工作区的 Cargo 命令计时，不代表完整应用冷构建收益；生产目录未强制清空。

## 自动验证

| 命令／边界 | 结果 |
| --- | --- |
| `cargo fmt --all --check`、`pnpm rust:test:build`、`pnpm test:rust` | 通过；481 项测试、54 个测试程序和四组 doctest，预编译独立，执行硬限仍为 60 秒 |
| `pnpm lint`、`pnpm typecheck`、`pnpm bff:typecheck` | 通过 |
| `pnpm bff:build`、`pnpm scheduling:build`、`pnpm learning:build` | 通过，消费公共最终目录 |
| WASM ABI、`pnpm test:scheduling`、`pnpm test:learning`、`pnpm test:learning:backups` | 通过 |
| 公共缓存探针 | 通过；直接共享能力 `limited`，隔离回退及临时清理保留通过 |
| 原 target／公共区保留复核 | 通过；详见保留收据 |
| `pnpm desktop:build --no-bundle --target x86_64-pc-windows-msvc --profile release` | 通过；程序位于公共最终目录 |
| Windows Lite 打包及产物消费 | 通过；ZIP 60,476,483 字节、安装内容 300,217,409 字节，188 个文件校验通过，包内程序与公共 Release 程序相同 |
| Cargo／Web 准备／Web 发出 WASM | 2,781,459 字节且逐字节相同；Node／Worker bundle 均存在 |
| 原生离线烟测 | 隔离 SQLite 启动、三份随包词典九次查询、变位 IPC 和重启通过；自有 host／worker／helper 均为零 |
| `pnpm test:tooling` | 101 项通过、1 项因缺少已验证语音包／Opus 输入跳过；不据此宣称完整语音发行通过 |
| `pnpm test:docs`、`pnpm test:docs:validator` | 677 份文档及 13 项校验器回归通过；交付记录最终补充另经定向格式／链接检查 |

执行日志与收据按 `rust`、`frontend`、`wasm`、`desktop`、`probe` 和 `package`
保存在本票证据根。`artifacts.json` 记录实际消费路径；原生夹具保留在公共区
`target\release-v0.1.0-beta.1\issue301-...`，具体路径见 `native-destination.txt`。
原生检查从本票证据根启动，以符合既有夹具对测试目的目录的限定；学习库为本次新建，
不读取或覆盖已有用户学习目录。
本阶段不修改 UI 流程；完整桌面 E2E 与 Web/PWA 套件未重跑，适用完整 Rust 与工具
回归各执行一次，原生运行及产物消费另按上表验证。

## 回退与后续边界

回退目录时，仅在当前任务进程把 `CARGO_BUILD_BUILD_DIR` 和 `CARGO_TARGET_DIR`
同时设为原仓库 `target` 的绝对路径，重新执行 metadata 核对。完成后恢复原环境值；
原先未设置时删除该进程的覆盖变量即可恢复公共配置。无需搬移或清空任一目录，
原资源、历史发行物和旧 WASM／程序仍作为回退输入保留。
旧工具链对照使用已安装的 1.99.1，明确解析其 Cargo/rustc；不使用本机可能过时的
`stable` 别名作为版本证据。重新构建旧版本时使用独立目录并核对实际产物，
不将本次探针的工具链 miss 对照当作完整旧版本发行验收。

后续核心词典与可选资源任务采用本阶段固定工具链、工作区隔离及真实产物消费约定。
完整人工语言审核留到后续使用；Docker、macOS 实机／DMG、托管 CI、完整语音发行输入、
真实云账户与完整 PWA 更新用例分别保持其既有待验状态。
本票不替代平台、内容或正式发行验收，见[验证记录](../../verification.md)。
