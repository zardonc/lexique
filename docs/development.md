# Development

Build and test Lexique from source. For the product overview, see [README](../README.md).

## 公共 Cargo 中间缓存（#300）

后续开发采用 [#301 第一阶段交付基线](evidence/issue-301/README.md)。
2026-12-29 已按明确清单清理公共区旧 Cargo 中间目录；原 `lexique\target`、
资源、历史包和证据保留。后续清理仍须逐项确认归属和使用状态，不能整根删除公共缓存。

固定工具链为 Rust/Cargo 1.101.0。仓库 `.cargo/config.toml` 设置
`build.build-dir = "../cargo-build-cache/{workspace-path-hash}"`；Cargo 从 checkout 根目录
解析相对路径，以工作区 manifest 路径的 hash 分配独立子目录。
本机公共根目录为 `C:\Users\inthe\IdeaProjects\cargo-build-cache`。
`build.target-dir = "../cargo-build-cache/targets/lexique"` 将后续最终产物写入公共根下的
`targets\lexique`；中间缓存继续按工作区 hash 隔离。已有
`C:\Users\inthe\IdeaProjects\lexique\target` 中的资源、发行包、证据与 WASM 保留原位，
不搬运旧目录。资源准备目录与 Cargo 最终产物目录各自独立，桌面构建从已有资源目录读取。

中间目录按命令行 `--config build.build-dir=...`、`CARGO_BUILD_BUILD_DIR`、当前仓库
配置、祖先目录配置、Cargo home 配置的优先级选择。最终目录独立按 `--target-dir`、
`CARGO_TARGET_DIR`、Cargo `build.target-dir` 选择；最终目录变化不改变公共中间目录。
可用 `cargo metadata --no-deps --format-version 1` 查看 `build_directory` 和
`target_directory`。其他位置的 checkout 可用 `CARGO_BUILD_BUILD_DIR` 指向上述公共根下
该工作区独有的绝对路径，
无需修改其他项目或全局 Cargo 配置。同一项目的多个 checkout 并行构建时，应分别设置
`CARGO_TARGET_DIR` 为公共根下各自独有的最终目录。

探针在同一中间目录观察到条件匹配的公共依赖复用，以及版本、features、profile、目标、
工具链和 rustflags 改变后的 miss；源位置也可能影响指纹。Cargo 1.99.1 的不同包名同名程序
在后续暖构建中误读另一工作区内容；1.101.0 的该样本通过，但相同包身份样本仍存在误复用。
因此直接共享模式未满足产物隔离要求，默认使用工作区隔离回退。这只集中管理中间目录，
不代表当前配置实现跨项目依赖复用；不应把 `CARGO_BUILD_BUILD_DIR` 指向公共根来绕过隔离。

回退到原布局可在当前进程将 `CARGO_BUILD_BUILD_DIR` 和 `CARGO_TARGET_DIR` 均设为仓库
`target` 的绝对路径；删除这两个环境变量即恢复配置。中间产物和最终产物保持可重新构建，回退无需删除公共缓存或
现有 target。公共配置生效时不要运行 `cargo clean`：它会清理当前中间目录，可能影响
共享者。单项目清理必须先确认最终目录和中间目录均为该项目独有；本票只在现有
target 之外的新建临时工作区执行清理隔离测试，不清理 Lexique 当前 target 或公共缓存根。

在初始化 MSVC 并确认 pinned Cargo 后运行 `pnpm test:build:cache`，或运行：

```powershell
python -B -X utf8 scripts/check-cargo-cache.py --alternate-toolchain 1.99.1
```

探针默认将证据写入 Cargo 最终目录下的 `cache-probes`，可用 `--output-dir` 覆盖。
它在有效中间目录下创建本次运行专用的冷缓存子目录，在证据目录建立临时小工作区，
记录 Cargo JSON 中的依赖 `fresh`、同名程序的实际输出与并行等待，比较依赖版本、
features、profile、WASM target、rustflags 和可选已安装工具链导致的 miss。
另记录同名程序暖构建／相同包身份的限制，并实际验证各自独立中间目录的冷／暖构建。
清理测试在系统临时目录创建相同包身份的 A/B，使用公共缓存中本次探针独有命名空间下的
`{workspace-path-hash}` 子目录。执行前检查两项目最终目录归属和中间目录不重叠，
只对 A 执行 `cargo clean --locked --offline`；检查 A 程序已移除，B 程序逐字节不变且
输出正确，B 的资源、证据和中间目录哨兵文件均保留。临时源码、B 产物与清理报告保留供复查。
报告的 `status=passed` 表示探针完成，共享准入由 `shared_mode` 单独记录；
`shared_mode=limited` 不能作为共享模式验收通过。完整 JSON／stderr 和生成的工作区保留在
输出目录，便于复查。
不传 `--alternate-toolchain` 时明确记录该比较未执行。探针不初始化 Vane-Snip。
配置依据见 [Cargo build cache](https://doc.rust-lang.org/cargo/reference/build-cache.html)
与 [Cargo configuration](https://doc.rust-lang.org/cargo/reference/config.html#buildbuild-dir)。

## 开始开发

安装 Node.js 22.12+、pnpm 11.25.0、Python 3.12+（仅标准库，用于内置资源转换）与 Rust。原生开发还需要 [Tauri 平台依赖](https://v2.tauri.app/start/prerequisites/)：Windows 的 MSVC C++ Build Tools / Windows SDK / WebView2，macOS 的 Xcode command line tools。Rust 工具链文件会安装所需组件和 WASM 目标。

Rust/Cargo 固定为 `1.101.0`，包含 rustfmt、Clippy 与 `wasm32-unknown-unknown`；
本机、CI、发行和 Docker 构建保持同一版本。工作区最低版本仍为 `1.99`，测试、
WASM 与桌面 release profile 保持；实测比较、平台边界及回退见
[工具链验证](evidence/issue-297/README.md)。Windows 原生编译先初始化 MSVC，
再将 `rustup which cargo` 所在目录放在 PATH 首位，避免本机 Cargo wrapper 或 stable
别名覆盖仓库 pin。

```sh
pnpm install --frozen-lockfile
pnpm dev                 # 浏览器开发预览
pnpm desktop             # Tauri 原生窗口，初始化本地 SQLite
```

浏览器预览不会模拟 SQLite 成功，也不保存学习数据。Windows 使用便携目录：数据库位于 `.exe` 同级的 `Lexique-data/data/lexique.sqlite3`，WebView 缓存与临时文件分别位于 `Lexique-data/webview/` 和 `Lexique-data/temp/`，配置、缓存和日志也统一位于 `Lexique-data/`。路径基于可执行文件，与启动工作目录无关；目录不可写则启动失败，不回退到 AppData。既有 AppData 数据不会自动迁移或删除。macOS 暂沿用系统应用数据目录 `io.github.zardonc.lexique`。

## 独立 Web 学习端（#280、#281）

Google 连接后自动上传采用 15 秒空闲、10 次评分及队列完成触发；启动、恢复联网与按 60 秒
节流的回前台拉取，后台尽力上传。失败、断网或重开保留原始批次及待发操作。设置提供公共设备
临时模式与退出清库，均复用备份／明确确认；账号不符或临时哨兵失配先隔离再开放学习。
存储状态反映实际持久性，授权须单独点击；Safari 请先添加主屏幕再登录，并使用该应用的存储。

`pnpm bff:build` 编译生产 Web/WASM 和 BFF。Workers 的自定义构建和 Docker 多阶段构建直接
装配 `dist-web`，包括 manifest 和仅缓存静态外壳的 SW。新版本须点击更新；草稿和待发数据阻止
刷新，其他标签不会因 worker 激活而重载。首次在线缓存成功后可断网打开并评分。
使用 `WEB_PRODUCTION=1 WEB_BFF=1` 运行 `pwa.spec.ts` 可验证实际 Node BFF 静态外壳、离线
重开和 SW 更新；Google/BFF 身份边界使用测试响应，真实服务／移动端／Docker 另验。

```sh
pnpm web:build           # 锁定构建共享 WASM，产物 apps/desktop/dist-web/
pnpm web:dev             # 使用已构建 WASM，打开 /web.html
pnpm test:web            # 真实 Chromium、IndexedDB 与 WASM 的持久化及故障检查
```

首次开发前运行 `pnpm web:build`。生产静态入口为 `dist-web/index.html`，连同 `assets/`
及 `notices/` 部署在同一来源；服务端需以 `application/wasm` 提供 WASM。使用 HTTPS 或本机回环来源。
独立入口复用三语、三主题笔记／分类／复习界面，支持手工生词、例句、共享分类、独立语法笔记和问答卡。
语法标题允许重名和修改，交换身份与卡片身份保持；笔记与问答草稿分别保存。识义及语法卡实际调用
共享 WASM FSRS，支持分类范围、暂停／恢复、每日额度与未来生词自动加卡；听力卡身份与进度保留。
`pnpm dev` 的桌面浏览器预览仍不保存学习数据。

学习数据保存在当前来源的 IndexedDB `lexique_learning_v1`（版本 1）。保存、分类与建卡仅在
事务 `complete` 后确认，同时持久写入业务数据、同步身份及待发操作。配额不足、事务中断及
不可写错误保留输入；跨标签页通过 BroadcastChannel 刷新并保留修订冲突检查。升级被阻塞时
提示关闭其他标签页；收到版本变化的旧标签页关闭数据库并要求重载。界面显示浏览器实际授予的
持久存储或 best-effort 状态；清除该来源的站点数据会清除学习库。

共享 WASM 执行学习内容准入与协议 v1 操作构造，快照保持 v6；手工记录使用
`reference: null`、`digest: []`，不虚构词典或导入来源。现有协议单行及操作构造输入上限为
1 MiB，超限内容失败并保留草稿；记录数量不占用排程入口的 16 KiB 输入预算。
评分与评分前状态、完整请求／结果、原始时间／时区／学习日、额度类型及 outbox 原子持久化。
最新有效评分的一级撤销跨刷新和强制浏览器进程关闭恢复；删除、外部进度修订或冲突锁定使撤销失效。
删除保留已消耗额度。五项全局调度偏好与字段级 HLC、`settings.set_scheduling` 在同一 strict 事务提交。
历史与候选按有界请求传给 Rust，超额历史保持，宿主不实现另一份排程规则。
浏览器听力默认暂缓，可在设置中启用浏览器系统法语语音并选择声音；开关与声音仅保存在本机
IndexedDB 元数据，不写同步操作或用户暂停。规范化语言标签后匹配 `fr`／`fr-*`，优先
`fr-FR`／`fr_FR`。无声音、权限拒绝及播放错误如实显示；声音可能由浏览器调用系统或远程服务，
不保证断网可用。点击重播后，仅当前卡片、当前播放会话的 `onstart` 开放评分；排队不解锁，
取消、失败、切卡及新会话清除资格。评分、撤销仍使用同一 WASM 和 strict 事务。
设置中的备份入口完全在前端下载 LearningSnapshot v6 JSON。可导入裸 JSON v1–v6 和桌面
Stored `.lexique-backup`；音频字节不进入浏览器，Included 引用转为缺失状态。非空库先显示
记录及待同步操作数，提供下载备份后确认继续；直接覆盖须明确勾选，取消及事务失败保留原库和 outbox。
恢复保留稳定记录／卡片、历史、删除屏障和水位，生成新的同步副本及序号；本机界面和浏览器声音设置保持。
桌面备份预览的选择器也支持无 Included 音频载荷的裸 `.json`，沿用隔离暂存、回读和可恢复切换。
设置中的 Google Drive 支持合并、下载备份后使用云库、新建数据集与手动同步。使用与桌面
相同的 Google 项目，在同源部署 [BFF](../apps/bff/README.md) 并配置登录回调；短期 token 只留
模块内存，学习文件由浏览器 CORS 直连 Drive。绑定账号变化、撤销及续期失败须重新登录。
实际同步状态和四类冲突复用共享界面；坏对象保留本机内容与待发操作。冻结批次和检查点可
跨重开重试，自动调度／PWA／账号清理在 #286，真实账号和移动互通在 #287／#294。
桌面词典、OCR、原生权限与适配器不进入此产物。

`pnpm learning:build` 后运行 `pnpm test:learning:backups`，执行真实原生／WASM 的完整结果对照。
真实浏览器／原生交换检查需先单独预编译 release 桌面 lib 测试程序，再以
`LEXIQUE_SNAPSHOT_NATIVE_EXECUTABLE` 指定该程序并运行 `pnpm test:web snapshot.spec.ts`。
`WEB_PORT` 可指定本次测试独占端口（默认 1430）；Playwright 启动并关闭自己的服务。
此原生 fixture 使用隔离临时学习目录，不代表物理桌面文件选择器或 GUI 验收。

## 仓库结构

```text
apps/desktop/             React 界面、运行时适配器与浏览器 E2E
  src-tauri/              Tauri 入口、状态 / 查词 / 生词本 / 建卡及语音命令
crates/core/              可编译为 WASM 的共享 Rust 核心入口
crates/storage/           SQLite 迁移、生词记录、幂等保存及双卡身份
crates/dictionary/        校验内置资源、只读 SQLite 快照查询、TEI 文本及有界 MDX 读取
docs/                     产品基线、模块职责、开发顺序与验证记录
scripts/                  60 秒后端测试限制、WASM 实际执行检查
.github/workflows/        前端、存储、WASM 及四目标原生编译检查
```

## 检查与构建

```sh
pnpm lint
pnpm typecheck
pnpm build
pnpm bff:lint && pnpm bff:typecheck && pnpm bff:build && pnpm bff:test
pnpm test:docs           # 跟踪文档的格式与仓库链接；本机证据链接单独计数
pnpm test:docs:validator # 隔离 Git fixture 验证文档检查的成功及失败路径
pnpm --filter @lexique/desktop exec playwright install chromium
pnpm test:e2e
pnpm rust:fmt
pnpm rust:check
pnpm rust:test:build      # 先编译测试，避免将首次编译计入运行预算
pnpm test:rust            # 真正执行后端测试，硬性 60 秒超时并终止进程树
pnpm test:rust:runner     # 并发边界、失败传播和全进程树超时终止回归
pnpm core:prepare         # 从逐字段独立复核的选编输入生成 D2 只读核心及来源材料
pnpm test:core            # 完整性、材料中的准入计数、许可／署名材料、覆盖缺口及可复现转换检查
pnpm mdict:test:build     # 独立 MDX/MDD 兼容探针；预编译可公开夹具检查
pnpm test:mdict           # 实际查询与配对媒体／失败检查，同一 60 秒硬限
pnpm wasm:build
node scripts/check-wasm.mjs
pnpm scheduling:build     # 编译同一调度入口的原生 CLI 与 WASM，编译不计入执行预算
pnpm test:scheduling      # 固定向量 + 4,096 个校准向量，实际执行并严格比较日期 / 阶段
pnpm learning:build       # 单一共享学习／同步／快照 WASM 与原生 JSON CLI
pnpm test:learning        # 独立预期夹具、逐字段原生／WASM 对照及临时缓冲释放
pnpm desktop:build       # 默认 Cargo --locked；仅构建原生可执行文件，暂未开启安装包与签名
pnpm desktop:portable    # Windows x64 release ZIP，免安装，解压后运行 Lexique.exe
pnpm test:native:fixtures # Windows 原生批次目录准入；检查后不启动应用
pnpm test:tooling        # 原生目录准入、构建参数传递与隔离打包回归，不编译原生程序
pnpm test:web:artifacts  # Web/WASM 外置产物、缺失产物及 Docker 装配交接回归
pnpm test:speech:cleanup # Windows 缓存清理；需设置 LEXIQUE_TEST_EXECUTABLE
cargo test --locked --release -p lexique-desktop --test speech_cache --lib --no-run
pnpm test:speech:cache   # Windows 缓存发布 / 并发 / 重解析点；执行硬限 60 秒
pnpm test:desktop:lib    # 先预编译原生桌面库，再顺序九次执行测试，每次硬限 60 秒
```

`pnpm wasm:build` 使用独立的 `wasm` Cargo profile，以体积优化、跨 crate LTO 和符号裁剪
构建共享核心；默认产物位于 Cargo 最终目录下的
`wasm32-unknown-unknown/wasm/lexique_core.wasm`，当前默认最终目录为
`../cargo-build-cache/targets/lexique`。
Web 装配、ABI 和原生／WASM 对照检查通过 Cargo metadata 解析最终产物目录，
支持 `CARGO_TARGET_DIR` 和 Cargo `build.target-dir`，始终使用专用 WASM target／profile。
原生对照程序按实际目标架构读取 `release/examples/schedule` 和 `debug/examples/learning`。
构建与检查须使用相同的目录配置；缺失产物直接失败，不读取本地旧产物。

设置外置目录后，继续使用 `pnpm bff:build`、`pnpm scheduling:build`、
`pnpm learning:build` 及对应检查命令。Web／BFF 输出仍为 `apps/desktop/dist-web/`
和 `apps/bff/dist/`，资源、发行物及验收证据保留原目录。Docker 编译阶段使用
`rust:1.101.0-bookworm`，默认最终目录为 `/cargo-build-cache/targets/lexique-bff`，支持
`--build-arg CARGO_TARGET_DIR=/cargo-final/lexique-bff` 覆盖，将解析到的 WASM 交接给
Node 装配阶段；`node scripts/prepare-web.mjs --wasm <文件>` 可直接消费此交接文件，
装配阶段无需 Cargo 或 Python。普通 Web 准备和对照检查需要 Cargo 与 Python 3.11+。

Web／BFF CI 使用 runner 临时目录编译，WASM 上传路径从同一解析器取得；
生产 Web／BFF、对照报告和资源证据分别上传。Rust 测试仍先运行
`pnpm rust:test:build`，再运行 `pnpm test:rust`，runner 从 Cargo 编译 JSON
发现测试程序，支持同一外置目录且保留硬 60 秒执行上限。

私有在线端控制面支持 Workers 与 Node 24 Docker，配置和定向验证见 [BFF 说明](../apps/bff/README.md)。
同项目 Google 双客户端、HTTPS 自部署、密钥轮换及学习备份恢复见
[操作指南](google-web-self-deployment.md)，实际服务／平台门槛见[#287 验收记录](evidence/issue-287/README.md)。

GitHub Actions 的 `scaffold checks` 在 PR（含草稿）创建、重新打开或收到新提交时自动运行。合并或直接推送到 `main` 后，CI 检查 `main` 上的新提交。尚未开 PR 的分支可手动运行 `scaffold checks`。详见 [CI 工作流](../.github/workflows/ci.yml)。

后端 runner 在独立预编译后读取 Cargo 测试程序清单，V03 独占执行，其他测试程序最多四个并发，最后执行四个包的 doctest。全部测试执行共用一个硬 60 秒截止时间；失败停止后续排队，超时终止正在运行的进程树。

### 手动预发行

[发布工作流](../.github/workflows/release.yml) 仅支持 `workflow_dispatch`，不会因推送、tag 或定时任务发布。先完成本地 Windows 人工验收，再在 GitHub Actions 的 **Manual pre-release preparation → Run workflow** 中选择平台，设置 `human_verified=true`。发布独立语音资源时同时设置 `publish_speech_assets=true`。

PowerShell 7 手动触发当前版本的两平台构建与发布准备：

```powershell
gh workflow run release.yml --repo zardonc/lexique --ref main -f release_tag=v0.1.0-beta.1 -f build_windows=true -f build_macos=true -f human_verified=true -f create_draft_release=true -f publish_speech_assets=true
```

新应用 Release 保持 Draft + Pre-release；已有 Release 复用其公开资产，只补充缺少的文件。语音 ZIP 保持不可变，清单可扩展新平台；脚本拒绝改变已有清单条目。仅补充或复核已有发布时，可将两个 `build_*` 都设为 `false`，工作流从已发布资产重建并校验完整矩阵。`human_verified=false` 时仅构建，不执行 Release 操作。

`backend` 和 `native` 的存储测试步骤设置 `RUST_TEST_NOCAPTURE=1`。在 job 日志中搜索 `V03` 可查看已输出的事务耗时、竞争写入耗时和实际争用结果。对照同一提交的本机运行时也设置 `RUST_TEST_NOCAPTURE=1`。测试单独预编译，运行硬限为 60 秒。复核依据见[计时与争用规则](../CODING_STANDARDS.md#timing-and-contention-tests)。

已有 portable 交付会被保留；再次交付可运行 `pnpm desktop:portable --output-dir <新目录>`。构建入口会在最终进程边界追加 Cargo 的 `--locked`，无需经 pnpm 手动传递分隔符。

桌面最终产物目录由 `cargo metadata` 的 `target_directory` 解析，支持默认布局、
Cargo `build.target-dir` 配置、`CARGO_TARGET_DIR` 和显式 `--target-dir`。
桌面入口的相对 `--target-dir` 从仓库根目录解析，优先于环境和配置；路径可以包含空格。
目标架构按 `--target`、`CARGO_BUILD_TARGET`、Cargo `build.target` 的顺序解析，
支持 Cargo 的分层配置及单目标数组；多目标配置须显式选择一个目标。
`--profile` 支持 `dev`、`release` 和自定义应用 profile，其中 `dev` 使用 `debug`；
默认仍为 release。Tauri 不支持的 `test`／`bench` 在构建和打包前报错。
Windows 打包的 `--architecture` 校验真实 PE 架构，显式 `--target` 必须与之匹配。
macOS 打包按 `--arch` 传递目标三元组，并用 `lipo` 校验 `.app` 中的真实可执行文件。
这些入口需要 Node、Cargo 和 Python 3.11 或更新版本；macOS DMG 生成需要原生 Mac。

在 PowerShell 7 中只为桌面构建和打包设置外置目录，例如：

```powershell
$taskPriorTargetDir = $env:CARGO_TARGET_DIR
try {
  $env:CARGO_TARGET_DIR = 'D:\Lexique final artifacts'
  pnpm desktop:build --no-bundle --target x86_64-pc-windows-msvc
  if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed' }
  python -B -X utf8 scripts/package_portable.py --variant lite --target x86_64-pc-windows-msvc --output-dir target/new-delivery
  if ($LASTEXITCODE -ne 0) { throw 'Portable packaging failed' }
} finally {
  $env:CARGO_TARGET_DIR = $taskPriorTargetDir
}
```

构建与打包须使用相同的目录、target 和 profile。Windows 打包另支持 `--profile`
和 `--target-dir`；macOS 的 `package_macos.py` 同样支持这两项，并在内部构建所选架构。
词典、核心词典、变位和词频生成物仍位于仓库 `target/desktop-*`，语音和 OCR 来源、
历史发行物及验收证据继续按原目录使用。资源拷贝从这些源目录写入最终产物目录，
打包保留既有资源验证；路径错误或缺失产物直接失败。配置新目录不会搬移或清理当前
`target`，也不会改变 WASM 的现有构建入口。原生 portable CI 与手动发行 CI 使用
runner 临时目录验证外置最终产物，上传的发行包和资源证据保持现有独立目录。

文档检查与 #24 设计验证共用格式及链接规则，检查 Git 跟踪的 Markdown。`vendor/` 与 `.gitattributes` 标注 `-text` 的原样许可保持上游格式；`target/`、`.tooling/` 的本机证据链接及 `AGENTS.md` 的可选环境指针单独计数。CI 独立运行文档检查及其回归；Windows portable job 预编译缓存和桌面库测试后分别执行；缓存测试有 60 秒硬限，桌面库全套按其余测试、词典恢复域测试、备份测试、普通恢复测试、三项强制退出循环测试各自独立执行、回滚强制退出循环测试及独立启动／原始文件恢复测试分为九次顺序执行，每次显式单线程并保持 60 秒硬限。

2026-11-15 UTC，Windows x64 桌面库八分区共 95 个条目各选一次，93 通过，两个中断子进程入口按用途忽略；原有 94 个条目全部保留，新增原始恢复回退门禁回归。完整名单、时限与实际结果见 [#68 验证记录](evidence/issue-68/README.md)。

Windows ARM64 开发样例可在已配置该目标工具链时先运行 `node scripts/build-desktop.mjs --no-bundle --target aarch64-pc-windows-msvc`，再运行 `python -X utf8 scripts/package_portable.py --architecture arm64`。打包器检查可执行文件的 PE 架构并保留已有交付；它不构成 ARM64 实机或正式发行验收。

便携交付默认位于 `target/portable/Lexique-0.1.0-beta.1-windows-x64-portable.zip`，附带 `.zip.sha256`。解压整个 ZIP 到可写目录，保持 `dictionary/`、`conjugation/`、`frequency/` 与 `Lexique.exe` 同级；首次启动生成 `Lexique-data/`，退出后可将整个目录一起移动或备份。更新时保留 `Lexique-data/`。打包命令拒绝覆盖同名交付目录或 ZIP；重复交付使用新的 `--output-dir`，保留使用中的旧目录。CI 产物 `windows-x64-portable` 提供相同布局。

当前便携包是未签名的 Windows 11 x64 开发小样，需要系统已有 WebView2；不启动依赖安装器、不联网补下载。无 WebView2 的干净机器和 ARM64 / macOS 发行尚未验收，完整离线依赖交付仍属于后续发行门槛。

Windows x64 语音开发小样可在构建后运行 `python -X utf8 scripts/package_portable.py --speech-bundle <已校验的 v16-revised 目录> --speech-encoder <固定 opusenc.dll> --speech-sources <Opus 源包目录> --output-dir <新目录>`。三个语音参数必须一起提供；打包器检查固定资源哈希、保留分别许可，并生成名称带 `-speech` 的新交付。默认 portable 不含模型，加入复习时会保留两卡并明确显示语音生成失败。这些开发小样不等于 M5 完整版 / Lite 发行；复验输入、命令和试听音频见 [#15 证据](evidence/issue-15/README.md)。

资源独立入口：`pnpm resources:build target/dictionary-sample`、`pnpm resources:query target/dictionary-sample/dictionary.sqlite3 "œil"`、`pnpm test:resources`。源包和许可已随仓库保存，生成及查询无需联网；`build` 输出目录必须是新目录。原生构建自动准备 `target/desktop-dictionary-sample`，复用前验证内容；损坏时直接失败，人工检查后移走该生成目录再重建。可先运行 `pnpm resources:prepare`。来源、覆盖缺项、只读查询契约和体积见 [FreeDict 小样记录](../resources/freedict-fra-zho-2025.11.23/README.md)。

应用支持 MDX 导入、持久顺序、多标签与按需正文。文件复制到 `Lexique-data/data/dictionaries/`，移出列表保留文件及学习记录；首个读取成功的词典默认选中，其他标签点击后读取。HTML 在无脚本、无同源权限的 iframe 中隔离显示，来源与同键记录分别保留，见 [#9 D1／D3 证据](evidence/issue-9/README.md)。MDX/MDD 的[独立探针](../tools/mdict-probe/README.md)及 [#3 支持矩阵](evidence/issue-3/README.md)继续约束格式与许可；MDD 媒体和正文跳转尚未接入。

Windows x64 开发包随包提供一份 [FreeDict 法英 0.4.1 MDX](../resources/freedict-fra-eng-mdx-0.4.1/README.md)：原内容日期 2018-08-11，273,758 字节、8,505 条记录，GPL-2.0-or-later。它是有缺项的补充词典；内置法中小样的注册保持。核心、法中小样、法英补充词典均可排序，15 份自定义 MDX 的容量保持；移出只适用于自定义词典。设置中共九类、13 项来源入口，含一项随包核心材料入口及原有八类、12 项自选来源／下载页；其他词典不随包或自动下载。校验与重建入口为 `python -B -X utf8 scripts/freedict_mdx.py`，对应原始源、许可、作者和修改说明随包保留；[原生接入与打包证据](evidence/d2-mdx/README.md)记录原法英接入范围。完整默认词典／CEFR 继续按 D2 准入。

[Lexique FR–EN–ZH](../resources/core-pilot-79/README.md) 已独立审定 **4,062 组／16,248 字段**，版本 `core-162-v1`。#160–#162 覆盖冻结行 3951–4087，新增 135 组／540 字段；所有者批准 `rex/NOM` 与 `ais/NOM` 为零字段注记。原 3,927 组／15,708 字段、SQLite 内容、出处、15 项拼写关系、11 个查询别名及三项专业义（`ça/NOM`、`par/NOM`、`pars/NOM`）保持；25 项注记保留 100 个缺失字段。固定分母为 4,087 组／3,773 个词头，日常义为 4,059 组齐备、28 组未齐备，三项专业义分别计量。`pnpm core:prepare` 无需联网，可重现只读核心、逐组缺项与体积报告。逐字段来源、原作者及转换／许可材料（含 CC BY-SA 4.0 与 FranceTerme Licence Ouverte 1.0 原文）随包保留，见[资源通知](../resources/core-pilot-79/NOTICES.md)及[#160–#162 综合证据](evidence/issues-160-162/README.md)。源码 `14212a3` 对应的新 Windows x64 包通过三批逐组查找／保存／重开，以及旧 `core-159-v1` 数据目录的升级保留检查；学习者验收、其他平台原生、整机离线与正式发行仍未完成，CEFR 仍未知。

词频入口：`pnpm frequency:prepare`、`pnpm test:frequency`。固定 Lexique 3.83 完整源、CC BY-SA 4.0 法律原文及署名随仓库保存；准备到 `target/desktop-frequency-v1/`，缓存复用前验证输入、数据库和通知。生词本当前页批量读取最多 100 个词头，详情显示字幕词元／词性数值与来源；高／中／低／未知均有文字标签，资源失败保留笔记编辑及重试。词频不改变记录、FSRS 或选定音频，详见 [#57 证据](evidence/issue-57/README.md)。

变位资源入口：`pnpm conjugation:build target/conjugation-sample`、`pnpm conjugation:query target/conjugation-sample/conjugation.sqlite3 sommes`、`pnpm conjugation:table target/conjugation-sample/conjugation.sqlite3 falloir`、`pnpm test:conjugation`。固定 Lefff 3.4 词形及句法（LGPL-LR）、Grammalecte 2.3.0 元数据（GPL-3.0-only）和 RosaeNLG 省音资料（CC BY-SA 3.0）随仓库保存。原生构建自动准备格式 6 的 `target/desktop-conjugation-v6-stats`，或先运行 `pnpm conjugation:prepare`；已有生成物须通过完整性及转换器版本检查，失败则保留原物，使用新目录重建。构建入口把两种资源放到可执行文件旁，portable 保留原始源、许可、纠正资料、八份 MIT 转换源码及 LGPL-LR 词尾规则；用户学习数据不参与资源准备。共享简单变位模型与运行时表达构造将当前数据库保持在 10.50 MiB；存储契约及格式 5 的全量等价检查见[变位存储](conjugation-storage.md)。格式 6 资源须配套对应的重建 reader。

#43 准入 2,955 个独立代词式身份，支持 `se laver`、`je me lave`、`elles se sont abstenues`、`va-t’en` 等完整表达及适用的 23 区块。普通用法、代词用法、依语境配合和不变分词分别展示；性数备选保持可单独匹配，不推测缺少的宾语。来源、覆盖、实际 Windows 检查及成本见 [#43 证据](evidence/issue-43/README.md)。

桌面「动词变位」现可精确查询简单词形、选择所有候选、查看 23 个独立区块并辨认全部匹配格。可试 `sommes`、`suis`、`paie`、`falloir`。默认将七个重点时态排在最前，未确认的结构和缺少词形明确标注；浏览器预览不模拟本机资源。普通复合／非限定表达覆盖全部已准入普通动词，23 区块报告无缺失或未确认状态；缺陷、代词专用及罕见／历史用法单独标明。可试 `avons aimé`、`je suis allée`、`en ayant aimé`、`j’habite`、`j’occirai`；来源策略、Windows 验证及首进程 CLI 延迟超预算见 [#41 证据](evidence/issue-41/README.md)。英文释义已以独立字段接入词头和候选项：固定 FreeDict fra-eng 0.4.1（GPL-2.0-or-later），覆盖 1,377 个身份，其余显示暂缺；来源用法与代词式义项分别标明，见 [#42 证据](evidence/issue-42/README.md)。来源与覆盖见 [#39 验证](evidence/issue-39/README.md)，桌面与 Windows 原生检查见 [#40 验证](evidence/issue-40/README.md)。

三种着色可直接选择：完整动词部分、主要动词、主要动词词尾，默认模式 3。`nous avions lavé` 分别标出 `avions lavé`、`lavé`、`é`；`lavais` 的词尾为 `ais`。代词保持普通文字，第三组在模式 3 中整类不着色。斜体、匹配下划线和七个重点时态标记分别可辨；偏好保存到现有用户库，跨动词和原生重启恢复，失败明确显示。独立词尾规则及验证见 [#45 证据](evidence/issue-45/README.md)。浏览器预览明确提示着色更改不会保存。

全部 23 时态区块可通过「要移动的区块」及「向前移动／向后移动」调整顺序，支持键盘，并显示当前位置。自定义顺序跨动词及原生重启保留，缺陷动词的不适用区块不会被丢弃；「重置区块顺序」恢复准确的默认重点时态顺序及其余区块。重点标记随时态身份保留，匹配和着色不受移动影响；排序与着色偏好独立保存，错误明确显示。实际 Windows 重启、重置、故障恢复及数据保留见 [#46 证据](evidence/issue-46/README.md)。浏览器预览明确提示排序更改不会保存。

词典的明确动词词条现可打开同一变位视图，再返回对应词条。关联要求词典的 `v` 标记及完整原形匹配；缺项和歧义明确显示，需选择时不代选。返回后的词典入口保留原查询、所选身份和其他候选，同时重新读取资源；直／弯撇号词条分别选择，保留原词头及既有大小写／撇号记录区别。普通／代词式不混同，浏览和导航不自动收藏或加入复习。未保存修改仍须选择保存、放弃或继续编辑，失败和冲突保留输入；键盘焦点到达对应标题。三语／主题、着色和排序、实际 Windows 资源故障恢复及学习数据保留见 [#47 证据](evidence/issue-47/README.md)。

输入已收录动词的形式时，可明确选择资源给出的普通／代词式原形；每个目标先在当前词典核对，保留词典实际拼写、来源和全部歧义。缺失目标保留原查询，选择原形仍经过未保存笔记保护。名词／形容词屈折与新增异写来源另行准入。

每个显示的变位表达均有独立「播放表达」按钮，完整朗读该项主语、反身代词和动词部分。拼写与性数备选分别播放，不向语音发送斜杠并列。沿用 CPU 离线 Supertonic 3、已保存的女／男声及共用 80–240 WPM，界面明确标示机器语音；资源、生成、偏好与播放失败可见并可重试。选择另一表达、切换词元、重新查询或离开页面释放播放并忽略迟到响应，已提交的共享合成工作继续沿用现有生命周期。不会整表预生成、保存笔记、建卡、重置进度或替换选定单词音频。三语／主题、逐项文本、真实 Windows 合成／播放、资源恢复及七天临时保留见 [#48 证据](evidence/issue-48/README.md)；当前 WPM 规则见 [#56](evidence/issue-56/README.md)。

CLI 与桌面变位查询接受大小写、Unicode 等价写法、直／弯撇号及首尾／重复空白差异，保留重音、原始显示拼写、完整表达匹配和全部解释。可试 `SOMMES`、` J'AI  AIMÉ `、` VA-T'EN `；实现与 Windows 原生验证见 [#44 证据](evidence/issue-44/README.md)。

2026-11-07，#38 的 Windows x64 变位范围通过 #39–#49 及用户新鲜完整语音包断网验收。匹配格式 6 的资源／reader、全资源覆盖、逐表达实播、显示恢复、词典往返、学习数据保持及 CLI 预算见 [#38 收尾](evidence/issue-38/README.md)。英语释义仍为明确标注缺项的部分覆盖；其他 M3 模块、其他平台实机和 M5 正式发行继续分别验收。

2026-11-05，#39 在同一 CLI 加入固定 Grammalecte 2.3.0 的传统组别、普通主动式助动词与用法元数据，保留原始标记、纠正依据及未知／不适用状态；构建报告列出全资源覆盖。数据许可分别为 Lefff 的 LGPL-LR 与元数据的 GPL-3.0-only，许可、源数据和转换材料随资源保留。新生成资源格式为 2；旧小样保持原样，使用新输出目录重新构建。查询须保留数据库旁的 `grammalecte-2.3.0/` 目录。见 [#39 证据与限制](evidence/issue-39/README.md)。

E2E 结束后在 `apps/desktop/test-results/` 产生桌面 / 手机截图，在 `apps/desktop/playwright-report/` 产生报告。若使用已安装浏览器，可设置 `PLAYWRIGHT_EXECUTABLE_PATH` 为其可执行文件路径。测试自己的服务由 Playwright 启动与关闭，不复用其他开发服务。
