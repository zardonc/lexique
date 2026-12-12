# 同步错误、复制副本与 Drive 持久化回归

基线：`14390a79e52b054866def6df08c32a0cd0cace20`，Windows x64；本记录对应本轮修复工作树的验证。

## 修复行为

- 本地 SQLite／JSON 存储错误显示为不可用，保持错误内容；协议或冻结内容异常继续隔离，较新 schema 提示升级。读取持久同步状态失败时，同时保留原始同步错误与读取错误。
- OAuth 凭据存储读取失败与需要重新授权区分。底层原因保存在清零容器中，显示、Debug 和错误源格式保持脱敏。
- `changes.list` 的无效 `pageToken` 400 和过期 410 均回退分页重扫；其他 400 保留真实失败。
- OAuth 表单及重试请求共享由 `Zeroizing` 管理的原始分配；回调参数直接进入清零容器。`bytes` 与 `form_urlencoded` 使用锁文件已有版本，不新增依赖版本。
- 便携目录复制后的旧来源操作由新副本的检查点发布，保持操作身份、序号、实体身份与学习内容；旧冻结批次保留，不以旧副本继续发布。收到远端已确认操作时，在应用事务中确认对应 outbox，避免重复发布。
- Drive 清单读取与写入分别限定连接作用域，网络分页期间不持 SQLite 连接；清单和游标、预留上传编号和冻结批次编号分别在短立即事务中原子保存。
- 卡片身份合并后，备份先验证别名指向现存身份或墓碑，再接受评分历史的别名身份；保留历史原始来源，导出、读取、恢复和继续评分有真实双设备回归覆盖。
- OAuth 构建配置按读取／临时目录／复制阶段输出大小、文件类型、缺失、权限、I/O 等脱敏类别，不输出私有路径或底层错误消息。
- 评分额度投影复用现有 `sync::local_review_quota`。

复制副本的原因是冻结批次沿用旧 outbox 来源作为发布者，且远端去重没有确认本地待发操作。检查点保留原始来源，并使用当前副本发布；远端确认与本地应用共用事务。

## 验证

| 命令／检查 | 结果 |
| --- | --- |
| 新增回归首次执行 | 备份读取报 `Invalid committed review history identity`；构建大小诊断缺失，均先观察到失败 |
| `cargo test --locked -p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --no-run` | 通过，编译与执行分离 |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` | 通过；5 项既有 speech_cache dead-code 警告 |
| `node scripts/test-rust.mjs` | 380 项通过、3 项失败；未触发 60 秒超时。失败均为词典 core_pilot 读取既有资源访问被拒绝；sync_engine 52 项、sync_remote 32 项和 schema-22 回归通过 |
| `cargo test --locked -p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --doc` | 通过，4 crate 当前均无 doctest |
| 预编译 `lexique_desktop_lib-d08c96348fbcd943.exe google_drive::tests:: --test-threads=1` | 46 项通过（14.83 秒） |
| 同一预编译程序 `sync_runtime::tests:: --test-threads=1` | 28 项通过（1.03 秒），含上传编号原子回滚和错误上下文 |
| `node --test --test-name-pattern="OAuth\|CLI" scripts/test-build-desktop.mjs` | 4 项通过；未执行依赖 pnpm 启动器的公共 build 参数测试 |
| `cargo fmt --all --check`、`git diff --check` | 通过 |
| `cargo check --locked --workspace` | 未通过：桌面 build.rs 刷新 core 资源时读取既有 COPYING 被拒绝 |
| `scripts/check-docs.ps1` | 通过；新增证据文件另用临时 Git 索引校验链接，不修改实际暂存区 |

桌面 runner 的 Cargo JSON 发现步骤重新触发 build.rs，也因既有 COPYING 访问失败。随后直接执行已成功预编译的同一测试程序完成相关桌面回归；没有修改 runner 或降低其 60 秒硬限。

## 范围与限制

现行 ADR 0013 和实施计划包含自定义 Client Secret、客户端凭据槽与快照 v6；本次保留这些现有功能。原始票据与后续范围修订的差异，不能仅凭当前文档推断历史授权。测试 runner 未修改，60 秒硬限保持。重复的 `invalid` 帮助函数和既有 SQL JSON 路径未重构。

pnpm 11.25.0 的缓存启动器运行脚本时尝试写入受限制的全局目录；验证使用 `package.json` 中相同的 Cargo、Python 与 Node 入口。资源准备在既有 `target/desktop-core-pilot/COPYING` 的访问限制处停止，测试复用已有夹具。真实 Google 服务、跨计算机和 macOS 验收不在本轮本机自动检查中。

## 评分跨身份合并的撤销恢复

补充修复基于 `508fb2b`。评分保留合并前的别名，撤销保留合并后的规范身份；备份校验在验证别名目标后，按规范卡片身份匹配撤销与其引用的评分。记录原文、操作编号、活动状态与数据格式保持。

真实双设备存储回归覆盖独立建卡、合并前评分、身份合并、合并后撤销、备份导出／读取／恢复、恢复后撤销重试及继续评分。不同卡片和缺失评分引用仍被拒绝。

| 补充检查 | 结果 |
| --- | --- |
| `cargo test --locked -p lexique-storage --test sync_engine undo_ -- --test-threads=1` | 6 项通过，含新增的真实合并／撤销恢复与不同卡片／缺失评分拒绝 |
| 四 crate 后端 `cargo test --locked ... --no-run` | 通过，编译与执行分离 |
| `cargo check --locked -p lexique-storage`、`cargo fmt --all --check` | 通过 |
| `node scripts/test-rust.mjs` | 本次已执行 377 项通过、3 项失败，sync_engine 54 项全部通过；3 项失败均为既有 core_pilot 资源访问权限，runner 因失败退出，未触发超时 |
| `scripts/check-docs.ps1`、`git diff --check` | 通过 |

补充检查仅验证存储与快照边界；未重跑桌面库和真实跨计算机验收。

后续复验使用实际 Python 解释器完成 `pnpm rust:test:build`，随后 `pnpm test:rust` 全部通过；撤销相关 6 项、Rust 格式与文档链接检查也通过。
