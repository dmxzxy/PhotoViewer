export interface Photo {
  id: number;
  path: string;
  name: string;
  directory: string;
  extension: string;
  sizeBytes: number;
  width: number | null;
  height: number | null;
  modifiedAt: number;
  favorite: boolean;
  importedAt: number;
  mediaType: "image" | "video";
  version?: number;
  contentUrl?: string;
  thumbnailUrl?: string | null;
}

export interface CropRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PhotoEditOperations {
  rotation: 0 | 90 | 180 | 270;
  flipHorizontal: boolean;
  flipVertical: boolean;
  crop: CropRect | null;
}

export interface PhotoEdit {
  id: number;
  mediaId: number;
  revision: number;
  mediaVersion: number;
  operations: PhotoEditOperations;
  note: string | null;
  createdBy: number;
  createdAt: number;
}

export interface PhotoFilter {
  search: string;
  favoritesOnly: boolean;
  sortBy: PhotoSort;
  root: string | null;
  mediaType: MediaTypeFilter;
}

export interface PhotoPage {
  items: Photo[];
  total: number;
}

export type PhotoSort = "newest" | "oldest" | "name" | "size";
export type MediaTypeFilter = "all" | "image" | "video";

export interface LibraryRoot {
  id?: number;
  path: string;
  name: string;
  addedAt?: number;
  photoCount: number;
  online?: boolean;
  lastScanAt?: number;
}

export interface LibraryStats {
  totalCount: number;
  totalSizeBytes: number;
  favoriteCount: number;
  folderCount: number;
  lastIndexedAt: number;
}

export interface ScanSummary {
  indexedCount: number;
  removedCount: number;
  skippedCount: number;
  root: string;
}

export type ScanProgress =
  | { phase: "scanning"; discovered: number }
  | { phase: "indexing"; processed: number; total: number };
