# dsh-desktop v0.2.3 需求规格

> 版本：`0.2.3` | 基线：`0.2.2` | 参考实现：`dsh-java 0.2.3` | 文档目录：`docs/0.2.3/`
>
> **版本定位**：0.2.3 是桌面端的对齐版本。在 0.2.2 数字人协作能力之上，对齐 dsh-java 0.2.3 的连接器设置、EMIS 企业身份登录与登录态跨重启；同时完成工程更名（`dsh-java-desktop` → `dsh-desktop`）与 Harness 品牌 / LOGO 图标更新。
>
> **范围声明**：本版不批量替换界面品牌文案（`DSH Java Desktop` → `DSH Harness Desktop`），仅记录品牌方向并以 LOGO/图标先行；文案替换待后续版本确认。
>
> **依赖声明**：连接器、EMIS 登录均由内嵌 `dsh-java` 运行时提供；桌面端不直接持有任何 OIDC token 或连接器 token。

---

# 1. 组件定位

## 1.1 核心职责

1. **连接器设置**：在 `设置 → 扩展 → 连接器` 展示服务端评估目录与账号状态，支持连接 / 重新授权 / 断开 / 刷新令牌。
2. **EMIS 企业登录**：通过 OIDC 授权码 + PKCE + JWKS 验签完成企业身份登录，token 只保存在宿主 HttpSession。
3. **登录态保持**：登录成功后由后端签发 HMAC session，桌面端通过 Tauri 安全凭据跨重启恢复并定时清理。
4. **版本对齐**：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、README badge、`UI_BUILD_ID`、`UpdateStatusBadge` 统一至 0.2.3。
5. **工程更名**：仓库与工程标识由 `dsh-java-desktop` 调整为 `dsh-desktop`。
6. **Harness 品牌与图标**：以 `resources/harness.png` 为唯一图标源，更新 desktop / mobile 全套图标资源。

## 1.2 核心输入

1. **后端连接**：内嵌 Java JAR（默认）、可选 `dsh-runtime` sidecar（`DSH_AGENT_RUNTIME=rust` / `DSH_RUST_BIN`），或外部 `dsh-java`（`DSH_AGENT_URL` / 默认探测 8090）。
2. **连接器接口**：`GET/POST /api/harness/connectors/**`，统一响应 `{code:"00000",data}`。
3. **EMIS 配置**：`DSH_EMIS_OIDC_ENABLED`、`BASE_URL`、`CLIENT_ID`、`CLIENT_SECRET`、`REDIRECT_URI`、`ISSUER`、`POST_LOGOUT_REDIRECT_URI`。
4. **登录开关**：设置 → 系统 → EMIS 登录 → “开启登录入口”。
5. **图标源**：`resources/harness.png`（1024×1024）。

## 1.3 核心输出

1. **连接器状态**：提供方评估、账号状态、诊断（`code/message/retryable`）、授权跳转 URL。
2. **登录身份**：当前人员展示信息（头像/昵称/角色），不含 token。
3. **持久化凭据引用**：`DSH_EMIS_SESSION`（Tauri 安全凭据，0600）。
4. **版本标识**：`0.2.3` 全链路一致；`UI_BUILD_ID = 20261128-0.2.3`。
5. **图标资源**：desktop 全套 56 文件、mobile 同步 57 文件、Harmony 4 张、`public/dsh-icon.png`。

## 1.4 职责边界

本版**不负责**：

1. **连接器提供方实现**：WeCom/DingTalk/Notion/Linear 等由内嵌后端插件注册；未注册时显示“提供方未注册”。
2. **OIDC IdP**：由 linlan-emis 提供，桌面端不实现 IdP。
3. **token 透传**：桌面端不接触 OIDC access/id token，也不接触连接器 token。
4. **品牌文案批量替换**：本版不动 `DSH Java Desktop` / `DSH Java Mobile` 等文案。
5. **Harmony 图标高清化**：本版沿用原 128×128 尺寸。
6. **deep-link**：EMIS 回跳使用浏览器 bridge 页 + 桌面端轮询，不引入 Tauri deep-link。

---

# 2. 领域术语

**连接器（Connector）**
:: 由后端插件注册的外部系统账号能力；桌面端只展示评估与状态，不持有令牌。

**评估目录（Assessment）**
:: 服务端对连接器能力的评估结果，描述是否可接入、提供方与功能预览。

**账号状态（Account Status）**
:: `CONNECTED` / `DISCONNECTED` / `AUTHORIZATION_REQUIRED` / `EXPIRED` / `ERROR` 等状态。

**EMIS**
:: linlan-emis 企业身份服务；桌面端通过 OIDC 授权码 + PKCE 获取身份。

