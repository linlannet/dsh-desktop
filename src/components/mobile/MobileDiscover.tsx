import { HumanAvatar } from "../DigitalHumanCatalog";
import type { DigitalHuman } from "../../types";

interface props {
  humans: DigitalHuman[];
  onOpenProjects: () => void;
  onOpenSection: (section: string) => void;
}

const common = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.8,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
};

/** 我的文件 */
function FileStackIcon() {
  return (
    <svg viewBox="0 0 24 24" width="22" height="22" {...common}>
      <path d="M6 3.5h8l4 4V20a1 1 0 01-1 1H6a1 1 0 01-1-1V4.5a1 1 0 011-1z" />
      <path d="M14 3.5V8h4M8.5 12h7M8.5 16h5" />
    </svg>
  );
}

/** 技能：锤子 */
function SkillIcon() {
  return (
    <svg viewBox="0 0 24 24" width="22" height="22" {...common}>
      <path d="M14.5 4.5a5 5 0 00-6 6.2L4 15.2a2 2 0 002.8 2.8l4.5-4.5a5 5 0 006.2-6L15 10l-1.5-1.5 1-4z" />
    </svg>
  );
}

/** 连接器：链环 */
function ConnectorIcon() {
  return (
    <svg viewBox="0 0 24 24" width="22" height="22" {...common}>
      <path d="M10 13.5a4 4 0 005.7 0l2.8-2.8a4 4 0 10-5.7-5.7L11.5 6.3" />
      <path d="M14 10.5a4 4 0 00-5.7 0l-2.8 2.8a4 4 0 105.7 5.7l1.3-1.3" />
    </svg>
  );
}

/** 数字人：人+齿轮的简化（人像+星） */
function DigitalHumanIcon() {
  return (
    <svg viewBox="0 0 24 24" width="22" height="22" {...common}>
      <circle cx="12" cy="8" r="3.2" />
      <path d="M5.5 20a6.5 6.5 0 0113 0" />
      <path d="M18.5 3.5l.6 1.4 1.4.6-1.4.6-.6 1.4-.6-1.4-1.4-.6 1.4-.6z" />
    </svg>
  );
}

export default function MobileDiscover({ humans, onOpenProjects, onOpenSection }: props) {
  return (
    <div className="mobile-discover">
      <div className="mobile-list-group">
        <button type="button" className="mobile-list-row" onClick={onOpenProjects}>
          <div className="mobile-row-icon"><FileStackIcon /></div>
          <div className="mobile-row-main"><strong>我的文件</strong></div>
          <div className="chev">›</div>
        </button>
      </div>
      <div className="mobile-list-group">
        <button type="button" className="mobile-list-row" onClick={() => onOpenSection("digital-humans")}>
          <div className="mobile-row-icon"><DigitalHumanIcon /></div>
          <div className="mobile-row-main"><strong>数字人</strong></div>
          <div className="chev">›</div>
        </button>
        <button type="button" className="mobile-list-row" onClick={() => onOpenSection("skills")}>
          <div className="mobile-row-icon"><SkillIcon /></div>
          <div className="mobile-row-main"><strong>技能</strong></div>
          <div className="chev">›</div>
        </button>
        <button type="button" className="mobile-list-row" onClick={() => onOpenSection("connectors")}>
          <div className="mobile-row-icon"><ConnectorIcon /></div>
          <div className="mobile-row-main"><strong>连接器</strong></div>
          <div className="chev">›</div>
        </button>
      </div>
      {humans.length > 0 ? (
        <>
          <div className="mobile-list-group-label">我的数字人</div>
          <div className="mobile-list-group">
            {humans.map((human) => (
              <button key={human.id} type="button" className="mobile-list-row" onClick={() => onOpenSection("digital-humans")}>
                <HumanAvatar human={human} health={human.endpoint?.healthState} />
                <div className="mobile-row-main">
                  <strong>{human.displayName}</strong>
                  <span>{human.purpose.length > 26 ? `${human.purpose.slice(0, 26)}…` : human.purpose}</span>
                </div>
                <div className="chev">›</div>
              </button>
            ))}
          </div>
        </>
      ) : null}
    </div>
  );
}
