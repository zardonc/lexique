# 免凭据微软与 Google 翻译服务规格

日期：2026-12-13。状态：已确认设计规格并发布父规格票 [#255](https://github.com/zardonc/lexique/issues/255)，待分片实施。对应分片实施计划见[分片实施计划](keyless-translation-providers-plan.md)，相关术语见[词汇表](../GLOSSARY.md)，核心架构权衡与边界见 [ADR 0014](adr/0014-keyless-public-web-translation-providers.md)。

## 1. 范围与边界

### 1.1 交付范围

- 为桌面端翻译模块新增微软翻译（`microsoft`）与 Google 翻译（`google`）两项**免凭据翻译服务**，直接调用第三方固定官方 HTTPS 公开网页翻译接口，无需用户登录、注册云账号或填写 API 密钥，与既有**凭据翻译服务**（DeepL、OpenAI 兼容服务）并列。
- 在桌面端 HTTP 客户端启用 `system-proxy` 特性，自动遵循 Windows 与 macOS 系统代理设置，同时保留固定官方域名与严格跳转策略，不提供自定义镜像或代理 URL 输入。
- 在翻译页服务栏提供覆盖全部五项状态（未启用、微软翻译、Google 翻译、DeepL、OpenAI 兼容服务）的快捷服务商切换器，在设置页为微软翻译与 Google 翻译各提供只读说明区块与独立「测试连接」入口。
- 对齐既有 5,000 字符上限、三语互译（`auto / fr / zh-CN / en`）、`auto → fr` 自动回退、段落／句子边界顺序分片、逐片 `delta` 推送、取消控制与不误导“检查密钥”的独立错误归类。

### 1.2 不在范围

- 接入官方付费或需密钥的 Azure AI Translator、Google Cloud Translation API，或自建中转代理／BFF。
- 为**免凭据翻译服务**提供自定义 Base URL、反代域名或镜像地址配置。
- 新安装默认启用外部翻译服务，或单个服务商失败时静默自动回退到其他服务商。
- 任何形式的 CAPTCHA 识别、人机验证绕过或反爬对抗。
- 展示网页接口附带的词典释义、音标、近义词或多种备选译文。
- 将翻译偏好或匿名网页会话状态写入学习快照、云端同步或系统凭据槽。
- macOS 实机 GUI 验收与签名／公证正式发行认证。

## 2. 命名、默认态与服务策略

### 2.1 三语命名与枚举身份

| 内部枚举值 | 类别 | 中文名称 | English | Français |
| --- | --- | --- | --- | --- |
| `disabled` | 未启用 | 未启用 | Disabled | Désactivé |
| `microsoft` | **免凭据翻译服务** | 微软翻译 | Microsoft Translate | Microsoft Traducteur |
| `google` | **免凭据翻译服务** | Google 翻译 | Google Translate | Google Traduction |
| `deepl` | **凭据翻译服务** | DeepL | DeepL | DeepL |
| `openai_compatible` | **凭据翻译服务** | OpenAI 兼容服务 | OpenAI-compatible | Service compatible OpenAI |

### 2.2 隐私边界与失败显性原则

- **新安装默认态**：尚无已保存 `translation-preferences` 时，`active_provider` 继续默认为 `disabled`，保持“离线优先、主动启用后才向第三方外发原文”。
- **单服务商失败不自动回退**：无论当前选中哪项服务，请求失败时直接报错，绝不静默改发给另一家第三方服务；用户可手动重试或切换其他服务。
- **best-effort 与零绕过**：在设置页明确提示两项**免凭据翻译服务**使用非官方公开网页接口，可用性依赖第三方公开服务；遇限流或反爬验证（CAPTCHA）时立即显性失败并保留重试／切换路径，绝不尝试解决或绕过人机验证。

## 3. 传输、端点与会话边界

### 3.1 固定官方端点与系统代理

- **系统代理**：桌面端 `reqwest` 客户端启用 `system-proxy` 特性（并同步更新锁文件），自动读取操作系统代理配置与标准代理环境变量，不新增应用内代理输入框。
- **固定端点**：仅内置官方 HTTPS 端点，不向前端或存储开放镜像地址覆写；测试环境沿用本地 `127.0.0.1` 回环注入端点进行确定性测试。
- **统一超时与大小限制**：单次 HTTP 请求超时 30 秒，多片翻译总超时 90 秒，设置页「测试连接」超时 15 秒；单次响应正文施加有界大小上限，防止异常响应耗尽内存。

### 3.2 Google 翻译接入契约

- 向固定端点 `https://translate.googleapis.com/translate_a/single` 发起 `POST`（`application/x-www-form-urlencoded`，包含 `client=gtx`、`dt=t` 等必要参数）。
- 禁用 HTTP 重定向（`Policy::none`），防止跳转至非预期域名。
- 只提取并拼接翻译文本主段落数组，保留原文段落与换行格式，忽略词典、音标、词性等附加字段。

### 3.3 微软翻译（Bing 网页会话链路）接入契约

- **会话获取与白名单重定向**：先向 `https://www.bing.com/translator` 发起 `GET` 请求，提取页面中的匿名防滥用参数（`IG`、`IID`、`params_AbusePreventionHelper`）及会话 Cookie。仅允许在 `https://www.bing.com` 与 `https://cn.bing.com` 之间执行最多 3 跳的 HTTPS 白名单跳转，拒绝任何非白名单域名跳转或 HTTP 降级跳转。
- **同主机翻译请求与进程内存缓存**：后续 `POST /ttranslatev3` 请求必须发往签发当前会话的同一 Bing 主机；匿名会话参数与 Cookie **仅缓存在进程内存中**，不落盘、不写入 SQLite、不进入日志或备份，进程退出即销毁。
- **自动刷新与拦截**：当内存会话临近过期或请求被拒（如令牌失效）时自动重新获取一次会话并重放当前请求；若刷新后仍被拒或响应包含 CAPTCHA／验证页面特征，立即停止并以 `service_blocked_or_unavailable` 显性失败。

## 4. 语言、长文本分片、流式推送与错误归类

### 4.1 语言与纯文本输出契约

- 统一沿用 `auto`、`fr`、`zh-CN`、`en` 四种源语言选项与 `fr`、`zh-CN`、`en` 三种目标语言，输入上限保持 5,000 个 Unicode 字符（禁止除 `\n`、`\r`、`\t` 外的控制字符）。
- 延续“当 `source = auto` 且检测到源语言等于非法语目标语言时，自动转为译向 `fr`”的规则；若检测到三语之外的其他语言，保留有效译文并将返回 `source` 保持为 `auto`。
- 译文始终输出纯文本并保留段落／换行结构，不附加任何 Markdown 围栏、解释或词典卡片字段。

### 4.2 长文本顺序分片与增量进度

- **分片阈值与边界**：当待译文本超出公开网页接口单次字符限制（微软 Bing 约 1,000 字符／片，Google 约 4,000 字符／片）时，后端适配器按段落换行、句末标点、空白及字符上限顺序切分，保留片间分隔换行，对前端维持统一的 5,000 字符上限体验。
- **首片锁定与回退重译**：多片翻译始终先请求首片以确定真实检测源语言与目标语言；若 `source = auto` 且首片触发 `auto → fr` 回退，则在确认最终目标语言为 `fr` 后重译首片（并将确定的源／目标语言锁定到全部后续分片），随后再向前端发出首条 `translation-progress` `delta` 事件，避免界面先闪现错误目标语言译文。
- **增量推送、半截保留与取消**：每完成一片即推送一条 `delta` 事件更新译文；若后续分片中途失败，保留界面已接收的部分译文并进入既有“译文不完整，请重试”状态与重试按钮；用户切换服务商、编辑原文、取消操作或切离页面时立即中止当前多片任务。

### 4.3 错误分类

- 新增错误码 `service_blocked_or_unavailable`，用于**免凭据翻译服务**遇到的 `401`、`403` 或 CAPTCHA／人机验证拦截（中文：「翻译服务暂时不可用或触发访问限制，请稍后重试或切换其他服务。」；英文：`The translation service is temporarily unavailable or rate-blocked; retry later or switch providers.`；法文：`Le service de traduction est temporairement indisponible ou bloqué ; réessayez plus tard ou changez de service.`），避免复用会引导用户“检查 API 密钥”的 `auth_failed`。
- `429` 继续映射为 `quota_or_rate_limited`，上游结构变化或空译文映射为 `invalid_response`，网络连接或超时映射为 `network_or_timeout`。

## 5. 界面与交互规则

### 5.1 翻译页快捷服务商切换器

- 在翻译页顶部服务状态栏提供包含全部五项（未启用、微软翻译、Google 翻译、DeepL、OpenAI 兼容服务）的快捷下拉选择器，展示规范三语名称。
- 用户选择任一项后立即调用设置保存接口持久化 `active_provider`，并立即取消任何在途翻译请求。
- 切至 `microsoft` 或 `google` 后翻译按钮立即可用；切至尚未配置密钥或端点的 DeepL／OpenAI 兼容服务时保留用户选择，在旁原地展示缺失状态与「前往设置」按钮；从设置页配置完密钥返回翻译页后自动反映最新就绪状态。
- 浏览器非桌面预览模式下继续显示桌面端专用提示，不假装可调用本地原生翻译接口。

### 5.2 设置页服务与密钥面板

- 「当前翻译服务」下拉选择器增加 `microsoft` 与 `google` 选项并可保存。
- 为 `microsoft` 与 `google` 各自提供轻量只读说明区块：展示固定官方目标域名、简短的“免配置公开网页接口，可用性依赖第三方公开服务”说明，以及独立的「测试连接」按钮（复用连接测试命令发送 `"Bonjour"` → `zh-CN` 并显示目标主机与耗时 ms，不读取或写入系统凭据库）。
- 界面布局、文案、可访问性及窄宽视口（`360px` / `1366px`）在简体中文、English、Français 三语及 Neo-Ink、E-Ink、Grayscale E-Ink 三套主题下保持一致。

## 6. 存储、备份与降级边界

- `crates/storage` 的 `TranslationPreferences` 仅在 `TranslationProvider` 枚举新增 `microsoft` 与 `google` 两个变体；不新增顶层 JSON 字段，不修改 SQLite schema 版本。
- `microsoft` 与 `google` 不占用、不读取也不清除系统凭据槽（`deepl`、`openai_compatible` 槽位与既有凭据读写逻辑保持隔离）。
- 翻译偏好继续不进入学习快照导出／导入与云端同步协议，并在整份学习备份恢复时通过 `preserve_translation_preferences` 保留目标设备设置。
- **旧版二进制降级边界**：若用户在当前版本将翻译服务保存为 `microsoft` 或 `google` 后直接回退运行旧版应用，旧版因不识别新枚举值会判定 `translation-preferences` 已损坏；回退前须先在设置或翻译页将当前服务切回 `disabled`、`deepl` 或 `openai_compatible`。

## 7. 测试与验收策略

1. **本地回环 HTTP 协议与分片集成测试（Rust）**：沿用 DeepL／OpenAI 适配器的本地 `127.0.0.1` `TcpListener` 测试模式，覆盖 Google 与 Bing 请求编码、Bing `www` ↔ `cn` 白名单重定向与非法跳转／降级拒绝、进程内存会话缓存复用与单次自动刷新、CAPTCHA／401／403／429／畸形载荷／超时映射、5,000 字多片切分、首片 `auto → fr` 锁定重译、`delta` 增量推送、中途失败保留半截输出及取消行为。
2. **存储偏好集成测试（Rust）**：验证 `microsoft`／`google` 序列化与反序列化、无配置默认 `disabled`、非法配置报错、学习快照隔离及 `preserve_translation_preferences` 恢复保留。
3. **界面与端到端回归测试（Playwright）**：复用桌面 IPC 测试夹具验证设置页免凭据区块与独立测试连接、翻译页五项快捷切换与取消、未配置凭据服务原位引导、分片 `delta` 与不完整重试提示、`service_blocked_or_unavailable` 三语文案，以及三语／三主题／`360px` 与 `1366px` 视口回归。
4. **Windows 原生宿主与实网烟测**：通过桌面原生测试脚本在真实 WebView2 宿主下验证回环端到端翻译、重启持久化与恢复隔离，并单独执行及记录实网／系统代理连通性烟测（区分自动化回环证据与受网络环境影响的实网烟测结论）。
