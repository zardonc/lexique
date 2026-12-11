# Google Drive 同步行为与执行预算验证

平台：Windows x64。验证源码为基线 `7547d5f840aaabe2dcf366e5e60277234314f1bf`
及本轮工作区修改。完整暂存差异保留在本工作区
`target/sync-review-fixes/tested-source.patch`，执行日志位于同一目录。

## 行为

- 同一账号重新授权时核对原目录和数据集身份，直接恢复已连接状态；账号切换、目录缺失
  或数据集身份变化会解除旧绑定，保留学习库和待上传操作。
- 仅手动模式不执行启动拉取、定时拉取及自动重试，显式同步仍可立即执行。
- 空库面对多个云端数据集时，在确认前只加载预览；键盘切换不触发连接。
- 并发分类重命名与同名创建在两端合并为同一身份，保留归属并重映射本机复习范围。
- 不支持的协议或加密方式使用持久化 `upgrade_required`，显示中英法升级提示，暂停该
  数据集的导入与发布；损坏介质继续隔离并提供修复入口。
- 远端跟踪重置与凭据槽名称共用定义，客户端配置只解析一次；运行时不保存冗余 BYO ID。
  检查点协调、本地替换和远端下载／预览分别由独立模块负责。

## 范围

变位布局与相关浏览器测试独立交付于 PR #246，分支提交
`e52f63f5cfa2d14614c632ea0f6acca64f329696`。同步分支的四个对应文件与 `main` 一致。

已确认的范围修订保留快照 v6 与设置页 Client Secret，作为原始分片之外的两项扩展。
v6 保存完整冲突备选、稳定身份和复习历史，继续接受 v1–v5 备份。
设置页 Client Secret 支持在应用内完成自定义 OAuth 配置。
客户端配置沿用系统保护的 `google_drive_client` 槽，令牌沿用 `google_drive_oauth`，
不改变既有配置形状或存储位置。

## 验证

