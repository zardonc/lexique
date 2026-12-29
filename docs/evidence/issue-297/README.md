# Rust 工具链验证（#297）

## 固定版本与保留配置

2026-12-28 的任务基线上选择 Rust/Cargo `1.101.0`，官方发布时间为 2026-12-24。
运行时独立获取稳定通道清单及 `1.101.0` 版本清单，Windows x64 的 rustc、Cargo、
rustfmt、Clippy 与 `wasm32-unknown-unknown` 均可安装。实际 rustc 为
`4fe83d837`（2026-12-22，LLVM 23.1.8），Cargo 为 `6b5fa4792`（2026-12-16）。
原 pin `1.99.1` 已安装并完成对照，保留的源提交为
`44af484e959e59fffd8fb8dc1d7dc6aee0f5e0fc`，ref 为 `baseline/spec-297-wasm-44af484e`。

根工具链、发行 workflow 与 BFF Docker 构建阶段使用相同明确版本；普通 CI 从根
`rust-toolchain.toml` 选版。工作区及独立 MDX 工具的最低版本继续为 `1.99`：本次没有
使用新语言／Cargo API，也没有新增依赖；最低版本声明与固定构建版本分别维护。
本机验证的是 `1.99.1` 和 `1.101.0`，没有补充 `1.99.0` 的 MSRV 认证。

`profile.test`、sha2 测试优化、桌面 release、WASM 的 `opt-level = "z"`、LTO、
单 codegen unit、符号裁剪及 getrandom 目标 cfg 均保留。共享核心、26 个 JSON ABI、
学习备份格式、云同步协议、应用特性和锁文件未修改。

## 对照边界

两版在同一工作树、相同源提交／锁文件、Windows x64、Ryzen 9 8945HS（8 核／16 线程）、
32 GB 内存、MSVC `14.52.37025`、SDK `10.0.28000.0` 上运行，`CARGO_BUILD_JOBS=8`，
无 rustc wrapper 或外部 build-dir。PowerShell 7、Node `26.13.1`、pnpm `11.25.0`、
Python `3.14.10`；原生命令初始化 MSVC，并将 `rustup which --toolchain VERSION cargo`
所在目录放在 PATH 首位。执行日志的 UTC 日期为 2026-12-29，任务上下文日期为 2026-12-28；
候选的 2026-12-24 发布在两者之前。

下载／registry 缓存预先可用。每版使用本工作树内独立且原先不存在的 Cargo target 目录；
后端 test、桌面 release、WASM profile 顺序构建，各 profile 的首次编译为冷构建，
紧接的同命令为暖构建。WASM 可能复用此前的宿主 proc-macro；冷构建不代表 OS 文件缓存清空。
前端与资源准备不计入构建对照；全部源码在两版计时之间保持不变。

首轮旧版后端与前端资产准备重叠，225.49／1.25 秒和候选 200.01／1.21 秒只保留在原始日志。
正式后端比较使用随后独立、无任务前端／原生构建重叠的串行两版冷／暖构建。

| 工作负载 | 1.99.1 冷／暖（秒） | 1.101.0 冷／暖（秒） |
| --- | --- | --- |
| 四个后端包测试预编译 | 186.14／1.15 | 170.86／1.70 |
| Windows 完整桌面 release | 441.65／5.63 | 433.34／6.09 |
| 共享核心 WASM profile | 71.65／2.26 | 65.81／2.24 |

| 最终文件／中间文件 | 1.99.1（字节） | 1.101.0（字节） |
| --- | --- | --- |
| Windows `lexique-desktop.exe` | 36,134,400 | 35,979,264 |
| WASM | 2,784,184 | 2,781,459 |
| WASM gzip（Node zlib 默认） | 635,408 | 633,965 |
| 动态库 | 1,766,912 | 1,769,984 |
| 静态库 | 256,275,876 | 256,889,980 |
| `.exe` 调试符号 PDB | 15,036,416 | 15,192,064 |
| 库调试符号 PDB | 2,772,992 | 2,830,336 |
| Cargo 中间文件逻辑长度合计 | 8,266,092,651 | 7,811,386,287 |

中间文件在两版完整对照后、额外验收前统计，排除表中最终文件，包含测试程序、
重复的 deps 输出、incremental 和 build-script 结果；不含 registry、生成资源、
证据、运行时缓存或任何 `Lexique-data`。这是逐文件逻辑长度，硬链接会重复计数，
不等于 NTFS 物理占用。发布 ZIP、完整资源包与运行时内存未在本次测量。

候选的小幅体积收益及兼容性支持统一稳定 pin；桌面暖构建略慢，静态／动态库和 PDB
略大。单次冷／暖样本不足以证明普遍提速，WASM gzip 仍高于原 350 KiB 设计目标。
没有据此调整 profile 或宣称 nightly／新版本必然更小。

## 验收与限制

选定 pin 的 Windows x64 检查通过：

