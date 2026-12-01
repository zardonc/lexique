# D2 工单与验证环境收尾

2026-11-29，#163、#164 和父项 #78 已关闭为 completed。父项的 86 个子工单全部关闭；
#9 其他范围和 M5 正式发行继续开放。

| 工单 | 状态 | 在线证据 |
| --- | --- | --- |
| [#163](https://github.com/zardonc/lexique/issues/163) | completed | [验收结果](https://github.com/zardonc/lexique/issues/163#issuecomment-7264115954) |
| [#164](https://github.com/zardonc/lexique/issues/164) | completed | [验收结果](https://github.com/zardonc/lexique/issues/164#issuecomment-7264116150) |
| [#78](https://github.com/zardonc/lexique/issues/78) | completed | [验收结果](https://github.com/zardonc/lexique/issues/78#issuecomment-7264152273) |

## 验收结论

本次 Windows x64 候选为 `c8905bc8c800d09102a3a18effc4361d2c6e57a9`／
`core-162-v1+gender-2`（格式 2），79 项原生断言通过。用户反馈语义验收完成，
原生文件选择和取消通过，官方 FLELex 下载、导入及显示正常。
完整结果和 44 个义项的应用对照见[验收记录](verification-2026-11-29.md)。

本次无模型包跳过发音，用户反馈语音前期已通过；旧版升级本次按用户要求跳过，未记为通过。
[历史 D2 升级](../issues-160-162/README.md)保持源码 `14212a3d16e06758caf38b7d6bd9af4b5ee10020`
及 core-159-v1 → core-162-v1／schema 20 → 21 的实际测试身份。
592 个扩展组、默认随包 CEFR、其他平台、干净机器和正式发行仍保留原有边界。

## 文档与证据归档

本机归档目录为 `target/verification-archive-20261129/`：

- [验证归档 ZIP](../../../target/verification-archive-20261129/lexique-d2-verification-20261129.zip)。
- [文件清单](../../../target/verification-archive-20261129/manifest.json)。
- `evidence/` 保留可直接阅读的报告、步骤、学习者审核包、产品／准备／路线图／验证概览、
  原始日志、截图、执行脚本、包与工单记录，以及 13 个隔离验证目录的学习数据库和配置。
- ZIP 逐项回读与原文件比较通过；13 份 SQLite `quick_check` 通过。
  可重建的重复程序／资源和 WebView／临时缓存不进入证据归档；临时 Git index 和 Wi-Fi 标识不保留。
- 原始 `target/acceptance-20261128/Lexique-0.1.0-windows-x64-portable/`、原始 ZIP、
  手动验收使用的数据及其他开发／研究目录保持原样。

## 清理范围

仅清理本次创建的 `target/issue-164/verification-20261129-*` 共 13 个验证副本、
本次执行脚本／日志的原位置和两个临时 Git index。验证数据已归档，报告证据链接已改指向保留目录。
清理结果另保留在归档目录，不删除原包、既有学习数据、Git 分支或其他工作树。

实际清理完成：删除 13 个验证副本、39 个已归档的临时文件及工单草稿目录，
验证目录文件体积合计 3,797,635,727 字节，剩余验证副本数为 0。
原始程序、原始 ZIP 和证据归档均存在，详见[清理结果](../../../target/verification-archive-20261129/cleanup-result.json)。

文档格式和仓库链接检查通过（600 份文档）。本次 D2 报告和归档的本机证据链接均存在。
额外检查发现验证总览中 40 个既有语法测试日志链接在当前工作区缺失，已记录于
[本机链接检查](../../../target/verification-archive-20261129/local-links-final.json)；它们不属于本次清理范围。