| 命令／边界 | 结果 | 日志 |
| --- | --- | --- |
| `pnpm rust:test:build` | 通过，资源准备与测试预编译独立于执行 | `rust-final-precompile.log` |
| `pnpm test:rust` | 364 项通过，42 个测试程序及四个包的 doctest 全部执行；总墙钟 42.96 秒 | `rust-three-workers.log` |
| `node --test scripts/test-rust.test.mjs` | 5 项通过，覆盖并发上限、V03 独占、失败／信号、共享截止时间与进程树终止 | `runner-unit.log` |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` | 通过 | `native-final-build.log` |
| `node scripts/test-rust.mjs --desktop-lib sync_runtime::` | 25 项通过 | `native-runtime-green.log` |
| `node scripts/test-rust.mjs --desktop-lib sync_schedule::` | 4 项通过 | `native-schedule-green.log` |
| `node scripts/test-rust.mjs --desktop-lib google_drive::` | 40 项通过，1 项私有编译期配置验收跳过 | `native-drive-green.log` |
| `node scripts/test-rust.mjs --desktop-lib translation_store::` | 1 项凭据槽准入测试通过 | `native-slots.log` |
| 九个同步 Playwright 文件，`--workers=3` | 63 项通过，含三语升级提示和多数据集键盘确认 | `sync-targeted-e2e.log` |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过 | `lint.log`、`typecheck.log`、`frontend-build.log` |
| 后端四个包的 `cargo clippy --locked ... --all-targets -- -D warnings`；`cargo fmt --all --check` | 通过 | `clippy.log`、`rust-fmt.log` |
| `pnpm test:docs`、`git diff --check` | 644 篇文档及 4,884 个本地链接通过，差异格式通过 | `docs.log` |
| PR #246 独立工作区的 lint、typecheck、build 及三个受影响浏览器文件 | 89 项浏览器测试通过 | `conjugation-{lint,typecheck,build,e2e}.log` |

后端 runner 在预编译后枚举测试程序，先独占执行 V03，再最多三个程序并发，最后执行
doctest。全部执行共用硬 60 秒截止时间，失败停止后续排队，超时终止全部活动进程树。
批量阈值夹具继续在同一事务中准备，保留被测事务边界。

同步浏览器命令：

```powershell
pnpm test:e2e sync-ui.spec.ts sync-sidebar.spec.ts sync-settings.spec.ts sync-replacement.spec.ts sync-recovery.spec.ts sync-locales.spec.ts sync-learning.spec.ts sync-contract.spec.ts sync-conflicts.spec.ts --workers=3
```

## 数据集恢复与分类连续修改

验证源码为 `d6b33d4882319326c82508a47f7b1bc79c177261` 及本次工作区修改，
完整差异为 `target/sync-followup/tested-source-final.patch`，日志位于同一目录。

- 只有首次连接的空库允许自动创建空数据集。重新授权、账号切换或本地已有数据时，
  发现操作不创建目录、不发布本地整库；缺失的数据集等待显式新建确认。
- 新数据集使用本机副本身份作为创建者，已加入其他设备数据集的副本也可显式新建，
  保留本地内容及原设备的数据集。
- 取消、拒绝或未能完成重新授权时保持 `reauthorization_needed`，保留学习与 outbox，
  继续显示重新连接入口并阻断自动和手动同步。
- 同名分类合并后的连续重命名在两端及检查点恢复副本上收敛；真正并发的重命名仍保留冲突。
- 未绑定客户端关闭不兼容数据集的预览后可重新打开选择列表，同时保留升级提示和发布阻断。
- POSIX 超时清理忽略已退出进程组的 `ESRCH`，其他清理错误保持可见并继续终止剩余进程组；
  连接重置与授权状态共用解绑 SQL，客户端加载仅更新配置，状态保存错误保留原始类别。

| 命令／边界 | 结果 | 日志 |
| --- | --- | --- |
| `pnpm test:rust:runner` | 5 项通过，含 `ESRCH`／其他清理错误及剩余进程终止 | `runner-final.log` |
| `pnpm rust:test:build`、原生 release `--no-run` | 独立预编译通过 | `backend-precompile-final.log`、`native-precompile-final.log` |
| `pnpm test:rust` | 364 项通过，42 个程序及四个包的 doctest；含准备的命令墙钟 51.19 秒，执行硬限保持 60 秒 | `backend-final.log` |
| `node scripts/test-rust.mjs --desktop-lib sync_runtime::` | 29 项通过 | `native-runtime-final.log` |
| `node scripts/test-rust.mjs --desktop-lib google_drive::` | 41 项通过，1 项私有编译期配置验收忽略 | `native-drive-final.log` |
| 九个同步 Playwright 文件，`--workers=3` | 64 项通过 | `sync-e2e-final.log` |
| `sync-recovery.spec.ts --grep 'incompatible preview' --workers=1` | 不兼容预览后的选择入口回归通过 | `preview-final.log` |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过，保留既有大 chunk 提示 | `lint-final.log`、`typecheck-final.log`、`build-final.log` |
| 严格后端 Clippy、`cargo fmt --all --check` | 通过 | `clippy-final.log`、`fmt-final.log` |

## 同名分类创建的检查点恢复

同名分类创建合并保留身份别名；检查点与学习备份以创建态作为共享基线，
仅为实际改名保留内容头。归属增删不推进分类内容头；已保存的归属头沿原操作链
投影到名称版本。合并前或合并后的检查点恢复副本均可接收连续改名，
并发改名保留双方名称并支持显式裁决。沿用已有可空 `parent_op_id`，
协议 v1、SQLite schema 与备份形状保持一致，导出不修改本地身份。

首次连接合并沿用检查点中的分类内容头，创建态保持可空父操作；同名合并与冲突
保留本地内容头、身份别名及待上传操作。合并后再次导出检查点或完整 v6 备份，
恢复副本可继续接收普通改名，实际并发改名仍保留双方分支。

验证平台为 Windows x64，Rust `1.99.1`、pnpm `11.25.0`。
源码为 `257caec0c8a2e1be611748ae8a791f24e6bf5e4e` 及工作区修改，
完整差异为 `target/sync-category-lineage-review/tested-source.patch`，日志位于同一目录。

| 命令／边界 | 结果 | 日志 |
| --- | --- | --- |
| `cargo test --locked -p lexique-storage --test sync_engine` | 33 项通过，包含首次连接合并后的检查点／v6 备份恢复、本地内容头与 outbox 保留、归属增删及并发改名裁决 | `sync-engine.log` |
| `pnpm rust:test:build` | 独立预编译通过 | `backend-precompile.log` |
| `pnpm test:rust` | 371 项通过，42 个程序及四个包的 doctest；命令墙钟 30.85 秒，共用硬 60 秒截止时间 | `backend.log` |
| `cargo fmt --all --check`、`pnpm test:docs`、`git diff --check` | 通过 | `format.log`、`docs.log`、`diff.log` |

## 检查点对账的内容版本保留（2026-12-11）

生词、语法与分类的创建态检查点保留已有本地版本，新增记录不保存占位内容头。
已共享的身份、generation 与内容头不合成为新的本地修改；缺少完整 journal 的
检查点／v6 备份副本仍按已知父操作识别祖先，保留本地后继和待上传操作。
真实并发分类改名与笔记修改继续保留冲突分支。协议、schema 与备份形状保持一致。

验证平台为 Windows x64，Rust `1.99.1`、pnpm `11.25.0`。源码为
`31c8eccde3faec3fe844f67749bbfd3a319ddcbe` 及工作区修改，完整差异为
`target/sync-reconcile-diagnosis/tested-source.patch`，日志位于同一目录。

| 命令／边界 | 结果 | 日志 |
| --- | --- | --- |
| 预编译后的 `sync_engine` 程序，过滤 `reconcile_` | 6 项通过，覆盖创建态分类、本地直接／连续后继、v5 生词／语法及检查点／v6 备份恢复、真实并发分支 | `green.log` |
| `cargo test --locked -p lexique-storage --test sync_engine` 对应的预编译程序 | 39 项通过 | `sync-engine.log` |
| `pnpm rust:test:build` | 独立预编译通过 | `backend-precompile.log` |
| `pnpm test:rust` | 377 项通过，42 个测试程序及四个包的 doctest；保留共用硬 60 秒截止时间 | `backend.log` |

本轮未执行原生 UI、浏览器、真实 Google／跨电脑及 POSIX 平台验收，未重新制包。
下述历史 V03 失败样本的原因仍未确定。

## 验证边界

同一源码的 V03 事务检查另有 774.1242 ms 的失败样本，原因未确定；
日志为 `target/sync-category-lineage-review/backend-first-attempt.log`。

这些原生与浏览器夹具不替代真实 Google 授权、Drive 读写或跨电脑同步。Windows ARM、
macOS 与发布提交的 CI 仍须分别通过；本轮没有重新制包或执行干净机器验收。
本轮 POSIX 清理错误路径在 Windows 子进程夹具中执行，真实 POSIX 运行仍由平台 CI 验收。
基线 `d6b33d4` 的 CI 有两项失败：前端交互尺寸读为 39.999969 像素，Windows V03
事务样本为 165.1611 ms；这些不是本轮新发布提交的通过证据，后者须单独验收。
旧应用回退须使用旧 reader 支持的升级前备份和独立数据目录，保留当前库及完整 v6 备份，
详见[架构中的快照契约](../../architecture.md)。
