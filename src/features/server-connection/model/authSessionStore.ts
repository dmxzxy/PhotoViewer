import { create } from "zustand";

export type ServerRole = "admin" | "editor" | "viewer";
export type ServerAuthMode = "unknown" | "trusted" | "accounts";

export interface ServerUser {
  id: number;
  username: string;
  role: ServerRole;
}

interface AuthSessionState {
  authMode: ServerAuthMode;
  sessionRevision: number;
  token: string | null;
  expiresAt: number | null;
  user: ServerUser | null;
  setSession: (token: string, expiresAt: number, user: ServerUser) => void;
  setAccountMode: () => void;
  setTrustedSession: (user: ServerUser) => void;
  clearSession: () => void;
  resetAuth: () => void;
}

export const useAuthSessionStore = create<AuthSessionState>((set) => ({
  authMode: "unknown",
  sessionRevision: 0,
  token: null,
  expiresAt: null,
  user: null,
  setSession: (token, expiresAt, user) => set((state) => ({
    authMode: "accounts",
    token,
    expiresAt,
    user,
    sessionRevision: state.sessionRevision + 1,
  })),
  setAccountMode: () => set((state) => ({
    authMode: "accounts",
    token: null,
    expiresAt: null,
    user: null,
    sessionRevision: state.sessionRevision + 1,
  })),
  setTrustedSession: (user) => set((state) => ({
    authMode: "trusted",
    token: null,
    expiresAt: null,
    user,
    sessionRevision: state.sessionRevision + 1,
  })),
  clearSession: () => set((state) => ({
    token: null,
    expiresAt: null,
    user: null,
    sessionRevision: state.sessionRevision + 1,
  })),
  resetAuth: () => set((state) => ({
    authMode: "unknown",
    token: null,
    expiresAt: null,
    user: null,
    sessionRevision: state.sessionRevision + 1,
  })),
}));

export function getAuthSession() {
  return useAuthSessionStore.getState();
}

export function canEditRemote() {
  const role = getAuthSession().user?.role;
  return role === "admin" || role === "editor";
}
