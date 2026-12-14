# 免凭据翻译 Windows 集成验收（#259）

Microsoft Edge 匿名 JSON 接口的当前源码、原生与实网验证见
[Edge 接入验收](edge-2026-12-13.md)。下文保留原 Bing 实现的源码与实网观察归属。

原验收：2026-12-13，Windows 11 Home x64 `10.0.26300`。Google／Microsoft 固定主机翻译、
五项快捷切换、独立连接测试与本机数据隔离已完成原生验收；实际生产程序的 Google
实网翻译通过，Microsoft 实网返回 `service_blocked_or_unavailable`。
本记录对应 [#255 规格](../../keyless-translation-providers-spec.md)与
[ADR 0014](../../adr/0014-keyless-public-web-translation-providers.md)，尚未发布发行版本。

后续中文句界、共享 helper 与新 Windows Lite 包的当前源码验证见
[修复记录](review-fixes-2026-12-13.md)；以下原验收保留其源码与实网观察归属。

## 源码、构建与证据归属

运行时代码与最终原生驱动为 `12eda63a21d2c929782f50e99d33481e2c85d664`，tree
`696576bc5c4fa16315601bf5545af7dff608ccc5`，集成基线
`71099311aa911e168dcb9744bc62a3168f23aca3`。之后的交付修改仅为文档。
完整前端套件源码为 `e3c5e32d7e2761a907da5d9da8cadde637b08ec3`；最终提交的
界面运行时代码及该套件保持一致，新增修复只调整 Rust 响应限额和原生驱动。

证据拥有者为
`C:/Users/inthe/.t3/worktrees/lexique/t3-dfa62d83-8d8eab82edd8bd01/target/issue-259/`
（下文 E）；完整日志、命令 JSON、截图、合成数据库及包均保留于此。
标量身份、精确命令与结果见 [检查记录](final-checks.json)；每个原生 fixture 的
`run-metadata.json` 绑定实际执行文件，`cleanup.json` 记录所属进程清理结果。
资源从保留的 #253 Windows Lite 包只读复制，测试不使用用户学习库。

| 文件 | SHA-256／校验 |
| --- | --- |
| `target/release/lexique-desktop.exe` | `f5cc198e36ff1935859caff10dccdfb1400b879c098ea82716612de0a46d12b5` |
| `target/release/deps/lexique_desktop_lib-a9647b465009570a.exe` | `b56e1a47ee77cb2088b397d9ffeb6d3b22c88979b168da325acbb0ec136c39c1` |
| `E/portable-final/Lexique-0.1.0-beta.3-windows-x64-lite.zip` | `fabae7aaf308f9f83a3a38b04bc253d588ce2bf4f15aac8104809df92c00d9e3`；57,146,952 字节，188 文件校验通过 |

生产程序由 `pnpm desktop:build --no-bundle` 的既有锁定构建生成，Lite 包由
`python -X utf8 scripts/package_portable.py --output-dir target/issue-259/portable-final --variant lite`
生成。原生测试主机另用 `cargo test --locked -p lexique-desktop --lib --release
--features tauri/custom-protocol --no-run` 嵌入最终前端；loopback 注入只在 `cfg(test)` 中启用。
PowerShell `7.6.11`、Node `v26.13.1`、pnpm `11.25.0`、Edge `159.0.4402.55`，
Cargo 由仓库固定 toolchain 解析，MSVC 环境在编译前初始化。

## 原生行为与数据边界

`native-translation-keyless-check.mjs` 实际通过 WebView2／Tauri IPC 验证两项服务的
设置页独立连接测试、短文本翻译、五个选项、立即保存、双向切换取消、DeepL／OpenAI
缺少配置的指引、无静默回退及 Microsoft 重启持久化。Bing 合法 HTML 加 600 KiB
填充仍能建立会话；超过 1 MiB 的合法页面返回 `invalid_response`。两项翻译 JSON
保持 256 KiB 上限，既有 HTTP 回归覆盖超限拒绝。

`native-translation-google-check.mjs` 另验证 5,000 字输入、首片检测与译向锁定、
逐片 `delta`、403／429／畸形响应、显式取消和实际 15 秒连接期限。
Google／Microsoft 的 `native-translation-keyless-state-check.mjs` 分别通过真实文件
选择器完成备份导出、预览、整包恢复与重启，保留目标全部翻译偏好及合成模型字段。
两个生词、两张卡和一条评分保持，NFC／NFD 公共回读与已保存操作重放通过；
两项服务均未创建凭据文件。

存储公共入口示例 `keyless_translation_acceptance` 分别在两个原生合成库上导出、
读取、导入学习快照，并编码、验证、替换同步检查点。翻译偏好及模型字段均不进入
学习快照、备份清单或云端记录，源库偏好和学习记录保持。协议及 schema 24 不变。
所有最终原生场景正常退出，所属 host／worker／helper 均无残留。

## 旧应用与系统代理

实际旧 `Lexique.exe` 来源 `d31b9a71234fb3eff52fa0a83634af314f0ce5e0`，SHA-256
`5ab9ee5d156cd7da19899f4663ee052ed4ae474546957a7968dafb54981ac617`。
五个独立合成库副本验证：旧程序支持 schema 24；`google`／`microsoft` 使整份翻译
设置响应失败，生词和卡片仍可读取；`disabled`、`deepl`、`openai_compatible` 能读回
完整偏好。旧资源包及原生源库保留。降级前必须在新版切回这三个旧值之一，同时
核对目标程序的数据库版本支持。

独立编译的旧存储 reader 来自
`64a5440837335618a83fb6589de5c1d3a0754d17:crates/storage/src/translation.rs`
（blob `dc6b9df40a376652b571c518ef15a0c741f7d327`；旧程序来源含相同 blob），
同样验证五个值及完整偏好边界。

OS 路由测试在测试进程中用临时 HKCU 映射配置合成代理，实际观察两适配器的
`CONNECT translate.googleapis.com:443` 和 `CONNECT www.bing.com:443`。
代理返回 502，两项服务均显式报告网络失败；没有 TLS 拦截。临时注册表已删除，
原机器设置和无关进程流量保持，未记录私人代理或会话值。

| 实网／路由检查 | 实际结果 |
| --- | --- |
| 最终生产 Google 原生 IPC | 连接 95 ms；`Bonjour` → `早上好`，`fr` → `zh-CN` |
| 最终生产 Microsoft 原生 IPC | 连接返回 `service_blocked_or_unavailable`；未执行翻译，无回退 |
| 配置 OS 代理的进程路由 | 两项固定主机的 CONNECT 均到达合成代理，失败保持可见 |

## 集成检查与门槛

lint、typecheck、前端 build、Rust 格式及锁定 workspace 编译通过；完整前端
`pnpm test:e2e --workers=4` **859 项通过**。桌面翻译分区 **50 项通过、5 项按用途忽略**，
Google host、两项实网与 OS 代理入口分别执行；既有 DeepL 专用 host 未重跑。
后端预编译与隔离执行分开，**418 项、43 个程序及四包 doctest 通过**，命令墙钟
51.106 秒，共用原有硬 60 秒执行上限；精确命令与计时见检查记录。
文档检查及差异检查通过。构建保留既有 bundle 大小及未使用代码警告。

限制：Microsoft 真实服务当前阻断，不能据 loopback 声称实网可用。机器原 OS 代理
未启用，合成拒绝代理证明路由选择，尚未证明真实启用代理后的成功 TLS 翻译。
原后端超时样本的原因未确定，隔离通过不证明跨机器时序稳定性。macOS／ARM64
实机、干净机器、整机离线、真实云端双设备、签名／公证、发行提交 CI 与正式发行
继续分别验收；本包为未发布的 Windows 便携验收产物。