**ticket**
:: 登录中转票据，32 字节随机 Base64URL，5 分钟有效、一次性消费。

**session**
:: 后端签发的自包含会话凭据 `base64url(身份JSON|过期毫秒).HMAC-SHA256`，默认 7 天，仅含展示身份。

**UI 构建标识（UI_BUILD_ID）**
:: 前端构建版本串 `20261128-0.2.3`，用于排查前端与版本不一致。

**图标源（icon source）**
:: `resources/harness.png`；`src-tauri/icons` 为唯一派生根，其他端从其拷贝/缩放。

---

# 3. 角色与边界

## 3.1 核心角色

1. **终端用户**：登录企业账号、连接外部系统、查看状态。
2. **部署者**：配置内嵌/外部后端与 OIDC 环境变量。
3. **连接器插件作者**：在 dsh-java 侧注册提供方与品牌信息。
4. **发布维护者**：打包桌面端与移动端，校验图标与版本。

## 3.2 外部系统

1. **dsh-java 运行时**：连接器与 EMIS 接口的生产者。
2. **linlan-emis**：OIDC IdP。
3. **连接器提供方**：WeCom/DingTalk/Notion/Linear 等。
4. **系统浏览器**：OAuth / OIDC 授权页宿主。

## 3.3 交互上下文

```text
桌面端设置页 ──HTTP──► dsh-java /api/harness/connectors/**
      │                     │
      │                     └─► 连接器插件（提供方）
      │
      ├─连接/重新授权──► 系统浏览器（OAuth）
      │
账号入口 ──ticket──► 系统浏览器 ──► linlan-emis（OIDC）
      │                              │
      └──轮询 /api/emis/ticket ◄─────┘
                 │
                 └─► Tauri 安全凭据（session）
```

---

# 4. DFX 约束

## 4.1 性能

1. 连接器页面首次加载并发请求评估与账号状态，避免串行等待。
2. 登录轮询按固定间隔进行，成功后立即停止。
3. 图标资源按目标尺寸一次生成，不在运行时缩放。

## 4.2 可靠性

1. **单次消费**：ticket 取回即删，重复使用失败。
2. **session 校验**：过期/篡改/密钥轮换返回 40100，桌面端清除凭据。
3. **网络抖动**：不可达时不清除 session，避免误删。
4. **连接器失败**：诊断原文展示，不伪报已连接。
5. **OAuth 中断**：可重新发起连接，不残留半连接状态。

## 4.3 安全性

1. **token 不落前端**：连接器与 OIDC token 均不进入 DTO、localStorage 或日志。
2. **协议校验**：只允许 http/https 的授权 URL 交给系统浏览器。
3. **凭据存储**：Tauri 安全凭据文件 0600，仅保存后端签发 session。
4. **不降级匿名**：OIDC 未启用返回 50300，界面提示失败。
5. **密钥轮换**：HMAC 密钥派生自 client secret，变更即失效全部 session（符合语义）。

## 4.4 可维护性

1. **单一图标源**：desktop `src-tauri/icons` 为源，mobile/Harmony/H5 派生。
2. **缓存版本**：替换 LOGO 后同步刷新 `?v=`，避免 WebView 旧图。
3. **版本单点**：版本以 `tauri.conf.json` 为引用目标，其他声明与之对齐。
4. **文档归档**：0.2.3 需求/设计/任务/说明与两份实现指南同目录。

## 4.5 兼容性

1. 连接器接口沿用 dsh-java 0.2.3 契约。
2. EMIS 环境变量与 Web 控制台共用 `DSH_EMIS_OIDC_*`。
3. 图标尺寸保持既有文件名与像素规格，不改变打包配置。
4. iOS 图标不透明、Android adaptive 背景 `#F0F0F0`。

---

# 5. 核心能力

## 5.1 连接器设置

### 5.1.1 Business Rules

1. **入口**：`设置 → 扩展 → 连接器`。
2. **数据来源**：`GET /api/harness/connectors/assessments` 与 `/accounts`。
3. **动作**：`connect` / `disconnect` / `refresh` 对应 `POST /accounts/{id}/...`。
4. **授权跳转**：`connect` 返回 `AUTHORIZATION_REQUIRED` 且带 `authorizationUrl` 时，协议校验后调用 `native_invoke("open_external")`。
5. **按钮可见性**：断开仅在非 `DISCONNECTED` 时显示；刷新仅在 `connected=true` 时显示。
6. **诊断展示**：`diagnostic {code,message,retryable}` 原文展示。
7. **统一响应**：仅接受 `response.ok && code === "00000"`。

### 5.1.2 Acceptance Criteria

