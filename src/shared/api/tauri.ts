import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";

export async function invokeCommand<T>(command: string, args?: Record<string, unknown>) {
  if (!isTauri()) {
    throw new Error("此功能需要在 Tauri 桌面应用中运行");
  }
  return invoke<T>(command, args);
}

export function toPhotoSrc(path: string) {
  if (/^https?:\/\//i.test(path)) return path;
  return isTauri() ? convertFileSrc(path) : "";
}
