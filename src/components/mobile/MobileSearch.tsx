import { useState } from "react";
import type { WorkspaceEntry } from "../../types";
import type { DigitalHuman } from "../../types";

interface props {
  sessions: Array<{ title?: string; lastMessage?: string; sessionId?: string; agentId?: string }>;
  projects: WorkspaceEntry[];
  humans: DigitalHuman[];
  activeSessionId?: string;
  onSelectSession: (sessionId: string) => void;
  onOpenProjects: () => void;
}

export default function MobileSearch({
  sessions,
  projects,
  humans,
  activeSessionId,
  onSelectSession,
  onOpenProjects,
}: props) {
  const [query, set_query] = useState("");
  const q = query.trim().toLowerCase();

  const hit_sessions = q
    ? sessions.filter((s) => (s.title || "").toLowerCase().includes(q) || (s.lastMessage || "").toLowerCase().includes(q)).slice(0, 8)
    : [];
  const hit_projects = q
    ? projects.filter((p) => (p.name || "").toLowerCase().includes(q) || (p.path || "").toLowerCase().includes(q)).slice(0, 8)
    : [];
  const hit_humans = q
    ? humans.filter((h) => h.displayName.toLowerCase().includes(q)).slice(0, 8)
    : [];

  return (
    <div className="mobile-search-page">
      <div className="mobile-search">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none">
          <circle cx="11" cy="11" r="7" stroke="currentColor" strokeWidth="2" />
          <path d="M16.5 16.5L21 21" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
        </svg>
        <input
          value={query}
          placeholder="搜索会话、项目、数字人"
          onChange={(event) => set_query(event.target.value)}
        />
      </div>
      {!q ? (
        <>
          <div className="mobile-list-group-label">分类</div>
          <div className="mobile-list-group">
            <div className="mobile-list-row"><div className="mobile-row-icon">会</div><div className="mobile-row-main"><strong>会话</strong></div><div className="chev">›</div></div>
            <div className="mobile-list-row" onClick={onOpenProjects}><div className="mobile-row-icon">项</div><div className="mobile-row-main"><strong>项目</strong></div><div className="chev">›</div></div>
            <div className="mobile-list-row" onClick={onOpenProjects}><div className="mobile-row-icon">人</div><div className="mobile-row-main"><strong>数字人</strong></div><div className="chev">›</div></div>
          </div>
          <div className="mobile-list-group-label">推荐</div>
          <div className="mobile-list-group">
            <div className="mobile-list-row"><div className="mobile-row-icon">荐</div><div className="mobile-row-main"><strong>试试新建一个对话</strong><span>输入任务，让数字人开始工作</span></div></div>
          </div>
        </>
      ) : (
        <>
          {hit_sessions.length > 0 ? (
            <>
              <div className="mobile-list-group-label">会话</div>
              <div className="mobile-list-group">
                {hit_sessions.map((session) => (
                  <button
                    key={session.sessionId || session.agentId || session.title}
                    type="button"
                    className={`mobile-list-row${session.sessionId === activeSessionId ? " active" : ""}`}
                    onClick={() => session.sessionId && onSelectSession(session.sessionId)}
                  >
                    <div className="mobile-row-main"><strong>{session.title || "未命名会话"}</strong><span>{session.lastMessage || ""}</span></div>
                  </button>
                ))}
              </div>
            </>
          ) : null}
          {hit_projects.length > 0 ? (
            <>
              <div className="mobile-list-group-label">项目</div>
              <div className="mobile-list-group">
                {hit_projects.map((project) => (
                  <div key={project.path || "default"} className="mobile-list-row" onClick={onOpenProjects}>
                    <div className="mobile-row-main"><strong>{project.name || "默认工作区"}</strong></div>
                    <div className="chev">›</div>
                  </div>
                ))}
              </div>
            </>
          ) : null}
          {hit_humans.length > 0 ? (
            <>
              <div className="mobile-list-group-label">数字人</div>
              <div className="mobile-list-group">
                {hit_humans.map((human) => (
                  <div key={human.id} className="mobile-list-row" onClick={onOpenProjects}>
                    <div className="mobile-row-main"><strong>{human.displayName}</strong></div>
                    <div className="chev">›</div>
                  </div>
                ))}
              </div>
            </>
          ) : null}
          {hit_sessions.length === 0 && hit_projects.length === 0 && hit_humans.length === 0 ? (
            <div className="mobile-empty">没有匹配结果</div>
          ) : null}
        </>
      )}
    </div>
  );
}
