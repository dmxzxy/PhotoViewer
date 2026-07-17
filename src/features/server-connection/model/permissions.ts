import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";

export function useCanEditMedia() {
  const mode = useServerConnectionStore((state) => state.mode);
  const role = useAuthSessionStore((state) => state.user?.role);
  return mode === "local" || role === "admin" || role === "editor";
}

export function useIsRemoteMode() {
  return useServerConnectionStore((state) => state.mode) === "remote";
}
