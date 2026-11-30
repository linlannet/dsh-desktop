interface props {
  onOpenSection: (section: string) => void;
  version: string;
  identity?: { userName?: string; nickName?: string; avatarUrl?: string } | null;
}

const groups: Array<{ label: string; items: Array<{ id: string; label: string; icon: string }> }> = [
  {
    label: "AI 能力",
    items: [
      { id: "models", label: "模型", icon: "模" },
      { id: "connectors", label: "连接器", icon: "连" },
      { id: "mcp", label: "MCP 服务", icon: "器" },
    ],
  },
  {
    label: "服务",
    items: [
      { id: "service", label: "远程服务", icon: "服" },
      { id: "mobile-devices", label: "移动设备", icon: "移" },
    ],
  },
  {
    label: "通用",
    items: [
      { id: "account", label: "账号", icon: "账" },
      { id: "preferences", label: "通用", icon: "通" },
      { id: "plugins", label: "插件", icon: "插" },
      { id: "bots", label: "飞书 Bot", icon: "机" },
      { id: "skills", label: "技能", icon: "技" },
      { id: "cli", label: "CLI", icon: "C" },
      { id: "digital-humans", label: "数字人", icon: "人" },
    ],
  },
];

export default function MobileSettingsList({ onOpenSection, version, identity = null }: props) {
  const name = identity?.nickName || identity?.userName || "未登录";
  return (
    <div className="mobile-settings-list">
      <div className="mobile-profile-card">
        <div className="mobile-profile-avatar">{name.slice(0, 1)}</div>
        <div className="mobile-profile-main">
          <strong>{name}</strong>
          <span>{identity ? "企业账号" : "未登录 · 使用企业账号登录"}</span>
        </div>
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
      <div className="mobile-version">dsh-mobile · {version}</div>
    </div>
  );
}
