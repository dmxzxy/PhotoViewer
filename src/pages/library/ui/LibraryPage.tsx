import { AlertCircle } from "lucide-react";
import { useCallback, useDeferredValue, useMemo } from "react";

import { useLibraryRoots, useLibraryStats, usePhotos } from "@/entities/photo/api/queries";
import { useLibraryStore } from "@/features/library-state/model/libraryStore";
import { PhotoLightbox } from "@/features/photo-preview/ui/PhotoLightbox";
import { LibrarySidebar } from "@/widgets/library-sidebar/ui/LibrarySidebar";
import { LibraryToolbar } from "@/widgets/library-toolbar/ui/LibraryToolbar";
import { PhotoGrid } from "@/widgets/photo-grid/ui/PhotoGrid";
import { PhotoInspector } from "@/widgets/photo-inspector/ui/PhotoInspector";

export function LibraryPage() {
  const search = useLibraryStore((state) => state.search);
  const favoritesOnly = useLibraryStore((state) => state.favoritesOnly);
  const sortBy = useLibraryStore((state) => state.sortBy);
  const activeRoot = useLibraryStore((state) => state.activeRoot);
  const mediaType = useLibraryStore((state) => state.mediaType);
  const selectedPhotoId = useLibraryStore((state) => state.selectedPhotoId);
  const previewPhotoId = useLibraryStore((state) => state.previewPhotoId);
  const inspectorOpen = useLibraryStore((state) => state.inspectorOpen);
  const deferredSearch = useDeferredValue(search);
  const filter = useMemo(
    () => ({ search: deferredSearch, favoritesOnly, sortBy, root: activeRoot, mediaType }),
    [activeRoot, deferredSearch, favoritesOnly, mediaType, sortBy],
  );
  const photosQuery = usePhotos(filter);
  const statsQuery = useLibraryStats();
  const rootsQuery = useLibraryRoots();
  const photos = useMemo(
    () => photosQuery.data?.pages.flatMap((page) => page.items) ?? [],
    [photosQuery.data],
  );
  const totalCount = photosQuery.data?.pages[0]?.total ?? 0;
  const roots = rootsQuery.data ?? [];
  const selectedPhoto = photos.find((photo) => photo.id === selectedPhotoId);
  const previewPhoto = photos.find((photo) => photo.id === previewPhotoId);
  const loadMore = useCallback(() => {
    void photosQuery.fetchNextPage();
  }, [photosQuery.fetchNextPage]);
  const rootName = roots.find((root) => root.path === activeRoot)?.name;
  const title = favoritesOnly
    ? "收藏"
    : rootName ?? (mediaType === "video" ? "视频" : mediaType === "image" ? "照片" : "所有媒体");

  return (
    <main className="app-shell">
      <LibrarySidebar stats={statsQuery.data} roots={roots} />
      <section className="library-main">
        <LibraryToolbar
          title={title}
          resultCount={totalCount}
          loading={photosQuery.isFetching && !photosQuery.isFetchingNextPage}
        />
        {photosQuery.isError ? (
          <div className="error-banner" role="alert"><AlertCircle size={18} />无法读取媒体库：{photosQuery.error.message}</div>
        ) : (
          <div className="library-body">
            <PhotoGrid
              photos={photos}
              totalCount={totalCount}
              loading={photosQuery.isLoading}
              hasLibrary={(statsQuery.data?.totalCount ?? 0) > 0}
              hasNextPage={photosQuery.hasNextPage}
              loadingMore={photosQuery.isFetchingNextPage}
              onLoadMore={loadMore}
            />
            {inspectorOpen && <PhotoInspector photo={selectedPhoto} />}
          </div>
        )}
      </section>
      {previewPhoto && <PhotoLightbox photos={photos} photo={previewPhoto} />}
    </main>
  );
}