1. [打开连接器页] → [展示评估目录与账号状态]
2. [未注册提供方] → [显示“提供方未注册”，按钮禁用]
3. [点击重新授权] → [系统浏览器打开授权页，应用不内嵌导航]
4. [断开已连接账号] → [状态更新为未连接]
5. [刷新令牌] → [状态/诊断更新，不暴露 token]

## 5.2 EMIS 企业身份登录

### 5.2.1 Business Rules

1. **入口**：底部账号入口或设置面板“使用企业账号登录”，受“开启登录入口”开关控制。
2. **ticket 流程**：生成一次性 ticket → 系统浏览器打开 `/api/emis/login` → IdP 授权 → 后端回调 → bridge 页 → 桌面端轮询 `/api/emis/ticket`。
3. **身份展示**：成功后显示头像/昵称/角色；localStorage 仅存展示身份。
4. **退出**：调用 `/api/emis/logout` 并清除本地身份与凭据。
5. **配置缺失**：`/api/emis/login` 返回 50300，界面提示失败。
6. **协议约束**：登录 URL 必须 http/https。

### 5.2.2 Acceptance Criteria

1. [开启登录入口并保存] → [底部账号入口出现]
2. [完成浏览器授权] → [桌面端自动同步身份]
3. [退出登录] → [后端 session 失效，本地身份清除]
4. [OIDC 未配置] → [提示失败，不降级匿名]

## 5.3 登录态跨重启保持

### 5.3.1 Business Rules

1. **签发**：callback 成功返回 HMAC session（7 天），仅含展示身份。
2. **保存**：`save_credential` 写入应用数据目录 0600 文件，引用键 `DSH_EMIS_SESSION`。
3. **恢复**：服务就绪后 `restoreEmisSession()` 读取并调 `/api/emis/session` 验签。
4. **清理**：每 10 分钟 `cleanupExpiredEmisSession()`；40100 立即清除；网络不可达不清除。
5. **同文件存储**：与数字人凭据共用 `digital-human-credentials.json`。

### 5.3.2 Acceptance Criteria

1. [登录后重启桌面端] → [自动恢复身份，无需重新授权]
2. [session 被篡改] → [40100，凭据与本地身份清除]
3. [client secret 轮换] → [旧 session 全部失效]
4. [断网启动] → [保留凭据，不误删]

## 5.4 版本对齐

### 5.4.1 Business Rules

1. `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 为 `0.2.3`。
2. `UI_BUILD_ID = "20261128-0.2.3"`；`UpdateStatusBadge` 默认 `0.2.3`。
3. `README.md` 与 `README.en.md` badge 均为 `0.2.3`。
4. 内嵌运行时 JAR 与 dsh-java 0.2.3 对齐（构建脚本沿用）。

### 5.4.2 Acceptance Criteria

1. [检查版本声明] → [四处一致，无 0.2.2 残留]
2. [构建后底部版本] → [显示 0.2.3]

## 5.5 工程更名

### 5.5.1 Business Rules

1. 工程名由 `dsh-java-desktop` 调整为 `dsh-desktop`。
2. 新文档与提交信息统一使用 `dsh-desktop`；历史文档保留旧名。
3. 包名、Bundle ID、数据目录不因更名改变。

### 5.5.2 Acceptance Criteria

1. [仓库/目录名] → [`dsh-desktop`]
2. [应用标识] → [Bundle ID 仍 `net.linlan.desktop`]

## 5.6 Harness 品牌与 LOGO

### 5.6.1 Business Rules

1. **品牌方向**：Linlan Harness（简称 LL Harness）；字体沿用 `--font`（SF Pro / PingFang），字重字距不变。
2. **图标源**：`resources/harness.png`（1024×1024，浅灰底 + 蓝色 LL/HARNESS）。
3. **desktop 派生**：32/64/128/256/512/1024、Square×9、StoreLogo、iOS 18、Android 15、`icon.ico`、`icon.icns`、`icon-white`、`tray-icon`、`logo.svg`。
4. **mobile 派生**：`src-tauri/icons` 全量同步；Harmony `app_icon`/`startIcon`（128）与 H5 `dsh-icon.png`（256）。
5. **缓存刷新**：前端 `dsh-icon.png?v=20261128`。
6. **文案暂缓**：界面品牌文案替换不在本版执行。

### 5.6.2 Acceptance Criteria

1. [desktop 打包] → [macOS/Windows/Linux 图标均为新 LOGO]
2. [mobile 打包] → [Android/iOS/Harmony 图标均为新 LOGO]
3. [WebView 加载] → [侧栏 LOGO 为新图，无旧图缓存]
4. [iOS 资源] → [无 alpha 通道]
5. [Android adaptive] → [背景 `#F0F0F0`，前景透明]

