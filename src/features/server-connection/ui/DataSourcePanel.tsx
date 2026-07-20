import { useQueryClient } from "@tanstack/react-query";
import { CircleCheck, CircleX, Database, Home, Laptop, LoaderCircle, LogOut } from "lucide-react";
import { useEffect, useState } from "react";

import { photoKeys } from "@/entities/photo/api/queries";
import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import {
  type DataSourceMode,
  useServerConnectionStore,
} from "@/features/server-connection/model/serverConnectionStore";
import { getServerAuthConfig, loginToServer, logoutFromServer } from "@/shared/api/http";
import { UserManagementPanel } from "@/features/server-connection/ui/UserManagementPanel";

type ConnectionStatus = "idle" | "checking" | "online" | "offline";

const ROLE_LABEL = { admin: "管理员", editor: "编辑者", viewer: "只读者" } as const;

export function DataSourcePanel() {
  const client = useQueryClient();
  const mode = useServerConnectionStore((state) => state.mode);
  const serverUrl = useServerConnectionStore((state) => state.serverUrl);
  const username = useServerConnectionStore((state) => state.username);
  const setMode = useServerConnectionStore((state) => state.setMode);
  const setServerUrl = useServerConnectionStore((state) => state.setServerUrl);
  const setUsername = useServerConnectionStore((state) => state.setUsername);
  const user = useAuthSessionStore((state) => state.user);
  const authMode = useAuthSessionStore((state) => state.authMode);
  const setSession = useAuthSessionStore((state) => state.setSession);
  const setAccountMode = useAuthSessionStore((state) => state.setAccountMode);
  const setTrustedSession = useAuthSessionStore((state) => state.setTrustedSession);
  const resetAuth = useAuthSessionStore((state) => state.resetAuth);
  const [urlDraft, setUrlDraft] = useState(serverUrl);
  const [usernameDraft, setUsernameDraft] = useState(username);
  const [password, setPassword] = useState("");
  const [status, setStatus] = useState<ConnectionStatus>("idle");
  const [error, setError] = useState("");

  useEffect(() => {
    if (mode !== "remote" || authMode !== "unknown") return;
    let cancelled = false;
    setStatus("checking");
    setError("");
    void getServerAuthConfig(serverUrl)
      .then((config) => {
        if (cancelled) return;
        if (config.authMode === "trusted" && config.user) {
          setTrustedSession(config.user);
          setStatus("online");
          void client.invalidateQueries({ queryKey: photoKeys.all });
        } else {
          setAccountMode();
          setStatus("idle");
        }
      })
      .catch((reason) => {
        if (cancelled) return;
        setStatus("offline");
        setError(reason instanceof Error ? reason.message : String(reason));
      });
    return () => { cancelled = true; };
  }, [authMode, client, mode, serverUrl, setAccountMode, setTrustedSession]);

  async function switchMode(nextMode: DataSourceMode) {
    await client.cancelQueries({ queryKey: photoKeys.all });
    await client.cancelQueries({ queryKey: photoKeys.thumbnails });
    setMode(nextMode);
    if (nextMode === "local") {
      resetAuth();
      setStatus("idle");
    } else {
      resetAuth();
    }
    client.removeQueries({ queryKey: photoKeys.all });
    client.removeQueries({ queryKey: photoKeys.thumbnails });
  }

  async function connect(event: React.FormEvent) {
    event.preventDefault();
    setError("");
    setStatus("checking");
    setServerUrl(urlDraft);
    setUsername(usernameDraft);
    try {
      const config = await getServerAuthConfig(urlDraft);
      if (config.authMode === "trusted") {
        if (!config.user) throw new Error("家庭模式未初始化服务端用户");
        setTrustedSession(config.user);
        setStatus("online");
        await client.invalidateQueries({ queryKey: photoKeys.all });
        return;
      }
      setAccountMode();
      if (!password) {
        setStatus("idle");
        return;
      }
      const session = await loginToServer(usernameDraft, password);
      setSession(session.token, session.expiresAt, session.user);
      setPassword("");
      setStatus("online");
      await client.invalidateQueries({ queryKey: photoKeys.all });
    } catch (reason) {
      setStatus("offline");
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  }

  async function logout() {
    await logoutFromServer();
    setStatus("idle");
    client.removeQueries({ queryKey: photoKeys.all });
    client.removeQueries({ queryKey: photoKeys.thumbnails });
  }

  return (
    <section className="data-source-panel" aria-label="数据源设置">
      <div className="data-source-panel__modes">
        <button type="button" className={mode === "local" ? "is-active" : ""} onClick={() => void switchMode("local")}>
          <Laptop size={13} />本地
        </button>
        <button type="button" className={mode === "remote" ? "is-active" : ""} onClick={() => void switchMode("remote")}>
          <Database size={13} />服务端
        </button>
      </div>
      {mode === "remote" && user ? (
        <div className="session-summary">
          <div>
            <strong>{user.username}</strong>
            <span>{authMode === "trusted" ? "家庭可信模式" : ROLE_LABEL[user.role]}</span>
          </div>
          {authMode === "accounts" ? (
            <button type="button" aria-label="退出团队服务端" title="退出登录" onClick={() => void logout()}>
              <LogOut size={13} />
            </button>
          ) : <Home size={16} aria-hidden="true" />}
          <div className="connection-status is-online"><CircleCheck size={11} />{authMode === "trusted" ? "局域网免登录" : "已认证"}</div>
          {authMode === "accounts" && user.role === "admin" && <UserManagementPanel />}
        </div>
      ) : mode === "remote" ? (
        <form className="data-source-panel__fields" onSubmit={connect}>
          <label htmlFor="server-url">服务地址</label>
          <input id="server-url" value={urlDraft} onChange={(event) => setUrlDraft(event.target.value)} />
          {authMode === "accounts" && (
            <>
              <label htmlFor="server-username">用户名</label>
              <input id="server-username" autoComplete="username" value={usernameDraft} onChange={(event) => setUsernameDraft(event.target.value)} />
              <label htmlFor="server-password">密码</label>
              <input id="server-password" type="password" autoComplete="current-password" value={password} onChange={(event) => setPassword(event.target.value)} />
            </>
          )}
          <button type="submit" className="data-source-login" disabled={status === "checking" || (authMode === "accounts" && !password)}>
            {status === "checking" && <LoaderCircle className="spin" size={11} />}
            {authMode === "accounts" ? "登录团队库" : "连接服务端"}
          </button>
          {error && <p className="data-source-error" role="alert"><CircleX size={11} />{error}</p>}
        </form>
      ) : null}
    </section>
  );
}
