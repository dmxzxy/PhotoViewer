import { create } from "zustand";
import { persist } from "zustand/middleware";

import type { PhotoSort } from "@/entities/photo/model/types";

interface LibraryState {
  search: string;
  favoritesOnly: boolean;
  sortBy: PhotoSort;
  activeRoot: string | null;
  thumbnailSize: number;
  selectedPhotoId: number | null;
  previewPhotoId: number | null;
  inspectorOpen: boolean;
  setSearch: (search: string) => void;
  setFavoritesOnly: (value: boolean) => void;
  setSortBy: (value: PhotoSort) => void;
  setActiveRoot: (path: string | null) => void;
  setThumbnailSize: (size: number) => void;
  selectPhoto: (id: number | null) => void;
  openPreview: (id: number | null) => void;
  setInspectorOpen: (value: boolean) => void;
}

export const useLibraryStore = create<LibraryState>()(
  persist(
    (set) => ({
      search: "",
      favoritesOnly: false,
      sortBy: "newest",
      activeRoot: null,
      thumbnailSize: 220,
      selectedPhotoId: null,
      previewPhotoId: null,
      inspectorOpen: true,
      setSearch: (search) => set({ search }),
      setFavoritesOnly: (favoritesOnly) => set({ favoritesOnly, activeRoot: null }),
      setSortBy: (sortBy) => set({ sortBy }),
      setActiveRoot: (activeRoot) => set({ activeRoot, favoritesOnly: false }),
      setThumbnailSize: (thumbnailSize) => set({ thumbnailSize }),
      selectPhoto: (selectedPhotoId) => set({ selectedPhotoId }),
      openPreview: (previewPhotoId) => set({ previewPhotoId }),
      setInspectorOpen: (inspectorOpen) => set({ inspectorOpen }),
    }),
    {
      name: "photoviewer-ui",
      partialize: (state) => ({
        sortBy: state.sortBy,
        thumbnailSize: state.thumbnailSize,
        inspectorOpen: state.inspectorOpen,
      }),
    },
  ),
);