## 5.7 文档归档

### 5.7.1 Business Rules

1. 0.2.3 目录包含 spec / design / tasks / release notes。
2. 连接器与 EMIS 实现指南归档于同目录。
3. 图标预览归档于同目录。
4. CHANGELOG 记录 0.2.3 全部可见变更。

### 5.7.2 Acceptance Criteria

1. [docs/0.2.3] → [四件套 + 两份指南 + 预览齐全]
2. [CHANGELOG] → [0.2.3 段落包含连接器/EMIS/登录态/版本/更名/图标]

## 5.8 验证与回归

### 5.8.1 Business Rules

1. 版本声明检查：四处版本与 README badge 一致。
2. 图标一致性：desktop 与 mobile icons 关键文件 md5 一致。
3. 前端构建/单测：在依赖安装环境下执行 `npm run build` 与 `npm test`。
4. 回归：登录、连接器、会话恢复三条链路手工验证。

### 5.8.2 Acceptance Criteria

1. [版本检查] → [无 0.2.2 残留]
2. [图标校验] → [md5 一致、尺寸正确]
3. [构建/单测] → [通过；若依赖未安装需如实标注]
4. [手工回归] → [三链路可用]

---

# 6. 数据与安全约束

1. **不新增数据库表**：连接器账号状态与令牌缓存在 dsh-java 进程内（0.2.3 已知限制）。
2. **本地存储**：`localStorage` 仅存展示身份；session 存 Tauri 安全凭据。
3. **凭据文件**：`digital-human-credentials.json`，0600。
4. **ticket**：内存、5 分钟、一次性。
5. **session**：默认 7 天，HMAC 签名，密钥随 client secret 轮换。
6. **图标**：源图 1024，派生产物不引入新格式。

---

# 7. 验收标准（版本级）

1. 连接器页可展示、连接、断开、刷新，且不暴露 token。
2. EMIS 登录可完成并展示身份；退出可清理。
3. 重启后登录态可恢复；失效 session 自动清除。
4. 版本四处一致，README 中英 badge 均为 0.2.3。
5. desktop / mobile / Harmony / H5 图标均为新 LOGO。
6. `docs/0.2.3` 四件套与指南齐全；CHANGELOG 完整。
7. 在依赖可用环境下构建与单测通过；否则明确标注未执行。

---

# 8. 边界与后续版本

| 能力 | v0.2.3 | 后续 |
| --- | --- | --- |
| 连接器提供方 | 后端插件注册 | 按 dsh-java 版本跟进 |
| 连接器令牌持久化 | 进程内 | 后续版本（后端） |
| 品牌文案替换 | 未执行 | 0.2.4 / 确认后 |
| Harmony 高清图标 | 128×128 | 512/1024（待确认） |
| deep-link 登录 | 无 | 评估 |
| 多租户 | 无 | 由后端能力决定 |

---

## 附：v0.2.3 能力清单

| 序号 | 能力 | 归属 | 状态 |
| --- | --- | --- | --- |
| 1 | 连接器设置 | §5.1 | 已实现 |
| 2 | EMIS OIDC 登录 | §5.2 | 已实现 |
| 3 | 登录态跨重启 | §5.3 | 已实现 |
| 4 | 版本对齐 0.2.3 | §5.4 | 已实现 |
| 5 | 工程更名 | §5.5 | 已实现 |
| 6 | LOGO / 图标更新 | §5.6 | 已实现 |
| 7 | 文档归档 | §5.7 | 已实现 |
| 8 | 品牌文案替换 | 边界 | 待后续 |
| 9 | Harmony 高清图标 | 边界 | 待确认 |

# 9. 参考源 alpha.4 同步（2026-12-11）

## 9.1 Business Rules

1. fork、工具 environmentMode 展示、session-store 原型名防护三项在桌面侧无对应组件，不新增 UI 或契约字段；Rust sidecar 新增的可选 `environmentMode` 对桌面透明。
2. compaction checkpoint handoff 约束由 Java 后端负责，桌面只在 E2E 探针中验证其保留，不改变 SSE 事件与前端解析。
3. 探针不得改变 fake LLM 的响应行为，只增加可观测量。

## 9.2 Acceptance Criteria

1. [E2E] 低阈值压缩回落发生后，后续上游请求记录中 `handoffConstraints=true`（同时含 unresolved tool calls / resume anchors / context boundaries）。
2. [兼容] 未提供 `DSH_BASE_LOW` 时 S2b 跳过，不产生假失败；既有统计字段不变。
3. [边界] 探针脚本通过 `node --check`，平台边界检查通过，未新增依赖或运行时字段。