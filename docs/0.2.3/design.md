# dsh-desktop v0.2.3 实现方案文档

> 版本：`0.2.3` | 基线：`0.2.2` | 参考：`dsh-java 0.2.3` | 配套指南：`connectors-0.2.3-guide.md`、`emis-oidc-desktop-guide.md`
>
> 本文给出“怎么落地”：分层、链路、文件落位、安全边界与验证方式；实现细节以同目录两份指南为准。

---

# 一、需求与存量功能关系分析

## 1.1 0.2.2 存量与 0.2.3 增量

| 0.2.2 存量 | 0.2.3 用法 | 变更类型 |
| --- | --- | --- |
| 数字人目录 / 协作房间 | 不变 | 保留 |
| 内嵌 dsh-java 运行时 | 升级到 0.2.3 接口（连接器、EMIS） | 同步 |
| 设置页（系统 / 扩展） | 新增连接器页、EMIS 登录面板 | 扩展 |
| 账号入口（旧用户名密码模式） | 改为 OIDC 流程，删除旧弹窗 | 替换 |
| Tauri 凭据命令 | 复用 `save/read/delete_credential` 存 session | 复用 |
| 图标资源 | 以 `resources/harness.png` 全量替换 | 替换 |
| 工程名 `dsh-java-desktop` | 调整为 `dsh-desktop` | 更名 |

## 1.2 存量约束

1. **Tauri 无路由**：OAuth 不能在 WebView 内导航，必须系统浏览器 + 回跳 bridge。
2. **凭据边界**：桌面端不持有 OIDC/连接器 token，只有展示身份与后端 session。
3. **外链端口不确定性**：内嵌 JAR 为随机端口，`REDIRECT_URI` 必须与实际端口一致。
4. **版本多处声明**：package / Cargo / tauri / README / UI 标识需同步。
5. **图标多端派生**：desktop、mobile、Harmony、H5 四套资源必须同源。

---

# 二、总体设计

## 2.1 连接器设置

```text
设置 → 扩展 → 连接器（ConnectorsSettings.tsx）
   ├─ GET /api/harness/connectors/assessments    → 评估目录
   ├─ GET /api/harness/connectors/accounts       → 账号状态
   ├─ POST /accounts/{id}/connect                → AUTHORIZATION_REQUIRED + authorizationUrl
   │       └─ native_invoke("open_external", {url}) → 系统浏览器 OAuth
   ├─ POST /accounts/{id}/disconnect             → 断开
   └─ POST /accounts/{id}/refresh                → 刷新令牌
```

设计要点：

1. **协议转换在 `agent-client.ts`**：组件只拿 DTO，不拼 URL。
2. **统一响应校验**：`request()` 只接受 `ok && code === "0000"`。
3. **按钮状态机**：按 `state`/`connected` 控制可见性，避免无效动作。
4. **诊断透传**：`diagnostic` 原文展示，前端不翻译错误语义。
5. **不落 token**：所有令牌在 dsh-java 进程内。

## 2.2 EMIS OIDC 登录

```text
账号入口
  → 生成 ticket
  → open_external: {base}/api/emis/login?return=/bridge.html&ticket=...
  → dsh-java 302 → linlan-emis /oauth2/authorize（PKCE S256）
  → 用户登录 → 回调 /api/emis/callback
  → 验 state/code/JWKS/issuer → 身份挂 ticket
  → 302 /bridge.html?ticket=...&status=success
  → 桌面端轮询 GET /api/emis/ticket → 一次性取回身份
  → localStorage 存展示身份（无 token）
```

设计要点：

1. **ticket 一次性**：32 字节随机、5 分钟、取回即删。
2. **PKCE + JWKS**：后端完成，桌面端只负责打开浏览器与轮询。
3. **协议校验**：只允许 http/https 交给系统浏览器。
4. **无 deep-link**：复用 bridge 页，减少 Tauri 插件依赖。
5. **失败不降级**：OIDC 未启用返回 50300。

## 2.3 登录态跨重启

```text
登录成功
  → 后端返回 HMAC session（身份|exp）.HMAC-SHA256（7 天）
  → Tauri save_credential("DSH_EMIS_SESSION", session)（0600）
启动
  → restoreEmisSession() → GET /api/emis/session?session=... → 身份
  → 40100：清除凭据 + 本地身份
定时
  → 每 10 分钟 cleanupExpiredEmisSession()
  → 网络不可达：保留凭据
```

设计要点：

1. **后端自包含 session**：不依赖服务端存储，重启即恢复。
2. **密钥派生**：`SESSION_SIGN_PREFIX + CLIENT_SECRET`，轮换即全失效。
3. **同文件凭据**：与数字人凭据共用 `digital-human-credentials.json`。
4. **清理策略**：懒清理 ticket、定时清理 session、启动即校验。

## 2.4 版本对齐

