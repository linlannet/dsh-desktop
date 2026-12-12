# dsh-desktop v0.2.3 开发说明

> 版本：`0.2.3` | 基线：`0.2.2` | 参考：`dsh-java 0.2.3` | 状态：功能与文档已完成，部分验证待环境
>
> 配套：`spec.md`、`design.md`、`tasks.md`、`connectors-0.2.3-guide.md`、`emis-oidc-desktop-guide.md`

## 1. 版本概览

0.2.3 是桌面端的对齐版本，交付五块内容：

1. **连接器设置**：对齐 dsh-java 0.2.3 `ConnectorController`，支持连接/重新授权/断开/刷新。
2. **EMIS 企业登录**：OIDC 授权码 + PKCE + JWKS，token 只在宿主 HttpSession。
3. **登录态跨重启**：后端 HMAC session + Tauri 安全凭据，启动恢复、定时清理。
4. **工程更名**：`dsh-java-desktop` → `dsh-desktop`（仅工程/文档标识，应用标识不变）。
5. **Harness 品牌与图标**：以 `resources/harness.png` 为源，desktop / mobile / Harmony / H5 全量更新。

## 2. 交付明细

| 能力 | 关键文件 | 说明 |
| --- | --- | --- |
| 连接器页 | `src/components/ConnectorsSettings.tsx` | 评估目录、账号状态、动作、诊断 |
| 连接器 API | `src/lib/agent-client.ts` | 5 个接口，统一 `code=00000` 校验 |
| EMIS 登录 | `src/lib/emis-oidc.ts` | ticket、轮询、身份存取、退出 |
| 账号面板 | `src/components/AccountSettings.tsx` | 开关 / 登录 / 刷新 / 退出 |
| 账号入口 | `src/components/Sidebar.tsx` | OIDC 流程，删除旧弹窗 |
| 凭据存储 | `src-tauri/src/lib.rs` | `save/read/delete_credential`，0600 |
| 启动恢复 | `src/App.tsx` | `restoreEmisSession` + 10 分钟清理 |
| 图标源 | `resources/harness.png` | 1024×1024，唯一派生源 |
| 图标派生 | `src-tauri/icons/`、`dsh-mobile/src-tauri/icons/`、Harmony、`public/` | 全端同源 |

## 3. 验证结论

| 检查 | 命令/方式 | 结果 |
| --- | --- | --- |
| 版本声明 | `package.json` / `Cargo.toml` / `tauri.conf.json` / `App.tsx` / `UpdateStatusBadge` / README 中英 badge | 均为 0.2.3 |
| 图标一致性 | desktop ↔ mobile 关键文件 md5 | 一致 |
| 图标格式 | `sips` 尺寸/alpha、`iconutil` 反向校验 | 通过 |
| iOS 透明通道 | `sips -g hasAlpha ios/AppIcon-512@2x.png` | `no` |
| 前端构建 | `npm run build` | **未执行**（`node_modules` 未安装） |
| 前端单测 | `npm test` | **未执行**（同上） |
| 手工回归 | 连接器 / EMIS 登录 / 重启恢复 | **未执行**（需 dsh-java + linlan-emis 环境） |

> 未执行项不计为通过；需在依赖安装与后端环境中复跑后再更新本节。

## 4. 已知限制

1. **连接器令牌在进程内**：账号状态、待授权 state、令牌缓存由 dsh-java 进程持有，服务重启需重新连接（0.2.3 后端已知限制）。
2. **无 deep-link**：EMIS 回跳依赖浏览器 bridge 页 + 轮询，不引入 Tauri deep-link。
3. **品牌文案未替换**：界面仍为 `DSH Java Desktop` / `DSH Java Mobile`；本版只落地工程名与 LOGO/图标。
4. **Harmony 图标 128×128**：沿用原尺寸，上架高清版待确认后升 512/1024。
5. **HMAC 轮换**：client secret 变更会导致既有 session 全部失效，需重新登录（预期语义）。
6. **构建/回归未执行**：见 §3，文档不将其计为通过。

## 5. 升级与回滚注意

- **工程更名不影响运行**：Bundle ID `net.linlan.desktop`、数据目录、更新通道保持不变。
- **图标缓存**：前端引用已刷新为 `?v=20261128`；若仍见旧图，检查 WebView 缓存。
- **登录态回退**：删除 Tauri 凭据 `DSH_EMIS_SESSION` 即可强制退出。
- **回滚**：本版无数据库迁移；回退版本声明与图标资源即可。

## 6. 文档索引

| 文档 | 内容 |
| --- | --- |
| `spec.md` | 需求与验收标准 |
| `design.md` | 链路、文件落位、安全与风险 |
| `tasks.md` | 任务状态与阻塞项 |
| `connectors-0.2.3-guide.md` | 连接器接口与交互细节 |
| `emis-oidc-desktop-guide.md` | OIDC 链路、配置、会话保持 |
| `icons-update-preview.png` | 图标更新预览 |

## 7. 后续建议

| 优先级 | 建议 |
| --- | --- |
| P0 | `npm ci` 后复跑 `npm run build` 与 `npm test`，回填 §3 |
| P1 | 在后端环境完成连接器/登录/重启恢复手工回归 |
| P1 | 确认品牌命名后批量替换界面文案与窗口标题 |
| P2 | Harmony 图标升 512/1024；按需补 deep-link |

## 8. 参考源 alpha.4 同步（2026-12-11）

- 判定：fork inclusive seq、工具 environmentMode 展示、session-store 原型名防护在桌面壳无对应组件，未移植；Rust sidecar 新增的可选 `environmentMode` 对桌面透明，无需前端改动。
- 配套验证：`fake-llm-server.mjs` 记录 `handoffConstraints`（system 同时含 unresolved tool calls / resume anchors / context boundaries）；`run-e2e.mjs` S2b 在低阈值压缩回落后断言该标记并记录 `checkpointHandoffRetained`，未提供 `DSH_BASE_LOW` 时跳过。
- 验证：`node --check` 两探针脚本通过；`node scripts/check_platform_boundary.mjs` 既有失败项 `src/App.tsx:1007` 直接 `localStorage` 不在本轮范围，未新增依赖。