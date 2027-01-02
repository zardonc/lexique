# 架构与开发边界

## 双检查点恢复链与受控历史清理（#293）

`lexique-sync` 规划当前 epoch 的 GC：所有已知且未退役副本须持久确认最新检查点，
没有缺口、检查点分叉、未决冲突、旧基线依赖或未发布 outbox。离线时长与成功下载不能
替代 ack。清理 frontier 等于上一完整检查点的覆盖边界；最新与上一检查点、全部恢复增量
及其清单完整保留。当前实现保留所有其他检查点对象，仅回收覆盖边界之前的 oplog、
对应提交清单和不再需要的 ack。评分、撤销、额度、身份与用户内容不属于删除集合。

SQLite 在隔离检查点库中调用既有操作应用路径；Web 调用既有 `Exchange` 应用路径。
共享核心逐项比较恢复后的全部协议记录与最新检查点，避免仅凭相同 frontier 接受无法
重放的重配内容。失败保留数据和计划。新副本优先使用最新完整检查点；只有可信替代
证明明确列出的最新检查点损坏才允许上一检查点加完整保留链恢复。

删除前发布并回读 `commits/<commit_id>.json` 的不可变 `protocol_version: 2` 替代证明。
证明链保留所有父节点，缺失证明或分叉停止同步／清理；不改写 `dataset.json` 或历史清单。
v1 decoder 先返回 `UnsupportedVersion(2)`，新 reader 在检查旧对象缺失前读取全部证明，
仅接受证明明确替代的缺失提交。原生 SQLite／Web strict IndexedDB 保存计划、证明与剩余
路径，每次最多删除 16 个对象，逐项持久记录结果。失败、事务中止或响应丢失保留剩余
计划，404 是幂等成功。新检查点、缺 ack 或新冲突先暂停；随后只有新确认基线仍证明
全部未完成路径可删除时才重规划，已删清单但尚未删对象的证明随计划保留。

语法卡编辑同时发布既有语法记录更新，使时间戳可以从增量精确恢复。Web 删除语法卡
复用原生的 `usage-<rating_op_id>` 额度身份并将保留评分标为非活动；已由删除载荷覆盖的
评分不生成新冲突或重复额度。两端新删除墓碑的默认 context 均为 null，未决分支另存于
既有冲突记录。

Google 检查已绑定 dataset、完整记录／字节与实际父目录链；OneDrive 检查已绑定 dataset、
受管相对路径、根目录及完整内容。提供商只能接收共享核心从有效证明生成的删除路径，
不接受任意文件 ID。现有账号绑定、单同步引擎、晚归隔离与完整备份边界保持。
实际平台与服务验收范围见[验证记录](verification.md)。

## 退役副本晚归与受保护重配（#292）

发现更高有效云端 epoch 且原副本已退役或不在活动集合时，SQLite／IndexedDB 持久保存
需重配标记。自动及手动同步在读取该标记后停止发布；重开仍保留原身份、学习库、评分／
撤销历史与 outbox。设置显示云端 epoch、绑定数据集、本机计数和未发数。

两端复用首次连接预览与 Merge／ReplaceLocal 两项显式选择。桌面提供现有完整备份入口，
允许用户明确确认继续，并在实际重配中额外保留 `pre-sync-*.lexique-backup`；Web 使用完整
JSON 下载及保存确认或显式勾选。取消关闭对话框，不改变学习库。

重配先隔离下载最新有效检查点和增量。Merge 在临时库／内存中保留本机数据并对账，
ReplaceLocal 从云端完整状态重建；两项都分配新 replica_id，从独立序号 1 开始。
原 epoch 的 outbox 不以旧身份重放。新检查点携带既有评分、撤销、卡片、语法身份及删除
屏障，先发布并回读验证，再原子安装并移除隔离标记。备份、下载、发布或安装失败时原库
与待发操作仍可重开并重试。原评分不会重新计算排程。

共享检查点选主先比较 epoch 和覆盖边界；覆盖父检查点的直接后继优先于父节点，
并发最大边界仍按 ID 确定选择。零序号与缺省零覆盖等价，允许重配检查点在无新评分时
携带迟到状态。Web 对 Rust f32 记忆参数和模型参数按同一精度比较历史，保留原历史值。
长期离线但仍活动的 SQLite／Web 副本保留原身份并正常追平。两端沿有效成员链找到本机
原 epoch 的覆盖边界，将边界之后的本机操作与 outbox 按 op_id 去重；已发布且被检查点
覆盖、但本机尚未确认的操作不再发布。未覆盖操作保留载荷、事务组和身份，改用新 epoch
从序号 1 发布。检查点、学习投影与新 outbox 在同一 SQLite／strict IndexedDB 事务中
安装，重置冻结批次、旧 frontier、应用标记及上传句柄；事务中止保留原库与待发修改。
评分／撤销保留已有协议记录，只调整待发历史的副本／序号元数据，不重新计算排程。
缺口或不完整检查点保留原库与待发修改。

Web 显式断开后连接其他数据集时，原 dataset_id／epoch 仅属于旧同步状态，不用于新数据集
成员链校验。首次 Merge 保留本机学习及待发修改，ReplaceLocal 使用新云端完整状态；
两者原子安装新绑定、epoch、序号与投影，清除旧批次／frontier／应用标记，再发布新检查点。
跨数据集连接分配新 replica_id，并以同一新身份重排待发操作；切回曾使用的数据集也不复用
该数据集已经发布的副本序号。操作 ID、载荷和事务组保持，学习数据与同步状态同事务安装。
返回数据集时，目标已发布的同 ID 操作须在协议版本、数据集、epoch、副本及序号之外完整一致；
一致操作沿用目标原记录，不再重排发布，其本机确认与学习投影在同一严格事务完成。
尚未发布的操作继续重排，内容不一致仍报告身份冲突并保留原库与 outbox。
跨数据集改写待发位置前，将原操作记录保存在本机 `sync_pending_origins` 元数据中。
返回时同时核对目标日志与选定检查点的覆盖边界；较早 epoch 的位置沿已校验成员链查找
原覆盖边界，避免将仅保留在检查点中的已发布操作再次发布。原记录用于核对完整业务内容，
不以改写后的位置判断确认。原位置、学习投影与新 outbox 同事务安装，重开保留；发布确认
原子移除对应原位置，ReplaceLocal、重配与完整快照恢复清除原位置。
该元数据不进入云端协议或备份快照，旧版读取器忽略它；回滚到旧应用会失去检查点去重保证。
完整备份恢复分配新本机身份，保留学习内容，不恢复旧待发操作的发布位置。
同一数据集跨 epoch 仍沿原成员链过滤已覆盖操作。

## 持久副本确认与显式退役（#291）

`lexique-sync` 定义匿名平台标签、不可变 `ReplicaAck`、`MembershipTransition` 和成员链选取。
`acks/<replica_id>/<checkpoint_id>-<ack_id>.json` 携带 dataset、epoch、检查点覆盖边界及首次／最近
确认 UTC，不接收主机名或本机路径。SQLite 在持久应用检查点后确认；Web 只有严格 IndexedDB
事务完成后才上传 ack。设置中的副本清单复用同一个三语组件，长期离线不会自动退役。

手动退役须先选择副本，再明确确认旧版 v1 客户端需要升级。同步引擎先追平全部可见提交、
上传待发操作，且没有未决冲突、缺口或成员分叉，随后写入新检查点对象，最后发布
`commits/<commit_id>.json` 的不可变 v2 成员转换。转换顶层包含 `protocol_version: 2`、
`previous_epoch`、`parent_transition_id`、旧覆盖边界、活跃／退役身份集合及新 epoch 的
`checkpoint` 清单。`dataset.json` 和历史对象保留；新检查点保留学习身份、评分、撤销和
额度历史，新 epoch 的操作覆盖边界为空，活动副本从序号 1 继续。

同一成员父节点出现两个转换时没有自动胜者，整个成员链停止发布；缺失父节点同样停止。
成功上传、回读校验和本机安装后才显示退役完成。失败保留已有成员和本机学习；已退役身份
拒绝任何自动或手动上传，保留晚归编辑供 #292 重配。活动 SQLite／Web 副本的旧 epoch
待发编辑按上述规则追平并重新分配序号。

