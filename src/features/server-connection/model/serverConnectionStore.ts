import { create } from "zustand";
import { persist } from "zustand/middleware";

export type DataSourceMode = "local" | "remote";

interface ServerConnectionState {
  mode: DataSourceMode;
  serverUrl: string;
  username: string;
  setMode: (mode: DataSourceMode) => void;
  setServerUrl: (serverUrl: string) => void;
  setUsername: (username: string) => void;
}

function normalizeServerUrl(value: string) {
  return value.trim().replace(/\/+$/, "") || "http://127.0.0.1:8787";
}

export const useServerConnectionStore = create<ServerConnectionState>()(
  persist(
    (set) => ({
      mode: "local",
      serverUrl: "http://127.0.0.1:8787",
      username: "admin",
      setMode: (mode) => set({ mode }),
      setServerUrl: (serverUrl) => set({ serverUrl: normalizeServerUrl(serverUrl) }),
      setUsername: (username) => set({ username: username.trim() || "admin" }),
    }),
    { name: "photoviewer-server-connection" },
  ),
);

export function getServerConnection() {
  return useServerConnectionStore.getState();
}

export function getDataSourceKey() {
  const { mode, serverUrl } = getServerConnection();
  return mode === "remote" ? `remote:${serverUrl}` : "local";
}
