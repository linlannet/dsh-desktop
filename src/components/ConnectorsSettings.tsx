import { useCallback, useEffect, useState } from "react";
import {
  connectConnector,
  disconnectConnector,
  listConnectorAccounts,
  listConnectorAssessments,
  refreshConnector,
} from "../lib/agent-client";
import { native_invoke } from "../platform/native";
import { connection_base_url, type ConnectionProfile } from "../platform/connection";
import type { ConnectorAccountState, ConnectorAccountStatus, ConnectorAssessment } from "../types";

/**
 * 连接器账号设置（dsh-java 0.2.3），与 Web 端「扩展 → 连接器」对齐。
 * 品牌/预览/状态来自服务端；令牌只保存在服务端。OAuth 用系统浏览器打开。
 */

type ConnectorsSettingsProps = { serviceTarget: number | ConnectionProfile | null };

function stateLabel(state?: ConnectorAccountState): string {
  const map: Record<string, string> = {
    CONNECTED: "已连接",
    DISCONNECTED: "未连接",
    AUTHORIZATION_REQUIRED: "等待授权",
    EXPIRED: "授权已过期",
    ERROR: "连接异常",
  };
  return (state && map[state]) || state || "未知";
}

function stateClass(status?: ConnectorAccountStatus | null): string {
  if (status?.connected) return "online";
  if (status?.state === "ERROR" || status?.state === "EXPIRED") return "offline";
  return "muted";
}

/** 品牌图标：与 Web 端 icon() 中 8 个 connector* SVG 保持一致的线性风格。 */
function brandIcon(id: string): string {
  const paths: Record<string, string> = {
    feishu: "<path d='M8.5 5.5c-2.5 0-4.5 2-4.5 4.5 0 2.2 1.6 4 3.7 4.4l-1.2 3.6 3.6-2.1c.5.1 1 .1 1.4.1 2.5 0 4.5-2 4.5-4.5S13 5.5 10.5 5.5H8.5Z'/><path d='M16 13.5c2.2.2 3.9 2 3.9 4.2 0 1.1-.4 2.1-1.1 2.8l.6 1.8-1.9-1.1c-.4.1-.8.2-1.2.2-2.3 0-4.1-1.8-4.1-4s1.8-3.9 4.1-3.9h-1.3Z' opacity='.75'/>",
    wecom: "<path d='M8.8 5.5c-3 0-5.3 2.1-5.3 4.8 0 1.5.7 2.8 1.9 3.7L4.8 17l2.9-1.4c.7.2 1.4.3 2.2.3h.7'/><path d='M15.2 8.5c3 0 5.3 2.1 5.3 4.8 0 1.5-.7 2.8-1.9 3.7l.6 3-2.9-1.4c-.5.1-1 .2-1.6.2-3 0-5.3-2.1-5.3-4.8s2.3-5.5 5.8-5.5Z'/><path d='M9.5 10.2h.01M14.5 12.8h.01' stroke-width='2'/>",
    dingtalk: "<path d='M5 14.5c2.5-4.5 5.2-7 8.2-8.5-.8 2-1.2 3.8-1.2 5.4 3.8-2.2 6.4-2.6 7.5-2.2-3 2.4-5.3 4.9-6.8 7.5 3.5-.5 5.6.2 6.3 1.1-2.8 1.5-6.4 2-10.5 1.1C5.6 18 4.3 16.5 5 14.5Z'/>",
    notion: "<rect x='5' y='4' width='14' height='16' rx='2'/><path d='M9 8.5v7M9 8.5l5.5 6M14 9.5v6.5'/>",
    linear: "<circle cx='12' cy='12' r='8'/><path d='M6.8 16.3 16.3 6.8M8.5 19.2 19.2 8.5M5 12.8 12.8 5' opacity='.75'/>",
    "tencent-docs": "<path d='M7 3.5h6.5L18 8v12.5H7a1.5 1.5 0 0 1-1.5-1.5V5A1.5 1.5 0 0 1 7 3.5Z'/><path d='M13 3.8V8h4.5M8.5 12h7M8.5 15.5h7'/>",
    "tencent-meeting": "<rect x='3.5' y='6.5' width='12' height='11' rx='2.5'/><path d='M15.5 10.5 20 8v8l-4.5-2.5v-3Z'/>",
  };
  return paths[id] || "<circle cx='12' cy='12' r='4'/><path d='M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3M6 6l2 2M16 16l2 2M18 6l-2 2M8 16l-2 2'/>";
}

function BrandGlyph({ id, color }: { id: string; color: string }) {
  return (
    <span className="conn-brand" style={{ background: color }} aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" dangerouslySetInnerHTML={{ __html: brandIcon(id) }} />
    </span>
  );
}

