export type mobile_tab = "conversation" | "projects" | "discover" | "search";

// 「项目」入口暂时从底部移除（保留 mobile_tab 类型供发现页/深链内部跳转使用）
const tabs: Array<{ key: mobile_tab; label: string }> = [
  { key: "conversation", label: "对话" },
  { key: "discover", label: "发现" },
  { key: "search", label: "搜索" },
];

function Icon({ tab }: { tab: mobile_tab }) {
  const common = {
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.8,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
  };
  if (tab === "conversation") {
    return (
      <svg viewBox="0 0 24 24" width="25" height="25">
        <path d="M4 6.5A3.5 3.5 0 017.5 3h9A3.5 3.5 0 0120 6.5v6A3.5 3.5 0 0116.5 16H10l-5 4v-4.2A3.5 3.5 0 014 12.5v-6z" {...common} />
      </svg>
    );
  }
  if (tab === "projects") {
    return (
      <svg viewBox="0 0 24 24" width="25" height="25">
        <rect x="3.5" y="5" width="8" height="8" rx="2" {...common} />
        <rect x="12.5" y="5" width="8" height="8" rx="2" {...common} />
        <rect x="3.5" y="14" width="8" height="5" rx="2" {...common} />
        <rect x="12.5" y="14" width="8" height="5" rx="2" {...common} />
      </svg>
    );
  }
  if (tab === "discover") {
    return (
      <svg viewBox="0 0 24 24" width="25" height="25">
        <circle cx="12" cy="12" r="8.5" {...common} />
        <path d="M14.8 9.2l-1.8 4-3.8 1.6 1.8-4z" {...common} />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 24 24" width="25" height="25">
      <circle cx="11" cy="11" r="7" {...common} />
      <path d="M16.5 16.5L21 21" {...common} />
    </svg>
  );
}

export default function MobileTabBar({
  active_tab,
  onSelect,
}: {
  active_tab: mobile_tab;
  onSelect: (tab: mobile_tab) => void;
}) {
  return (
    <nav className="mobile-tabbar" aria-label="主导航">
      {tabs.map((tab) => (
        <button
          key={tab.key}
          type="button"
          className={`mobile-tab${active_tab === tab.key ? " active" : ""}`}
          aria-label={tab.label}
          aria-selected={active_tab === tab.key}
          onClick={() => onSelect(tab.key)}
        >
          <Icon tab={tab.key} />
          <span>{tab.label}</span>
        </button>
      ))}
    </nav>
  );
}
