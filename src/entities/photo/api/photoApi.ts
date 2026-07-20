import { Channel, isTauri } from "@tauri-apps/api/core";

import type {
  LibraryRoot,
  LibraryStats,
  Photo,
  PhotoEdit,
  PhotoEditOperations,
  PhotoFilter,
  PhotoPage,
  ScanProgress,
  ScanSummary,
} from "@/entities/photo/model/types";
import { getAuthSession, useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import { getServerConnection } from "@/features/server-connection/model/serverConnectionStore";
import { apiRequest, absoluteServerUrl } from "@/shared/api/http";
import { invokeCommand } from "@/shared/api/tauri";

const EMPTY_STATS: LibraryStats = {
  totalCount: 0,
  totalSizeBytes: 0,
  favoriteCount: 0,
  folderCount: 0,
  lastIndexedAt: 0,
};

function remoteMode() {
  return getServerConnection().mode === "remote";
}

export async function getPhotos(filter: PhotoFilter, offset: number, limit: number) {
  if (remoteMode()) {
    const params = new URLSearchParams({
      offset: String(offset),
      limit: String(limit),
      sortBy: filter.sortBy,
    });
    if (filter.search) params.set("search", filter.search);
    if (filter.favoritesOnly) params.set("favoritesOnly", "true");
    if (filter.root) params.set("root", filter.root);
    if (filter.mediaType !== "all") params.set("mediaType", filter.mediaType);
    return apiRequest<PhotoPage>(`/api/v1/media?${params}`);
  }
  if (!isTauri()) return { items: [], total: 0 } as PhotoPage;
  const page = await invokeCommand<PhotoPage>("list_photos", { filter, offset, limit });
  return { ...page, items: page.items.map((photo) => ({ ...photo, version: photo.version ?? 1 })) };
}

export async function getLibraryRoots() {
  if (remoteMode()) return apiRequest<LibraryRoot[]>("/api/v1/library/roots");
  if (!isTauri()) return [] as LibraryRoot[];
  return invokeCommand<LibraryRoot[]>("list_library_roots");
}

export async function getLibraryStats() {
  if (remoteMode()) return apiRequest<LibraryStats>("/api/v1/library/stats");
  if (!isTauri()) return EMPTY_STATS;
  return invokeCommand<LibraryStats>("library_stats");
}

export function scanDirectory(
  directory: string,
  onProgress: (progress: ScanProgress) => void,
) {
  if (remoteMode()) {
    return scanRemoteDirectory(directory, onProgress);
  }
  const progressChannel = new Channel<ScanProgress>();
  progressChannel.onmessage = onProgress;
  return invokeCommand<ScanSummary>("scan_directory", { directory, onProgress: progressChannel });
}

type RemoteImportEvent =
  | { type: "progress"; progress: ScanProgress }
  | {
    type: "completed";
    summary: {
      indexedCount: number;
      missingCount: number;
      skippedCount: number;
    };
  }
  | { type: "error"; message: string };

async function scanRemoteDirectory(
  directory: string,
  onProgress: (progress: ScanProgress) => void,
): Promise<ScanSummary> {
  const { serverUrl } = getServerConnection();
  const { token } = getAuthSession();
  const response = await fetch(`${serverUrl}/api/v1/library/roots/import-stream`, {
    method: "POST",
    headers: {
      Accept: "application/x-ndjson",
      "Content-Type": "application/json",
      "X-Request-Id": crypto.randomUUID(),
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify({ path: directory }),
  });
  if (!response.ok) {
    if (response.status === 401) useAuthSessionStore.getState().clearSession();
    let message = `服务端导入失败（HTTP ${response.status}）`;
    try {
      const error = await response.json() as { message?: string };
      if (error.message) message = error.message;
    } catch {
      // Keep the HTTP fallback message.
    }
    throw new Error(message);
  }
  if (!response.body) throw new Error("服务端未返回导入进度流");
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffer = "";
  let completed: Extract<RemoteImportEvent, { type: "completed" }> | undefined;
  while (true) {
    const { value, done } = await reader.read();
    buffer += decoder.decode(value, { stream: !done });
    let newline = buffer.indexOf("\n");
    while (newline >= 0) {
      const line = buffer.slice(0, newline).trim();
      buffer = buffer.slice(newline + 1);
      if (line) {
        const event = JSON.parse(line) as RemoteImportEvent;
        if (event.type === "progress") onProgress(event.progress);
        if (event.type === "error") throw new Error(event.message);
        if (event.type === "completed") completed = event;
      }
      newline = buffer.indexOf("\n");
    }
    if (done) break;
  }
  if (!completed) {
    throw new Error("导入进度连接已中断；服务端任务可能仍在继续，请稍后刷新媒体库");
  }
  return {
    indexedCount: completed.summary.indexedCount,
    removedCount: completed.summary.missingCount,
    skippedCount: completed.summary.skippedCount,
    root: directory,
  };
}

export function setPhotoFavorite(photo: Photo, favorite: boolean) {
  if (remoteMode()) {
    return apiRequest<Photo>(`/api/v1/media/${photo.id}/favorite`, {
      method: "PATCH",
      body: JSON.stringify({ favorite, expectedVersion: photo.version ?? 1 }),
    });
  }
  return invokeCommand<void>("set_favorite", { id: photo.id, favorite });
}

export function removePhotoFromLibrary(photo: Photo) {
  if (remoteMode()) {
    return apiRequest<Photo>(`/api/v1/media/${photo.id}/trash`, {
      method: "POST",
      body: JSON.stringify({ expectedVersion: photo.version ?? 1 }),
    });
  }
  return invokeCommand<void>("remove_from_library", { id: photo.id });
}

export function getTrashedPhotos(offset = 0, limit = 100) {
  if (!remoteMode()) return Promise.resolve({ items: [], total: 0 } as PhotoPage);
  return apiRequest<PhotoPage>(
    `/api/v1/media?trashedOnly=true&offset=${offset}&limit=${limit}&sortBy=newest`,
  );
}

export function restorePhotoFromTrash(photo: Photo) {
  if (!remoteMode()) return Promise.reject(new Error("本地媒体库没有团队回收站"));
  return apiRequest<Photo>(`/api/v1/media/${photo.id}/restore`, {
    method: "POST",
    body: JSON.stringify({ expectedVersion: photo.version ?? 1 }),
  });
}

export function getPhotoEdits(photo: Photo) {
  if (!remoteMode()) return Promise.resolve([] as PhotoEdit[]);
  return apiRequest<PhotoEdit[]>(`/api/v1/media/${photo.id}/edits`);
}

export function createPhotoEdit(
  photo: Photo,
  operations: PhotoEditOperations,
  note?: string,
) {
  if (!remoteMode()) return Promise.reject(new Error("本地媒体暂不支持版本化编辑"));
  return apiRequest<PhotoEdit>(`/api/v1/media/${photo.id}/edits`, {
    method: "POST",
    body: JSON.stringify({
      expectedVersion: photo.version ?? 1,
      operations,
      note: note?.trim() || null,
    }),
  });
}

export function getPhotoThumbnail(photo: Photo) {
  if (remoteMode()) {
    if (!photo.thumbnailUrl) return Promise.reject(new Error("该媒体没有服务端缩略图"));
    return Promise.resolve(absoluteServerUrl(photo.thumbnailUrl));
  }
  return invokeCommand<string>("get_thumbnail", {
    path: photo.path,
    modifiedAt: photo.modifiedAt,
    sizeBytes: photo.sizeBytes,
  });
}