export default function ConnectorsSettings({ serviceTarget }: ConnectorsSettingsProps) {
  const [assessments, setAssessments] = useState<ConnectorAssessment[]>([]);
  const [accounts, setAccounts] = useState<ConnectorAccountStatus[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [notice, setNotice] = useState("");

  // 统一按 agent-client 的解析规则取服务端地址：number → http://127.0.0.1:<port>；profile → profile.base_url
  const baseUrl = serviceTarget != null ? connection_base_url(serviceTarget) : "";

  const load = useCallback(async () => {
    if (serviceTarget == null) return;
    setLoading(true);
    setError("");
    try {
      const [a, s] = await Promise.all([
        listConnectorAssessments(serviceTarget),
        listConnectorAccounts(serviceTarget),
      ]);
      setAssessments(Array.isArray(a) ? a : []);
      setAccounts(Array.isArray(s) ? s : []);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "读取连接器失败");
    } finally {
      setLoading(false);
    }
  }, [serviceTarget]);

  useEffect(() => { void load(); }, [load]);

  const upsert = (next: ConnectorAccountStatus) => {
    setAccounts((current) => [...current.filter((a) => a.connectorId !== next.connectorId), next]);
  };

  const runAction = async (connectorId: string, action: "connect" | "disconnect" | "refresh") => {
    if (serviceTarget == null || busyId) return;
    setBusyId(connectorId);
    setNotice("");
    try {
      const next = action === "connect"
        ? await connectConnector(serviceTarget, connectorId)
        : action === "disconnect"
          ? await disconnectConnector(serviceTarget, connectorId)
          : await refreshConnector(serviceTarget, connectorId);
      upsert(next);
      if (action === "connect" && next.state === "AUTHORIZATION_REQUIRED" && next.authorizationUrl) {
        let target: URL;
        // 相对 URL 以服务端 base 解析；绝对 URL 原样保留（与 Web 端 new URL(url, origin) 语义一致）
        try { target = new URL(next.authorizationUrl, baseUrl || undefined); }
        catch { throw new Error("授权地址格式无效"); }
        if (target.protocol !== "https:" && target.protocol !== "http:") throw new Error("授权地址协议不受支持");
        await native_invoke("open_external", { url: target.toString() });
        setNotice("已打开系统浏览器进行授权，完成后回来刷新状态。");
        return;
      }
      setNotice(action === "disconnect" ? "连接器已断开" : `操作完成：${stateLabel(next.state)}`);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "连接器操作失败");
    } finally {
      setBusyId(null);
    }
  };

  const colors: Record<string, string> = {
    feishu: "#3370ff", wecom: "#07c160", dingtalk: "#1677ff", notion: "#292929",
    linear: "#5e6ad2", "tencent-docs": "#2b6de5", "tencent-meeting": "#2563eb",
  };

  return (
    <div className="conn-root">
      <div className="conn-toolbar">
        <div>
          <div className="conn-title">连接器账号</div>
          <div className="conn-desc">品牌、功能预览与连接状态由服务端提供；令牌仅保存在服务端。OAuth 授权会打开系统浏览器。</div>
        </div>
        <button type="button" className="ghost-action compact" onClick={() => void load()} disabled={loading || serviceTarget == null}>
          {loading ? "加载中…" : "刷新"}
        </button>
      </div>
      {error ? <div className="account-msg err">{error}</div> : null}
      {notice ? <div className="account-msg ok">{notice}</div> : null}

      <div className="set-section-label">可用连接器</div>
      {loading && assessments.length === 0 ? (
        <section className="set-card"><div className="conn-empty">正在加载连接器…</div></section>
      ) : assessments.length === 0 ? (
        <section className="set-card"><div className="conn-empty">暂无连接器评估信息</div></section>
      ) : (
        <div className="conn-grid">
          {assessments.map((item) => {
            const account = accounts.find((a) => a.connectorId === item.connectorId) ?? null;
            const previews = item.featurePreviews?.["zh-CN"] || item.featurePreviews?.["en-US"] || [];
            return (
              <section className="set-card conn-card" key={item.connectorId}>
                <div className="conn-card-head">
                  <BrandGlyph id={item.connectorId} color={colors[item.connectorId] || "#5570f1"} />
                  <div className="conn-card-meta">
                    <strong>{item.displayName || item.connectorId}</strong>
                    <span>{item.connectorId} · {item.upstreamForm || ""}</span>
                  </div>
                  {item.decision ? <span className="status-chip muted">{item.decision}</span> : null}
                </div>
                {previews.length ? (
                  <ul className="conn-preview">{previews.map((text, idx) => <li key={idx}>{text}</li>)}</ul>
                ) : null}
                {item.javaStrategy ? <div className="conn-strategy">{item.javaStrategy}</div> : null}
                <div className="conn-card-foot">
                  <span className={`status-chip ${stateClass(account)}`}>
                    {account ? stateLabel(account.state) : "提供方未注册"}
                  </span>
                  {account?.expiresAt ? <span className="conn-expiry">到期：{account.expiresAt}</span> : null}
                </div>
                {account?.diagnostic ? (
                  <div className="account-msg err">
                    {account.diagnostic.code} · {account.diagnostic.message}
                    {account.diagnostic.retryable ? "（可重试）" : ""}
                  </div>
                ) : null}
                <div className="account-actions">
                  <button
                    type="button"
                    className="primary-action compact"
                    disabled={!account || busyId === item.connectorId || serviceTarget == null}
                    title={account ? undefined : "请先由插件注册账号提供方"}
                    onClick={() => void runAction(item.connectorId, "connect")}
                  >
                    {account?.connected ? "重新授权" : "连接"}
                  </button>
                  {account && account.state !== "DISCONNECTED" ? (
                    <button type="button" className="ghost-action compact" disabled={busyId === item.connectorId || serviceTarget == null}
                      onClick={() => void runAction(item.connectorId, "disconnect")}>断开</button>
                  ) : null}
                  {account?.connected ? (
                    <button type="button" className="ghost-action compact" disabled={busyId === item.connectorId || serviceTarget == null}
                      onClick={() => void runAction(item.connectorId, "refresh")}>刷新令牌</button>
                  ) : null}
                </div>
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}
