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
}

export interface PhotoFilter {
  search: string;
  favoritesOnly: boolean;
  sortBy: PhotoSort;
  root: string | null;
}

export interface PhotoPage {
  items: Photo[];
  total: number;
}

export type PhotoSort = "newest" | "oldest" | "name" | "size";

export interface LibraryRoot {
  path: string;
  name: string;
  addedAt: number;
  photoCount: number;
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
