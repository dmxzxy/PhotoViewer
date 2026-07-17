import type { ServerRole } from "@/features/server-connection/model/authSessionStore";
import { apiRequest } from "@/shared/api/http";

export interface ServerUserAccount {
  id: number;
  username: string;
  role: ServerRole;
  active: boolean;
  createdAt: number;
  updatedAt: number;
}

export function listServerUsers() {
  return apiRequest<ServerUserAccount[]>("/api/v1/users");
}

export function createServerUser(input: { username: string; password: string; role: ServerRole }) {
  return apiRequest<ServerUserAccount>("/api/v1/users", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function updateServerUserRole(id: number, role: ServerRole) {
  return apiRequest<ServerUserAccount>(`/api/v1/users/${id}/role`, {
    method: "PATCH",
    body: JSON.stringify({ role }),
  });
}

export function updateServerUserActive(id: number, active: boolean) {
  return apiRequest<ServerUserAccount>(`/api/v1/users/${id}/active`, {
    method: "PATCH",
    body: JSON.stringify({ active }),
  });
}
