import { isTauri } from "@tauri-apps/api/core";

import type {
  LibraryRoot,
  LibraryStats,
  PhotoFilter,
  PhotoPage,
  ScanSummary,
} from "@/entities/photo/model/types";
import { invokeCommand } from "@/shared/api/tauri";

const EMPTY_STATS: LibraryStats = {
  totalCount: 0,
  totalSizeBytes: 0,
  favoriteCount: 0,
  folderCount: 0,
  lastIndexedAt: 0,
};

export async function getPhotos(filter: PhotoFilter, offset: number, limit: number) {
  if (!isTauri()) return { items: [], total: 0 } as PhotoPage;
  return invokeCommand<PhotoPage>("list_photos", { filter, offset, limit });
}

export async function getLibraryRoots() {
  if (!isTauri()) return [] as LibraryRoot[];
  return invokeCommand<LibraryRoot[]>("list_library_roots");
}

export async function getLibraryStats() {
  if (!isTauri()) return EMPTY_STATS;
  return invokeCommand<LibraryStats>("library_stats");
}

export function scanDirectory(directory: string) {
  return invokeCommand<ScanSummary>("scan_directory", { directory });
}

export function setPhotoFavorite(id: number, favorite: boolean) {
  return invokeCommand<void>("set_favorite", { id, favorite });
}

export function removePhotoFromLibrary(id: number) {
  return invokeCommand<void>("remove_from_library", { id });
}

export function getPhotoThumbnail(path: string, modifiedAt: number) {
  return invokeCommand<string>("get_thumbnail", { path, modifiedAt });
}
