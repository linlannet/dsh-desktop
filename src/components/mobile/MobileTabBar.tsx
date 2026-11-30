export type mobile_tab = "conversation" | "digital-humans" | "settings";

const tabs: Array<{ key: mobile_tab; label: string }> = [
  { key: "conversation", label: "对话" },
  { key: "digital-humans", label: "数字人" },
  { key: "settings", label: "我的" },
];

function Icon({ tab, active }: { tab: mobile_tab; active: boolean }) {
  const stroke = active ? "currentColor" : "currentColor";
  const common = { fill: "none", stroke, strokeWidth: 1.8, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };
  if (tab === "conversation") {
    return (
      <svg viewBox="0 0 24 24" width="25" height="25">
        <path d="M4 6.5A3.5 3.5 0 017.5 3h9A3.5 3.5 0 0120 6.5v6A3.5 3.5 0 0116.5 16H10l-5 4v-4.2A3.5 3.5 0 014 12.5v-6z" {...common} />
      </svg>
    );
  }
  if (tab === "digital-humans") {
    return (
      <svg viewBox="0 0 24 24" width="25" height="25">
        <circle cx="12" cy="8" r="3.4" {...common} />
        <path d="M5.5 20a6.5 6.5 0 0113 0" {...common} />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 24 24" width="25" height="25">
      <circle cx="12" cy="12" r="3" {...common} />
      <path d="M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2M6 6l1.4 1.4M16.6 16.6L18 18M18 6l-1.4 1.4M7.4 16.6L6 18" {...common} />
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
          <Icon tab={tab.key} active={active_tab === tab.key} />
          <span>{tab.label}</span>
        </button>
      ))}
    </nav>
  );
}
