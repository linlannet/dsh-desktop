import type { ReactNode } from "react";

interface props {
  identity?: { userName?: string; nickName?: string; avatarUrl?: string } | null;
  version: string;
  onOpenSection: (section: string) => void;
  onBack: () => void;
  onLogout: () => void;
}

const common = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.8,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
};

const svg = (children: ReactNode) => (
  <svg viewBox="0 0 24 24" width="22" height="22" {...common}>{children}</svg>
);

/** 苹果 SF Symbols 风格线性图标：设置页左侧用图形代替汉字 */
const icons: Record<string, ReactNode> = {
  models: svg(<><circle cx="12" cy="12" r="3" /><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" /></>),
  connectors: svg(<><path d="M10 13.5a4 4 0 005.7 0l2.8-2.8a4 4 0 10-5.7-5.7L11.5 6.3" /><path d="M14 10.5a4 4 0 00-5.7 0l-2.8 2.8a4 4 0 105.7 5.7l1.3-1.3" /></>),
  mcp: svg(<><rect x="4" y="4" width="16" height="7" rx="2" /><rect x="4" y="13" width="16" height="7" rx="2" /><path d="M7.5 7.5h.01M7.5 16.5h.01" /></>),
  skills: svg(<path d="M14.5 4.5a5 5 0 00-6 6.2L4 15.2a2 2 0 002.8 2.8l4.5-4.5a5 5 0 006.2-6L15 10l-1.5-1.5 1-4z" />),
  bots: svg(<><rect x="4" y="8" width="16" height="12" rx="3" /><path d="M12 4v4M8 13h.01M16 13h.01M9 16h6" /></>),
  service: svg(<><path d="M6.5 18a4 4 0 01-.4-8 6 6 0 0111.6-1.3A3.8 3.8 0 0118 18H6.5z" /><path d="M9 21h6" /></>),
  "mobile-devices": svg(<><rect x="7" y="3" width="10" height="18" rx="2" /><path d="M10.5 5.5h3M12 18.3h.01" /></>),
  "digital-humans": svg(<><circle cx="12" cy="8" r="3.2" /><path d="M5.5 20a6.5 6.5 0 0113 0" /><path d="M18.5 3.5l.6 1.4 1.4.6-1.4.6-.6 1.4-.6-1.4-1.4-.6 1.4-.6z" /></>),
  preferences: svg(<><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 00.3 1.9l.1.1-1.8 1.8-.1-.1a1.7 1.7 0 00-1.9-.3 1.7 1.7 0 00-1 1.6v.2h-2.6v-.2a1.7 1.7 0 00-1-1.6 1.7 1.7 0 00-1.9.3l-.1.1L7.6 17l.1-.1a1.7 1.7 0 00.3-1.9 1.7 1.7 0 00-1.6-1H6.2v-2.6h.2a1.7 1.7 0 001.6-1 1.7 1.7 0 00-.3-1.9L7.6 9 9.4 7.2l.1.1a1.7 1.7 0 001.9.3 1.7 1.7 0 001-1.6v-.2h2.6v.2a1.7 1.7 0 001 1.6 1.7 1.7 0 001.9-.3l.1-.1L18.8 9l-.1.1a1.7 1.7 0 00-.3 1.9 1.7 1.7 0 001.6 1h.2v2.6h-.2a1.7 1.7 0 00-1.6 1z" /></>),
  plugins: svg(<path d="M10 4.5h4v1.6a1.9 1.9 0 103.8 0V4.5H20v4.4h-1.6a1.9 1.9 0 100 3.8H20V20h-4.4v-1.6a1.9 1.9 0 10-3.8 0V20H7.2v-4.2h1.5a1.9 1.9 0 100-3.8H7.2V4.5H10z" />),
  cli: svg(<><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M7 9l3 3-3 3M13 15h4" /></>),
  account: svg(<><circle cx="12" cy="8" r="3.2" /><path d="M5.5 20a6.5 6.5 0 0113 0" /></>),
  about: svg(<><circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" /></>),
};

const groups: Array<{ label: string; items: Array<{ id: string; label: string }> }> = [
  {
    label: "AI 能力",
    items: [
      { id: "models", label: "模型" },
      { id: "connectors", label: "连接器" },
      { id: "mcp", label: "MCP 服务" },
      { id: "skills", label: "技能" },
      { id: "bots", label: "飞书 Bot" },
    ],
  },
  {
    label: "服务",
    items: [
      { id: "service", label: "远程服务" },
      { id: "mobile-devices", label: "移动设备" },
      { id: "digital-humans", label: "数字人" },
    ],
  },
  {
    label: "通用",
    items: [
      { id: "preferences", label: "偏好设置" },
      { id: "plugins", label: "插件" },
      { id: "cli", label: "CLI" },
    ],
  },
];

export default function MobileSettingsPage({
  identity = null,
  version,
  onOpenSection,
  onBack,
  onLogout,
}: props) {
  const name = identity?.nickName || identity?.userName || "未登录";

  return (
    <div className="mobile-settings-page mobile-shell-root">
      <div className="mobile-nav">
        <button type="button" className="mobile-nav-btn" aria-label="返回" onClick={onBack}>
          ‹
        </button>
        <div className="mobile-nav-title">设置</div>
        <div className="mobile-nav-right" />
      </div>
      <div className="mobile-scroll">
        <div className="mobile-profile-card" onClick={() => onOpenSection("account")}>
          <div className="mobile-profile-avatar">{name.slice(0, 1)}</div>
          <div className="mobile-profile-main">
            <strong>{name}</strong>
            <span>{identity ? "企业账号 · 已登录" : "未登录 · 点击使用企业账号登录"}</span>
          </div>
          <div className="chev">›</div>
        </div>
        {groups.map((group) => (
          <div key={group.label}>
            <div className="mobile-list-group-label">{group.label}</div>
            <div className="mobile-list-group">
              {group.items.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  className="mobile-list-row"
                  onClick={() => onOpenSection(item.id)}
                >
                  <div className="mobile-row-icon">{icons[item.id]}</div>
                  <div className="mobile-row-main"><strong>{item.label}</strong></div>
                  <div className="chev">›</div>
                </button>
              ))}
            </div>
          </div>
        ))}
        <div className="mobile-list-group">
          <div className="mobile-list-row">
            <div className="mobile-row-icon">{icons.about}</div>
            <div className="mobile-row-main"><strong>关于</strong><span>dsh-mobile · 契约 v1</span></div>
            <div className="row-side">{version}</div>
          </div>
        </div>
        {identity ? (
          <button type="button" className="mobile-logout" onClick={onLogout}>
            退出登录
          </button>
        ) : null}
      </div>
    </div>
  );
}