保留的 `decode_json`／`decode_jsonl` 是实际 v1 reader 边界；新 reader 显式调用
`decode_current_json`／`decode_current_jsonl`。v1 reader 在解析清单字段前返回
`UnsupportedVersion(2)`，映射为 `upgrade_required` 三语升级提示，不进入 `quarantined`。
协议实现参考 MIT 许可的 [Automerge Repo](https://github.com/automerge/automerge-repo)，
事务确认边界遵循 [IndexedDB 标准](https://www.w3.org/TR/IndexedDB/)，没有复制代码或新增依赖。

## Web 自动同步、账号隔离与 PWA（#286）

`AutomaticSync` 订阅已提交的 outbox 变化，15 秒空闲、10 次待发评分或实际队列完成触发上传。
冷启动、online 和按 60 秒节流的回前台触发拉取；运行中的 online 合并为随后一次拉取。
切后台尽力上传，pending 非零触发浏览器离开提醒。失败保留原始冻结批次，15 秒后或恢复联网重试；
不把关闭回调或 Background Sync 当作保存保证。评分先确认 strict 事务，队列完成检查不改变评分结果。
保存返回前更新离开提醒的本机 pending 状态，网络上传继续异步执行；无内容变化的拉取保留
生词及语法修订，避免让已打开的草稿产生无意义保存冲突。
上传复用 `GoogleSync` 的冻结／发布和同源 Web Lock；业务写入仍与 outbox 原子提交。

`WebRuntimeAdapter` 在挂载学习界面前读取元数据绑定，通过无令牌、no-store 的 BFF session GET
核对 provider/sub。确认账号不符或会话失效时阻断普通读写与同步并广播隔离状态；离线或服务暂不可用
保留已绑定本机学习，联网后重试核对。保护界面只读计数，明确下载时才调用共享 WASM 导出快照。
换号、退出及启用公共设备临时模式共用 `OverwriteFlow` 的备份／确认和修订核对；删库同时清除
冻结批次、outbox 与持久上传句柄。退出前在 localStorage 保存仅含 provider 的待退出标记，
重开及其他标签保持隔离并阻止认证；未提交清理标记的非空库须重新确认，重试先完成本机清理，再请求服务端退出，只有成功才
移除标记。退出清除模块 token，服务端退出失败显示独立重试入口。
清库确认以 strict 事务核对修订并写入清理标记，后续业务写入拒绝该标记；重开继续隔离清理。

临时模式在同一个 strict 元数据事务中保存生命周期标记，快照恢复保留该本机元数据且不将其导出。
同源 Web Lock 串行化启动与清理；每个活跃学习连接持有对应标记的共享锁，直接打开的新标签页
加入现有会话，不清空记录或 outbox。最后一个会话关闭后，下一次启动先隔离删库再开放学习；
同标签刷新核对匹配的 `sessionStorage` 标记；本机临时元数据保存参与页面的浏览器 client 身份，
现有 service worker 在导航时交接原 client 与 resulting client。启动除共享锁外还核对活跃
client，刷新页面主模块尚未加载时仍保留记录与 outbox，不将加载空档视为最后会话关闭。
`deleteDatabase.onblocked` 立即阻断新标签
读取并提示关闭其他标签。旧连接收到 versionchange 后关闭并阻断读写／同步，已挂载的生词和
语法草稿仍可访问；账号隔离与显式清库则切换保护界面，隐藏草稿。显式清库在修订核对与清理
标记事务成功后、删库前广播隔离，已因升级关闭连接的页面也切换保护界面。清理不依赖 unload 异步删除。

正式 Vite 构建发出 manifest、图标和精确静态缓存清单的 `sw.js`，只缓存同源 HTML/JS/CSS/WASM/
字体，认证、令牌和网盘文件不进入缓存。新 worker 保持 waiting，更新按钮须用户点击且没有草稿或
待发操作；其他标签收到 controllerchange 时保留草稿。HTML 标记自身静态缓存版本，worker
在激活、页面加载及重新聚焦时查询存活页面，保留当前版本、仍打开的旧页面及待安装版本。
旧页面未响应时暂缓回收；最后一个旧页面关闭或更新后，下次查询删除其过期静态缓存，
保留其他用途的缓存。已保留的旧资源仍可离线读取。Workers 构建直接装配 `dist-web`，Docker
分阶段编译锁定 Rust WASM、Web 与 BFF，最终镜像仅携带运行包和静态资源。启动先查询
`persisted()`，未获持久授权时自动调用 `persist()`，并在界面显示实际持久性状态及手动申请入口；
Safari 提示先添加主屏幕再登录及独立存储分区。

Web API 依据 MDN／IndexedDB 标准，缓存与可控更新设计参考 MIT 许可的
[GoogleChrome/workbox](https://github.com/GoogleChrome/workbox)，未引入依赖或复制实现。
实测范围及平台门槛见[验证记录](verification.md)。

## 共享学习规则与 WASM JSON 核心

`scripts/wasm-json.mjs` 的冻结 `JsonEntry` 表统一命名现有 26 个 JSON ABI 入口，
对应声明保留字面量类型。Web 与原生／WASM 对照脚本共用该表；Rust dispatch、入口编号、
缓冲区限制与协议格式保持一致。

`lexique-core::learning` 统一处理原始学习日的有效评分／保留额度、分类范围、暂停／到期资格与候选排序；桌面 SQLite 适配层读取事实并执行返回的决策。`lexique-core::portable` 持有完整学习快照 DTO、严格校验及构造规则，桌面捕获与导入实际调用同一实现。核心依赖 `lexique-sync`，单一 WASM 产物包含同步合并、确认历史及已验证检查点选主；无宿主导入，时间与随机身份由宿主注入。分级 JSON 入口及临时缓冲区释放见 [共享学习 ABI](wasm-learning-abi.md)。

## 独立 WebRuntimeAdapter 与 IndexedDB（#280、#281）

`state-metadata.ts` 在读取 IndexedDB 时复用平台的保存请求、保存结果、复习设置与范围校验，
并校验本机状态和语法交换身份。损坏条目使整次状态读取失败并保留原始错误上下文，
不修改数据库；持久化结构保持不变，合法记录继续兼容旧读端。

`apps/desktop/src/web/` 使用真实 `WebRuntimeAdapter`、浏览器 IndexedDB 和无宿主导入的
共享 WASM，复用已有 JSON ABI bridge、笔记／分类组件和三语三主题样式。独立 Vite 入口
构建至 `dist-web/index.html`；构建边界拒绝包含 Tauri、OCR 或 native 模块的 chunk。
桌面浏览器预览及 SQLite 运行时保持各自入口，未实现的 Web 能力显式失败。

IndexedDB `lexique_learning_v1` 版本 1 建立 18 个设计存储，词头唯一索引使用 NFC 身份。
读取事实、校验内容及 WASM 入口 12 的协议操作准备均在写事务外完成；事务内读取并核对
全局修订后同步排入业务、成员关系、身份、outbox、序号及水位写入。采用 strict durability，
只有 `oncomplete` 确认成功；请求成功后发生 abort 仍报告失败。过期准备重新读取事实并
保留记录级冲突判定。保存操作编号绑定原始输入，重放不重复写；双卡建卡保留已有卡片与排程。

BroadcastChannel 只广播已提交变化；另一标签页重载列表，脏编辑器保留输入并在保存时核对
修订。`blocked` 提示关闭旧标签页；`versionchange` 关闭旧连接，后续保存失败并要求重载。
浏览器持久化授权、配额及不可写错误直接呈现；听力延后不写入暂停状态。
合法手工记录的空摘要／nullable reference 在前端、共享 portable 及原生读写路径一致接受，
有词典引用时继续严格验证摘要与例句 sense。协议 v1、快照 v6 及既有 1 MiB 操作边界保持。

存储接口依据 [IndexedDB 标准](https://w3c.github.io/IndexedDB/)；事务完成、自动关闭及升级设计
参考 ISC 许可的 [jakearchibald/idb](https://github.com/jakearchibald/idb)。未复制项目代码或引入依赖。
命令见[开发说明](development.md#独立-web-学习端280281)，实测范围见[验证记录](verification.md)。

语法记录与生词共享记录水位，但标题不是身份；`metadata[grammar-exchange:<id>]` 保存稳定交换身份，
问答内容与笔记独立保存，卡片身份保存在 `cards` 与 `sync_identities`。识义／语法评分调用 WASM
入口 1；额度历史分批调用入口 2，入口 13 输出资格、候选排序键与有界窗口，宿主只整合返回事实。
评分事务再次读取卡片修订，竞争标签只接受一份；拒绝返回 `RatingRejected(conflict)` 并通知队列刷新。

`ratings` 持久保存原始请求、评分前状态、完整结果、学习日、额度、有效标记、单调评分顺序及
对应 outbox 操作。最新评分撤销检查当前进度修订与冲突锁，恢复 before-state 并持久写入
`card.undo`；刷新不丢撤销资格，失效请求不覆盖更新后的进度。删除语法卡将评分保留至
`metadata[history:<operation>]`，额度迁入 `retained_usage`，保留协议 wire usage 与删除墓碑，
同时记录已删除保存操作。后续快照／同步宿主须维持原始有效历史和 retained usage 的归属。

五项全局调度设置逐字段调用共享 Rust HLC，`sync_settings_clock`、偏好值及
`settings.set_scheduling` 原子提交。用户暂停是持久业务操作；默认听力延后和本次跳过只作为
队列请求事实，不写暂停状态。

Web 备份（#282）在同一 IndexedDB 读取事务中捕获全部学习存储，再调用共享 WASM 入口 8
构造完整 v6。入口 14 严格读取旧 JSON 或桌面 Stored ZIP（包括 ZIP64 条目尺寸），接受
`snapshot.json`／`learning-snapshot.json`，丢弃音频字节并归一化 Included 引用；不引入解压依赖。
备份不包含凭据、账号绑定、outbox 或实际本机界面／浏览器声音偏好；默认桌面元数据由 Rust 补齐。
导入沿用同一共享校验器，保留原始数值领域时间和字符串 wire 时间、历史 operation ID、类别与稳定身份。
恢复在 strict 写事务中核对预览时的全局修订，再替换业务与同步存储，生成新 dataset／replica、序号 1，
清空 outbox／远端状态；事务失败保留原库。保留本机 `interface`／`browser_speech`，成功后取消旧播放会话。
`OverwriteFlow` 接受计数与带修订的替换操作，可供后续换号或退役重配复用；下载后须用户确认已保存，
无完成备份路径的直接覆盖须勾选。桌面裸 JSON 通过已有 owned staging、import/readback 和恢复 journal 切换。

`BrowserSpeech`（#283）持有浏览器系统语音列表、当前卡片与当前 utterance 会话；
`metadata[browser_speech]` 只保存本机开关和 voice URI，不产生同步 outbox。
规范化 BCP-47 标签后匹配 `fr`／`fr-*` 并优先 `fr-FR`／`fr_FR`，监听 `voiceschanged`
更新可用性。默认或无声音时，在 WASM 队列事实中暂缓听力；用户暂停仍由持久业务状态决定。
共享队列通过可选听力渲染入口调用 Web 播放器，桌面仍使用原有选定音频和缺音频修复路径。
Web 不创建音频版本，不更改双卡身份或进度。仅当前会话的 `onstart` 置为已开始，
新会话、取消、错误、切卡与声音消失清除资格；失效会话回调不能恢复资格。
WebRuntimeAdapter 评分准入再次检查本机播放资格，再调用原有 WASM 排程和 strict 写事务。
系统语音来源、缺少法语声音、`not-allowed` 及其他实际播放错误在界面可见。
语音事件依据 [Web Speech API 标准](https://webaudio.github.io/web-speech-api/#speechsynthesis)，
事件和生命周期设计参考 MIT 许可的 [VueUse useSpeechSynthesis](https://github.com/vueuse/vueuse/tree/main/packages/core/useSpeechSynthesis)，未引入依赖或复制实现。

## Web Google Drive 手动同步（#285）

`GoogleSync` 通过同源 BFF 获取短期 token；token 和续期 promise 只在模块内存中，提前
60 秒续期，手动操作重新核对账号 `sub`。数据文件以 CORS 直接访问 Drive，省略 Cookie，
使用 no-store 和拒绝重定向；续期失败、撤销或账号变化要求重新登录，旧库绑定保持。
活动目标同时绑定 provider、account_sub、dataset_id、remote_root_id 和 epoch。

Web 的 `remote-store.ts` 定义提供商无关的 `RemoteStore`、`RemoteStoreError`、受限字节
读取和目录路径重建。共享引擎只接收 `RemoteFile` 的身份、名称、父目录与可选修改时间；
Google 的 MIME／appProperties／description 校验和 OneDrive 的 folder／file 元数据
留在各自适配器中。OneDrive 不使用 Google 的文件夹 MIME 类型。

Drive 适配器分页发现数据集和 changes，游标 410 重新扫描；扫描前取得 cursor，再补齐
扫描期间变化。重复 page token、文件身份不匹配和目录循环显式失败。generateIds 结果先
写 IndexedDB，重试使用同一 ID；不可变对象与文件名／父目录回读核对，随后核对实际字节。
共享 WASM 入口 15／16 再验证 metadata、manifest、对象摘要、序号和完整事务组。
损坏的已提交对象隔离并报告，本机内容及待发操作保留；鉴权失败和不兼容协议阻断同步。

首次连接支持合并、备份后使用云库、新建。云端替换沿用 `OverwriteFlow` 的下载／明确确认
和修订核对；损坏或不完整云库不能覆盖本机。共享 Rust 决定内容、分类重命名、同词身份
和卡片进度四类冲突、评分分支选择、HLC 与删除屏障。宿主投影完整历史与 retained usage，
保持原始评分请求和排程；仅宿主的 `projected_revision` 使最新评分在无进度变化的同步后
仍可撤销，不进入协议或快照。浏览器声音偏好和当前播放资格保持本机边界。

业务写入与 outbox 仍共用 strict 事务。同步冻结原始批次，先上传并验证分段，最后发布
commit，再原子确认本机 outbox；进程重开和响应丢失继续同一不可变对象，异内容不覆盖。
2000 操作或 50 分段触发一致捕获的检查点，先发布全部已纳入的本机操作，再发布检查点。
冻结检查点保留捕获的进度，重试确认不能丢掉之后已发布的分段计数。
Web Lock 串行化同源同步；BroadcastChannel 只在事务完成后刷新学习与实际同步状态订阅。
新副本从共享校验与选主后的检查点、完整批次恢复。

接口与已维护参考沿用 [Web 设计来源](wasm-web-learning-design.md#6-一手来源)及
[BFF 部署](../apps/bff/README.md)。自动调度／PWA／账号清理属于 #286，真实 Google、
移动端及物理桌面互通由 #287／#294 验收；本票模拟 HTTP 不扩大为这些通过结论。

## 桌面 OneDrive 同步与持久续传（#288、#289）

桌面同步使用 `sync_runtime/cloud.rs` 的提供商枚举，把 Google Drive 和 OneDrive
连接到同一首次连接、备份后替换、批次发布、冲突裁决和工作线程。OneDrive 位于
`onedrive/`，复用既有受限 HTTP、PKCE 和原生凭据边界，不新增依赖。客户端配置
仅接受 UUID Application ID，保存在 `sync_client:onedrive`；令牌单独保存在
`sync_oauth:onedrive`。Google 的命名空间及旧槽迁移保持独立。

`cloud_http.rs`、`cloud_error.rs` 与 `cloud_dataset.rs` 承载两种网盘共用的受限 HTTP、
错误上下文和数据集发现类型。`oauth_loopback.rs` 共用浏览器启动、回环请求读取、Host／
state／重复参数校验与授权码提取；Google 的 `127.0.0.1` 和 OneDrive 的 `localhost`
分别从实际 redirect URI 校验，提供商保留超时、PKCE、授权端点、管理员授权与凭据逻辑。
凭据存储错误仍隐藏敏感文本，并通过 error source 保留清理或读取失败上下文。

Entra `/common` 的公开授权码流请求 `Files.ReadWrite.AppFolder` 和
`offline_access`，使用动态 `http://localhost:<port>/oauth/callback` 与 S256 PKCE。
桌面不请求身份令牌或额外的 User.Read 权限；从 approot 的 drive identity
绑定账号，避免依赖可修改的邮箱。断开清除本机 OneDrive 令牌及当前绑定，保留学习
数据和事务 outbox；Microsoft 服务端的应用授权由账号管理界面管理。

approot 的一级子目录通过受限、已校验的 `dataset.json` 发现数据集。对象目录
递归分页列举，授权分页 URL 限于同一 Graph 来源。上传统一创建 JSON
`@microsoft.graph.conflictBehavior: fail` 会话；不超过 4 MiB（含边界）整对象提交，
更大对象顺序提交 3,276,800 字节片段，除末片外按 320 KiB 对齐。
预签名上传及下载请求不携带 bearer；409/412、响应丢失和成功响应均回读实际字节，
由 SHA-256 和长度确认不可变对象相等。已有异内容及缺失对象沿用原生异常隔离。
会话 URL、有效期、缺失范围及预期长度／摘要按 Schema 25 的提供商、根目录与路径
持久保存；重开先查询缺失范围，过期或 404／410 后重新创建。预签名 URL 不进入日志
及学习快照，断开清除会话和游标，保留学习数据及 outbox。限流及服务故障沿用
`Retry-After` 重试；未完成或错误对象不能发布提交。

原生目录缓存按对象 ID 与父 ID 重建路径，完整消费 delta 分页后才在同一 SQLite
事务保存清单及游标；名称变化与缺少名称的删除记录均按 ID 应用。410 先完整扫描，
再重新枚举 delta 建立新游标；中途失败保留上次完整清单、游标和 outbox。

接口依据 [Graph AppFolder](https://learn.microsoft.com/en-us/graph/onedrive-sharepoint-appfolder)、
[上传会话](https://learn.microsoft.com/en-us/graph/api/driveitem-createuploadsession?view=graph-rest-1.0)、
[delta](https://learn.microsoft.com/en-us/graph/api/driveitem-delta?view=graph-rest-1.0)
与 [Entra 授权码流](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow)；
实现参考 MIT 的 [oxalica/onedrive-api 固定源码](https://github.com/oxalica/onedrive-api/blob/531423a909bc09589d9743448452cfafb23d730a/src/onedrive.rs)。
本地回环验证及实网／平台门槛见 [验证记录](verification.md)。

## 单活动云盘目标与 Schema 25（#279）

SQLite 在原迁移事务中升级至 Schema 25，Google 目录、游标及冻结批次文件身份原位改名为
`remote_root_id`、`remote_root_name`、`remote_cursor`、`remote_file_id` 与 `commit_remote_file_id`。
`provider` 回填 `google_drive`；旧预分配上传身份迁入
`sync_upload_sessions(provider, root_id, path, remote_handle_json)`，目录清单缓存改用提供商命名空间。
学习数据、outbox、冻结批次、远端 frontier 和待清理标记保持。检查点替换继续保留本机提供商、目录与上传会话。

系统凭据使用 `sync_client:<provider>` 与 `sync_oauth:<provider>`。Google 新槽未命中时先读取旧槽，
将敏感缓冲置于 `Zeroizing` 中，写入新槽成功后才清除旧槽；失败保留可重试的凭据。
断开同时清理旧、新 Google 令牌，防止旧槽恢复授权。清理暂停在整包恢复后仍保留原提供商。

原生／React 契约显式携带 `provider`、`available_providers` 与提供商选择动作；已连接、授权进行中
或清理未完成时拒绝切换，设置以三语显示错误。本阶段仅公布 Google Drive 可用，OneDrive 由后续任务接入。
云端协议 v1 与学习快照 v6 不变；旧版应用按高版本保护拒绝打开 Schema 25，
回退使用升级前备份及独立数据目录，保留新库及其学习备份。验证范围见 [验证记录](verification.md)。

## 在线端控制面 BFF（#284）

`apps/bff` 以同一 Fetch Handler 承载 Google Drive 机密客户端授权、PKCE／OIDC 校验、默认拒绝的
账号白名单、HKDF／AES-GCM 密封会话及 CSRF；Workers Static Assets 与 Node 24 Docker 只装配静态
目录和限流边界。`PUBLIC_ORIGIN` 为唯一公开回调／Origin 来源。长期令牌仅进入 HttpOnly 密封 Cookie，
短期令牌只通过禁止缓存的 token JSON 返回；无服务端会话数据库，也不代理同步文件。
开始登录时生成独立 `session_id`，写入 `kind: login` 的密封 `__Host-lexique_session` 锚点，
并在 `__Host-lexique_oauth-<session_id>` 临时 Cookie 中绑定同一身份。锚点不含续期凭据；
成功回调写入该身份的 `__Host-lexique_refresh-<session_id>` 并清除同一身份的临时授权 Cookie，
续期只写匹配的续期 Cookie，两者均不修改锚点。会话必须同时
持有有效锚点和匹配身份／provider 的凭据。重新授权保留一个当前已登录身份及其凭据，
新身份有凭据后优先使用它；缺少新凭据时仍允许原会话及缺 refresh token 的同账号授权。
Cookie 名称继续绑定密封 AAD。开始登录清理无关续期及临时授权 Cookie，退出清除请求携带的全部
续期 Cookie、锚点及 OAuth Cookie；迟到成功回调或续期不能重建已清除的锚点，也不能
覆盖新登录的凭据或临时授权。成功回调仅清理对应登录的临时授权；未完成授权由下一次登录、显式退出清理或自然到期。
升级前进行中的无后缀 `__Host-lexique_oauth` 授权在回调时返回 `403 invalid_oauth_cookie`，
须重新发起登录；旧临时 Cookie 在原十分钟有效期内到期。
旧凭据型锚点或已使用旧共用续期 Cookie 轮换的会话须重新登录；旧版应用拒绝新锚点，
回滚应用后须重新登录，本机学习不变。密封密钥轮换保留旧锚点的解密
密钥直到原会话到期；续期不会重写锚点，提前移除旧密钥会要求重新登录，学习库保持。
失败响应不修改任何 Cookie，保留真实错误、OIDC 拒绝与凭据撤销，避免迟到失败清除后续
登录的临时授权、登录锚点或续期 Cookie；新登录进行中及完成后均保持该边界。
Web 通过同源、按提供商的 Web Lock 串行执行 token 请求，锁覆盖响应处理；后续标签使用
浏览器已安装的轮换 Cookie 请求。短期令牌与页面内去重仍只留在内存，不增加服务端状态。
配置、Cookie 轮换与 API 契约见 [BFF 自部署说明](../apps/bff/README.md)。独立 HTML／WASM 夹具用于
控制面验证，正式在线学习端与真实账号／移动端验收由后续装配任务交付。

## 多引擎 OCR 流水线与共享 LLM 提供商（#261–#271）

桌面 `apps/desktop/src-tauri/src/ocr/` 与 `apps/desktop/src-tauri/src/llm/` 建立统一
`OcrManager`／`OcrProvider` 多引擎 OCR 管线与协议无关的共享 `LlmProvider` 抽象层，详细契约见
[规格](ocr-llm-redesign-spec.md)、[实施计划](ocr-llm-redesign-plan.md)及
[ADR 0015](adr/0015-unified-ocr-pipeline-and-shared-llm-provider.md)。

- **统一 OCR 管线（`ocr/`）**：沿用既有 `selection-input` 通道与单调递增 `request_id`，绑定独立
  `tokio_util::sync::CancellationToken` 防止过期响应覆写；在 Rust 内存中缓存最多 1 份最近框选的
  原始物理像素 `RgbaImage`（沿用 `4096×4096`／`16 MiB` 上限，不落盘、不写库或日志，在新截屏、
  取消、清空、离开翻译页、系统取词覆盖或应用退出时立即释放），支撑翻译页轻量 OCR 引擎下拉与独立
  AI 视觉预设下拉一键重识别（用户选定后在当前会话内维持该选项、不自动返回默认，直到手动切换或
  在「设置 → OCR」保存新全局默认；不改写全局默认引擎，若选定云端引擎则后续截图继续发送至该服务）。提供 5 种引擎：
  1. `web_worker`（Windows 默认／macOS 离线兜底）：Rust 预处理（小图 2× 放大、20 px 留白、
     暗色自动反色、灰度／可选二值化）+ 常驻懒加载 Tesseract.js 7.0.0 Worker + 随包 `fra`／`eng`
     `tessdata_fast` + PSM 6／7 调优与 30 秒切换卸载／10 分钟空闲释放；
  2. `apple_vision`（macOS 默认）：`#[cfg(target_os = "macos")]` 纯 Rust `objc2-vision` 调用
     `VNRecognizeTextRequest`（macOS 12 优先语种、macOS 13+ 运行时 `automaticallyDetectsLanguage`、
     坐标排序与屏幕录制权限系统设置直达引导）；
  3. `onnx_local`（双平台可选离线）：`ort`（`load-dynamic`）从 `Lexique-data/resources/ocr/runtime/<ver>/`
     动态加载 CPU `onnxruntime`（默认物理核数一半上限 4，预留 `execution_provider` 位），以纯 Rust
     DBNet／可选 `cls`／CRNN CTC 管线支持 RapidOCR（mobile）与 PaddleOCR（server）的 `latin`／`ch`
     模型包；`model_manager.rs` 保持共享类型与公开入口，`model_manager/` 内的 `manifest`、`download`、
     `archive`、`state` 分别负责清单与版本准入、传输、归档校验和本机安装状态，复用 `cap-std`（`FollowSymlinks::No`）与资源锁管理版本化目录、
     显式触发 `manifest.json`（ETag 缓存、零启动静默联网；`ocr-onnx-v1` 当前默认仅使用 GitHub Release 单一源，备用清单／压缩包镜像留空待后续补充，客户端已支持多源回退与 `LEXIQUE_OCR_MANIFEST_URLS` 覆写）、HTTP `Range` 断点续传、
     SHA-256／路径穿越／符号链接校验、`active_version` 原子切换与原生本地 ZIP 导入。清单与条目的
     `min_app_version` 按 SemVer 校验；不兼容条目不显示可用更新或下载，下载与导入在安装前拒绝不兼容版本；
     安装目录保存有效最低应用版本，离线就绪探测和加载同样校验。ZIP 导入按校验通过的清单或固定资源元数据
     判断版本，缓存中的较新条目不阻止导入兼容的固定版资源；
  4. `tencent_cloud`：纯 Rust TC3-HMAC-SHA256 v3 签名调用 `GeneralBasicOCR`／`GeneralAccurateOCR`，
     JPEG 有界压缩（`< 2 MiB` Base64）与内置 64×32 `OK` PNG 测试；
  5. `ai_vision`：通过共享 `LlmProvider` 发送多模态请求，支持 4 项预设（纯文本／结构化 Markdown／
     公式转 LaTeX／表格转 Markdown，仅输出源码且后处理自动跳过合并断行）+ 自定义 Prompt、默认开启
     SSE 流式（`ocr-stream`、`<think>` 剥离、5,000 字截断与编辑／取消即中止）及 64×32 `OK` PNG
     视觉测试。
- **应用关闭与 OCR 资源**：窗口关闭、应用退出请求及 macOS 退出菜单在等待未保存笔记确认前立即取消
  当前识别；用户放弃关闭后仍保留截图缓存、ONNX 会话和模型下载。仅在应用实际退出时清空缓存、
  释放 ONNX 会话并取消模型下载。
- **单向离线降级与统一后处理**：失败自动降级默认关闭；主动开启后仅允许 `onnx_local`／`tencent_cloud`／
  `ai_vision` 可恢复失败时回退至本机默认离线引擎，禁止离线→云端／AI，取消或权限被拒不降级，降级结果
  携带 `fallback_from` 在翻译页显式徽章提示。后处理统一 `\r\n`→`\n`、去首尾空白、默认保留换行（可选
  合并孤立断行）及 5,000 Unicode 字符截断。
- **共享 `LlmProvider` 与多 Profile**：`llm::openai_compatible` 收敛原 `translation_openai.rs`
  的 literal loopback HTTP 白名单、远端强制 HTTPS、禁止重定向、SSE／JSON 双解析、`<think>` 剥离与
  超时／体积上限，由在线翻译与 AI 视觉 OCR 共用，并预留 `JsonObject` 结构化输出位（不添加未实现协议
  桩代码）。设置页调整为 9 项分组（拆分「取词与快捷键」+「OCR」，升级原服务页为「AI 与服务」），
  并在词典、OCR 与 AI 与服务分组采用横向子标签页及三套主题滚动条样式（含沙箱词典 iframe 滚动条同步）。
- **本机持久化、凭据槽、权限与降级边界**：在 `app_metadata` 新增 `ai-providers` 与 `ocr-preferences`
  两个本机 JSON 键，不提升 SQLite schema 24、不改动 `LearningSnapshot` v6 与云同步协议；两者排除出
  `LEARNING_ROWS`、学习快照及云同步检查点／outbox，并在整库恢复（`preserve_ai_providers`／
  `preserve_ocr_preferences`）与同步检查点替换（`replace_sync_checkpoint`）中保留目标设备配置。
  首次读取 `ai-providers` 缺失时自动无损迁移既有 `translation-preferences.openai_compatible`，并在
  `TranslationPreferences.openai_compatible` 中扩展可选 `profile_id`／`model_override`。由于旧版
  `OpenaiCompatiblePreferences` 启用了 `#[serde(deny_unknown_fields)]`，一旦写入上述两字段，旧版
  二进制读取 `translation-preferences` 会整条返回 `StorageError::Invalid`；如需回退至旧版，需先从
  `app_metadata['translation-preferences']` 移除 `profile_id` 与 `model_override`（或清空该键以恢复
  默认翻译偏好）。
  `CredentialStore`（Windows DPAPI + `zeroize`／macOS Keychain）扩展 `tencent_ocr` 与校验前缀槽
  `ai_provider:<id>`（保留旧 `openai_compatible` 槽回读），前端仅接收状态枚举；删除共享 AI 配置通过
  `ai_provider_delete_profile` 在单一 `maintenance.admit()` 内执行 SQLite 事务与凭据备份回滚。新增的 `ai_provider_*`
  与 `ocr_*` 命令全部登记于 `build.rs` 并仅授予本地 `main` 窗口。旧版二进制打开含新键的库时可忽略未知的
  `ai-providers`／`ocr-preferences` 键；
  在旧版直接调用 `import_learning_snapshot` 沿用与 `dictionary-recent-lookups` 相同的空库或移除本机键前提。
  自动化验证与待验清单见 [#271 证据](evidence/issue-271/README.md)。

## 免凭据翻译服务（#255–#259）

桌面 `translation_google` 与 `translation_microsoft` 通过既有翻译 IPC 接入，
`translation_keyless` 共用输入校验、顺序分片、检测语言锁定、增量进度与取消边界。
Google 向固定 `translate.googleapis.com/translate_a/single` POST 表单，拒绝重定向；
微软直接向固定 `edge.microsoft.com/translate/translatetext` POST JSON 字符串数组，
通过查询参数传递 `to`、显式 `from` 与 `isEnterpriseClient=false`；自动检测省略 `from`。
应用 `zh-CN` 映射为 `zh-Hans`；拒绝重定向，无需登录、令牌、Cookie 或凭据槽。
桌面 `reqwest` 启用 `system-proxy`；连接测试 15 s、单请求 30 s、整次分片 90 s。
两项服务的翻译响应保持 256 KiB 上限，逐块读取并拒绝超限；微软按应用策略每片最多
1,000 个 Unicode 字符，以提供顺序进度和取消边界。
两项服务解析纯译文，保持段落；首片完成检测与自动译向法语的决策后才发送 `delta`。
分片失败保留已完成内容；取消、编辑、导航和切换使旧结果失效，不跨服务商回退。

401／403／CAPTCHA 使用 `service_blocked_or_unavailable`，429 使用
`quota_or_rate_limited`，结构变化使用 `invalid_response`，传输／超时使用
`network_or_timeout`。设置中固定主机、尽力而为说明和连接测试相互独立；翻译页
选择立即保存整个偏好并取消在途请求，未配置凭据服务保留选择与设置指引。

仅扩展本机 `TranslationProvider` 的 `google`／`microsoft` 值，不新增顶层偏好字段，
不提升 schema 24 或学习快照版本。默认 `disabled`；学习快照和同步检查点排除翻译偏好，
整包恢复通过 `preserve_translation_preferences` 保留目标偏好，两项服务不占凭据槽。
旧 reader 不识别新枚举时拒绝整份翻译设置响应，学习记录读取仍可用；降级前必须在新版
切回 `disabled`、`deepl` 或 `openai_compatible`，并核对目标应用支持的数据库版本。

原生测试主机的 loopback 注入仅在 `cfg(test)` 编译，限定 `127.0.0.1` HTTP；生产端点
保持固定 HTTPS。Windows OS 代理检查通过测试进程的临时 HKCU 映射读取独立的合成
配置，保留机器原配置和其他进程的路由。源码、构建、实际旧 binary／reader、真实网络
与平台门槛见 [#259 证据](evidence/issue-259/README.md)及 [ADR 0014](adr/0014-keyless-public-web-translation-providers.md)。

## 自选 CEFR 叠层与名词性别

核心字段及首批内置等级、例句统一由 `resources/core-source-304/source.json` 维护。
`scripts/core_source.py` 校验精确 NFC 身份、冻结词性行位、来源及完整输入决定；
`scripts/core_batches.py` 从其中固定的词头范围生成内容与三轮审核清单。
正常桌面构建使用 `core_pilot.py --authority`，只编译已完成的准入义项；
历史 `core-pilot-79` 输入保留为不可编辑的来源与审核证据。
全量内容完成门阻塞全部 R1，随后以全局完成门依次启动 R2 和 R3，见[范围清单](core-scope-304.md)。
`core_pilot.py --content` 把补充内容写入格式 2 资源中的独立 `core_content` 表，
元数据标记 `core_content_format=1`；原 `senses` 载荷、`builtin-core` 身份、固定行号和
义项 ID 保持。构建要求完整来源、许可与 `checked` 审核状态，绑定已准入义项，
已完成内容批次的每个义项须有一至三条例句，法语原句、英语与中文译文均非空；
批次完成检查独立于正式三轮审核。读取器接受固定范围内的 1–8,609 行位，
查询仍受既有 4 MiB 总响应上限约束。
内容扩充期间，核心 SQLite 资源上限临时放宽至 128 MiB，构建契约、报告与
只读加载保持一致。超过原 24 MiB 的资源须配套更新后的读取器，回退应用时同时
恢复旧核心资源；学习数据库无需迁移。资源体积优化另行处理。

查询的可选 `core_content` 只读字段供展示与摘录，等级不进入持久学习记录。
例句须显式摘录、加入草稿并保存，沿用现有例句来源及义项选择字段。
资源更新不回写旧摘要、独立笔记或评分进度。旧应用可读取原行位义项；
`continue / NOM`、`contre / ADV`、`contradictoire / NOM`、`cool / NOM` 分别预分配于行位
8,606–8,609，现已整合第 0030 批内容；原有义项、字段、来源、等级与绑定保持。
包含行位 8,607–8,609 内容的资源需配套扩展后的读取器；行位上限 8,606 的旧读取器
不能读取这些新增义项，Rust 查询返回 `corrupt`，前端拒绝整份响应。回退应用时同时恢复旧资源。

冻结的 FLELex `DET:ART` 使用广义冠词标签，`CoreSense.pos`、Rust 与前端校验共同支持
该值，界面显示“冠词”，具体部分冠词等用法由义项说明表达。字段结构、资源格式、
SQLite schema 和学习快照版本保持。含该值的资源需配套更新后的读取器；旧读取器会
拒绝含该值的查词结果、生词摘要或快照，单条不支持的记录可使整份响应或导入失败。
回退应用时同时恢复旧词典资源；已摘录的冠词摘要及新备份继续保留，读取与恢复这些
记录须使用支持该值的读取器。

内置 `builtin-cefr.json` 从同一补充内容与已准入的词头、词性、来源拼写及义项 ID 生成。
已安装 FLELex 是整次查询的优先来源，其未命中项保持未知；移除后恢复内置小批次。
导入配置保留。补充数据、说明及许可通知随资源和便携包交付，各字段仍显示具体来源。
详见[首批核心内容](core-content-303.md)。

`CoreSense` 和字段来源新增可选 `gender`，仅允许 `NOM` 的 `m`／`f`／`mf`，值与来源成对。
资源格式 2 的 `core-162-v1+gender-2` 保留 4,062 个义项与 25 个注记；2,133 个名词带性别。
LMY 已复核 194 行：Lexique 非空时优先，否则采用 Candidate，两列均空时省略；仅 `gens` 省略。
复核记录按原义项及两列值重放，列值变化时要求新决定；Lexique 与固定词头候选分别保留真实出处。
新收藏保存性别与来源，既有摘要无需迁移或回填。

`RuntimeAdapter` 的 CEFR 模块经四个 Tauri 命令读取、导入、替换、移出本机
`Lexique-data/cefr/FleLex_TT_Beacco.tsv`。共享资源锁保护内存数据与文件安装；先校验 UTF-8、
5 MiB 上限、精确十列表头、频率、等级与键唯一性，再同步暂存并替换，失败保留已安装资源。
启动后首次读取重新校验本机文件。MIT 对齐表仅含词性、已核验拼写等价与义项排除规则。

等级仅通过查询响应进入显示，不进入 `VocabularyRecord`、摘要、导出、备份或同步。
核心生词行按已保存义项取最低匹配级；外部词典记录仅显示无歧义词头级。
识义正面保持词头，性别与等级在背面显示。决策见 [ADR 0012](adr/0012-user-imported-cefr-grading-overlay.md)，
证据见[残差复核表](evidence/noun-gender-residual-review.md)。

## 批量语法 CSV 导入（#215）

语法导入沿用原生文件 session、映射、预览、选择和提交边界，支持 UTF-8 BOM 可选、逗号／
分号及外部列映射。`grammar_mapping` 仅作用于语法；生词默认分派保持。预览按交换身份
分组，只有解析后值与字段存在状态都相同的行才合并；冲突使整个身份组无效，无身份行各自
独立。缺省正文保留，显式空正文清空；空白／缺省问答保留已有卡，完整问答成对更新。

提交要求逐组 create／update／skip 或排除无效组。storage 在一个立即事务内复核修订与身份
占用，保存所选内容、身份、卡、暂停状态和回执；任一步失败回滚全部所选写入。已有卡直接
复用编号，分类、学习进度、评分历史、到期及 active／paused 状态保持。新建卡（含既有笔记
新增的卡）在同一事务暂停，提交后按卡显式开始，错误和重试分别显示。

回执绑定操作、预览文件、所选内容及 `source_index`，因此文本相同的无身份行也不能互换
选择后重放。响应不确定时 UI 冻结原选择并重试同一请求。回执结果的 `new_card_ids` 沿用
暂停接口所需的本地记录编号；不表示 review card 的主键。单条 storage 包装入口继续可用。
没有新增导入框架、依赖、schema 或快照版本。验证见 [#215 记录](grammar-batch-import-verification.md)。

## 单条语法 CSV 导入（#214）

现有 `note_import_preview`／`note_import_commit`／取消命令和原生文件 session 根据
`options.record_kind` 分派生词或语法；省略时继续使用生词。语法入口接受单条规范 CSV，
保留字段缺省与显式空字符串的区别，复用语法标题、正文及问答校验。预览按交换身份匹配，
相同有效内容可跳过；已知身份有差异时展示双方内容并保留已有记录。

storage 在一个立即事务内写入新记录、交换身份、可选完整问答卡及 `review_paused`，
同时保存绑定原始请求与预览身份的 receipt。未带身份的独立提交总是新记录；相同提交重试
返回原结果，身份在预览后被占用或匹配记录修订改变时拒绝提交。新记录不带分类；导入成功后
的显式开始复习复用既有暂停接口，失败保留已提交内容和暂停状态。没有新增 schema 或依赖。

## 语法 CSV 导出与交换身份（#213）

schema 21 在独立的 `grammar_exchange_identities` 表中保存语法记录与唯一交换身份的关系。
迁移为既有记录分配身份，插入触发器在新记录的保存事务内分配身份；编辑标题、正文和问答
沿用原身份及本地记录编号，不改变分类、卡片或学习状态。应用分配的身份为 32 位十六进制文本。

共享 `note_export_snapshot` 命令的 `recordKind` 可选参数区分生词与语法，缺省仍为生词。
语法导出复用共享对话框、原生保存选择器及保留的读取快照，支持全部、当前搜索（含分类筛选）
和单条已保存记录；范围、数量、顺序、身份及内容来自同一个 SQLite 读取事务。CSV 仅包含
`exchange_id,title,body,question,answer`，UTF-8 BOM、逗号与 CRLF，问答缺失时写空字段。

学习快照导出升级为 v5，`grammar_exchange_identities` 必须为每条语法记录提供唯一身份。
恢复前校验完整覆盖、身份格式、重复和记录引用，再在原有完整恢复事务内安装身份。
读取继续支持 v1–v4；旧快照恢复时在插入事务内分配身份，之后重复导出及完整备份保持该身份。
原生备份的 manifest 同步接受 v5。schema 20 及更早应用不能打开新库，旧 reader 不能读取 v5；
回退须使用旧版支持的升级前备份及独立数据目录，保留当前学习库和备份。

2026-11-08：语音路径继续使用现有 Supertonic 3 CPU 主管，停止替代 TTS 模型测试，见 [ADR 0009](adr/0009-continue-with-supertonic-3.md)。沿用女声／男声、正常合成及音频版本／保护关系；共用播放偏好已接入 80–240 WPM，旧 normal／slow 读取为 180／100。新增系统选词、屏幕 OCR 与词频资源的接入边界见下文；正式许可与其他平台门槛见[准入清单](development-readiness.md)。

当前共享 schema 为 25（`QueueCache` 自 2026-11-19 schema 19 引入并延续至今；多网盘提供商字段已由 Schema 25 迁移接入，见 [ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md)）。`QueueCache` 从短读快照批量读取 progress／设置／额度／位置，随后按持久修订日志只加载普通进度、音频及位置变更涉及的行；初次读取、上下文／集合改变及超过 1,024 条保留日志时重建元数据。必要日切／位置变更进入短立即事务，修订在该事务内取得，提交后更新缓存，避免自身位置写回造成下一次重建。SQLite `data_version` 变化触发有限重读，持续竞争返回真实错误；持久队列修订与连接的 `data_version` 分工明确。

桌面 `WindowValidator` 持有一个元数据缓存、两个固定文件校验 worker、最多八个在途 probe；从前 50 个候选中返回最多四张可展示卡，压缩字节缓存／响应上限 32 MiB，等待起点 75 ms。文件 worker 不持数据库连接；等待后重新计算已提交资格及选定版本，不再追加 probe 批次。IPC cursor 携带上次修订及最多四张卡的指纹，响应分别返回变更项、移除 ID、顺序和总准入摘要；未改变的条目与字节省略，修订缺口明确返回全窗口。前端保留当前 presentation，并可在评分成功后先提升已加载下一卡，再补窗口。窗口外 readiness 仍仅代表候选。Windows x64 本期实现、性能及生命周期证据见[实施记录](evidence/issue-24/continuation-2026-11-04.md)与[验收清单](evidence/issue-24/acceptance-matrix-2026-11-05.md)。

schema 12–15 增量接入选定内容、后继执行、幂等更换操作及统一生命周期。内容版本和新发布的物理 locator／hash 与合成规格键分开；不同生词可共享一份已验证版本，归属不依赖卡片。平台先持久登记 intent，再发布独立不可变实例并安全回读，条件完成来源及选择；旧执行不覆盖新意图。当前、上一版／孤儿期限、迁移及发布保护统一由 `audio_version_protection` 仲裁。迁移 15 按 SQLite 父表重建流程，在 BEGIN 前关闭外键，事务内重建并检查外键，提交／回滚后恢复 enforcement；不降级或重建用户库。

schema 16 保存队列修订日志，schema 17 保存自动修复去重身份及窗口／本日／批量需求类别。近期及本日实际额度准入的缺词音频按原已知规格修复；未知 legacy 例外有三语提示，终态不随刷新重启。规划不写位置／额度／进度，不主动创建未来全库需求；主管每轮处理最多 16 个计划，后台每四个窗口任务服务其他需求，另有 30 秒老化及独立 P0 槽。首次旧音频登记仍按最近修改词每批 16 项后台执行。

```text
React / TypeScript
    └─ RuntimeAdapter（注入）
        ├─ 浏览器：明确报告预览，不冒充本地存储
        └─ 桌面：Tauri invoke → Rust → SQLite

Rust core → 同一 FSRS 调度入口 → 原生 / wasm32-unknown-unknown
Rust storage → 注入 SQLite connection → 事务迁移
```

## 当前模块

| 位置 | 职责 | 禁止混入 |
| --- | --- | --- |
| `apps/desktop/src` | 页面壳、主题、本地化、交互状态 | 原生文件操作、真实凭据 |
| `src/platform/runtime.ts` | Tauri IPC 与 Zod 响应校验；显式浏览器预览 | 假成功、吞掉 IPC 错误 |
| `apps/desktop/src-tauri` | 平台路径、应用启动、命令装配 | UI 状态与未授权的远程内容 |
| `crates/storage` | SQLite 迁移、生词及语法记录、学习分类、卡片身份、评分进度与历史、幂等操作及搜索排序 | 字典资源更新覆盖用户库 |
| `crates/dictionary` | 固定资源校验、只读快照查询、TEI 纯文本及有界 MDX 读取 | 用户库、网络、原始 HTML 执行 |
| `crates/core` | 可移植 Rust / WASM、固定 FSRS 与日历学习日调度 | 文件系统、Tauri、SQLite、令牌 |
| `crates/sync` | 不可变 JSON／JSONL 协议、清单、检查点和操作校验 | SQLite、OAuth、平台凭据 |

首个迁移创建 `app_metadata`；第二个迁移增量创建生词记录与已提交保存操作。NFC 标准词头唯一约束与立即事务防止并发副本；操作编号绑定原请求，在响应丢失后返回当前记录且不重放写入；修订号检查和更新在同一事务中完成。收藏时摘要与来源为只读 JSON，独立笔记另列保存。只保存已提交操作，不持久化草稿。第三个迁移创建 `review_cards`，以生词记录和卡片类型的唯一约束及立即事务实现幂等双卡创建；不复制生词内容、不重建已有卡片。第四个迁移创建 `review_progress` 和 `review_ratings`：评分在立即事务中检查修订号及资格，保存评分前状态、请求、调度结果、学习日和额度类型，并更新卡片进度；相同操作重试返回已保存结果，不重复计数。后续 M2 迁移已接入完整队列、一级撤销、暂停／自动加入、共享例句和排序；schema 11 接入持久批量／CPU 语音任务，schema 12–17 接入上述内容版本、生命周期、队列修订和修复需求。schema 18 保存逐例句出处，schema 19 接入语法与共享分类。schema 22–24 接入同步身份、事务 outbox、检查点、冲突／历史和原生上传状态；Google Drive v1 已接入，真实服务与各平台验收按构建身份分别记录。用户库与资源库独立；遇到更高 schema 立即报错，禁止降级重建；迁移失败回滚且不提高版本。

## 语法笔记与共享分类

两类记录沿用同一 `vocabulary` 身份空间，以 `record_kind` 区分；生词词头的唯一约束只适用于生词，语法标题可重名和修改。schema 19 在同一迁移事务中保留既有记录、卡片身份与引用，扩展卡片类型并创建 `grammar_cards`、`learning_categories`、`record_categories`、`retained_review_usage` 和 `deleted_grammar_operations`。问答内容与笔记分别保存，评分、排程、暂停和队列仍复用现有 M2 逻辑；语法卡不进入生词音频和批量加卡路径。

`RuntimeAdapter` 的语法／分类命令继续通过本地主窗口权限、Rust 严格请求校验和 Zod 响应校验。笔记内容与分类归属在同一立即事务内保存；操作身份与修订保护重试和编辑冲突。前端复用明确保存与离开保护，保留失败输入；问答草稿独立，保存笔记不会覆盖已修改的卡片或外部更新。批量归类逐条提交并报告真实结果，只修改指定归属。

删除语法记录移除内容、归属、卡片及评分历史，保留已消耗的学习日额度和失效保存操作编号，拒绝旧保存请求；若删除全局最新评分，持久阻断旧撤销直到新评分。失效操作编号及记录、卡片与分类的身份水位进入快照；整份恢复合并当前库身份水位及失效操作编号，防止旧请求误改新对象或重新创建已删除记录。备份中的有效保存操作继续绑定已恢复记录并正常重放。完整行为及边界见[确认设计](grammar-notes-classification-design.md)与[验证记录](verification.md#语法笔记与共享分类)。

#15 通过受限 `review_add` / `review_cards` 与 `speech_generate` / `speech_cached` 命令接入同一 `RuntimeAdapter`。ID 必须为正且处于 JavaScript 安全整数范围，响应由 Zod 校验；这些命令合成读取用户库的词头和语音偏好，不接受前端传入路径或模型。Windows 适配器用固定的本地 Python 运行库执行内嵌 worker，校验七个模型资源哈希，生成目标 48 kbit/s 的 Ogg Opus。合成失败保留已提交两卡和旧音频，响应丢失后的再次加入仍保持身份。听音卡使用内存音频副本，播放请求取消与对话框生命周期绑定；成功重播清除失败状态，翻面不再次播放。#16 通过 `review_progress`、`review_availability` 和 `review_rate` 命令接入评分及其持久化；听音卡本次未成功播放时不能评分。

词典和生词详情的测试播放按钮使用 `speech_preview`：限制非空、最多 200 个 Unicode 字符且无控制字符，读取已保存的声线及语速，通过应用拥有的 CPU 主管先读有效缓存、再投递有界交互需求。可选 `language` 只接受 `fr`／`en`，省略时为 `fr`；语言随需求、resident 协议及模型配置传递，进入既有语义规格和缓存身份。翻译原文与译文使用各自语言，中文只显示不支持提示。英文播放暂沿用法语声线 WPM 基准，尚未独立校准。临时查询内容按生成完成时间保留七天，不创建生词或复习卡、不改变进度；保存单词后现有选定内容优先。前端显示合成语音标识及真实失败信息。该入口不代表完整词典或正式发行已验收。

M1 请求由 Rust 严格反序列化，前端请求 / 响应由 Zod 校验。标准词头最多 200 个 Unicode 标量且无控制字符，独立笔记最多 20,000 个标量；保留笔记原样，组合重音不作自动合并。普通查词收藏的来源和摘要在平台层重新查询已校验词典生成，IPC 不接受前端提供的来源或摘要。逻辑引用保留源查询拼写，避免 NFC 身份归一改变现有精确查询。搜索独立采用 NFD 去组合音标及小写后的字面子串；排序同值时使用稳定身份打破平局。

原生数据命令在阻塞任务中重新打开已初始化用户库（不在库丢失时静默新建），读取错误保持可见。窗口关闭、macOS 菜单 Quit／Cmd+Q 与 `RunEvent::ExitRequested` 统一通知 React 的保存保护。关闭请求先使取词／OCR 请求失效、取消框选并显示／聚焦主窗口；明确保存成功、放弃或没有未保存修改后才调用受限 `finish_close`。最终关闭期间以运行内存授权退出，清理剩余截图窗口并停止后台任务；关闭失败撤销授权。macOS 系统入口的实际执行按[平台清单](macos-m1-blockers.md)暂缓。main 窗口获得应用命令、事件监听、完成关闭及自绘标题栏所需窗口权限，不开放文件系统、shell 或网络插件。

自绘标题栏在本地 main 的 `core:window` 范围启用 `allow-minimize`、`allow-toggle-maximize`、`allow-is-maximized`、`allow-close`、`allow-start-dragging` 与 `allow-internal-toggle-maximize`，用于最小化、最大化／还原、状态同步、关闭和拖动／双击。`allow-close` 发起的关闭仍经过上述保存保护。`allow-is-decorated` 与 `allow-is-minimized` 供[原生 UI 检查](../apps/desktop/e2e/native-ui-rebuild-check.mjs)读取装饰和最小化状态；权限不授予远程内容或词典 HTML。

状态命令只读且无外部输入；查词命令只接受 1–512 UTF-8 字节的无控制字符查询，保留原始拼写，不接受路径。通过应用命令清单自动生成权限，仅授权本地 main 窗口。未开放文件系统、shell、HTTP 插件或远程窗口。IPC 响应用 Zod 校验；SQLite 初始化错误保持原始错误链，不转换成成功。只有框架边界创建平台资源，存储逻辑接收 connection。

原生构建用 Python 标准库从已准入源包生成 SQLite，并附带来源、原始源包和许可；构建前验证已有生成物，损坏则失败。运行时由平台层解析 `dictionary/dictionary.sqlite3`，每次查询校验构建时固定的哈希，再反序列化同一批字节为只读 SQLite 快照，避免资源被并发替换时读取未验证内容。`entries.key` 采用二进制完全匹配与参数化查询，同键记录按源序排列；TEI 仅解析为 React 文本，不执行标记。缺失、损坏、查询失败与无结果分别返回。用户库路径、schema 及迁移完全独立。

## 新增需求的接入边界

共用 WPM、词频、系统选词与屏幕 OCR 在 schema 17 中接入 Windows x64；schema 19 增加语法笔记与共享分类，schema 20–21 接入外部笔记与语法交换身份，schema 22–24 接入云端同步与本机同步诊断。其他平台执行按[新增交付计划](lookup-notes-speech-plan.md)另验。

### 生词笔记内容交换（#183）

[ADR 0011](adr/0011-imported-vocabulary-can-exist-without-a-dictionary-link.md) 允许外部笔记暂缺词典逻辑引用和微型兜底摘要。[词汇存储](../crates/storage/src/vocabulary.rs)以可空引用、空摘要及真实文件名／格式的导入来源表示这种状态；列表、详情、编辑、复习和完整学习快照使用同一记录模型，不创建虚构词典信息。

[共享导入](../crates/storage/src/note_interchange.rs)按文件词头识别生词，只更新提供的独立笔记和有序法语／中文例句。缺失字段保留，显式空值清空；提供任一例句侧替换整组例句。未变例句按旧出现顺序保留出处与义项，额外例句的可空义项字段容纳移入的主例句关联。已保存的非空未关联例句仍可编辑，普通空记录新增例句沿用义项选择要求。所选记录在一个立即事务内复验身份／修订并提交，保留未交换的分类、词典信息、卡片、进度、暂停和音频，不自动加入复习或投递语音任务。

[导出](../crates/storage/src/note_export.rs)从一个已保存读取快照获取范围、排序、数量及全部交换文本，未保存草稿不进入文件。导入预览、文件读取与写入由受限原生命令拥有，前端不提供文件路径或可信词典快照。笔记内容交换与完整学习数据备份分别使用各自的内容契约。

### 多词典与动词原形（issue #9 D1／D3）

`dictionary_settings`、`dictionary_import`、`dictionary_relink`、`dictionary_remove` 与扩展的 `dictionary_lookup` 继续只授予本地 main 窗口。查询接受既有有界词形及可选的稳定词典 ID，不接受路径；导入／补齐接受非空且至多 128 MiB 的原始字节和 `x-lexique-dictionary-name` 中的 base64 UTF-8 文件名。补齐另外接受原逻辑 ID，以及需要确认时的已验证内容身份。最多 18 个词典，仅内置核心 `builtin-core`，可附 17 份自定义 MDX。平台将用户 MDX 复制到学习库旁的 `dictionaries/mdx-N.mdx`，先持久预留物理编号，以 `create_new` 保留已有文件；移出列表只取消自定义词典的注册。

逻辑身份、标题、顺序、已核实或未知的内容身份及下一编号保存于 `app_metadata['dictionary-settings']`；本机物理文件、保留编号与关联单独保存于 `dictionary-files`，不新增 schema 迁移。旧清单读取时保留顺序并核实已关联文件的内容。文件缺失保留原清单并显示补齐入口，同内容直接接回，不同／未知内容需明确确认；关联更新使用新托管副本，旧文件与学习记录保留。恢复清单只按已核实内容匹配保留文件，普通新增避开已注册、冻结收藏／例句出处、历史操作及本机保留的身份／文件编号。

初次按用户顺序选中首个读取成功的词典，空结果仍保持该词典；失败来源独立显示，其他正文点击标签后才读取。原生最多保留两个 `mdictlib 0.2.8 + lzo` 解析器，以物理路径、文件长度／修改时间变化使缓存失效，打开时核对内容身份；文件、块、单条、记录数及解析器内存沿用 #3 上限。单响应最多 200 条／4 MiB 正文，超限明确失败。前端只保留当前查询的已访问正文，换查询或离开页面释放；请求身份阻止迟到结果覆盖当前查询。

新目录仅注册 `builtin-core`。旧目录读取时移除 `builtin` 与 `builtin-fra-eng`，保留自定义 MDX 的相对顺序、身份与用户文件，缺少核心项时补入。历史备份可继续携带旧来源身份；学习摘要、笔记、评分及已保存出处保持原样。核心从 `dictionary/core-pilot-79/core.sqlite3` 读取，使用固定校验和与只读快照；用户库和变位资源保持独立。变位资源不再派生或携带 FreeDict 英语释义，相关字段明确返回不可用。

`dictionary_resource_open` 只授予本地 main，接受至多 64 字节且存在于内置链接目录的资源 ID；前端不传 URL 或路径。原生与界面使用同一 JSON 目录，Windows 通过已安装的 Windows API 调用 Shell，macOS 使用参数数组调用 `open`；浏览器预览直接打开同一来源链接。打开错误可见，不自动下载或导入。Windows Shell 的 COM 初始化和返回值按[官方说明](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutew)处理；实际检查范围见[证据](evidence/d2-mdx/README.md)。

MDX 原拼写、重复物理记录及从一开始的 ordinal 保留，未经独立提取的许可、音标、词性和释义字段保持未知。正文用 inert template 去除活动内容、跳转、媒体和事件属性，保留允许的格式与内联 CSS，再显示于无脚本、无同源权限的 sandbox iframe；正文 CSP 禁止外部资源。MDD 媒体、重定向及词条内导航仍按 C1 单独接入。固定解析器法律原文随包保留于 `mdx-notices/`。

收藏通过独立的 `dictionary_id` IPC 参数在平台重查对应来源，共享 `SaveRequest` 保持原样；来源引用保存可选词典 ID。旧记录和未指定来源的旧调用明确使用 `builtin`，已提交操作的重放先于资源读取。标准词头、创建时摘要、独立笔记、卡片、FSRS 和选定音频沿用现有身份与保存规则；来源升级只在原文旁提示版本变化。

D3 复用完整变位反查及当前目标词典查询。普通／代词式匹配提供显式原形按钮，多匹配由用户选择；内置目标要求明确 `v` 词性，MDX 未提取词性时提示核对正文。缺失或无法确认的目标保持原查询；直／弯撇号查询后使用目标词条原拼写。选择原形在同一词典进行正常查询，并经过现有未保存笔记保护。覆盖、命令、预算与数据保持见 [D1／D3 证据](evidence/issue-9/README.md)。

### 查词近似匹配与本机最近查询记录（#248）

交互式 `dictionary_lookup` 默认 `allow_approximate = true`（支持按需在候选切换时传入 `false`）；生词收藏校验（`vocabulary_save`）、生词原文回读（`RecordOriginal`）、外部笔记补全（`note_enrichment`）、变位到词典严格链接（`ConjugationDictionary`）及 D3 原形目标校验（`lemmaTargets`）均使用严格精确路径（`allow_approximate = false`）。MDX 在精确未命中时于既有两解析器缓存内按需构建只扫键折叠索引，受 64 MiB 折叠索引上限、200 条候选与 4 MiB 响应上限约束，不解码无关词条正文。

本机最近查词记录以 JSON 字符串数组保存于 `app_metadata['dictionary-recent-lookups']`，最多保留 10 个去重后的 NFC **标准词头**（每个 1–200 个 Unicode 标量且无控制字符）。`record_dictionary_lookup` 在单个立即事务内完成合法性校验、NFC 归一、去重置顶与 10 条截断；受限 `dictionary_recent_lookups` 命令仅授予本地 `main` 窗口。读取或写入遇到任一非法或损坏项时整项返回可见错误，不静默丢弃单条记录或退回空列表，且不阻塞生词本、复习或词典查询流程。

该记录不纳入学习快照导出／恢复与云端同步协议；原生整份备份恢复（`preserve_dictionary_recent_lookups`）与同步检查点替换保留目标库的本机历史。`LEARNING_ROWS` 排除 `dictionary-recent-lookups`，使仅含本机历史的已初始化目标库仍允许执行 `import_learning_snapshot`。

**旧版兼容与回退**：本功能不修改 SQLite schema 版本或只读词典／变位资源格式与固定摘要。旧版应用可直接打开包含 `dictionary-recent-lookups` 的用户库并正常使用生词列表、复习卡片、语法笔记、分类、语音、偏好、云端同步及快照导出，忽略该元数据键；但旧版 `import_learning_snapshot` 检查 `SELECT 1 FROM app_metadata LIMIT 1` 时未排除 `dictionary-recent-lookups`，若直接向已记录该键的数据库调用旧版 `import_learning_snapshot` 会因目标库非空而被拒绝（旧版原生正式备份恢复在新建空库中暂存导入，仍可成功，但不会保留该本机历史）。应用二进制直接回退无需数据库降级或备份迁移即可保留学习数据与资源兼容性；若需在旧版直接调用 `import_learning_snapshot`，应使用新建空库或先移除 `app_metadata['dictionary-recent-lookups']`。

### 取词、OCR、词频与 WPM

- 选词与截屏位于桌面平台适配，复用 `RuntimeAdapter` 的输入校验和查询／导航生命周期。先取得来源应用选择，再切换焦点；快捷键冲突、权限拒绝及不可选来源明确返回状态。图片解码与屏幕坐标验证在平台入口完成，前端不获得任意文件系统或其他应用的持续读取权限。
- Windows 取词沿焦点控件的 UI Automation 父节点查找 TextPattern，并在读取前确认节点属于捕获时的来源窗口；密码字段拒读。文字捕获先分配请求编号，完成读取后再发送结果，避免 Pending 导航及原文清空破坏应用内选区；截图与 OCR 保留原有 Pending 生命周期。
- Windows 来源祖先链没有 TextPattern 时，使用同一读取 worker 模拟 Ctrl+C，处理快捷键修饰键并等待新的剪贴板序列号；复制前后校验来源窗口及请求有效性。已知空选区、密码及来源校验失败不进入复制。复制阶段限时 500ms，须在 1,800ms 内完成，外层两秒等待与未结束 worker 的占用保持。复制文字留在系统剪贴板，可能被系统历史／同步记录；不在应用库、日志或应用同步中保存。具体行为及无选区来源的整行复制限制见[取词规格](selection-input.md)。
- 本地与多引擎 OCR 统一经 Rust `OcrManager` 调度（见文首[多引擎 OCR 流水线与共享 LLM 提供商](#多引擎-ocr-流水线与共享-llm-提供商261271)）：默认 Windows 离线路径在常驻懒加载 WebView Worker 中运行 Tesseract.js 7.0.0（六份内嵌 WASM 核心 + 随包 `fra`／`eng` `tessdata_fast`），消费 Rust 预处理图像并通过同源读取与 Blob URL 载入嵌套 worker（CSP 仅为本地 worker 允许 `blob:`）；macOS 默认路由至纯 Rust `objc2-vision` Apple Vision；可选路径涵盖本地 ONNX（`ort` 动态加载）、腾讯云 OCR 与共享 `LlmProvider` 驱动的 AI 视觉识别。原生 PNG／JPEG 解码与截图区域边界先验证，再返回可编辑文字；原文保留前 5,000 个 Unicode 字符，明确查词继续使用现有 1–512 UTF-8 字节入口。取消、新请求及离开页面使旧结果失效；截图和原文不写入用户库、日志或 outbox。固定资源与输入上限见[翻译输入规格](translation-inputs.md)、[#59 证据](evidence/issue-59/README.md)及 [#271 证据](evidence/issue-271/README.md)。
- 词频沿用资源与学习数据分离：受限 `frequency_lookup` 接受最多 100 个无控制字符、1–512 UTF-8 字节词头；平台解析固定 `frequency/frequency.sqlite3`，每批只校验并打开一个只读内存快照。按 `(NFC(lemme),cgram)` 去重合计，保留缺失／冲突及可靠原形要求；前端严格校验请求身份、数值与来源并只读取当前页／详情。资源及派生颜色不进入用户库或 outbox，不覆写摘要、笔记、卡片、FSRS 或音频，见[词频规格](word-frequency-colors.md)及 [#57](evidence/issue-57/README.md)。
- WPM 偏好继续由现有语音设置边界保存到 `app_metadata`，目标 JSON 为声线与整数 `wpm`，范围 80–240、步长 20、默认 180。已有 normal／slow 分别读取为 180／100，旧声线兼容保留，损坏内容仍失败。播放换算按已知声线基准统一处理，速度不是合成规格或内容版本；未知旧声线使用明确的近似默认基准，详见[语音偏好](speech-preferences.md)。

## 后续模块放置

变位查询复用 `RuntimeAdapter` 和 `lexique-dictionary` 资源 crate，通过仅授予本地 main 窗口的 `conjugation_lookup` 读取固定 `conjugation/conjugation.sqlite3`；请求只接受 1–512 UTF-8 字节的非空、无控制字符原始词形，不接受路径。构建时验证格式 6 的资源并固定摘要；运行时与词典共用校验字节、只读 SQLite 快照和参数化查询，在资源模块内展开共享简单变位模型，再按已准入规则构造复合／代词式、主语、省音和配合表达。原生交互查询先按 NFC、直撇号转弯撇号及 Unicode 空白折叠比较，保留大小写、重音和原始查询；精确阶段返回零张表时，才用共享折叠规则匹配模型后缀、词干及完整生成形式／表达。响应的 `match_kind` 区分 `exact` 与 `approximate`，前端的响应校验、逻辑匹配格数和逐表达高亮使用该类型选择比较规则，近似单元格与顶部提示使用三语文案。词典页的变位关联继续严格比较原形，D3 反查建议复用交互回退。没有物化表达索引，资源结构和固定摘要保持不变。返回全部候选的源格与元数据，前端用 Zod 校验身份和结构。此命令不打开用户库。前端按法语词元排序并独立计算候选数和逻辑匹配格数，保留源拼写、标签及不确定状态。10.50 MiB 数据库使用 16 MiB 原生快照上限；170 个模型、源行锚点及 zlib 元数据保留全部 10,781 个普通／代词式身份。两种资源通过构建入口与 portable 打包一起放到可执行文件旁，保留各自许可、八份 MIT 转换源码及 LGPL-LR 词尾规则。格式 5 原物及用户学习数据均保留；全量等价和存储契约见[变位存储](conjugation-storage.md)，查询验证见 [#44 证据](evidence/issue-44/README.md)及[近似反查规格](approximate-lookup-recent-history-spec.md)。

#45 在完整生成形式和表达上返回 `coloring`：`verbal`、`main` 与可空的 `ending` 范围按原始文字的 Unicode 字符计数，终点不包含在范围内。Python 与 Rust 使用独立的 `scripts/conjugation_endings.json`，不从压缩模型的 cut／suffix 推断词尾；支持的第三组采用共用时态及已准入的简单式词尾规则，词汇例外优先。过去分词根据已有完整阳性形式准入 392 个原形的 `é/i/u/s/t/ï/û` 词尾类别，并保留配合及原始变体。未匹配的第三组词形和未确认组别不推断词尾。Zod 校验范围、表达键及未确认组别排除。资源准备使用 `target/desktop-conjugation-v6-stats/`，对应资源和 reader 一起重建，旧交付包保留。

2026-11-07 CLI 校验在既有单次加载缓存内复用已排序形态槽，每条释义解析一次，保留全部来源、数据库和释义校验。新准备目录为 `target/desktop-conjugation-v6-cli/`，数据库与 #49 已验收包逐字节相同；此前生成目录与交付包保留。完整时序与边界见 [CLI 延迟验证](evidence/issue-49/cli-latency.md)。

当前准备使用 `target/desktop-conjugation-v6-stats/`，保留上述目录和已验收 ZIP。构建事务内通过仅回滚的 savepoint 计量 stem 表释放页，使用 SQLite 标准页大小／空闲页统计，适用于没有可选 `dbstat` 表的 SQLite；资源格式、最终数据字节、数值报告和用户学习边界保持不变。构建、打包、夹具和 CI 使用同一准备目录；执行与审查见 [#38 收尾](evidence/issue-38/README.md)。

受限 `conjugation_preferences` 命令复用 `RuntimeAdapter` 与现有 SQLite `app_metadata` JSON 偏好，键为 `conjugation-preferences`，只接受 `verbal`／`main`／`ending`。界面依次呈现“关”（`main`）、“词尾”（`ending`）、“词根+词尾”（`verbal`）；沿用持久键，词根背景不包含单独着色的词尾。仅配置不存在时使用默认 `ending`；损坏配置、读写和存储失败明确返回错误。前端保存成功才切换模式，读取失败禁用选择并提供重读，浏览器预览显示不保存提示。偏好不提高 schema 17，也不修改词汇、卡片、进度或音频；详见 [#45 证据](evidence/issue-45/README.md)。

#46 的受限 `conjugation_block_order` 命令沿用同一数据库边界，将完整 23 区块代码数组保存到独立的 `app_metadata['conjugation-block-order']`。Rust 反序列化和前端 Zod 均要求每个已约定代码恰好一次；只有偏好不存在时返回默认顺序，非法或损坏设置明确失败。着色的原有 JSON 契约和键保持不变，两项保存互不覆盖，schema 17 不变。前端按已保存顺序排列完整表，不丢弃缺陷动词的不适用区块；七个重点标记绑定时态身份，匹配及着色仍绑定原格与表达。浏览器预览明确不保存，原生重启、重置及故障恢复见 [#46 证据](evidence/issue-46/README.md)。

#47 的词典／变位导航只在 React 中保留当前查询、完整候选、所选原形及词典目标，复用 `RuntimeAdapter` 的两种只读查询和同一 `ConjugationPanel`。词典关联要求明确 `v` 词性及 #44 的完整原形比较；返回优先采用已选词典的原拼写，独立查询时分别核对直／弯撇号写法，并保留每份精确词典响应及词条编号供选择和焦点定位。重新从返回词条打开变位时，以原查询读取完整候选；新查词清除该上下文。无资源、无对应词条、歧义及读取错误分别展示，不剥除代词前缀。页面切换和关联按钮统一经过既有未保存修改保护；导航状态只保留于本次运行，着色和排序继续使用各自持久偏好。没有新增 IPC、资源格式、schema 或学习写入；实际 Windows 数据保留和资源恢复见 [#47 证据](evidence/issue-47/README.md)。

#13 在共享核心提供 `scheduling::schedule` 及严格 JSON 入口 `schedule_json`，接收卡片、评分、Unix 秒时间与 IANA 时区，不读取设备时钟。输出记忆状态、阶段、完整步骤秒数或取整天数、绝对到期时间、经过学习日、模型参数和时区库版本；调用方须保存完整请求和结果作为历史，不以最新设置重建旧请求。固定 FSRS 6.6.2 的标量调度数学使用显式 vendored 兼容补丁，统一调用关闭默认 features 的 libm 0.2.16；公式、官方参数、步骤及取整不变。历史标识 `fsrs-rs/6.6.2+libm-0.2.16` 与未修改上游包区分，拒绝混用。Windows x64 native / 实际 WASM 对照通过，其他平台实际执行另验。此票不迁移用户库、不添加 IPC 或评分 UI。原生 CLI 与 WASM 的有界输入缓冲区调用同一 JSON 入口；缓冲区 ABI 为同步调用，下一次请求使旧指针失效。详见 [#13 验证](evidence/issue-13/README.md)。

| 能力 | 建议实现位置 | 先决条件 |
| --- | --- | --- |
| 词典 / 变位资源 | 独立 Rust crate + 桌面资源适配 | 许可、数据格式、覆盖集与 HTML 隔离 |
| FSRS | 可编译 WASM 的纯 Rust 核心 | 算法实现 / 参数确认与跨端固定样例 |
| TTS / 音频 | 桌面平台适配，按需独立 crate | 模型许可、法语质量、四架构验证 |
| 凭据 / OAuth | 桌面系统凭据库；Web 经 BFF | 权限、回调、访问控制与刷新策略 |
| 同步 | 业务写入事务内 outbox；独立协调逻辑注入网络 / 存储 | 身份、连续 frontier、因果冲突 / 删除、来源认证、检查点与可验证 GC |
| Web 复习 / BFF | 第二阶段新增应用，复用已验证核心 | WASM 真正调度、认证、限流和 CSRF |

桌面同步已通过 `crates/storage`（schema 22–25）与 `crates/sync` 落地：在同一次 SQLite 立即事务中保存稳定操作、replica / seq 与 durable outbox，收到的远端操作与去重回执也原子应用且不再次发出；同步协调器通过平台边界处理 JSONL 封存、最后发布 JSON 清单、批量重试和冲突，不把云 API、路径或令牌放进纯调度核心，SQLite 文件 / WAL 不直接交给云盘客户端热复制。

2026-12-19 确认的下一阶段多网盘与 M6 在线端架构边界（尚未合入运行时代码，详见 [WASM 在线端架构设计](wasm-web-learning-design.md)、[ADR 0016](adr/0016-wasm-web-client-indexeddb-and-stateless-bff.md)、[ADR 0017](adr/0017-multi-cloud-single-target-and-onedrive-appfolder.md) 与[分片实施计划](multi-cloud-and-wasm-web-plan.md)）：先将冲突检测、HLC 设置合并与额度计算从 `crates/storage` 下沉至纯 Rust 模块编译进 `wasm32-unknown-unknown`，并通过桌面 Schema 25 解耦单活动云盘同步目标（为 OneDrive `Files.ReadWrite.AppFolder` 双端适配消除 Google 专属列）；在线端由 IndexedDB 单 `readwrite` 事务（`durability: "strict"`、`transaction.oncomplete` 确认）配合 `navigator.locks` 与 `BroadcastChannel` 承载本地持久化，控制面采用单套标准 Web Fetch / Web Crypto 零数据库无状态 BFF（`/api/auth/:provider/*`，Fail-Closed OIDC 白名单 + AEAD `__Host-` Cookie + 限流与四层 CSRF 防护，兼容 Cloudflare Workers Static Assets 与单容器 Docker），数据面由浏览器持内存短期 `access_token` 经 CORS 直连 Google Drive / OneDrive API。当前 `RuntimeAdapter` 浏览器路径仍为只读预览，待按上述四阶段切片实施。

#48 的逐表达发音在每个独立显示表达上复用 `SpeechButton` 与 `RuntimeAdapter.previewSpeech`，完整文字送入既有 `speech_preview`；主语、代词和每份拼写／性数备选不拆分、不截断或合并为斜杠文本。沿用 NFC 后最多 200 个 Unicode 字符、无控制字符的原生语音输入校验，已保存声线、共用 WPM 播放、CPU 主管、内存音频副本、错误与临时版本保留。同表播放器共享当前取消回调，选择另一表达停止上项并忽略其迟到响应；选择另一词元会重新挂载表内播放器。重新查询或离开页面释放本页音频并通过请求编号忽略迟到响应，已提交的共享合成任务继续按现有生命周期完成和清理。查表不主动生成整表，也不保存笔记、建卡、更换词汇选定音频或改变学习进度；机器语音与 Supertonic 3 标识可见，模型通知随语音资源保留。没有新增 IPC、schema、资源格式或依赖，实际 Windows 合成／播放及保留证据见 [#48 证据](evidence/issue-48/README.md)，当前播放规则见 [#56](evidence/issue-56/README.md)。

## 配置与发行

Google Drive 的原生同步入口 `sync_runtime.rs` 负责本地主窗口准入、IPC 和工作线程生命周期；`sync_runtime/` 下的状态、凭据、连接、命令、Drive 持久化及调度模块各自拥有对应实现。状态和客户端模式以枚举保存，IPC 和 SQLite 的已有字符串值保持一致；Drive、协议和存储错误在转换为显示文字之前分类，附加持久化错误保留原始失败类别。

`connection` 集中打开同步运行库及写入 `app_metadata`；Drive 缓存与上传身份沿用短事务，不跨网络等待持有连接。
工作线程的 `retain_cycle_result` 保存重试计时、状态、周期历史和介质异常；`complete_cycle` 负责刷新视图、
回复请求及唤醒语音任务。`sync_cycle_history` 与受限 `history` IPC 仅用于本机诊断，不进入云端协议或学习备份。

Google Drive 断开先提交 `app_metadata['sync-disconnect-pending']`，再执行 OAuth 撤销与本地令牌清理；写入失败不开始凭据操作。标记存在时，运行时入口与工作线程重新准入均拒绝手动同步、授权、客户端切换和远端数据集操作／修复，周期调度也不执行自动同步。本地学习、诊断和冲突裁决保持可用。`SyncView.cleanup_pending` 以严格布尔字段传到设置页与侧栏，优先呈现“同步已暂停”与显式“重试清理”；重新加载只刷新状态。

清理失败保留账号、目录、缓存和标记；清理成功后在同一 SQLite 事务中清除这些本机连接状态，提交失败可幂等重试。远端撤销单独失败不阻止成功的本地断开，错误仍可见；清理完成后须显式重新登录。标记不进入学习快照或云同步，整包恢复通过 `preserve_cleanup_pending` 保留目标设备标记（恢复后的数据集仍断开），同步检查点替换保留本机元数据。schema 24、快照 v6 和同步状态枚举保持；旧版二进制忽略此键，不能继续执行待清理暂停，回退前应先在新版完成清理。

`DisconnectCleanup` 同时保留可选的撤销失败与本地清理原因，`source()` 指向本地清理错误；凭据存储原因使用 `Zeroizing<String>` 保存，公开 `Display`／`Debug` 保持脱敏。OAuth 配置不可用时的备用清理分支复用该类型的脱敏格式，保留原有配置失败状态。Windows 在正常或缺失的凭据文件中清理不存在的槽不创建或重写文件，支持本地已清理而连接事务尚未提交时的重试；损坏文件仍按既有规则备份并重建。共享 AI 配置整份保存以立即事务覆盖已有 Profile 检查、替换凭据写入与配置保存，防止检查后覆盖并发新增的 Profile；事务保持既有不可读凭据替换入口，不预读旧密钥。

首次连接只有完整引导或发布成功后才能成为已连接状态。普通 pull-only 周期只为已绑定目录的设备记录同步时间和准确的待上传状态；空库完成隔离校验与拉取后才保存同步时间和状态。保留账号但未绑定目录的设备显示首次连接入口，失败的非空库 Merge 保留学习数据和待上传操作。检查点与增量同步共用清单及对象读取、完整性和身份校验；构建期与运行期 OAuth 配置共用有界读取和客户端／秘密校验。

首次连接弹窗在缺少数据集列表时调用既有 `datasets` 动作重新发现云端目录，单目录自动选中，多目录由用户选择。弹窗保留已加载列表和选择，后台状态事件不覆盖它们；发现失败提供重试，关闭弹窗后忽略迟到结果。合并与替换仍以所选目录的完整预览为准。

首次授权发现零个数据集时，空库与已有本地数据的设备均自动创建目录并发布初始检查点；空库检查点只包含协议头与 5 项调度设置，不创建空 oplog 批次。曾经授权但丢失绑定的设备仍须显式恢复。无远端数据集的普通首次连接预览默认选中创建新数据集，修复流程仍要求用户选择。

同一账号重新授权时，原目录和 `dataset_id` 均匹配就恢复已连接状态，保留待上传操作；账号变化或原数据集不可用时解除旧目录绑定及发现缓存，再进入首次连接。仅手动模式不执行启动拉取、定时拉取或自动重试。空库选择多个数据集时须确认，单数据集仍可自动引导。

未知协议版本或加密方式持久化为 `upgrade_required`，停止该数据集的自动同步与手动同步，界面以三语提示升级并保留学习库与 outbox。损坏介质继续使用隔离与修复路径。

`sync_connect.rs` 负责首次连接编排；`sync_connect/reconcile.rs` 协调检查点与本地记录，`replacement.rs` 保留完整备份并替换本地库，`remote.rs` 负责远端下载、暂存与预览。同名分类创建与重命名碰撞共用身份别名，合并归属并重映射本机复习范围。

分类归属操作只修改边集，保留分类内容头。检查点与学习备份共用 `sync_checkpoint::category_identity`：创建态使用可空父操作作为共享基线，实际改名保留操作头，已保存归属头沿操作链读取名称版本。首次连接合并保留检查点的实际分类内容头，创建态不保存占位操作头；同名合并或冲突保留的本地内容头继续有效。该投影不修改本地身份，协议、学习库与备份格式保持一致。

检查点对账保留已存在的生词、语法与分类创建态基线，不覆盖本地内容版本；新增记录的占位操作不写入内容头。
与远端身份、generation 及内容头一致的共享版本不生成新的本地内容操作。检查点或 v6 备份恢复后，
即使祖先没有完整 journal，冲突检测仍保留已知父操作关系，跳过本地后继的祖先版本；真实并发修改继续保留分支。

便携目录复制后，原生启动分配新 replica；主界面通过已有通知区域自动提示，每个新 replica 在本次运行中提示一次。删除冲突仅允许确认已删除分支，编辑分支保持可比较，合并与例句追加入口关闭；裁决失败显示原始错误，分支变化才显示重载提示。

`crates/sync/src/merge.rs` 及其 `apply`、`history` 子模块拥有纯内存操作判定、四类冲突检测／裁决、身份别名、generation 删除屏障、字段 HLC 与已保存评分历史投影，不依赖 SQLite、Tauri、文件系统或网盘传输。桌面 `sync_engine/merge.rs` 与 `sync_apply/input.rs` 在现有 SQLite 事务内加载身份、候选操作、祖先与检查点基线，再由 `sync_engine/conflict.rs`、`sync_engine.rs` 和 `sync_apply.rs` 落盘核心返回的结果；评分裁决沿所选分支激活已有历史，不重新执行 FSRS。检查点和学习备份复用稳定身份别名及 tombstone 读取；存储与原生连接共用数据集元数据读取。原始评分额度保存在同步历史中，本地 `review_ratings` 的额度投影由检查点和增量应用共用，`Quota::None` 对应既有 `review` 值。原生断开连接在本地凭据清理成功后，以一个事务清理账号、目录绑定、Drive 缓存和待清理标记，保留学习数据与 outbox；工作线程的周期结果持久化及不可用回复由独立方法处理。

语音偏好通过受限 `speech_preferences` 命令读取／保存，沿用 `app_metadata` 中单条 JSON；偏好本身不提高 schema 版本。Rust 与前端 Zod 限制声线 `female`／`male` 和整数 `wpm`（80–240、步长 20）。旧 `siwis`／`tom` 保留兼容；旧 `normal`／`slow` 分别读取为 180／100，读取不改写记录，成功保存才写新格式。未知字段、非法响应和损坏配置保持错误；只有配置不存在时使用女声／180 默认值。失败写入保留待保存选择和旧持久设置。

`speech_preview`、`speech_generate`、`speech_cached` 和队列音频返回 `{ bytes, voice }`；前端保留只读数字数组，在创建内存音频时转为字节缓冲。试听可指定待保存声线。选定音频的声线通过内容版本的既有语义规格读取，文件 worker 仍只验证／读取字节，元数据查询位于持有数据库的线程。未知旧声线返回 `null`，损坏规格保持错误。

单词、听音卡和逐表达变位使用共用 `speechPlaybackRate`，按目标 WPM 除以已录制声线的[实测基准](evidence/issue-56/calibration.json)换算；未知声线使用女声基准并显示近似提示。播放器开启音高保持，每次播放读取保存偏好，正在播放的速率不随保存跳变。合成继续固定 CPU、`speed=1.0`、八步与 48 kbit/s Opus；偏好修改不更换选定版本，不改卡片、FSRS 或音频保护关系。缺失或失败音频保留现有重试入口。

上述为当前运行契约。WPM 字段及共用播放换算已经按[语音规格](speech-preferences.md)接入；用户库 schema 和正常合成规格保持不变。

2026-10-26 确认的发行要求：四个平台 / 架构各提供内嵌模型的完整版和不内嵌模型的 Lite 版。Lite 在用户通过“额外资源”明确发起后下载模型，完成并验证后方可离线合成；缺失或下载失败须显示真实状态。下载实现须固定可信来源、版本及校验值，限制文件大小和解压路径，并先暂存验证再安装，不覆盖学习数据；Windows portable 的下载资源仍须位于 `Lexique-data/`。完整版须避免保留无谓的模型副本。以上是待实现要求，并不表示已开放网络权限、完成模型准入或具备 TTS。

Windows 的 `tauri.windows.conf.json` 通过 Tauri `appDirectoriesOverride` 将五类应用目录定位到可执行文件旁的 `Lexique-data/`；WebView 未设置独立 `dataDirectory`，由框架继承被覆盖的 local-data 路径。入口在启动框架线程前将子进程继承的 `TEMP` / `TMP` 定位到同一目录下的 `temp/`，并固定 `WEBVIEW2_USER_DATA_FOLDER` 到 `webview/EBWebView/`，避免继承的外部路径覆盖框架设置。用户库、WebView profile、配置、日志和临时文件因此随目录移动，不依赖启动工作目录。不可写时保留失败，不回退系统目录；原 AppData 内容保持原样。操作系统自身的事件日志、预取和安全软件记录不由应用控制。

产品语音生成使用 `Lexique-data/temp/speech/` 专用目录。应用拥有的独立维护 worker 在启动、成功发布及每六小时维护，GC 每批最多 100 个精确版本，目录对账保留安全 iterator、每步最多 200 项；有剩余工作时继续短批次。删除失败保存版本／mark generation 和错误，当前 sweep 继续经过其他项，下一轮重试；正常关闭停止并 join 该 worker。短事务只计算一次容量，已标记待删除字节也计入计划，达到 200 MiB 软目标便停止额外临时淘汰。文件删除／扫描不在合成 actor 或用户库写事务内进行。

统一保留规则见 [ADR 0008](adr/0008-selected-word-audio-content-versions.md)：当前选定永久、每词上一版十四天、最后归属解除七天、临时完成起七天，容量不能打断保护。访问过期即拒用，不等待物理清理。对账分别报告登记内容的逻辑字节、按安全句柄取得的文件长度／Windows 实际分配、永久／保护／可回收内容及未知文件；未完成扫描、分配测量失败与权限／重解析点失败保持可见，不删除未知文件。大小／时间不是完整性证明，使用窗口仍完整校验 SHA。macOS 路径／实机及完整生命周期按 [验证记录](verification.md) 分别验收。

Windows 缓存以能力目录句柄及 nofollow 打开目录／文件，写入和清理共用目录锁并拒绝重解析点。兼容读取保留正整数 `.ogg`；规格兼容路径与不可变新实例均使用 `s-{physical_locator}-{hash}.ogg`，新发布始终分配独立物理身份，仅管理已登记内容及应用自己的临时文件。先写临时文件并同步，再发布并完整回读校验；失败保留旧文件。播放器读取完成即释放文件句柄，播放依赖内存副本。访问时间不是有效期权威；临时期限由持久生成完成时间确定。错误写入 `Lexique-data/logs/speech-cache.log`，日志目录和文件也拒绝链接。窗口缓存、GC 竞争和持续维护的逐项运行状态见 #24 证据。

`pnpm desktop:portable` 构建 Windows x64 release 后，仅打包可执行文件、已准入词典资源、许可与使用说明，生成独立 ZIP 和 SHA-256 清单，并逐项回读校验压缩包。打包器也可对预先编译的 Windows ARM64 release 检验 PE 架构并生成独立开发样例；实际运行尚未验证。新交付必须使用空路径；不打包运行时 `Lexique-data/`，也不覆盖旧交付。当前仍依赖系统已有 WebView2，不启动安装器或首次联网下载；这不等于缺运行依赖机器、签名或完整资源发行已验收。

打包器新增成组的 `--speech-bundle` / `--speech-encoder` / `--speech-sources` 参数，仅接受 Windows x64。固定输入清单、模型 / 运行库及 Opus DLL / 源包逐项校验后，在名称带 `-speech` 的开发交付中保留资源及分别许可；输入不完整、架构不支持或校验失败时不创建新交付。最终逐文件清单与 ZIP 回读校验包含语音资源，但不因此取得 M5 完整版 / Lite 发行结论。

公开原生构建入口由 `scripts/build-desktop.mjs` 用参数数组调用已安装 Tauri CLI，在最终进程边界追加 Cargo 的 `-- --locked`，避免 pnpm 消耗转发分隔符。portable 使用同一入口，可通过 `--output-dir` 指定新交付父目录；隔离工具测试已接入现有 CI。macOS 专属退出及实际运行统一由 [blocked 清单](macos-m1-blockers.md) 管理。

仓库中的配置仅包含构建、测试和应用标识，不包含部署配置、凭据、用户数据、服务端点或 OAuth 客户端配置。真实设置在运行时注入并与秘密分开保存；#235 的内置默认凭据可通过 `LEXIQUE_GOOGLE_OAUTH_BUILD_CONFIG` 从私有 JSON 在编译时注入原生二进制，运行时外部配置（`LEXIQUE_GOOGLE_OAUTH_CONFIG`）与设置页自定义凭据可覆盖默认值，且后端通过非敏感 `default_client_available` 布尔字段告知界面当前是否具备可用默认凭据。客户端配置不进入版本控制、日志、SQLite 或 `VITE_*` 前端；访问／刷新令牌仅保存在受保护的系统凭据边界。

设置页默认折叠的「高级设置」中的自定义 Client ID／OAuth Secret 经严格 IPC 校验后，以同一 JSON 记录写入既有 `google_drive_client` 加密凭据槽，Windows 使用 DPAPI（并在释放 DPAPI 明文缓冲前清零），macOS 使用既有系统凭据存储。前端仅在编辑和提交期间持有输入，支持在未登录或需重登时由主登录按钮或高级表单一步完成保存并登录（部分填写或格式错误直接阻断并内联提示，不静默回退默认凭据）；保存成功、折叠高级设置、切换设置子页（含 `forceMount` 隐藏页签）、断开连接或卸载时立即清空草稿并恢复 Secret 密码掩码；状态响应不回传客户端值，SQLite、浏览器存储和学习备份不保存这份配置。相同配置不撤销已有授权；任一值更换或恢复默认凭据时清除旧 OAuth 令牌并要求重新连接（已连接状态切换前须在界面确认），保留学习与待上传操作。已保存的自定义凭据在后续登录与重登时持续优先使用，直到显式恢复默认凭据。

账号或目录仍绑定时，`reauthorization_needed` 也属于需确认的会话；主登录按钮提交新凭据、高级保存及恢复默认均先确认，取消保留绑定。沿用已保存凭据重新授权直接登录；绑定会话处于 `unavailable` 时也提供此恢复入口，原始读取错误保持可见。Windows DPAPI 解密所得缓冲区移交 UTF-8 解码，不复制明文；无效 UTF-8 的错误字节在释放前清零。

读取仍接受旧凭据槽中的单独 Client ID，但继续登录前须在设置中补全密钥或使用匹配的默认配置。旧版客户端不能读取新的双字段记录；若需回退，先在新版设置中恢复默认凭据，再在旧版重新配置和登录。此变更不修改学习库 schema 或云端数据协议。

双字段 JSON 读取时同时验证 ID 与密钥，空密钥不作为旧记录兼容。配置保存先写客户端槽，
成功后清除令牌；清除失败恢复旧客户端，恢复失败保留完整诊断并使内存授权实例失效。
系统凭据槽与 SQLite 不构成跨存储事务，连接重置失败仍报告原始错误。
保存成功进入未连接态并清除旧错误与发现结果；配置动作先中断正在等待的授权。
token 端点的 `invalid_client`／`unauthorized_client` 属于配置错误，`invalid_grant`
和已授权 Drive 请求的 401 属于重新授权；生产 OAuth 端点强制 `https://`，loopback 回调响应
附加 `Cache-Control: no-store`、`Referrer-Policy: no-referrer` 与 `X-Content-Type-Options: nosniff`。
原生客户端密钥、IPC 动作中的密钥、序列化配置与令牌 JSON、`Tokens`、`TokenResponse`、PKCE `verifier`/`state`、授权 `code` 以及表单请求体均由 `zeroize` 在释放时清零；网络框架与系统凭据 API 内部副本不属于该保证。具体回归与执行边界见 [审查修复记录](evidence/issue-239/oauth-review-fixes-2026-12-10.md)。

安装器、签名、公证、更新和完整默认离线资源尚未就绪，`bundle.active` 因此关闭。开发图标是随骨架提供的原创临时 L 字形，不代表最终品牌。`pnpm desktop:build` 仅编译程序，不声称生成完整可分发安装包。CI 对四个系统 / 架构做编译检查，不能替代实际安装、首装断网和 TTS 验收。

依据：[Tauri Vite 配置](https://v2.tauri.app/start/frontend/vite/)、[命令调用](https://v2.tauri.app/develop/calling-rust/)、[权限能力](https://v2.tauri.app/security/capabilities/)。

2026-11-06，#41 将变位资源升级为格式 3，单独准备到 `target/desktop-conjugation-v3/`，保留旧生成物。构建器物化已准入的普通复合、分词和副动词表达，附带显式主语表达与用法；原始 Lefff 行不变。原生查询先以完整词形或去除已识别主语后的完整表达查索引，再验证原输入属于该格的表达列表，不回退到单独成分。仍使用固定摘要与只读快照，资源上限按实测扩为 128 MiB；Zod 校验新增区块和表达字段。固定 Lefff 句法的最新正面普通用法提供准入、助动词及形态可用性；较旧正面用法仅补充新版未列的普通用法。Grammalecte 补充词形，RosaeNLG 数据约束 h/y 省音，有引用的罕见／历史纠正显式标注。原始源、独立许可及四份 MIT 转换器随资源保存；过期转换器或损坏输入使准备失败并保留原物。全部已准入普通动词的 23 区块报告已无缺失／未确认项，学习库和原生接口边界不变；来源政策、明确不可用项及 CLI 成本限制见 [#41 证据](evidence/issue-41/README.md)。

2026-11-06，#42 在格式 4 的 `verbs.meanings` 中保存独立英文义项，固定 FreeDict fra-eng 0.4.1 源归档、官方摘要、GPL-2.0-or-later 及署名随资源保存。只准入明确动词词性和翻译引用，精确原形／显式代词前缀映射保留源词头及词条／义项序号，不覆盖 Lefff 元数据。原生既有查找返回同一字段，Zod 校验状态和义项；缺释义不影响变位表。构建改用 `target/desktop-conjugation-v4/` 并保留旧版生成物，用户库与 IPC 命令权限不变。详见 [#42 证据](evidence/issue-42/README.md)。

2026-11-06，#43 使用格式 5 的 `target/desktop-conjugation-v5/` 保存普通／代词式独立身份；可选 `verb.pronominal` 元数据记录原形、适用人称、en／相互用法、配合类型及固定来源。复用现有词形／完整表达索引、原生 IPC 与 Zod 边界，不改变用户库或隐式保存行为。全部 2,955 个代词式身份报告适用的 23 区块及明确不可用项；上下文配合保留参考式和源性数备选，主语配合包含单复数 vous 与集合 on。六份 MIT 转换器与原始许可随资源保存。数据库约 239 MiB，原生只读快照上限扩为 256 MiB；反查索引采用显式 36 MiB 证据预算，原有 1,700 ms CLI 延迟预算单独报告。完整成本与执行边界见 [#43 证据](evidence/issue-43/README.md)。


## 逐例句出处（#66）

用户库 schema 18 为主例句增加可空 `example_source`，更多例句 JSON 各项使用可缺失的 `source`，均复用 `Reference`。迁移不从整份生词引用追认旧例句；旧保存操作和旧 JSON 保持可重试。来源字段参与保存请求、修订检查及操作身份。

摘录入口固定当前词典上下文，手动粘贴后明确转入编辑草稿；空主例句优先，否则追加，原文／译文／完整出处一致才定位已有项。词典标签切换保留摘录草稿，其他离开继续经过既有保护。主／更多例句共用现有保存和卡背，试听继续使用共同例句语音入口。

原生 `vocabulary_save` 先回放已提交操作，再校验新增出处：以明确的词典身份及来源词头读取，构造受信 `Reference` 并逐字段核对固定上下文。版本或资源变化使新增出处保存失败并保留草稿；已保存的出处可以在资源移除后继续编辑和回读。原文重开沿用词典缺失／版本提示，用户库、卡片、进度、评分和选定语音身份不随出处新增而重建。

## 便携学习快照与原生备份（#71）

[规格 #68](https://github.com/zardonc/lexique/issues/68) 的学习快照由 storage 的 `LearningSnapshot`、一致读导出及严格读取／领域校验共同拥有，与 SQLite 物理 schema 分开版本化。当前导出写入逻辑 v6，覆盖语法交换身份、外部笔记的可空词典引用、真实导入来源、额外例句义项、语法、分类、归属、问答内容、保留额度、撤销状态及身份水位，保留 #79 核心的四字段义项、字段出处及例句—摘要关联。读取仍接受既有 v1–v5，未知高版本在恢复前拒绝；本次逻辑版本变化不改变同步所用的 SQLite schema 24。导出保留原始队列、未建立的进度、评分／批量提交顺序和全部幂等历史，复用现有卡片、排程结果、保存请求与 #70 词典清单。词汇创建／更新时间沿用既有毫秒单位；领域时间仍用原秒单位。历史模型参数保持 core 的原始 f32 值，不重算排程。

v6 的 `sync_learning` 保存已提交的本地／稳定身份映射、已选和未选评分／撤销历史、待裁决及已裁决的内容备选与裁决标记、身份别名、删除屏障和保留额度。严格 reader 校验完整映射、引用、内容和重复身份，原生 manifest 与预览计数同步支持 v6；恢复保留已选排程和冲突锁，生成新副本并保持云端断开。OAuth 配置、凭据、账号、provider binding、outbox、上传批次及远端 frontier 不进入备份。

旧快照 reader 拒绝 v6，不能只降级二进制后沿用新库或删掉 `sync_learning` 冒充旧版备份。应用回退使用升级前、旧版支持的备份及旧版独立数据目录，保留当前新库及其 v6 备份；资源回退继续按各资源 reader 的格式要求执行，不删除学习数据。

云端整库替换先在旧库完成待确认评分／撤销／批量请求对账，并在隔离数据库核验完整检查点及全部增量；远端不完整、损坏或读取失败时保留旧学习与请求。核验成功后保留完整备份，再从旧库持久身份水位之后分配新本地编号并安装，安装后不再进行远端 I/O。保留删除操作屏障；进程中断后遗留请求也不能命中新映射。原请求保留到替换成功，随后复用整份恢复的 pending 清理并刷新学习视图。

完整快照的 `preferences.review_scope` 保存最后已应用的复习范围，分类身份与归属同份恢复；待应用选择仅在界面内存中。导出核对同一读取快照中的分类引用，读取及导入在替换前校验范围形状、唯一安全身份和分类引用，合法的 `needs_selection` 保持原样。既有 v1–v4 备份缺少此字段时恢复为 All reviews，不沿用目标设备偏好。该扩展不改变 SQLite schema 或资源格式；分类复习前的 v4 reader 会因未知字段拒绝整份新备份，回退到该应用须使用不含此字段、且与其资源 reader 匹配的升级前备份和独立数据目录，保留当前学习库及备份。

原生 `MaintenanceCoordinator` 在接受写入前发放覆盖完整阻塞任务与回调的租约。采集先关闭新写入并排空已接受操作，再可逆暂停合成主管和独立 GC／对账 worker，完成一致读及受保护音频复制；释放暂停与租约后才打包。队列读取中的位置写回、缓存验证／发布、批量分块、自动修复、旧音频登记和词典清单规范化均在此边界内。当前 schema 的只读命令仍可使用。

备份仅包含当前选择、原绝对期限内的上一版及按既有播放顺序验证的初始／旧已归属音频。同一哈希只保存一份字节，逻辑版本和全部已确认需求仍分别保存；原缺失／损坏有明确状态。验证完成但尚未条件发布的已封存实例是合法中断状态，其 pending 指针／意图保留，字节仍标为 unpublished。设备路径、物理 locator、快捷键、日志、凭据、MDX 正文和模型不进入契约。

原生主窗口独占三个备份命令与进度事件，保存选择器和流式文件 I/O 留在 Rust；WebView 只接收操作状态及最终结果。Stored ZIP／ZIP64 在目标文件系统暂存，同步后回读固定 JSON、精确条目集合、CRC、音频身份／长度和全部关系，再独占发布新文件。失败／取消由 RAII 清理本次暂存并解除暂停；已完成发布后的取消不能撤销成功。平台边界和验证限制见 [#71 证据](evidence/issue-71/README.md)。新增 ZIP／原生选择器依赖的原始许可随桌面与 portable 交付放在 `backup-notices/`，WebView 未获授文件系统或选择器插件权限。

## 隔离备份预览（#72）

`backup_preview_start`、`backup_preview_status`、`backup_preview_cancel` 和 `lexique-backup-preview-progress` 继续只开放给本地主窗口。原生选择器读取所选文件，以同一打开句柄取得大小并完成既有 ZIP／ZIP64、严格 JSON、版本、数量、关系及全部音频检查后，在应用自有隔离目录初始化当前 schema 的新 SQLite 和托管音频。前端只接收操作身份、完整状态和已核实的名称／大小／时间／版本／数量／待补齐词典及重启要求；选择和预览保留当前学习库与编辑草稿。

storage 的 `import_learning_snapshot` 在一个立即事务中参数化写入全部已校验的学习快照集合，仅接受已初始化的空目标。导入保留评分／批量提交顺序、已保存结果、未建立的进度、原始队列、冻结出处、语音预算与全部原绝对保护期限；词汇时间仍为毫秒，领域时间仍为秒。版本的物理 locator 由逻辑 locator 建立，来源 hash／时间／pending 执行由版本指针投影；GC 修订／错误和访问状态重新建立。已包含版本要求已知长度，可保留 `NULL` 生成时间和未验证状态；原缺失版本可保留 `NULL` 长度／生成时间。公共长度与资产时间读接口投影为零，`AudioVersion.generated_at` 仍为可空值。选择触发器所需的验证状态在私有事务内满足并在提交前恢复原值；完整性、外键和现有领域读接口通过后才提交。

暂存只为每个 `included` 引用发布音频。共享哈希的缺失、损坏和排除引用仍分别无文件，`unpublished` 的封存意图保留原状态。发布后的托管字节独立回读并校验 Ogg／hash／长度，暂存阶段保留捕获时的可空元数据及验证／封存状态，正常运行校验可以随后补充长度。

预览和导出共用 `BackupOperations`。取消立即使暂存身份失效，终态供界面继续核对；独立在途租约覆盖选择器、文件、SQLite 和清理，完成前继续阻止新操作及关闭。重新选择、开始导出或关闭会释放就绪预览，迟到工作不能恢复旧身份。就绪状态持有不可变的已核实暂存对象，`consume_preview` 按操作身份原子取得该对象和独立的 `CloseGuard`，只可取得一次，后续正式恢复直接使用已准备内容。#73 在持久 prepared journal 发布后通过 `keep()` 取得根目录清理责任；关闭保留权继续覆盖恢复交接。验证证据和后续实际平台边界见 [#72 证据](evidence/issue-72/README.md)。

## 整份恢复与普通启动（#73）

正式确认按 #72 的就绪身份取得唯一暂存和关闭保留权。原生先暂停写入与语音维护，完成当前状态 B 的可恢复备份，再将 A 的便携偏好和逻辑词典清单应用到暂存；目标设备快捷键保持，MDX 仅按已核实的精确内容接回。正式切换排空已接受的只读回调并终止旧 worker。进入终止关闭后，即使交接失败也保持学习入口关闭；失败释放备份关闭保留权，使恢复状态可以沿用原生关闭／退出协调，成功则提交该保留权并请求受控重启。

数据库同级的 `.lexique-restore.json` 只使用 `prepared`、`swapping`、`committed`。记录保存原组件存在性、各次隔离／安装前的移动意图、回退进度和旧请求清理进度；SQLite 主库及存在的 WAL／SHM／rollback journal 为一组，托管音频为另一组。`prepared` 允许普通启动继续已确认的切换；`swapping` 重复恢复完整 B，原先不存在的组件保持不存在；`committed` 始终保留 A，并继续清理。每次移动前持久记录意图，新状态同步和校验完成后才提交。

回退先将已有保留目录中的 `decision.json` 写为持久回退决定，再替换活动记录；活动记录因共享锁仍停在 `prepared` 时，普通启动也遵循匹配的回退决定。无法读取或完成任一决定时，启动保留错误及副本位置，在 SQLite 初始化、迁移、缓存和 worker 之前停止。回退复制并同步保留的原组件，可重复执行且不消耗原副本。

`startup_status`／`lexique-startup-status` 在学习对象建立前提供恢复状态。已提交 A 先等待 `backup_restore_cleanup_begin`；前端只删除所有 `lexique-pending-rating-*`、确切的 `lexique-pending-undo` 和 `lexique-pending-review-batch`，验证不存在后调用 `backup_restore_cleanup_complete`。原生持久确认、完成清理并初始化学习后才返回就绪；失败和重启继续保持入口关闭。订阅和缓存重新建立，已确认语音需求按既有取消、预算和原期限规则恢复。

恢复前 `.lexique-backup`、原数据库及原音频位于 `retained-restores/<native identity>/`，独立于托管音频 GC 和暂存清理。前端展示原生记录的类型、路径和大小，打开目录只接受返回的副本 ID；七项新增命令仅授予本地主窗口。行为、实际子进程中断和平台限制见 [#73 证据](evidence/issue-73/README.md)。

## 预发行语音包安装边界

`speech_pack` 复用现有 reqwest、zip、storage SHA-256 与 cap-std 文件能力，不增加依赖或学习库迁移。Tauri 命令返回严格状态，ZIP 由原生文件选择器选取或从固定 HTTPS Release 地址下载；下载与展开均有上限，安装前验证构建时固定的 SHA-256。解压只接受 speech/ 下的普通文件和目录，拒绝路径穿越、重复名称、链接与特殊文件；在用户数据目录 resources/ 中暂存，完整验证后原子发布为 speech/。已有安装原样保留，失败删除本次暂存。安装期间使用维护准入、资源锁和 SpeechTasks 暂停边界；恢复后下一次 worker 启动重新解析资源，无需重启应用。

Full 首先使用 resource_dir/speech；Lite 回退到可写数据目录 resources/speech。Windows 保留 runtime/python.exe、opusenc.dll 和 Win32 Job Object；macOS 使用可搬移的 runtime/bin/python3、libopusenc.dylib，后台缓存维护开放至 macOS，磁盘分配按 POSIX blocks 计量。macOS .app 保持只读。源锁、模型逐文件哈希与真实 CPU 合成烟测由构建脚本执行；该流程尚需 macOS runner 与实机验收。
