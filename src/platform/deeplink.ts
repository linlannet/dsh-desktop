/** 平台深链接入：Tauri 桌面/移动走 plugin-deep-link；浏览器或未声明 scheme 的环境安全降级为无深链。 */
export type deeplink_unlisten = () => void;

async function load_plugin(): Promise<typeof import("@tauri-apps/plugin-deep-link") | null> {
  try {
    return await import("@tauri-apps/plugin-deep-link");
  } catch {
    return null;
  }
}

/** 读取冷启动深链（应用由 dsh:// 拉起时非空）；不可用环境返回 []。 */
export async function deeplink_current(): Promise<string[]> {
  const plugin = await load_plugin();
  if (!plugin) return [];
  try {
    const current = await plugin.getCurrent();
    return current ?? [];
  } catch {
    return [];
  }
}

/** 订阅运行期深链；不可用环境返回 noop 退订函数。 */
export async function deeplink_subscribe(
  on_urls: (urls: string[]) => void,
): Promise<deeplink_unlisten> {
  const plugin = await load_plugin();
  if (!plugin) return () => undefined;
  try {
    return await plugin.onOpenUrl((urls) => on_urls(urls));
  } catch {
    return () => undefined;
  }
}
