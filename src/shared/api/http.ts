import { getServerConnection } from "@/features/server-connection/model/serverConnectionStore";
import { getAuthSession, useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";

interface ApiErrorBody {
  code?: string;
  message?: string;
}

export async function apiRequest<T>(path: string, init?: RequestInit): Promise<T> {
  const { serverUrl } = getServerConnection();
  const { token } = getAuthSession();
  const response = await fetch(`${serverUrl}${path}`, {
    ...init,
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      "X-Request-Id": crypto.randomUUID(),
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
      ...init?.headers,
    },
  });
  if (!response.ok) {
    let body: ApiErrorBody | undefined;
    try {
      body = await response.json() as ApiErrorBody;
    } catch {
      body = undefined;
    }
    if (response.status === 401) useAuthSessionStore.getState().clearSession();
    throw new Error(body?.message ?? `服务端请求失败（HTTP ${response.status}）`);
  }
  return response.json() as Promise<T>;
}

export function absoluteServerUrl(path: string) {
  if (/^https?:\/\//i.test(path)) return path;
  const base = `${getServerConnection().serverUrl}${path.startsWith("/") ? path : `/${path}`}`;
  const token = getAuthSession().token;
  if (!token) return base;
  return `${base}${base.includes("?") ? "&" : "?"}access_token=${encodeURIComponent(token)}`;
}

export interface LoginResponse {
  token: string;
  expiresAt: number;
  user: import("@/features/server-connection/model/authSessionStore").ServerUser;
}

export interface ServerAuthConfig {
  authMode: "trusted" | "accounts";
  user: import("@/features/server-connection/model/authSessionStore").ServerUser | null;
}

export async function getServerAuthConfig(serverUrl?: string) {
  const base = (serverUrl ?? getServerConnection().serverUrl).trim().replace(/\/+$/, "");
  const response = await fetch(`${base}/api/v1/auth/config`, {
    headers: { Accept: "application/json" },
  });
  if (!response.ok) throw new Error(`无法连接服务端（HTTP ${response.status}）`);
  return response.json() as Promise<ServerAuthConfig>;
}

export function loginToServer(username: string, password: string) {
  return apiRequest<LoginResponse>("/api/v1/auth/login", {
    method: "POST",
    body: JSON.stringify({ username, password }),
  });
}

export async function logoutFromServer() {
  try {
    await apiRequest<{ ok: boolean }>("/api/v1/auth/logout", { method: "POST" });
  } finally {
    useAuthSessionStore.getState().clearSession();
  }
}
