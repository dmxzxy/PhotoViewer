import { useQueryClient } from "@tanstack/react-query";
import { CircleCheck, CircleX, Database, Laptop, LoaderCircle, LogOut } from "lucide-react";
import { useState } from "react";

import { photoKeys } from "@/entities/photo/api/queries";
import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import {
  type DataSourceMode,
  useServerConnectionStore,
} from "@/features/server-connection/model/serverConnectionStore";
import { loginToServer, logoutFromServer } from "@/shared/api/http";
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
  const setSession = useAuthSessionStore((state) => state.setSession);
  const clearSession = useAuthSessionStore((state) => state.clearSession);
  const [urlDraft, setUrlDraft] = useState(serverUrl);
  const [usernameDraft, setUsernameDraft] = useState(username);
  const [password, setPassword] = useState("");
  const [status, setStatus] = useState<ConnectionStatus>("idle");
  const [error, setError] = useState("");

  async function switchMode(nextMode: DataSourceMode) {
    await client.cancelQueries({ queryKey: photoKeys.all });
    setMode(nextMode);
    if (nextMode === "local") {
      clearSession();
      setStatus("idle");
    }
    client.removeQueries({ queryKey: photoKeys.all });
  }

  async function login(event: React.FormEvent) {
    event.preventDefault();
    setError("");
    setStatus("checking");
    setServerUrl(urlDraft);
    setUsername(usernameDraft);
    try {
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
    await client.removeQueries({ queryKey: photoKeys.all });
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
            <span>{ROLE_LABEL[user.role]}</span>
          </div>
          <button type="button" aria-label="退出团队服务端" title="退出登录" onClick={() => void logout()}>
            <LogOut size={13} />
          </button>
          <div className="connection-status is-online"><CircleCheck size={11} />已认证</div>
          {user.role === "admin" && <UserManagementPanel />}
        </div>
      ) : mode === "remote" ? (
        <form className="data-source-panel__fields" onSubmit={login}>
          <label htmlFor="server-url">服务地址</label>
          <input id="server-url" value={urlDraft} onChange={(event) => setUrlDraft(event.target.value)} />
          <label htmlFor="server-username">用户名</label>
          <input id="server-username" autoComplete="username" value={usernameDraft} onChange={(event) => setUsernameDraft(event.target.value)} />
          <label htmlFor="server-password">密码</label>
          <input id="server-password" type="password" autoComplete="current-password" value={password} onChange={(event) => setPassword(event.target.value)} />
          <button type="submit" className="data-source-login" disabled={status === "checking" || !password}>
            {status === "checking" && <LoaderCircle className="spin" size={11} />}
            登录团队库
          </button>
          {error && <p className="data-source-error" role="alert"><CircleX size={11} />{error}</p>}
        </form>
      ) : null}
    </section>
  );
}
