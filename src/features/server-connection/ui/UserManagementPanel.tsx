import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { LoaderCircle, UserPlus, Users, X } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";

import {
  createServerUser,
  listServerUsers,
  updateServerUserActive,
  updateServerUserRole,
} from "@/features/server-connection/api/usersApi";
import {
  type ServerRole,
  useAuthSessionStore,
} from "@/features/server-connection/model/authSessionStore";

const USERS_KEY = ["server-users"] as const;
const ROLE_LABEL = { admin: "管理员", editor: "编辑者", viewer: "只读者" } as const;

export function UserManagementPanel() {
  const client = useQueryClient();
  const currentUser = useAuthSessionStore((state) => state.user);
  const [open, setOpen] = useState(false);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState<ServerRole>("viewer");
  const usersQuery = useQuery({
    queryKey: USERS_KEY,
    queryFn: listServerUsers,
    enabled: open,
  });
  const refresh = () => client.invalidateQueries({ queryKey: USERS_KEY });
  const createMutation = useMutation({
    mutationFn: createServerUser,
    onSuccess: async () => {
      setUsername("");
      setPassword("");
      setRole("viewer");
      await refresh();
    },
  });
  const roleMutation = useMutation({
    mutationFn: ({ id, nextRole }: { id: number; nextRole: ServerRole }) => updateServerUserRole(id, nextRole),
    onSuccess: refresh,
  });
  const activeMutation = useMutation({
    mutationFn: ({ id, active }: { id: number; active: boolean }) => updateServerUserActive(id, active),
    onSuccess: refresh,
  });
  const error = createMutation.error ?? roleMutation.error ?? activeMutation.error ?? usersQuery.error;

  return (
    <>
      <button type="button" className="manage-users-button" onClick={() => setOpen(true)}>
        <Users size={12} />管理账号
      </button>
      {open && createPortal(
        <div className="modal-backdrop" role="presentation" onMouseDown={() => setOpen(false)}>
          <section
            className="user-management-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="user-management-title"
            onMouseDown={(event) => event.stopPropagation()}
          >
            <header>
              <div><h2 id="user-management-title">团队账号</h2><p>创建账号并分配最小必要权限。</p></div>
              <button type="button" aria-label="关闭账号管理" onClick={() => setOpen(false)}><X size={17} /></button>
            </header>
            <form
              className="create-user-form"
              onSubmit={(event) => {
                event.preventDefault();
                createMutation.mutate({ username: username.trim(), password, role });
              }}
            >
              <label>用户名<input value={username} minLength={3} maxLength={64} required onChange={(event) => setUsername(event.target.value)} /></label>
              <label>初始密码<input type="password" minLength={12} required autoComplete="new-password" value={password} onChange={(event) => setPassword(event.target.value)} /></label>
              <label>角色<select value={role} onChange={(event) => setRole(event.target.value as ServerRole)}>
                <option value="viewer">只读者</option><option value="editor">编辑者</option><option value="admin">管理员</option>
              </select></label>
              <button type="submit" disabled={createMutation.isPending || username.trim().length < 3 || password.length < 12}>
                {createMutation.isPending ? <LoaderCircle className="spin" size={14} /> : <UserPlus size={14} />}创建账号
              </button>
            </form>
            {error && <p className="user-management-error" role="alert">{error.message}</p>}
            <div className="user-account-list" aria-busy={usersQuery.isLoading}>
              {usersQuery.isLoading ? <p><LoaderCircle className="spin" size={14} />正在读取账号…</p> : usersQuery.data?.map((account) => {
                const isSelf = account.id === currentUser?.id;
                return (
                  <article key={account.id} className={!account.active ? "is-disabled" : ""}>
                    <div><strong>{account.username}{isSelf ? "（当前）" : ""}</strong><span>{account.active ? ROLE_LABEL[account.role] : "已停用"}</span></div>
                    <select
                      aria-label={`修改 ${account.username} 的角色`}
                      value={account.role}
                      disabled={isSelf || roleMutation.isPending}
                      onChange={(event) => roleMutation.mutate({ id: account.id, nextRole: event.target.value as ServerRole })}
                    >
                      <option value="viewer">只读者</option><option value="editor">编辑者</option><option value="admin">管理员</option>
                    </select>
                    <button
                      type="button"
                      disabled={isSelf || activeMutation.isPending}
                      onClick={() => activeMutation.mutate({ id: account.id, active: !account.active })}
                    >{account.active ? "停用" : "启用"}</button>
                  </article>
                );
              })}
            </div>
          </section>
        </div>,
        document.body,
      )}
    </>
  );
}
