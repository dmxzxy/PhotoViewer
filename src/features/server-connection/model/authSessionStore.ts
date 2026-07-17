import { create } from "zustand";

export type ServerRole = "admin" | "editor" | "viewer";

export interface ServerUser {
  id: number;
  username: string;
  role: ServerRole;
}

interface AuthSessionState {
  token: string | null;
  expiresAt: number | null;
  user: ServerUser | null;
  setSession: (token: string, expiresAt: number, user: ServerUser) => void;
  clearSession: () => void;
}

export const useAuthSessionStore = create<AuthSessionState>((set) => ({
  token: null,
  expiresAt: null,
  user: null,
  setSession: (token, expiresAt, user) => set({ token, expiresAt, user }),
  clearSession: () => set({ token: null, expiresAt: null, user: null }),
}));

export function getAuthSession() {
  return useAuthSessionStore.getState();
}

export function canEditRemote() {
  const role = getAuthSession().user?.role;
  return role === "admin" || role === "editor";
}
