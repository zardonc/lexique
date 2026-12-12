# PR #247 审查修复

日期：2026-12-11。平台：Windows x64。基线：
`ca5ef392d86c90ee94b9bb315f21b9fc436b90f9`，加本工作区修复；
保留原有 `sync_engine.rs` 未使用 `mut` 的移除。

## 行为

- 检查点按评分／撤销父操作与已选分支识别祖先。顺序追平采用已保存的排程，
  旧检查点保留本地后继；真实并发继续保留双方历史与进度冲突，不重跑 FSRS。
  接受远端后继时同步更新已有历史的生效状态及每日额度。
- 检查点可解除已共享的暂停，保留检查点未覆盖的本机暂停操作。
  已知检查点内容头不再生成重复的本地内容或建卡操作。
- 已删除记录的迟到首次建卡继承记录的删除屏障，不复活记录或阻断同步。
  增量与检查点接收的迟到评分／撤销保留只读历史及正确的保留额度；
  没有已知删除屏障的缺失记录仍使整个批次回滚。
- 检查点删除使用现有引擎的冲突规则，检查覆盖范围后保留未见编辑。
  编辑后的暂停也不能遮蔽内容分支；已共享内容的正常删除不生成编辑冲突。
- 外部 OAuth JSON、解码后的 Client Secret、构建时序列化 JSON 及原生响应
  缓冲由 `Zeroizing` 持有。读取、大小限制、解析与校验失败也释放清零；
  构建序列化直接使用已校验结构，不经过额外的普通 JSON 值副本。
- 原生验收按未登录界面检查隐藏的同步频率控件，并通过现有
  `sync_action` IPC 保存频率、重启回读，继续检查凭据加密与三主题导航。

协议、SQLite schema、备份格式及用户学习数据形状保持一致。
没有新增第三方库版本；构建脚本复用已锁定的 `zeroize`。

## 验证

完整日志位于本工作区 `target/pr247-review-fixes/`。
新增 [12 项回归](../../../crates/storage/tests/sync_engine_review/mod.rs)
复用现有同步引擎夹具，覆盖顺序与并发、旧检查点、撤销额度、已裁决分支、
删除后的首次建卡／评分／撤销，以及未知 owner 的原子拒绝。

Windows x64 的 389 项后端测试通过，包含 51 项同步引擎测试和上述 12 项回归。
正式命令墙钟 46.79 秒；42 个测试程序及四个包的 doctest 共用原有硬 60 秒截止时间。
桌面库 279 项通过、4 项按既有规则忽略；初始 release 测试编译单独完成。

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| `pnpm rust:test:build` | 通过 | [独立预编译](../../../target/pr247-review-fixes/storage-build.log) |
| `pnpm test:rust` | 389 项通过，无忽略 | [后端测试](../../../target/pr247-review-fixes/rust-tests.log) |
| `cargo fmt --all --check` | 通过 | [格式](../../../target/pr247-review-fixes/fmt.log) |
| `cargo clippy --locked -p lexique-core -p lexique-storage -p lexique-dictionary -p lexique-sync --all-targets -- -D warnings` | 通过 | [CI 范围 Clippy](../../../target/pr247-review-fixes/backend-clippy.log) |
| `cargo check --locked --workspace` | 通过 | [编译](../../../target/pr247-review-fixes/workspace-check.log) |
| `cargo test --locked --release -p lexique-desktop --lib --no-run` | 通过 | [桌面独立预编译](../../../target/pr247-review-fixes/desktop-precompile.log) |
| `pnpm test:desktop:lib` | 279 项通过，4 项忽略 | [桌面库](../../../target/pr247-review-fixes/desktop-lib.log) |
| `pnpm desktop:build --no-bundle` | 通过 | [原生构建](../../../target/pr247-review-fixes/desktop-build.log) |
| `pnpm --filter @lexique/desktop exec node e2e/native-sync-ui-check.mjs <resources> <binary> <new-destination>` | 5 组原生断言通过，进程清理完成 | [原生日志](../../../target/pr247-review-fixes/native-ui.log) |
| `pnpm lint`、`pnpm typecheck`、`pnpm build` | 通过 | [lint](../../../target/pr247-review-fixes/lint.log)、[类型](../../../target/pr247-review-fixes/typecheck.log)、[前端构建](../../../target/pr247-review-fixes/frontend-build.log) |
| `pnpm test:docs`、`git diff --check` | 通过 | [文档](../../../target/pr247-review-fixes/docs.log)、[差异](../../../target/pr247-review-fixes/diff-check.log) |

原生验收使用新构建的 `target/release/lexique-desktop.exe`，资源来自
`target/review-fixes/oauth-settings-native-20261210`，新夹具目录为
`target/review-fixes/pr247-review-fixes-native-20261211`。未登录控件、频率 IPC、
凭据加密、三主题导航和正常重启均通过，见
[验收结果](../../../target/review-fixes/pr247-review-fixes-native-20261211/sync-ui-results.json)。
[清理结果](../../../target/review-fixes/pr247-review-fixes-native-20261211/cleanup.json)
确认无遗留 host、worker 或 helper。四个桌面忽略项为私有编译期 OAuth 配置、
DeepL 原生 host 和两个由父测试调用的中断子入口。

## 验收边界

后端与原生执行保持既有硬 60 秒截止时间，初始编译单独执行。
真实 Google 授权、跨计算机同步、服务配额与 macOS 实机尚未验收。
PR #247 原有 macOS Intel V03 样本为 `106.120264 ms`／`100 ms`；
该平台的变慢原因及恢复未确认，未修改计时阈值。

额外的 `cargo clippy --locked --workspace --all-targets -- -D warnings`
因桌面模块的 39 项既有诊断未通过，见 [完整日志](../../../target/pr247-review-fixes/clippy.log)。
该范围超出 CI 的后端 Clippy 命令；未扩展本次修复去改动无关模块。
