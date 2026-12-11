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

## 验证边界

这些原生与浏览器夹具不替代真实 Google 授权、Drive 读写或跨电脑同步。Windows ARM、
macOS 与发布提交的 CI 仍须分别通过；本轮没有重新制包或执行干净机器验收。
旧应用回退须使用旧 reader 支持的升级前备份和独立数据目录，保留当前库及完整 v6 备份，
详见[架构中的快照契约](../../architecture.md)。
