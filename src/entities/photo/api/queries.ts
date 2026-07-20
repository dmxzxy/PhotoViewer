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
  getPhotoEdits,
  getPhotos,
  getPhotoThumbnail,
  createPhotoEdit,
  removePhotoFromLibrary,
  setPhotoFavorite,
} from "@/entities/photo/api/photoApi";
import type {
  LibraryStats,
  Photo,
  PhotoEdit,
  PhotoEditOperations,
  PhotoFilter,
  PhotoPage,
} from "@/entities/photo/model/types";
import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";

const PHOTO_PAGE_SIZE = 240;

export const photoKeys = {
  all: ["photos"] as const,
  thumbnails: ["photo-thumbnail"] as const,
  lists: ["photos", "list"] as const,
  list: (source: string, filter: PhotoFilter) => ["photos", "list", source, filter] as const,
  thumbnail: (source: string, photo: Photo) => [
    "photo-thumbnail",
    source,
    photo.id,
    photo.modifiedAt,
    photo.sizeBytes,
    photo.version ?? 0,
    photo.thumbnailUrl ?? "",
  ] as const,
  stats: (source: string) => ["photos", "stats", source] as const,
  roots: (source: string) => ["photos", "roots", source] as const,
  edits: (source: string, photoId: number) => ["photos", "edits", source, photoId] as const,
};

function useDataSourceKey() {
  const mode = useServerConnectionStore((state) => state.mode);
  const serverUrl = useServerConnectionStore((state) => state.serverUrl);
  const userId = useAuthSessionStore((state) => state.user?.id);
  const sessionRevision = useAuthSessionStore((state) => state.sessionRevision);
  return mode === "remote"
    ? `remote:${serverUrl}:user:${userId ?? "anonymous"}:session:${sessionRevision}`
    : "local";
}

function useDataSourceEnabled() {
  const mode = useServerConnectionStore((state) => state.mode);
  const token = useAuthSessionStore((state) => state.token);
  const authMode = useAuthSessionStore((state) => state.authMode);
  return mode === "local" || authMode === "trusted" || Boolean(token);
}

export function usePhotos(filter: PhotoFilter) {
  const source = useDataSourceKey();
  const enabled = useDataSourceEnabled();
  return useInfiniteQuery({
    queryKey: photoKeys.list(source, filter),
    initialPageParam: 0,
    queryFn: ({ pageParam }) => getPhotos(filter, pageParam, PHOTO_PAGE_SIZE),
    getNextPageParam: (lastPage, pages) => {
      const loaded = pages.reduce((count, page) => count + page.items.length, 0);
      return loaded < lastPage.total ? loaded : undefined;
    },
    enabled,
  });
}

export function usePhotoThumbnail(photo: Photo) {
  const source = useDataSourceKey();
  const enabled = useDataSourceEnabled();
  return useQuery({
    queryKey: photoKeys.thumbnail(source, photo),
    queryFn: () => getPhotoThumbnail(photo),
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 30 * 60 * 1000,
    retry: 3,
    retryDelay: (attempt) => Math.min(250 * 2 ** attempt, 2_000),
    enabled: enabled && (photo.mediaType === "image" || source.startsWith("remote:")),
  });
}

export function usePhotoEdits(photo?: Photo) {
  const source = useDataSourceKey();
  const enabled = useDataSourceEnabled();
  return useQuery({
    queryKey: photoKeys.edits(source, photo?.id ?? 0),
    queryFn: () => getPhotoEdits(photo!),
    enabled: enabled && source.startsWith("remote:") && Boolean(photo),
  });
}

type CreateEditVariables = {
  photo: Photo;
  operations: PhotoEditOperations;
  note?: string;
};

export function useCreatePhotoEdit() {
  const client = useQueryClient();
  const source = useDataSourceKey();
  return useMutation<PhotoEdit, Error, CreateEditVariables>({
    mutationFn: ({ photo, operations, note }) => createPhotoEdit(photo, operations, note),
    onSuccess: (edit, { photo }) => {
      client.setQueriesData<PhotoPages>({ queryKey: photoKeys.lists }, (data) => {
        if (!data) return data;
        return {
          ...data,
          pages: data.pages.map((page) => ({
            ...page,
            items: page.items.map((item) => item.id === photo.id
              ? { ...item, version: edit.mediaVersion }
              : item),
          })),
        };
      });
      void client.invalidateQueries({ queryKey: photoKeys.edits(source, photo.id) });
    },
  });
}

export function useLibraryStats() {
  const source = useDataSourceKey();
  const enabled = useDataSourceEnabled();
  return useQuery({
    queryKey: photoKeys.stats(source),
    queryFn: getLibraryStats,
    enabled,
  });
}

export function useLibraryRoots() {
  const source = useDataSourceKey();
  const enabled = useDataSourceEnabled();
  return useQuery({
    queryKey: photoKeys.roots(source),
    queryFn: getLibraryRoots,
    enabled,
  });
}

type PhotoPages = InfiniteData<PhotoPage, number>;
type FavoriteVariables = { photo: Photo; favorite: boolean };
type FavoriteContext = {
  snapshots: Array<[readonly unknown[], PhotoPages | undefined]>;
  stats: LibraryStats | undefined;
  statsKey: readonly ["photos", "stats", string];
};

export function useSetFavorite() {
  const client = useQueryClient();
  const source = useDataSourceKey();
  return useMutation<Photo | void, Error, FavoriteVariables, FavoriteContext>({
    mutationFn: ({ photo, favorite }) =>
      setPhotoFavorite(photo, favorite),
    onMutate: async ({ photo: target, favorite }) => {
      const id = target.id;
      await client.cancelQueries({ queryKey: photoKeys.lists });
      const snapshots = client.getQueriesData<PhotoPages>({ queryKey: photoKeys.lists });
      const statsKey = photoKeys.stats(source);
      const stats = client.getQueryData<LibraryStats>(statsKey);

      for (const [key, data] of snapshots) {
        if (!data) continue;
        const filter = key[3] as PhotoFilter | undefined;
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
        client.setQueryData<LibraryStats>(statsKey, {
          ...stats,
          favoriteCount: Math.max(0, stats.favoriteCount + (favorite ? 1 : -1)),
        });
      }
      return { snapshots, stats, statsKey };
    },
    onError: (_error, _variables, context) => {
      for (const [key, data] of context?.snapshots ?? []) client.setQueryData(key, data);
      if (context?.stats) client.setQueryData(context.statsKey, context.stats);
    },
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: photoKeys.lists, refetchType: "active" });
      void client.invalidateQueries({
        queryKey: photoKeys.lists,
        predicate: (query) => Boolean((query.queryKey[3] as PhotoFilter | undefined)?.favoritesOnly),
        refetchType: "none",
      });
    },
  });
}

export function useRemoveFromLibrary() {
  const client = useQueryClient();
  return useMutation<Photo | void, Error, Photo>({
    mutationFn: removePhotoFromLibrary,
    onSuccess: () => client.invalidateQueries({ queryKey: photoKeys.all }),
  });
}
