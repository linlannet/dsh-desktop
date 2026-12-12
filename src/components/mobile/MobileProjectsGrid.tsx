import type { WorkspaceEntry } from "../../types";
import type { DigitalHuman } from "../../types";

interface props {
  projects: WorkspaceEntry[];
  digitalHumans: DigitalHuman[];
  onOpenProject: (path: string) => void;
}

export default function MobileProjectsGrid({ projects, digitalHumans, onOpenProject }: props) {
  return (
    <div className="mobile-card-grid">
      {projects.map((project) => {
        const members = digitalHumans.filter((human) => (human.projectPath ?? "") === (project.path || "")).length;
        return (
          <button
            key={project.path || "default"}
            type="button"
            className="mobile-project-card"
            onClick={() => onOpenProject(project.path || "")}
          >
            <strong>{project.name || "默认工作区"}</strong>
            <span>{members > 0 ? `${members} 个协作数字人` : "暂无协作数字人"}</span>
            <div className="chev">›</div>
          </button>
        );
      })}
    </div>
  );
}
