import { useCallback, useEffect, useState } from "react";
import {
  create_pairing_code,
  list_devices,
  read_mobile_access,
  revoke_device,
  rotate_device,
  write_mobile_access,
  type device_view,
  type pairing_code,
} from "../lib/device_pairing";

/** 移动设备访问与配对管理（与 dsh-java 0.2.3 /api/devices 契约对齐）。 */
export default function MobileDevicesSettings({ servicePort }: { servicePort: number | null }) {
  const base_url = servicePort ? `http://127.0.0.1:${servicePort}` : "";
  const [enabled, set_enabled] = useState(false);
  const [devices, set_devices] = useState<device_view[]>([]);
  const [code, set_code] = useState<pairing_code | null>(null);
  const [remaining, set_remaining] = useState(0);
  const [busy, set_busy] = useState(false);
  const [error, set_error] = useState("");

  const refresh = useCallback(async () => {
    if (!base_url) return;
    try {
      const [access, list] = await Promise.all([
        read_mobile_access(base_url),
        list_devices(base_url),
      ]);
      set_enabled(Boolean(access));
      set_devices(list ?? []);
      set_error("");
    } catch (cause) {
      set_error(cause instanceof Error ? cause.message : "读取移动设备状态失败");
    }
  }, [base_url]);

  useEffect(() => { void refresh(); }, [refresh]);

  useEffect(() => {
    if (!code) return;
    const update = () => {
      const left = Math.max(0, Math.round((new Date(code.expiresAt).getTime() - Date.now()) / 1000));
      set_remaining(left);
      if (left <= 0) set_code(null);
    };
    update();
    const timer = window.setInterval(update, 1000);
    return () => window.clearInterval(timer);
  }, [code]);

  const toggle_access = async () => {
    if (!base_url) return;
    set_busy(true);
    try {
      const next = await write_mobile_access(base_url, !enabled);
      set_enabled(Boolean(next));
      if (!next) set_code(null);
      set_error("");
    } catch (cause) {
      set_error(cause instanceof Error ? cause.message : "切换失败");
    } finally {
      set_busy(false);
    }
  };

  const generate_code = async () => {
    if (!base_url) return;
    set_busy(true);
    try {
      set_code(await create_pairing_code(base_url));
      set_error("");
    } catch (cause) {
      set_error(cause instanceof Error ? cause.message : "生成配对码失败");
    } finally {
      set_busy(false);
    }
  };

  const remove_device = async (device_id: string) => {
    if (!base_url) return;
    if (!window.confirm("吊销后该设备需重新配对，确定继续？")) return;
    try {
      await revoke_device(base_url, device_id);
      await refresh();
    } catch (cause) {
      set_error(cause instanceof Error ? cause.message : "吊销失败");
    }
  };

  const rotate = async (device_id: string) => {
    if (!base_url) return;
    try {
      const result = await rotate_device(base_url, device_id);
      window.alert(`新凭据已签发，请在该设备上重新输入：${result.token.slice(0, 12)}…`);
      await refresh();
    } catch (cause) {
      set_error(cause instanceof Error ? cause.message : "轮换失败");
    }
  };

  return (
    <div className="mob-root">
      <div className="set-section-label">移动设备访问</div>
      <section className="set-card">
        <div className="set-row">
          <div className="set-row-main">
            <strong>允许移动设备连接</strong>
            <span>
              默认关闭。开启后可在手机端输入配对码连接本机 Agent；如需局域网访问，请以
              <code> --server.address=0.0.0.0 </code> 启动服务。
            </span>
          </div>
          <button
            type="button"
            className={`settings-mode-tab${enabled ? " active" : ""}`}
            disabled={busy || !base_url}
            onClick={() => void toggle_access()}
          >
            {enabled ? "已开启" : "已关闭"}
          </button>
        </div>
      </section>

      <div className="set-section-label">配对码</div>
      <section className="set-card">
        <div className="mob-code-row">
          <button
            type="button"
            className="ghost-action compact"
            disabled={busy || !enabled || !base_url}
            onClick={() => void generate_code()}
          >
            生成配对码
          </button>
          {code ? (
            <>
              <strong className="mob-code">{code.pairingCode}</strong>
              <span className="mob-code-timer">{remaining > 0 ? `${remaining}s 后过期` : "已过期"}</span>
            </>
          ) : (
            <span className="mob-code-timer">{enabled ? "生成后 10 分钟内有效，仅可使用一次" : "请先开启移动设备访问"}</span>
          )}
        </div>
      </section>

      <div className="set-section-label">已配对设备</div>
      <section className="set-card">
        {devices.length === 0 ? (
          <div className="mob-empty">暂无已配对设备</div>
        ) : (
          <table className="mob-table">
            <thead>
              <tr>
                <th>设备</th>
                <th>指纹</th>
                <th>配对时间</th>
                <th className="mob-actions-col">操作</th>
              </tr>
            </thead>
            <tbody>
              {devices.map((device) => (
                <tr key={device.deviceId}>
                  <td>{device.deviceName}</td>
                  <td className="mob-mono">{device.fingerprint.slice(0, 8)}…</td>
                  <td className="mob-mono">{device.createdAt.slice(0, 19)}</td>
                  <td className="mob-actions-col">
                    <button type="button" className="session-action-btn" title="轮换凭据" onClick={() => void rotate(device.deviceId)}>↻</button>
                    <button type="button" className="session-action-btn danger" title="吊销设备" onClick={() => void remove_device(device.deviceId)}>✕</button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      {error ? <p className="account-msg err">{error}</p> : null}
    </div>
  );
}
