import { useMemo } from "react";

export interface mobile_list_session {
  title?: string;
  lastMessage?: string;
  updatedAt?: string;
  createdAt?: string;
  sessionId?: string;
  agentId?: string;
}

interface props {
  sessions: mobile_list_session[];
  pinnedSessionIds?: string[];
  activeSessionId?: string;
  onSelect: (sessionId: string) => void;
  onNewConversation: () => void;
}

function session_id(session: mobile_list_session): string {
  return session.sessionId || session.agentId || "";
}

function row_title(session: mobile_list_session): string {
  const raw = session.title || session.lastMessage || "";
  const trimmed = raw.trim().replace(/\s+/g, " ");
  if (!trimmed) return "未命名对话";
  return trimmed.length > 22 ? `${trimmed.slice(0, 22)}…` : trimmed;
}

/** WorkBuddy 式对话列表：顶部新建按钮 + 置顶区 + 紧凑任务行（无搜索/分组/头像）。 */
export default function MobileSessionList({
  sessions,
  pinnedSessionIds = [],
  activeSessionId,
  onSelect,
  onNewConversation,
}: props) {
  const pinned_set = new Set(pinnedSessionIds);
  const pinned = sessions.filter((session) => {
    const id = session_id(session);
    return Boolean(id) && pinned_set.has(id);
  });
  const rest = useMemo(
    () =>
      sessions.filter((session) => {
        const id = session_id(session);
        return !(id && pinned_set.has(id));
      }),
    [sessions, pinnedSessionIds],
  );

  const rows = (list: mobile_list_session[]) =>
    list.map((session) => {
      const id = session_id(session);
      const active = Boolean(id) && id === activeSessionId;
      return (
        <button
          key={id || `${session.title}-${session.updatedAt}`}
          type="button"
          className={`mobile-task-row${active ? " active" : ""}`}
          onClick={() => id && onSelect(id)}
        >
          <span className="mobile-task-title">{row_title(session)}</span>
        </button>
      );
    });

  return (
    <div className="mobile-session-list">
      <button type="button" className="mobile-new-btn" onClick={onNewConversation}>
        新建对话
      </button>
      {pinned.length > 0 ? (
        <>
          <div className="mobile-list-group-label">置顶</div>
          <div className="mobile-list-group">{rows(pinned)}</div>
        </>
      ) : null}
      {rest.length > 0 ? (
        <div className="mobile-list-group">{rows(rest)}</div>
      ) : (
        <div className="mobile-empty">还没有对话；点击上方按钮开始</div>
      )}
    </div>
  );
}