| 位置 | 值 |
| --- | --- |
| `package.json` | `0.2.3` |
| `src-tauri/Cargo.toml` | `0.2.3` |
| `src-tauri/tauri.conf.json` | `0.2.3` |
| `src/App.tsx` `UI_BUILD_ID` | `20261128-0.2.3` |
| `UpdateStatusBadge` 默认值 | `0.2.3` |
| `README.md` / `README.en.md` badge | `0.2.3` |

以 `tauri.conf.json` 为 badge 链接目标；其余声明与其对齐。

## 2.5 工程更名与品牌

| 项 | 0.2.2 | 0.2.3 |
| --- | --- | --- |
| 工程/仓库名 | `dsh-java-desktop` | `dsh-desktop` |
| 品牌方向 | DSH Java Desktop | Linlan Harness（LL Harness） |
| Bundle ID | `net.linlan.desktop` | 不变 |
| 界面文案 | `DSH Java Desktop` | 不变（本版暂缓替换） |

> 更名只影响工程标识与文档；应用标识、数据目录、更新通道不变，避免用户侧迁移。

## 2.6 图标派生管线

```text
resources/harness.png（1024，唯一源）
        │
        ├─ desktop src-tauri/icons（56 文件）
        │    ├─ 32/64/128/256/512/1024
        │    ├─ Square×9 + StoreLogo
        │    ├─ iOS 18（不透明）
        │    ├─ Android 15（adaptive，背景 #F0F0F0）
        │    ├─ icon.ico（7 档）/ icon.icns（iconutil）
        │    └─ icon-white / tray-icon / logo.svg
        │
        ├─ mobile src-tauri/icons（全量拷贝，57 文件）
        ├─ Harmony app_icon / startIcon（128）/ h5 dsh-icon（256）
        └─ desktop public/dsh-icon.png（256）
                └─ 前端引用 ?v=20261128
```

规则：

1. desktop `src-tauri/icons` 为唯一派生源，其他端从它拷贝。
2. iOS 去 alpha；Android foreground 透明、背景 `#F0F0F0`。
3. 替换后必须刷新 `?v=`，否则 WebView 缓存旧图。
4. 文件名、尺寸、打包配置保持不变。

## 2.7 智能体运行时选择（跨仓协同）

```text
External（DSH_AGENT_URL / 探测 8090）
        │ 命中
        ▼
   直接复用外部服务
        │ 未命中
        ▼
DSH_AGENT_RUNTIME=java | rust | auto（默认 auto）
        │
        ├─ rust：拉起 dsh-runtime sidecar（--bind/--api-key/--data-dir + ready 行）
        │        └─ 缺失二进制 → 报错（显式 rust 时）
        ├─ java：拉起内嵌 dsh-java-app.jar（连接器 / EMIS / Bot / 数字人完整能力）
        └─ auto：Java 优先；Java 运行时 / JAR 缺失且存在 dsh-runtime → 回退 Rust
```

设计要点：

1. **Java 默认**：桌面 0.2.3 的连接器、EMIS、Bot、数字人由 dsh-java 实现，默认切换 Rust 会造成功能降级，故 auto 模式保持 Java 优先。
2. **Rust 可选**：`DSH_AGENT_RUNTIME=rust` 或 `DSH_RUST_BIN` 显式启用；sidecar 使用 `--bind/--api-key/--data-dir`，stdout ready 行握手（5s 超时回退 `config/effective` 轮询）。
3. **生命周期**：SIGTERM ≤10s → SIGKILL 兜底；`agent-runtime.json` 记录 pid/port/程序路径，重启前清理遗留进程。
4. **打包**：`resources/agent/dsh-runtime` 与 JAR、JRE 一并内置；`npm run agent:prepare` 负责复制，CI 检出并构建 dsh-rust。
5. **模型边界**：Rust sidecar 的模型支持桌面运行时管理——「设置 → 模型」可新增/编辑/启用/删除渠道并同步上游模型列表，配置原子落盘 `models.json`（`DSH_MODELS_FILE`），激活后下一步即生效；启动环境（`DSH_MODEL` / `DEEPSEEK_API_KEY`）仅决定首个种子渠道。

---

# 三、模块级详细设计

## 3.1 连接器

- `src/components/ConnectorsSettings.tsx`：列表 + 动作按钮 + 诊断。
- `src/lib/agent-client.ts`：`listConnectorAssessments` / `listConnectorAccounts` / `connectConnector` / `disconnectConnector` / `refreshConnector`。
- 授权跳转：`native_invoke("open_external")`，协议白名单 http/https。

## 3.2 EMIS 登录

- `src/lib/emis-oidc.ts`：ticket 登录、轮询、配置/身份存取、退出。
- `src/components/AccountSettings.tsx`：开关 / 登录 / 刷新 / 退出 / 当前身份。
- `src/components/Sidebar.tsx`：账号入口走 OIDC，移除旧弹窗。
- 后端（dsh-java）：`EmisOidcController`、`RouteAuthResolver`、`static/bridge.html`。

