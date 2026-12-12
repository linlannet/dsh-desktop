# 更新日志（Changelog）

本项目遵循 [语义化版本](https://semver.org/lang/zh-CN/) 约定。格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

## [0.2.3] - 2026-11-28,2026-12-12

### 新增
- 连接器设置（对齐 dsh-java 0.2.3 `ConnectorController`）：设置 → 扩展 → 连接器，展示服务端评估目录与账号状态，支持连接/重新授权、断开、刷新令牌；OAuth 授权用系统浏览器打开，令牌仅存服务端
- EMIS 企业身份登录：设置 → 系统 → EMIS登录（OIDC 授权码 + PKCE + JWKS 验签），token 只在宿主 HttpSession，桌面端仅存展示身份
- 登录态跨重启保持：后端签发 HMAC session，桌面端用 Tauri 安全凭据（0600）保存，启动时恢复，并定时清理过期项
- 智能体运行时新增 `ManagedRust`：Tauri 壳可按需拉起 `dsh-runtime` sidecar（`--bind/--api-key/--data-dir`、stdout ready 行握手、SIGTERM 优雅退出），设置页显示 “Rust Sidecar”；`npm run agent:prepare` 同步打包 `resources/agent/dsh-runtime`

### 修复
- 智能体 sidecar 退出兜底：macOS 正常退出（Cmd+Q / `NSRunningApplication.terminate`）可能只触发 `RunEvent::Exit` 而不触发 `ExitRequested`，此前会残留托管进程与 `agent-runtime.json`；现在 `Exit` 时也调用幂等的 `shutdown_runtime`，GUI 冒烟确认 sidecar 收到 SIGTERM、优雅退出且无孤儿进程
- 连接器 / EMIS登录 / 移动设备 三个设置页样式：改用工程真实存在的样式类（`set-row` / `status-chip` / `settings-mode-tab` / `account-msg` 等），新增专用 CSS 类（`.conn-*` / `.emis-*` / `.mob-*`），修复此前借用的 Web 端类名在桌面端无定义导致的排版错乱
- 连接器品牌头像改为与 Web 端一致的 8 个线性 SVG 图标（飞书/企业微信/钉钉/Notion/Linear/腾讯文档/腾讯会议 + 通用回退）
- 连接器页 `servicePort` 改为 `serviceTarget: number | ConnectionProfile`，与 `agent-client.ts` 的 `connection_base_url` 解析规则一致（支持远端 profile）；OAuth 授权地址兼容相对 URL（以服务端 base URL 解析）
- 「开启登录入口」由无样式的"已开启/已关闭"按钮改为真正的勾选框，勾选即时保存并通过 `dsh-auth-changed` 让底部账号入口立即显示/隐藏（无需再点保存）；移除冗余的「保存配置」按钮
- 修复左下角账号入口被挤压/箭头错位：`.footer-gear` 的 `width:33px` 被后定义的 `.footer-link{width:100%}` 覆盖，改用 `.footer-link.footer-gear` 提高特异性；账号名去掉 `flex:1` 让箭头紧跟文字，入口高度与设置按钮对齐
- LOGO 统一为纯 LL（去掉 HARNESS 文字）：以 `resources/logo-source.png` 为唯一源，用 `npx tauri icon` 派生 desktop 全套图标（macOS icns/ico/32/64/128/256/512、Windows Square/StoreLogo、iOS 18 个、Android 5×3）；托盘图标单独生成黑色 LL 模板（256px = 128pt@2x，`icon_as_template` 自动反色）；前端 `public/dsh-icon.png` 同步并刷新缓存版本 `?v=20261128b`
- macOS 底部 Dock 图标补齐白色 squircle（超椭圆）底、四周留透明边距（方块占 90%）、LL 占 68%，与其他应用图标的圆角风格一致；仅替换 Dock 相关文件（app-icon/icon/32/64/128/icns），顶部菜单栏托盘与其他平台图标不变
- `scripts/prepare-runtime.mjs`：优先复用本地 JDK（`DSH_JDK_HOME` / `JAVA_HOME` / macOS `java_home` 自动探测），无本地 JDK 才回退 Adoptium 下载，解决离线构建时 `fetch failed` 超时问题
- `scripts/prepare-runtime.mjs`：macOS 下生成 runtime 后对只读 legal 文件先 `chmod u+w` 再尝试清 xattr，并删除 `target/debug|release/agent` 旧副本
- `src-tauri/build.rs`：macOS 下每次构建前用 `CARGO_MANIFEST_DIR` 定位 `target/{debug,release}/agent` 并删除旧副本——`npm run tauri dev` 不跑 `prepare-runtime`，此层保证 dev/release 均无 "Permission denied (os error 13)"（根因是 target 下旧副本含 444 只读文件与 `com.apple.provenance` xattr，`fs::copy` 覆盖失败）
- 深链 `dsh://`：补齐 Rust 侧——`Cargo.toml` 加 `tauri-plugin-deep-link`、`lib.rs` 注册插件、`capabilities/default.json` 加 `deep-link:default`、`tauri.conf.json` 的 `plugins.deep-link.desktop.schemes` 声明 `dsh`；与前端 `src/lib/deeplink.ts` + `App.tsx` 的 `onOpenUrl` 监听配对，敏感参数（token/secret 等）由 `parse_deeplink` 拒绝
- 依赖稳定性：定位"构建一会儿好一会儿坏"根因——shell 的 `NODE_ENV=production` 让 `npm install/ci` 跳过 devDependencies（tsc/vite/vitest/tauri CLI 缺失）。`scripts/tauri-build-here.sh` 显式 `unset NODE_ENV` + `npm_config_include=dev` 并在构建前自检 bin；新增 `npm run check:deps` 诊断命令。完整验证：`npm run tauri dev` Vite 启动 + Cargo 编译 + 应用运行全通过
- 设置页侧栏三个入口图标去重：插件换成 16px 可辨的清晰拼图块，连接器新增 `ConnectorIcon`（双节点链路，原复用拼图），移动设备新增 `MobileDeviceIcon`（手机轮廓，原复用设置齿轮/太阳图标）
- 移动端大标题导航（对话/项目/发现/搜索）：`.mobile-nav-large` 从 `display:block` 改为 flex，设置齿轮与"发现"等大标题同一行右侧对齐；修复 `MobileSettingsPage` 使用 `mobile-account-card/avatar` 而 CSS 实际为 `mobile-profile-card/avatar` 的命名不匹配导致设置页无样式，并补齐 `.mobile-logout`
- 移动端界面改动需重新投递 H5 才会生效：执行 `npm run build`（desktop）→ `npm run h5:meta` → `npm run deploy:h5`（dsh-mobile，生成 `h5-dist/` + `harmony/rawfile/h5/`，两宿主 content_hash 一致），再重新编译移动端 App 才会内嵌新 H5
- 修复移动端从设置页无法返回主界面：`SettingsView` 和 `MobileSettingsPage` 的返回回调在 mobile shell 下未复位 `activeView`，导致 `activeView === "settings"` 分支永远成立、反复回到配置页；现将两处返回都加上 `setActiveView("conversation")`
- 修复移动端点设置子项（模型/连接器等）无法进入配置页：`if (activeView === "settings")` 分支原先排在对话/项目/发现/搜索等 mobile tab 分支之后，点子项设置的 `activeView="settings"` 被这些分支先拦截 return，导致界面无反应、无法保存；现将该分支前移到所有 mobile tab 分支之前
- 移动端输入框改为 TRAE/App Store 风格：大圆角卡片 + placeholder「发消息或按住说话…」，左下 ＋ / 「TRAE Auto Model」胶囊，右下麦克风 / 紫色语音按钮；隐藏桌面端的项目/审批/推理/上下文环/发送按钮（仅 mobile shell 生效，桌面端不变）
- 修复移动端顶部工具栏「＋ / 太阳」换行：`.nav-pair` 类在 styles.css 中从未定义（UI 预览 HTML 里有但漏搬到实际样式），补上 `display:flex; gap:8px; margin-left:auto` 使其同行并靠右；两按钮改为 36px 灰底圆角方块
- 移动端输入框模型胶囊：文案从写死的「TRAE Auto Model」改为真实模型名（deepseek-flash），并移到 `＋` 按钮后面（DOM 顺序调整，去掉 order 技巧）
- 移动端发现页改为分组列表：我的文件 / 数字人 / 技能 / 连接器（各带苹果风格线性 SVG 图标）+ 我的数字人列表；底部 TabBar 暂时移除「项目」入口；设置页左侧汉字图标全部换成苹果 SF Symbols 风格线性 SVG
- `tests/unit/h5_smoke.test.ts`：`dist/index.html` 缺失时跳过断言而非报 ENOENT，使干净 checkout / CI（未先 build）也能跑通单测；已 build 时仍执行"无绝对路径引用"门禁
- `package.json` agent 脚本跨平台化：`agent:build`/`agent:copy`/`agent:verify` 从 POSIX shell（`cd "${VAR:-...}"` / `cp` / glob / `test -f`）改为 `node scripts/agent.mjs`，修复 Windows CI 上 "The filename, directory name, or volume label syntax is incorrect" 报错（Windows 下经 `cmd.exe /c mvn` 执行，规避 `spawnSync .cmd` EINVAL）
- `scripts/prepare-runtime.mjs`：Linux runtime 生成后对所有 `.so` 用 patchelf 设置 `$ORIGIN` 自包含 rpath；`build-desktop.yml` 给 tauri build 加 `LD_LIBRARY_PATH` 指向 `runtime/lib` 与 `runtime/lib/server`，修复 Linux AppImage 打包时 linuxdeploy 找不到 `libjvm.so`
- `build-desktop.yml` macOS 签名：keychain 搜索列表从「整表替换」改为「保留 login keychain 并把自定义 keychain 置前」，并在 codesign 前重新 unlock
- `build-desktop.yml`：新增 `Detect macOS signing config` 探测步骤，build 拆成 signed/unsigned 两个互斥步骤——未配置 Apple 签名 secrets 时**完全不设置** `APPLE_SIGNING_IDENTITY`（而非传空串），修复 `Signing with identity ""` / `codesign -s （空）` 导致的 "The specified item could not be found in the keychain"
- README 中英文新增「macOS 未签名安装包说明」：Gatekeeper 拦截的三种处理方式（右键打开 / `xattr -cr` / 隐私与安全性），并说明配置 `APPLE_*` secrets 后 CI 自动切换签名构建
- `build-desktop.yml`：新增 `Verify release source is master` 来源校验——线上构建仅允许来自 master（tag 触发校验 tag commit 在 master 上，手动触发校验 ref 为 master），防止从 develop/feature 误发版；checkout 加 `fetch-depth: 0` 保证历史完整
- Harness 品牌与 LOGO：以 `resources/harness.png` 为唯一图标源，更新 desktop 全套 56 个图标（32/64/128/256/512/1024、Square/StoreLogo、iOS 18、Android 15、`icon.ico`/`icon.icns`、`icon-white`、`tray-icon`、`logo.svg`），并同步 mobile 57 个文件、Harmony 4 张（`app_icon`×2、`startIcon`、H5 `dsh-icon`）与 `public/dsh-icon.png`
- 文档归档：`docs/0.2.3/` 新增 spec/design/tasks/release，归档连接器与 EMIS 指南及图标预览

### 变更
- 智能体运行时选择（跨仓协同）：Managed 默认仍为内嵌 Java JAR——连接器 / EMIS / Bot / 数字人由 dsh-java 实现；`DSH_AGENT_RUNTIME=rust` 或 `DSH_RUST_BIN` 可显式启用 Rust sidecar，Java 运行时 / JAR 缺失时自动回退 Rust
- 版本声明对齐 dsh-java 0.2.3：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`README` badge、`UI_BUILD_ID`、`UpdateStatusBadge` 默认版本统一至 0.2.3
- 底部账号入口只由"开启登录入口"开关控制，消除重复入口；开启后未登录可走 OIDC 登录，已登录显示当前人员
- 工程更名：`dsh-java-desktop` → `dsh-desktop`（仅工程与文档标识；Bundle ID `net.linlan.desktop`、数据目录、更新通道不变）
- 图标源规则：`src-tauri/icons` 为唯一派生源，其他端从其拷贝；前端引用刷新为 `dsh-icon.png?v=20261128`
- 修正 `README.en.md` 版本 badge（0.2.2 → 0.2.3），补齐中英声明一致

### 待办与已知限制
- 界面品牌文案（`DSH Java Desktop` / `DSH Java Mobile`）本版暂缓替换，仅落地工程名与 LOGO/图标
- Harmony 图标沿用 128×128，上架高清版待确认后升 512/1024
- 图标已校验 md5 与尺寸；前端 `npm run build`/`npm test` 与连接器/登录/重启回归待安装依赖与后端环境后执行
- Rust sidecar 模型配置沿用 spawn 时环境变量（`DSH_MODEL` / `DEEPSEEK_API_KEY`），模型设置页切换需重启 sidecar；Managed Rust 端到端冒烟已完成（`tests/evidence/gui-managed-rust-smoke.json`）

### 参考源 alpha.4 同步（2026-12-11）
- E2E 探针配套上游压缩交接约束：`fake-llm-server.mjs` 在上游请求记录中新增 `handoffConstraints` 标记（system 同时含 unresolved tool calls / resume anchors / context boundaries）；`run-e2e.mjs` S2b 在低阈值压缩回落后断言该标记并记录 `checkpointHandoffRetained`
- fork inclusive seq、工具 environmentMode 展示、session-store 原型名防护经判定在桌面壳无对应组件，未新增 UI 或契约字段；Rust sidecar 的可选 `environmentMode` 对桌面透明

## [0.2.2] - 2026-11-04

### 新增
- 飞书机器人接入（随内嵌运行时 JAR 同步 dsh-java 0.2.2）：
  - Bot 连接与生命周期管理：REST 接口 `/api/harness/bots`（list / pairing / save / update / delete / enable / disable / test），`feishu_bot` 表持久化
  - 一键配对：飞书设备授权（`FeishuPairingClient`），配对开始/轮询状态机
  - 消息链路：WebSocket 长连接网关（`FeishuWsGateway`）接收事件，入站消息桥接智能体后流式回发，`FeishuEventDeduplicator` 事件去重
  - 配置开关：`harness.yml` 新增 `dsh.feishu.*` 配置项（启停开关与长连接/流式/配对参数）

### 变更
- 版本声明对齐 dsh-java 0.2.2：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 统一至 0.2.2，前端构建标识 `UI_BUILD_ID`（`src/App.tsx`）与更新徽标默认版本常量（`UpdateStatusBadge.tsx`）同步更新
- 内嵌运行时 JAR 同步至 dsh-java 0.2.2 exec 构件：`agent:copy` 脚本从同级 dsh-java 仓库拷贝 `dsh-java-app-0.2.2-exec.jar` 至 `resources/agent/dsh-java-app.jar`，`agent:prepare` 串联构建、拷贝与 Java 17 Runtime 准备（`prepare-runtime.mjs`）

## [0.2.1] - 2026-10-31

### 新增
- 对齐 0.2.1，进行登录调整
- 调整项目的工程图标和输出目标环境

## [0.1.1] - 2026-09-23

### 新增
- 侧边栏改版：支持会话跨项目拖拽与组内排序、项目顶层排序（顺序持久化），新增搜索框、筛选弹层（状态/时间）与「对话/项目」列表模式切换，支持折叠收起。
- 智能体主动提问（ask_user_question）：对话流式期间智能体可向用户发起选择题/自定义回答，输入框上方渲染问答卡片，答复后自动唤醒智能体继续执行。
- 代码变更查看（DiffView）：消息内文件产物支持查看变更差异。
- 目录树视图增强（DirTreeView）：工作区目录结构可视化浏览。
- 数字人设置页（DigitalHumansSettings）：数字人目录、来源接入（本地 DSH / 远端 DSH / A2A）与凭据配置集中管理。
- 全局错误边界（ErrorBoundary）：渲染异常不再白屏，提供错误提示与恢复入口。
- 运行信息面板：展示工作区与子工程的 Git 分支，支持下拉切换分支（git checkout）与查看变更。

### 优化
- 文件产物卡片与预览体验增强：按扩展名分类图标/颜色、代码文件带行号查看、右键菜单（打开/打开文件夹/另存为/复制路径）、失效路径置灰标识。
- 对话流式稳定性：空闲看门狗、停止按钮 AbortSignal 立即打断、失败后按 agentId 走 REST 对账静默兜底。
- 房间事件流：指数退避自动重连 + 事件续传（afterSeq）+ 运行期 5s REST 轮询对账。
- SSE 链路统一 15s keepalive 心跳，done 事件瘦身（仅回当前回合消息 + 元信息）。
- 工具执行超时机制：`harness.agent.tool-timeout-ms` 可配置，防止工具卡死阻塞整个回合。

### 测试
- 新增 E2E 测试基建：fake-llm 服务、浏览器 stub（tests/browser-stub-init.js）、E2E 运行器与用例清单。
- 新增单元测试（vitest）覆盖 lib 层。

### 其他
- 更新通道与发布流程不变，仍通过 GitHub Releases + Tauri updater 自动更新。

## [0.1.0] - 2026-09（初版）

首个公开发布版本。

- 桌面壳：Tauri 2 + React 19 + TypeScript，内置 Java 17 Runtime 与 Agent Runtime 服务端 JAR，零依赖装完即用。
- 对话：项目/会话管理、SSE 流式消息、Markdown/GFM 渲染、停止生成、工具审批提示条。
- 模型接入：渠道模板、Base URL + API Key、模型列表同步与运行时切换。
- 资源插件：Word / Excel / Markdown / ECharts / draw.io 五类资源生成与预览。
- 数字人协作：协作房间、Planner 任务编排（DAG）、ASK 定向问答、失败自动恢复、任务取消级联终止。
- 开放协议：DSH v1 Agent Card 与 A2A 0.3.x（JSON-RPC + message/stream SSE），远端智能体可接入协作。
- 扩展管理：Skills（Git 安装）、MCP Servers（测连 + 热更新）、CLI 命令（claude / codex / acp）。
- 桌面体验：系统通知、完成提示音、自动更新（Tauri updater + GitHub Releases）。
