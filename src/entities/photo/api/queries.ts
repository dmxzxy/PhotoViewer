import {
  type InfiniteData,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";

import {
  getLibraryRoots,
  getLibraryStats,
  getPhotos,
  getPhotoThumbnail,
  removePhotoFromLibrary,
  setPhotoFavorite,
} from "@/entities/photo/api/photoApi";
import type {
  LibraryStats,
  Photo,
  PhotoFilter,
  PhotoPage,
} from "@/entities/photo/model/types";

const PHOTO_PAGE_SIZE = 240;

export const photoKeys = {
  all: ["photos"] as const,
  lists: ["photos", "list"] as const,
  list: (filter: PhotoFilter) => ["photos", "list", filter] as const,
  thumbnail: (photo: Photo) => ["photo-thumbnail", photo.id, photo.modifiedAt] as const,
  stats: ["photos", "stats"] as const,
  roots: ["photos", "roots"] as const,
};

export function usePhotos(filter: PhotoFilter) {
  return useInfiniteQuery({
    queryKey: photoKeys.list(filter),
    initialPageParam: 0,
    queryFn: ({ pageParam }) => getPhotos(filter, pageParam, PHOTO_PAGE_SIZE),
    getNextPageParam: (lastPage, pages) => {
      const loaded = pages.reduce((count, page) => count + page.items.length, 0);
      return loaded < lastPage.total ? loaded : undefined;
    },
  });
}

export function usePhotoThumbnail(photo: Photo) {
  return useQuery({
    queryKey: photoKeys.thumbnail(photo),
    queryFn: () => getPhotoThumbnail(photo.path, photo.modifiedAt),
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 30 * 60 * 1000,
    retry: 1,
  });
}

export function useLibraryStats() {
  return useQuery({ queryKey: photoKeys.stats, queryFn: getLibraryStats });
}

export function useLibraryRoots() {
  return useQuery({ queryKey: photoKeys.roots, queryFn: getLibraryRoots });
}

type PhotoPages = InfiniteData<PhotoPage, number>;

export function useSetFavorite() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ id, favorite }: { id: number; favorite: boolean }) =>
      setPhotoFavorite(id, favorite),
    onMutate: async ({ id, favorite }) => {
      await client.cancelQueries({ queryKey: photoKeys.lists });
      const snapshots = client.getQueriesData<PhotoPages>({ queryKey: photoKeys.lists });
      const stats = client.getQueryData<LibraryStats>(photoKeys.stats);

      for (const [key, data] of snapshots) {
        if (!data) continue;
        const filter = key[2] as PhotoFilter | undefined;
        let removed = 0;
        const pages = data.pages.map((page) => ({
          ...page,
          items: page.items
            .filter((photo) => {
              const shouldRemove = photo.id === id && Boolean(filter?.favoritesOnly) && !favorite;
              if (shouldRemove) removed += 1;
              return !shouldRemove;
            })
            .map((photo) => (photo.id === id ? { ...photo, favorite } : photo)),
        }));
        client.setQueryData<PhotoPages>(key, {
          ...data,
          pages: pages.map((page) => ({ ...page, total: page.total - removed })),
        });
      }

      if (stats) {
        client.setQueryData<LibraryStats>(photoKeys.stats, {
          ...stats,
          favoriteCount: Math.max(0, stats.favoriteCount + (favorite ? 1 : -1)),
        });
      }
      return { snapshots, stats };
    },
    onError: (_error, _variables, context) => {
      for (const [key, data] of context?.snapshots ?? []) client.setQueryData(key, data);
      if (context?.stats) client.setQueryData(photoKeys.stats, context.stats);
    },
    onSuccess: () => {
      void client.invalidateQueries({
        queryKey: photoKeys.lists,
        predicate: (query) => Boolean((query.queryKey[2] as PhotoFilter | undefined)?.favoritesOnly),
        refetchType: "none",
      });
    },
  });
}

export function useRemoveFromLibrary() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: removePhotoFromLibrary,
    onSuccess: () => client.invalidateQueries({ queryKey: photoKeys.all }),
  });
}
