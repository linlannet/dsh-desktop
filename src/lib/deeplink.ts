/** DSH 深链：`dsh://<route>?k=v`；只接受连接标识/配对码引用，拒绝凭据类参数。 */
export interface deeplink_target {
  route: string;
  params: Record<string, string>;
}

const FORBIDDEN = new Set([
  "token",
  "access_token",
  "refresh_token",
  "id_token",
  "secret",
  "password",
  "api_key",
  "authorization",
]);

/** 解析深链；含敏感参数或协议/路由非法时抛错。 */
export function parse_deeplink(raw: string): deeplink_target {
  const url = new URL(raw.trim());
  if (url.protocol !== "dsh:") {
    throw new Error(`仅支持 dsh:// 深链，收到 ${url.protocol}`);
  }
  const route = (url.hostname || url.pathname.replace(/^\/+/, "")).trim();
  if (!route) {
    throw new Error("深链缺少路由");
  }
  const params: Record<string, string> = {};
  for (const [key, value] of url.searchParams.entries()) {
    if (FORBIDDEN.has(key.toLowerCase())) {
      throw new Error(`深链包含敏感参数，已拒绝：${key}`);
    }
    params[key] = value;
  }
  return { route, params };
}