## 3.3 登录态

- `src-tauri/src/lib.rs`：`save_credential` / `read_credential` / `delete_credential`（0600）。
- `App.tsx`：启动恢复、10 分钟清理、40100 处理。
- 后端：HMAC session 签发与 `/api/emis/session`。

## 3.4 版本与文档

- 版本声明 6 处统一。
- `docs/0.2.3/`：spec / design / tasks / release + 两份指南 + 图标预览。
- `CHANGELOG.md`：0.2.3 分段记录。

---

# 四、安全与选型约束

1. **系统浏览器 OAuth**：避免 WebView 内导航与 token 暴露。
2. **凭据文件 0600**：仅应用进程可读。
3. **token 不落前端**：DTO、localStorage、日志均不含 token。
4. **不降级匿名**：OIDC 未启用即失败提示。
5. **HMAC 轮换语义**：secret 变更导致 session 全失效，属预期。
6. **图标源规则**：不引入第三方图像工具链，使用 PIL + iconutil（macOS）。

---

# 五、风险与回滚

| 风险 | 影响 | 缓解 |
| --- | --- | --- |
| REDIRECT_URI 端口不一致 | 登录失败 | 固定外部端口或按实际端口配置 |
| client secret 轮换 | 全部 session 失效 | 提示重新登录，符合语义 |
| 连接器提供方未注册 | 页面不可用 | 显示“提供方未注册”，不伪报 |
| 图标缓存 | 旧 LOGO 残留 | 刷新 `?v=`，WebView 强制更新 |
| iOS 图标带 alpha | 上架被拒 | 生成时合成不透明底 |
| 工程更名影响引用 | 构建/链接失败 | 保留 Bundle ID 与 package name，仅改目录/文档 |

**回滚**：0.2.3 不涉及数据库迁移；回退版本声明与图标资源即可。登录态可通过删除 `DSH_EMIS_SESSION` 强制退出。

---

# 六、实施与验证

| 阶段 | 内容 | 出口 |
| --- | --- | --- |
| S1 | 连接器页与接口 | 连接/断开/刷新可用 |
| S2 | EMIS 登录 | 浏览器授权 → 身份展示 |
| S3 | 登录态保持 | 重启免登录、失效清理 |
| S4 | 版本与更名 | 六处版本一致 |
| S5 | 图标派生 | desktop/mobile/Harmony/H5 同源 |
| S6 | 文档归档 | 四件套 + 指南 + CHANGELOG |

**验证口径**：

1. 版本声明检查（package/Cargo/tauri/App/UpdateStatusBadge/README）。
2. 图标 md5 与尺寸检查（desktop ↔ mobile）。
3. 依赖可用时执行 `npm run build`、`npm test`。
4. 手工回归连接器、登录、重启恢复三条链路。

# 七、参考源 alpha.4 增量（跨仓同步判定，2026-12-11）

> 基线：上游 `dsh-v0.2.3-alpha.3`→`dsh-v0.2.3-alpha.4`（`da0d984253`）。dsh-java 已完成适用项实施，dsh-rust 采纳工具环境声明元数据；本仓按桌面壳职责判定配套动作。

## 7.1 适用性判定

| 上游项 | 本仓结论 | 理由 |
| --- | --- | --- |
| Session fork inclusive seq | 不移植 | 桌面不持有会话事件存储或 fork 逻辑，`StreamEvent` 无 seq；仅消费后端接口 |
| 工具 environmentMode | 不展示 | `agent-client.ts` 不传递工具声明目录，只展示已执行工具名；Rust 侧新增可选字段对桌面透明 |
| compaction checkpoint handoff | 配套验证 | 提示词在 Java 侧 `BasicCompactionEngine`；桌面 E2E 探针验证压缩后请求仍保留交接约束 |
| session-store 原型名防护 | 不适用 | 桌面无 session store 与工具声明反序列化入口 |

## 7.2 E2E 探针设计

- `tests/harness/fake-llm-server.mjs` 在上游请求记录中增加 `handoffConstraints` 布尔标记：当 system 消息同时包含 `unresolved tool calls`、`resume anchors`、`context boundaries` 三个约束时为 true；不改变现有响应与统计字段。
- `tests/harness/run-e2e.mjs` 的 S2b 低阈值压缩场景在观察到上下文回落后，断言后续上游请求存在 `handoffConstraints=true`，并输出 `ctx.metric('checkpointHandoffRetained')`；仅当提供 `DSH_BASE_LOW` 时执行。
- 该探针验证的是后端语义，桌面只提供可观测入口，不引入新的 UI 文案或契约字段。

## 7.3 验证

- `node --check` 校验两个探针脚本语法；`node scripts/check_platform_boundary.mjs` 的既有失败项（`src/App.tsx:1007` 直接 `localStorage`）不在本轮范围，本轮不改变边界。
- `npm test` / `npm run build` 仍以 `node_modules` 就绪为前提；本轮不新增依赖。