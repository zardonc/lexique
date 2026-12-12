# 查词与变位近似匹配及查词页最近查询记录分片实施计划

日期：2026-12-12。对应规格见[查词与变位近似匹配及查词页最近查询记录规格](approximate-lookup-recent-history-spec.md)与父规格票 [#248](https://github.com/zardonc/lexique/issues/248)，既有词头身份约束继续遵循 [ADR 0004](adr/0004-one-vocabulary-record-with-reference-digest-and-notes.md)。

本计划将功能拆分为五张端到端垂直切片子票（[#249](https://github.com/zardonc/lexique/issues/249)–[#253](https://github.com/zardonc/lexique/issues/253)，均挂在 [#248](https://github.com/zardonc/lexique/issues/248) 下并配置原生 `blocked-by` 依赖），每张子票均可独立编译、测试与验收。

## 工单与依赖图

```mermaid
flowchart LR
  T1["#249 切片1：内置 SQLite 词典近似查词与顶部提示"] --> T2["#251 切片2：MDX 词典近似查词与多标签联动"]
  T1 --> T3["#252 切片3：动词变位近似反查与单元格标记"]
  T4["#250 切片4：查词页右侧栏最近查词记录（最多 10 条）"]
  T2 --> T5["#253 切片5：Windows 原生验收与 MDX 性能/同步回归"]
  T3 --> T5
  T4 --> T5
```

| 切片 | GitHub 工单 | 状态／标签 | Blocked by |
| --- | --- | --- | --- |
| 父规格 | [#248](https://github.com/zardonc/lexique/issues/248) | open / `ready-for-agent` | 无 |
| 切片 1 | [#249](https://github.com/zardonc/lexique/issues/249) | open / `ready-for-agent` | 无（可立即启动） |
| 切片 4 | [#250](https://github.com/zardonc/lexique/issues/250) | open / `ready-for-agent` | 无（可与切片 1 并行） |
| 切片 2 | [#251](https://github.com/zardonc/lexique/issues/251) | open / `ready-for-agent` | `#249` |
| 切片 3 | [#252](https://github.com/zardonc/lexique/issues/252) | open / `ready-for-agent` | `#249` |
| 切片 5 | [#253](https://github.com/zardonc/lexique/issues/253) | open / `ready-for-agent` | `#251`、`#252`、`#250` |

## 模块放置与边界约束

| 位置 | 职责 | 边界约束 |
| --- | --- | --- |
| `crates/dictionary` | 共享折叠键规则；`builtin`、`builtin-core`、MDX 与 `conjugation` 的精确优先及近似回退；`match_kind` 与 `approximate_candidates` 输出 | 不改动只读资源文件格式与固定哈希；MDX 近似回退只扫键不解码无关正文 |
| `crates/storage` | 复用 `app_metadata` 读写最多 10 条 NFC **标准词头**列表（校验、去重、置顶、截断、损坏报错） | 不新增数据库 schema 迁移；不进入学习快照导出/恢复；同步检查点替换时保留 |
| `apps/desktop/src-tauri` | 交互近似查询与收藏/原文/导入补全严格精确分流；MDX 两解析器缓存内的折叠索引缓存；受限 `dictionary_recent_lookups` 命令与权限登记 | 仅授权本地 `main` 窗口；错误保持可见 |
| `apps/desktop/src` | 共享查询框下方 `Approximate result` 提示显隐；多词头候选切换；变位近似单元格标记；查词页右侧常驻辅助侧栏最近查词列表（含浏览器预览内存回退） | 遵循 [UI 重构规格](ui-rebuild-spec.md) 与三语/三主题/窄屏约束；点击历史或候选均经过离开保护 |

## 垂直切片说明

### 切片 1：内置 SQLite 词典近似查词、多候选切换与顶部提示（[#249](https://github.com/zardonc/lexique/issues/249)）

打通内置核心词典与内置法中词典的精确优先/近似回退查询（大小写、变音符号、直/弯撇号，保留核心词典既有别名语义）、顶部全局搜索框下方三语 `Approximate result` 显示与隐藏规则、多词头近似命中时的顶部候选切换条及同会话对照体验，并确保收藏保存校验、原文回读与导入补全维持严格精确。

### 切片 2：MDX 词典近似查词与多标签 / 翻译选词联动（[#251](https://github.com/zardonc/lexique/issues/251)）

为随包法英 MDX 与用户自定义 MDX 增加精确未命中时的只扫键近似回退（按需缓存于现有两解析器缓存内，遵守 200 条/4 MiB/内存上限），打通多词典标签切换缓存恢复与翻译/OCR 快速查词卡片的近似提示及完整词条跳转保留。

### 切片 3：动词变位近似反查、顶部提示与单元格近似标记（[#252](https://github.com/zardonc/lexique/issues/252)）

为格式 6 变位反查实现精确优先（`j'ai` → `j’ai` 为精确）与大小写/去变音符号回退，接入顶部搜索框下方提示、近似单元格高亮与非精确匹配文案、多动词候选匹配计数，并保持词典页“变位↗”严格按原形精确关联，同时使 D3 动词原形建议支持无重音屈折词形输入。

### 切片 4：查词页右侧辅助侧栏最近查词记录（[#250](https://github.com/zardonc/lexique/issues/250)）

将查词页右侧辅助侧栏调整为在初始空态即渲染，有结果时置于元信息与已收藏状态下方；仅在查词页成功命中至少 1 条词条时记入 NFC **标准词头**，实现最近倒序、去重置顶、10 条自动淘汰、空态提示、点击经离开保护重查，以及 SQLite `app_metadata` 持久化与浏览器预览内存退化。

### 切片 5：Windows 原生实机验收、MDX 扫键性能与快照/同步回归（[#253](https://github.com/zardonc/lexique/issues/253)）

在真实 Windows 桌面打包环境与真实资源（含大体积自定义 MDX）下完成端到端近似查询、MDX 冷/热扫键延迟预算（1,500 ms / 250 ms）、重启后最近记录保持、以及学习快照与同步检查点替换回归验收，并回填验证记录。

## 风险控制与实施前核查清单

- **Tauri 权限登记**：新增 `dictionary_recent_lookups` 命令时，须同步核对构建命令清单与本地 `main` 窗口权限配置。
- **MDX 扫键性能实测**：利用既有资源探针在真实大体积法语 MDX 上验证只扫键首次构建耗时与内存占用，确保不突破既有缓存与响应上限。
- **既有断言与回归对齐**：排查现有端到端测试对查词页初始空态右侧栏及变位“完全匹配”文案的断言，区分严格精确与交互近似测试用例预期。
- **快照与同步隔离验证**：在学习快照导出/恢复与同步检查点替换回归测试中验证本机最近查词记录键既不污染跨端快照、也不会被远端替换误删。
