interface props {
  identity?: { userName?: string; nickName?: string; avatarUrl?: string } | null;
  version: string;
  onOpenSection: (section: string) => void;
  onBack: () => void;
  onLogout: () => void;
}

const groups: Array<{ label: string; items: Array<{ id: string; label: string; icon: string }> }> = [
  {
    label: "AI 能力",
    items: [
      { id: "models", label: "模型", icon: "模" },
      { id: "connectors", label: "连接器", icon: "连" },
      { id: "mcp", label: "MCP 服务", icon: "器" },
      { id: "skills", label: "技能", icon: "技" },
      { id: "bots", label: "飞书 Bot", icon: "机" },
    ],
  },
  {
    label: "服务",
    items: [
      { id: "service", label: "远程服务", icon: "服" },
      { id: "mobile-devices", label: "移动设备", icon: "移" },
      { id: "digital-humans", label: "数字人", icon: "人" },
    ],
  },
  {
    label: "通用",
    items: [
      { id: "preferences", label: "偏好设置", icon: "通" },
      { id: "plugins", label: "插件", icon: "插" },
      { id: "cli", label: "CLI", icon: "C" },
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
                  <div className="mobile-row-icon">{item.icon}</div>
                  <div className="mobile-row-main"><strong>{item.label}</strong></div>
                  <div className="chev">›</div>
                </button>
              ))}
            </div>
          </div>
        ))}
        <div className="mobile-list-group">
          <div className="mobile-list-row">
            <div className="mobile-row-icon">关</div>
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
