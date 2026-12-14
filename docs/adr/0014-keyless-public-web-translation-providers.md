# 翻译模块通过固定公开网页接口接入免凭据的微软与 Google 翻译

2026-12-12。Lexique 桌面端翻译模块在保留既有[凭据翻译服务](../../GLOSSARY.md)（DeepL、OpenAI 兼容服务）的基础上，新增微软翻译（`microsoft`：微软翻译 / `Microsoft Translate` / `Microsoft Traducteur`）与 Google 翻译（`google`：Google 翻译 / `Google Translate` / `Google Traduction`）两项[免凭据翻译服务](../../GLOSSARY.md)，直接调用第三方固定官方 HTTPS 公开网页翻译接口，无需登录、不要求用户申请 API 密钥，也不开放自定义镜像 URL。2026-12-13 集成分支已实现本记录的行为；实际构建、原生、真实网络及平台门槛见 [#259 证据](../evidence/issue-259/README.md)。

微软路径向固定 `https://edge.microsoft.com/translate/translatetext` POST JSON 字符串数组；目标语言放入 `to`，显式源语言放入 `from`，自动检测省略 `from`，并发送 `isEnterpriseClient=false`。不获取令牌、Cookie 或网页会话，拒绝重定向。该 Edge 浏览器服务接口无需登录或密钥，按尽力而为方式使用，不作为有稳定性承诺的 Azure API。Google 路径通过 POST 表单编码调用 `https://translate.googleapis.com/translate_a/single`（`client=gtx`、`dt=t`，拒绝重定向）。桌面端 `reqwest` 启用 `system-proxy` 特性。

新安装继续默认 `active_provider = disabled`，不静默外发文本；单个服务商失败时直接可见报错，不自动回退到其他服务商；严格遵守零 CAPTCHA／反爬绕过原则，并在设置页注明两者为尽力而为（best-effort）的非官方公开网页接口，提供各自独立的「测试连接」入口。翻译页同时新增包含全部五项的快捷服务商切换器：选择即持久化并取消在途请求，选中未配置凭据服务时原地展示状态与「前往设置」入口。

## Considered Options

- **官方付费／免费层 API（Azure AI Translator F0、Google Cloud Translation）**：需用户注册云账号、绑卡或手动管理密钥，不符合免登录免 token 的开箱目标。
- **自建中转代理／BFF**：违背 Lexique 桌面端本地直连、无账号体系与零托管服务的定位，且带来持续运维与带宽成本。
- **微软传统 Edge 匿名令牌接口（`edge.microsoft.com/translate/auth`）**：旧令牌入口返回 404，不适合继续使用。直接 `translatetext` 不依赖该入口；已核对 [bing-translate-api 的接入](https://github.com/plainheart/bing-translate-api/pull/49)及源码并以独立 HTTP 实网样例验证。
- **Bing 网页会话接口**：需要页面参数和 Cookie，原 Windows 实网返回服务阻断。当前改用已独立验证的 Edge 直接请求，原 Bing 验收记录保留原源码身份，不在应用内自动回退。
- **默认开启免凭据服务或失败时自动切换其他服务商**：会破坏离线优先与明确数据去向的隐私边界，容易导致用户未察觉文本被发送到预期之外的第三方服务。

## Consequences

- **统一语言与分片契约**：两项服务沿用 `auto / fr / zh-CN / en`、自动检测与非法语目标同语时回退译向 `fr`、仅输出保留段落换行的纯译文，以及 5,000 字符上限。超长文本在后端按段落／句子边界顺序分片（Microsoft 保留 1,000 字／片，Google 4,000 字／片），首片锁定检测语言与最终目标语言后通过既有 `translation-progress` 的 `delta` 事件逐片推送；中途失败保留已译片段并触发既有「译文不完整，请重试」与重试机制，遵循统一取消与超时控制（单请求 30 s、多片总超时 90 s、测试连接 15 s）。
- **独立错误归类**：新增 `service_blocked_or_unavailable` 错误码（中／英／法三语），用于免凭据服务的 401/403/CAPTCHA 拦截，避免误报需要检查 API 密钥的 `auth_failed`；`429` 仍归入 `quota_or_rate_limited`，结构变化归入 `invalid_response`，网络／超时归入 `network_or_timeout`。
- **存储与降级边界**：`crates/storage` 的 `TranslationPreferences` 仅扩展 `TranslationProvider` 枚举（新增 `microsoft`、`google`），不新增顶层 JSON 字段、不提升 SQLite schema 版本，继续排除出学习快照与云端同步并在整库恢复时由 `preserve_translation_preferences` 保留；两项服务不占用系统凭据槽。若用户从新版降级回旧版二进制，须先将当前翻译服务切回 `disabled`、`deepl` 或 `openai_compatible`，否则旧版会因不识别新枚举值而提示已保存的翻译设置损坏。
- **实施状态**：两项适配器、`reqwest` `system-proxy`、五项快捷切换与独立连接测试已在集成分支接入。确定性 loopback、真实服务和 OS 代理证据分别记录；公开网页接口的实测失败及 macOS／干净机器／正式发行门槛见 [#259 验收](../evidence/issue-259/README.md)。
