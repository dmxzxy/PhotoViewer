import { useQueryClient } from "@tanstack/react-query";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";

import { photoKeys } from "@/entities/photo/api/queries";
import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";

export function LibrarySyncBridge() {
  const client = useQueryClient();
  const mode = useServerConnectionStore((state) => state.mode);
  const serverUrl = useServerConnectionStore((state) => state.serverUrl);
  const token = useAuthSessionStore((state) => state.token);
  const authMode = useAuthSessionStore((state) => state.authMode);
  const clearSession = useAuthSessionStore((state) => state.clearSession);

  useEffect(() => {
    if (mode !== "local" || !isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<{ changedCount: number }>("library-changed", () => {
      void client.invalidateQueries({ queryKey: photoKeys.all, refetchType: "active" });
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [client, mode]);

  useEffect(() => {
    if (mode !== "remote" || (authMode !== "trusted" && !token)) return;
    const controller = new AbortController();

    async function connect() {
      while (!controller.signal.aborted) {
        try {
          const response = await fetch(`${serverUrl}/api/v1/events`, {
            headers: token ? { Authorization: `Bearer ${token}` } : undefined,
            signal: controller.signal,
          });
          if (response.status === 401) {
            clearSession();
            return;
          }
          if (!response.ok || !response.body) throw new Error(`SSE HTTP ${response.status}`);
          const reader = response.body.getReader();
          const decoder = new TextDecoder();
          let buffer = "";
          while (!controller.signal.aborted) {
            const { value, done } = await reader.read();
            if (done) break;
            buffer += decoder.decode(value, { stream: true }).replace(/\r\n/g, "\n");
            let boundary = buffer.indexOf("\n\n");
            while (boundary >= 0) {
              const message = buffer.slice(0, boundary);
              buffer = buffer.slice(boundary + 2);
              if (message.includes("event: library-changed") || message.includes("event: resync")) {
                void client.invalidateQueries({ queryKey: photoKeys.all, refetchType: "active" });
              }
              boundary = buffer.indexOf("\n\n");
            }
          }
        } catch (error) {
          if (controller.signal.aborted) return;
        }
        await new Promise((resolve) => setTimeout(resolve, 2_000));
      }
    }
    void connect();
    return () => controller.abort();
  }, [authMode, clearSession, client, mode, serverUrl, token]);

  return null;
}
