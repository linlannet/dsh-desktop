import { HumanAvatar, HEALTH_TEXT, healthDotClass } from "../DigitalHumanCatalog";
import type { DigitalHuman, WorkspaceEntry } from "../../types";

interface props {
  projects: WorkspaceEntry[];
  digitalHumans: DigitalHuman[];
  selectedPath: string;
  identity?: { userName?: string; nickName?: string } | null;
  onOpenSwitcher: () => void;
  onAddHuman: () => void;
}

export default function MobileProjectTeam({
  projects,
  digitalHumans,
  selectedPath,
  identity,
  onOpenSwitcher,
  onAddHuman,
}: props) {
  const project = projects.find((item) => item.path === selectedPath);
  const project_name = project?.name || "默认工作区";
  const members = digitalHumans.filter((human) => (human.projectPath ?? "") === selectedPath);
  const user_name = identity?.nickName || identity?.userName;

  return (
    <div className="mobile-project-team">
      <div className="mobile-project-head">
        <div className="mobile-project-head-main">
          <div className="mobile-list-group-label">当前项目</div>
          <div className="mobile-project-name">{project_name}</div>
        </div>
        <button type="button" className="mobile-switch-btn" onClick={onOpenSwitcher}>
          切换项目
        </button>
      </div>

      <div className="mobile-list-group-label">协作成员</div>
      <div className="mobile-list-group">
        {user_name ? (
          <div className="mobile-list-row">
            <div className="mobile-avatar">{user_name.slice(0, 1)}</div>
            <div className="mobile-row-main">
              <strong>{user_name}</strong>
              <span>我 · 项目成员</span>
            </div>
          </div>
        ) : null}
        {members.map((human) => (
          <div key={human.id} className="mobile-list-row">
            <HumanAvatar human={human} health={human.endpoint?.healthState} />
            <div className="mobile-row-main">
              <strong>{human.displayName}</strong>
              <span>{human.purpose.length > 30 ? `${human.purpose.slice(0, 30)}…` : human.purpose}</span>
            </div>
            <div className="mobile-row-side">
              <span className={`mobile-health-dot ${healthDotClass(human.endpoint?.healthState)}`} />
              {HEALTH_TEXT[human.endpoint?.healthState || "unknown"]}
            </div>
          </div>
        ))}
        {members.length === 0 ? (
          <div className="mobile-empty">该项目暂无协作数字人；点击下方按钮添加</div>
        ) : null}
      </div>

      <button type="button" className="mobile-new-btn" onClick={onAddHuman}>
        添加数字人
      </button>
    </div>
  );
}