| 检查 | 命令／结果 |
| --- | --- |
| 格式 | `cargo fmt --all --check`，通过 |
| 锁定工作区编译 | `cargo check --locked --workspace`，通过 |
| 严格后端 Clippy | `cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --all-targets -- -D warnings`，通过 |
| 测试预编译 | `pnpm rust:test:build`，通过；与执行计时分离 |
| 后端执行 | `RUST_TEST_THREADS=1 RUST_TEST_NOCAPTURE=1 pnpm test:rust`，481 项通过，0 失败／忽略，54 个程序及四包 doctest；完整命令 32.55 秒，runner 硬 60 秒保持 |
| WASM 构建／执行 | `pnpm wasm:build`、`node scripts/check-wasm.mjs`，通过 |
| 原生／WASM 排程 | `pnpm test:scheduling`，74 个固定向量与 4,096 个校准向量通过，排程字段零差异；原生 release example 与实际 WASM 对照 |
| 原生／WASM 学习 | `pnpm test:learning`，133 个对照通过；字段精确相等、无 host imports、临时缓冲区释放及重复大快照内存复用 |
| 原生／WASM 备份 | `pnpm test:learning:backups`，22 个对照通过；旧 JSON、桌面 Stored／Included 备份、损坏输入与缓冲区释放 |
| Windows release | `cargo build --locked --release -p lexique-desktop`，两版及选定 pin 通过；18 项既有桌面警告保留 |
| 前端构建前置 | `pnpm install --frozen-lockfile`、`pnpm lint`、`pnpm typecheck`、`pnpm build`，通过；生成原生编译所需静态资源 |
| 文档 | `pnpm test:docs`、`git diff --check`，通过 |

本次没有桌面 GUI／真实云端／离线首装验收，没有 macOS 或 Windows ARM64 执行、
Linux Docker 构建、签名或发行打包；改动后的托管 CI 尚未运行。现有 CI 矩阵仍保留对应
原生编译／测试，Docker tag 已确认存在，但 tag 可用不证明镜像构建成功。实际 Node WASM
调用证明这些冻结 ABI 的行为，不替代 IndexedDB、浏览器持久性／多标签、移动实播或云盘
服务验收。既有 M5／M6 和 macOS Intel V03 平台门槛保持。

## 重放与回退

先按[开发说明](../../development.md#开始开发)准备依赖，Windows 初始化 MSVC 并确认
实际 Cargo 解析到所选固定版本。以下命令在仓库根运行；保留预编译与执行分离。

```powershell
$taskPinnedCargo = rustup which cargo
$env:PATH = (Split-Path $taskPinnedCargo) + ';' + $env:PATH
cargo fmt --all --check
cargo check --locked --workspace
pnpm rust:test:build
$env:RUST_TEST_THREADS = '1'
$env:RUST_TEST_NOCAPTURE = '1'
pnpm test:rust
pnpm wasm:build
pnpm scheduling:build
pnpm learning:build
node scripts/check-wasm.mjs
pnpm test:scheduling
pnpm test:learning
pnpm test:learning:backups
pnpm build
cargo build --locked --release -p lexique-desktop
pnpm test:docs
```

完整本机日志、命令／状态／耗时 JSON、版本清单和计量脚本保留在实现工作树的
`target/spec-297-toolchain/`；`run.ps1` 用 `VERSION-artifacts` 控制最终输出，
`backend-compare.ps1` 运行独立两版后端对照。现有 WASM 对照脚本仍读取默认 target，
验收时只将本次编译的 WASM 与两个 example 程序复制到本工作树默认位置。
公共中间缓存与外置产物消费者由后续票处理。

工具链回退可将根 pin、发行 workflow 及 Docker builder 同步恢复为 `1.99.1`，
再执行上述验收。完整源回退使用单独分支，先确认拥有者的编辑已保存：

```powershell
git status --short
git show baseline/spec-297-wasm-44af484e:rust-toolchain.toml
git switch -c recovery/spec-297-wasm baseline/spec-297-wasm-44af484e
```

保留所有 stash、忽略的资源／证据和完整便携 `Lexique-data`；此任务无数据迁移，
工具链回退不更改学习数据。主工作树由并行 #302 拥有，本次没有修改其文件。

## 官方来源

- [Rust 1.101.0 发布公告，2026-12-24](https://blog.rust-lang.org/2026/12/24/Rust-1.101.0/)
- [稳定通道发行清单](https://static.rust-lang.org/dist/channel-rust-stable.toml)
- [固定 1.101.0 发行清单](https://static.rust-lang.org/dist/channel-rust-1.101.0.toml)
- [Cargo rust-version 的最低版本语义](https://doc.rust-lang.org/cargo/reference/rust-version.html)
- [Rust 官方 Docker builder tag](https://hub.docker.com/v2/repositories/library/rust/tags/1.101.0-bookworm)
