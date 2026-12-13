# 中文句界与共享 helper 修复（#255／#259）

2026-12-13，Windows 11 x64 `10.0.26300`。修复源码为
`046bee0a5f5e467da1e8ab49f42daca9daf05a5a`，tree
`c62d44bbc82b96b094a6b6db4dc95ae5d6ed70f7`，基线为
`6e41132a9a7be300b61f2979910f0e7b6c481cf5`。
本记录补充[原验收](README.md)，保留原源码、实网观察与验收归属。
精确命令、退出码、构建身份与复用映射见[修复检查记录](review-fixes.json)。

## 修复行为

Google／Microsoft 对合法的 `"你好。".repeat(1500)`（4,500 字符）分别在
3,999／999 字符的现有句界切分，`。！？` 均不要求后接空白。
拉丁 `.?!` 继续要求后接空白；段落优先级、Unicode 字符上限、分隔符、
检测语言锁定、增量进度、错误与取消契约保持。
两项提供方共用检测语言谓词及测试用 loopback HTTP transport；
两个原生状态驱动共用文件选择 helper，保留控件、进程与 dialog 断言。

## 当前源码验证

| 检查 | 结果 |
| --- | --- |
| 指定中文句界回归 | 两项修复前失败：Google 4,000／期望 3,999；Microsoft 1,000／期望 999；两项修复后通过，覆盖 `。！？` |
| 最终桌面翻译分区 | 53 项通过、5 项用途专用入口忽略；命令 7.300 s，测试执行 5.05 s，原硬 60 s 上限保持 |
| 响应、失败、分片、取消及 transport | 最终分区通过；包含拉丁有／无空白、Unicode、语言校验、会话刷新、响应上限及超时 |
| Google 原生状态驱动 | 真实文件选择、备份导出、预览、整包恢复、重启及降级选择通过，19.580 s |
| Google／Microsoft 免凭据状态驱动 | 两项分别通过，20.756／20.271 s；目标翻译偏好、两个生词、两张卡、一条评分、NFD 公共读取与保存重放保持，无凭据文件 |
| Google 原生 loopback IPC | 分片、语言锁定、delta、403／429／畸形响应、取消、实际 15 s 连接期限及重启通过，31.399 s |
| 前端检查 | `pnpm lint`、`pnpm typecheck`、`pnpm build` 通过 |
| Rust 格式与锁定编译 | 格式检查、release 测试预编译、`tauri/custom-protocol` 原生主机及生产构建通过；编译独立于测试执行 |

完整日志与命令 JSON 为
`C:/Users/inthe/.t3/worktrees/lexique/t3-83d05332-6b2f4165eed0bfa5/target/issue-259-review-fixes/`。
原生合成库、结果、`run-metadata.json` 与清理记录为同一工作树的
`target/issue-259/review-fixes/`，使用新 Lite 包的资源和新编译的测试主机；
loopback 注入仍只在 `cfg(test)` 中启用。
四个最终 fixture 的 host／worker／helper 均清理完成，所属进程检查为空。

## 复用证据

完整前端 E2E **859 项**继续归属
`e3c5e32d7e2761a907da5d9da8cadde637b08ec3`；前端运行时、完整 spec 套件与配置
经 Git 差异核对保持一致，原生驱动的修改由上述当前源码检查覆盖。
完整共享 Rust **418 项、43 程序及四包 doctest**继续归属
`12eda63a21d2c929782f50e99d33481e2c85d664`，原隔离命令 51.106 s；共享 crate
及 `scripts/test-rust.mjs` 经差异核对保持一致。本轮没有重跑这两项完整套件。
原日志分别保留于
`C:/Users/inthe/.t3/worktrees/lexique/t3-dfa62d83-8d8eab82edd8bd01/target/issue-259/e2e-full-final.log`
和该目录的 `rust-full-current-recovery.log`；[原检查记录](final-checks.json)保持原身份。

## 新便携包

新生产程序由既有 `pnpm desktop:build --no-bundle` 锁定构建生成；Lite ZIP 由
`python -X utf8 scripts/package_portable.py --output-dir target/issue-259/review-fixes/portable --variant lite`
生成，188 个文件回读校验通过。

| 产物 | SHA-256／计量 |
| --- | --- |
| 新生产可执行文件 | `1f429bdb47fbf8f59d5a86bebdb035eee8c6541c5b2e2f96dc5a266c6cfdf900` |
| 新 custom-protocol 原生测试主机 | `cb36d17e1cb65a41cdaf5e0dc5130af49d68312bced2961a7a4386ba36226878` |
| 新 Windows x64 Lite ZIP | `72a743d26988bf1e33947832f4c254b190baa464cd8bab031bd1d12a3d81486e`；57,147,406 字节 |

稳定交付路径为
`C:/Users/inthe/.t3/scratch/implement-255-20261213/artifacts/046bee0a5f5e467da1e8ab49f42daca9daf05a5a/Lexique-0.1.0-beta.3-windows-x64-lite.zip`。
旧包和旧证据均保留；此包未发布。

## 验证门槛

本轮未重跑实网、OS 代理、旧 binary／reader 或快照／检查点公共入口示例。
原 Microsoft 实网阻断与 Google 实网通过仅归属原生产源码，不能视为新包实网验收；
真实启用 OS 代理后的成功 TLS 翻译仍未验证。原 Rust 超时样本的原因未确定。
macOS／ARM64 实机、干净机器、整机离线、真实云端双设备、签名／公证、
最终集成 CI 与正式发行继续分别验收。
