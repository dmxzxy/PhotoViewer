import { useVirtualizer } from "@tanstack/react-virtual";
import { FolderOpen, ImageIcon, LoaderCircle } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { useSetFavorite } from "@/entities/photo/api/queries";
import type { Photo } from "@/entities/photo/model/types";
import { PhotoCard } from "@/entities/photo/ui/PhotoCard";
import { FolderImportButton } from "@/features/folder-import/ui/FolderImportButton";
import { useLibraryStore } from "@/features/library-state/model/libraryStore";
import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import { useCanEditMedia } from "@/features/server-connection/model/permissions";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";

const SIDE_PADDING = 24;
const TOP_PADDING = 22;
const COLUMN_GAP = 14;
const ROW_GAP = 20;
const CARD_META_HEIGHT = 52;

interface PhotoGridProps {
  photos: Photo[];
  totalCount: number;
  loading: boolean;
  hasLibrary: boolean;
  hasNextPage: boolean;
  loadingMore: boolean;
  onLoadMore: () => void;
}

export function PhotoGrid({
  photos,
  totalCount,
  loading,
  hasLibrary,
  hasNextPage,
  loadingMore,
  onLoadMore,
}: PhotoGridProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const [containerWidth, setContainerWidth] = useState(900);
  const thumbnailSize = useLibraryStore((state) => state.thumbnailSize);
  const selectedPhotoId = useLibraryStore((state) => state.selectedPhotoId);
  const selectPhoto = useLibraryStore((state) => state.selectPhoto);
  const openPreview = useLibraryStore((state) => state.openPreview);
  const favoriteMutation = useSetFavorite();
  const canEditMedia = useCanEditMedia();
  const mode = useServerConnectionStore((state) => state.mode);
  const remoteUser = useAuthSessionStore((state) => state.user);
  const emptyTitle = mode === "remote"
    ? remoteUser ? "团队媒体库为空" : "登录团队媒体库"
    : "建立你的本地媒体库";
  const emptyDescription = mode === "remote"
    ? remoteUser
      ? remoteUser.role === "admin"
        ? "导入服务端或 NAS 上的媒体文件夹，团队成员即可共同浏览。"
        : "请联系管理员在服务端导入媒体文件夹。"
      : "请在左侧输入服务端账号后登录。"
    : "选择一个媒体文件夹，PhotoViewer 会在本机为照片和视频建立快速索引。";

  useLayoutEffect(() => {
    const element = scrollRef.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => setContainerWidth(entry.contentRect.width));
    observer.observe(element);
    setContainerWidth(element.clientWidth);
    return () => observer.disconnect();
  }, []);

  const layout = useMemo(() => {
    const contentWidth = Math.max(1, containerWidth - SIDE_PADDING * 2);
    const columnCount = Math.max(
      1,
      Math.floor((contentWidth + COLUMN_GAP) / (thumbnailSize + COLUMN_GAP)),
    );
    const itemWidth = (contentWidth - COLUMN_GAP * (columnCount - 1)) / columnCount;
    const rowHeight = itemWidth * 0.75 + CARD_META_HEIGHT + ROW_GAP;
    return { columnCount, rowHeight };
  }, [containerWidth, thumbnailSize]);
  const rowCount = Math.ceil(photos.length / layout.columnCount);
  const rowVirtualizer = useVirtualizer({
    count: rowCount,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => layout.rowHeight,
    overscan: 3,
  });

  useEffect(() => rowVirtualizer.measure(), [layout.rowHeight, rowVirtualizer]);
  const virtualRows = rowVirtualizer.getVirtualItems();
  const lastVirtualRow = virtualRows[virtualRows.length - 1]?.index ?? -1;

  useEffect(() => {
    if (lastVirtualRow >= rowCount - 3 && hasNextPage && !loadingMore) onLoadMore();
  }, [hasNextPage, lastVirtualRow, loadingMore, onLoadMore, rowCount]);

  return (
    <div className="grid-scroll" ref={scrollRef}>
      {loading ? (
        <div className="photo-grid photo-grid--loading" aria-label="正在加载媒体">
          {Array.from({ length: 12 }, (_, index) => <div className="photo-skeleton" key={index} />)}
        </div>
      ) : !photos.length ? (
        <div className="empty-state">
          <div className="empty-state__icon">{hasLibrary ? <ImageIcon size={30} /> : <FolderOpen size={30} />}</div>
          <h2>{hasLibrary ? "没有匹配的媒体" : emptyTitle}</h2>
          <p>{hasLibrary ? "试试调整搜索词或筛选条件。" : emptyDescription}</p>
          {!hasLibrary && (mode === "local" || Boolean(remoteUser)) && <FolderImportButton />}
        </div>
      ) : (
        <div
          className="virtual-photo-grid"
          style={{ height: rowVirtualizer.getTotalSize() + TOP_PADDING * 2 + (loadingMore ? 38 : 0) }}
          aria-label={`媒体网格，共 ${totalCount} 个项目`}
        >
          {virtualRows.map((virtualRow) => {
            const start = virtualRow.index * layout.columnCount;
            const rowPhotos = photos.slice(start, start + layout.columnCount);
            return (
              <div
                className="virtual-photo-row"
                key={virtualRow.key}
                style={{
                  height: layout.rowHeight - ROW_GAP,
                  gridTemplateColumns: `repeat(${layout.columnCount}, minmax(0, 1fr))`,
                  transform: `translateY(${virtualRow.start + TOP_PADDING}px)`,
                }}
              >
                {rowPhotos.map((photo) => (
                  <PhotoCard
                    key={photo.id}
                    photo={photo}
                    selected={selectedPhotoId === photo.id}
                    onSelect={() => selectPhoto(photo.id)}
                    onOpen={() => openPreview(photo.id)}
                    onFavorite={() => favoriteMutation.mutate({ photo, favorite: !photo.favorite })}
                    canFavorite={canEditMedia}
                  />
                ))}
              </div>
            );
          })}
          {loadingMore && (
            <div className="grid-loading-more" aria-live="polite">
              <LoaderCircle className="spin" size={16} />正在加载更多媒体
            </div>
          )}
        </div>
      )}
    </div>
  );
}
