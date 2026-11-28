# dsh-desktop v0.2.3 编码任务清单

> 版本：`0.2.3` | 基线：`0.2.2` | 完成状态：`[x]` 已完成；`[ ]` 待办/待验证
>
> **任务统计**：40 条已完成，5 条待办/待验证（构建、单测、手工回归、品牌文案、Harmony 高清）。
>
> 覆盖：`spec.md` §5.1–§5.8、`design.md` 第二章与第三章。

---

## 1. 连接器设置

> 依赖：dsh-java 0.2.3 连接器接口 ｜ 状态：已完成

- [x] 新增 `ConnectorsSettings.tsx`，设置 → 扩展 → 连接器入口；验收：页面可打开并加载 —— `src/components/ConnectorsSettings.tsx`
- [x] `agent-client.ts` 增加评估/账号/连接/断开/刷新五个 API；验收：响应仅接受 `code=00000` —— `src/lib/agent-client.ts`
- [x] 授权跳转改用 `native_invoke("open_external")`，校验 http/https；验收：WebView 不内嵌导航
- [x] 按钮可见性按 `state`/`connected` 控制；验收：断开/刷新仅在适用状态出现
- [x] 诊断 `code/message/retryable` 原文展示；验收：错误不被翻译
- [x] 未注册提供方显示“提供方未注册”；验收：按钮禁用且不伪报

## 2. EMIS 企业登录

> 依赖：dsh-java OIDC 配置 ｜ 状态：已完成

- [x] 新增 `emis-oidc.ts`：ticket 登录、轮询、身份存取、退出；验收：链路可走通 —— `src/lib/emis-oidc.ts`
- [x] `AccountSettings.tsx` 重写为 OIDC 面板；验收：开关/登录/刷新/退出齐全 —— `src/components/AccountSettings.tsx`
- [x] `Sidebar.tsx` 账号入口改为 OIDC 流程，删除旧用户名密码弹窗；验收：入口只由开关控制
- [x] ticket 一次性消费与 5 分钟 TTL；验收：重复消费失败
- [x] OIDC 未启用返回 50300 并提示失败；验收：不降级匿名
- [x] 退出调用 `/api/emis/logout` 并清本地身份；验收：账号入口回到未登录

## 3. 登录态跨重启

> 依赖：Tauri 凭据命令 ｜ 状态：已完成

- [x] 后端签发 HMAC session（7 天，仅展示身份）；验收：`/api/emis/ticket` 返回 session
- [x] `save_credential("DSH_EMIS_SESSION", session)`，0600 文件；验收：凭据文件权限正确 —— `src-tauri/src/lib.rs`
- [x] 启动 `restoreEmisSession()` 验签恢复；验收：重启后免登录 —— `src/App.tsx`
- [x] 每 10 分钟 `cleanupExpiredEmisSession()`；验收：40100 清除凭据
- [x] 网络不可达保留凭据；验收：不误删

## 4. 版本对齐

> 依赖：无 ｜ 状态：已完成

- [x] `package.json` 0.2.3；验收：`npm pkg get version` —— `package.json`
- [x] `src-tauri/Cargo.toml` 0.2.3；验收：`cargo metadata` —— `src-tauri/Cargo.toml`
- [x] `src-tauri/tauri.conf.json` 0.2.3；验收：badge 链接目标一致 —— `src-tauri/tauri.conf.json`
- [x] `UI_BUILD_ID = 20261128-0.2.3`、`UpdateStatusBadge` 默认 0.2.3；验收：底部版本展示
- [x] `README.md` 与 `README.en.md` badge 均为 0.2.3；验收：英文 badge 由 0.2.2 修正

## 5. 工程更名

> 依赖：无 ｜ 状态：已完成

- [x] 工程/仓库名调整为 `dsh-desktop`；验收：目录名与文档一致
- [x] Bundle ID `net.linlan.desktop` 与数据目录不变；验收：应用标识未变
- [x] 0.2.3 新文档统一使用 `dsh-desktop`；验收：无旧名混用

## 6. Harness 品牌与 LOGO

> 依赖：`resources/harness.png` ｜ 状态：图标已完成，文案待后续

- [x] 以 `harness.png` 更新 desktop 全套 56 个图标；验收：尺寸/格式正确 —— `src-tauri/icons/`
- [x] iOS 图标去 alpha；验收：`sips hasAlpha=no`
- [x] Android adaptive 背景 `#F0F0F0`、前景透明；验收：mipmap 全量更新
- [x] `icon.ico`（7 档）/ `icon.icns`（iconutil 校验）/ `icon-white` / `tray-icon` / `logo.svg`；验收：文件有效
- [x] 全量同步 mobile 57 文件；验收：md5 一致 —— `dsh-mobile/src-tauri/icons/`
- [x] Harmony `app_icon`×2、`startIcon`（128）、H5 `dsh-icon`（256）；验收：尺寸正确
- [x] `public/dsh-icon.png` 更新并刷新 `?v=20261128`；验收：WebView 无旧图缓存
- [ ] 界面品牌文案 `DSH Java Desktop` → `DSH Harness Desktop`；状态：待后续版本确认
- [ ] Harmony 图标升级 512/1024；状态：待确认

## 7. 文档归档

> 依赖：1–6 ｜ 状态：本次交付

- [x] `docs/0.2.3/spec.md` 需求规格；验收：能力与验收标准齐全
- [x] `docs/0.2.3/design.md` 实现方案；验收：链路/文件/风险齐全
- [x] `docs/0.2.3/tasks.md` 任务清单；验收：状态与验收项明确
- [x] `docs/0.2.3/release-v0.2.3-development-notes.md` 开发说明；验收：验证结论与限制真实
- [x] 连接器 / EMIS 指南归档同目录；验收：`connectors-0.2.3-guide.md`、`emis-oidc-desktop-guide.md`
- [x] `CHANGELOG.md` 0.2.3 段补更名/品牌/图标/文档；验收：条目完整

## 8. 验证

> 依赖：环境与后端 ｜ 状态：部分完成

- [x] 版本声明一致性检查；验收：四处版本 + 两份 README badge 均为 0.2.3
- [x] 图标一致性检查；验收：desktop ↔ mobile md5 一致
- [ ] `npm run build`；状态：当前 `node_modules` 未安装，未执行
- [ ] `npm test`；状态：同上，未执行
- [ ] 连接器 / EMIS 登录 / 重启恢复三条链路手工回归；状态：需后端与浏览器环境

---

## 附：阻塞与待办

| 项 | 原因 | 下一步 |
| --- | --- | --- |
| `npm run build` / `npm test` | `node_modules` 未安装 | `npm ci` 后执行 |
| 三链路手工回归 | 需 dsh-java + linlan-emis 环境 | 按指南配置后验证 |
| 品牌文案替换 | 本版明确暂缓 | 确认命名后批量替换 |
| Harmony 高清图标 | 沿用原 128 | 待确认后升 512/1024 |