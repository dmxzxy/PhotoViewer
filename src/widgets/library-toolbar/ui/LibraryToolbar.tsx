import { Heart, Info, Search, SlidersHorizontal, X } from "lucide-react";

import type { PhotoSort } from "@/entities/photo/model/types";
import { FolderImportButton } from "@/features/folder-import/ui/FolderImportButton";
import { useLibraryStore } from "@/features/library-state/model/libraryStore";
import { IconButton } from "@/shared/ui/IconButton";

interface LibraryToolbarProps {
  resultCount: number;
  loading: boolean;
  title: string;
}

export function LibraryToolbar({ resultCount, loading, title }: LibraryToolbarProps) {
  const search = useLibraryStore((state) => state.search);
  const setSearch = useLibraryStore((state) => state.setSearch);
  const favoritesOnly = useLibraryStore((state) => state.favoritesOnly);
  const setFavoritesOnly = useLibraryStore((state) => state.setFavoritesOnly);
  const sortBy = useLibraryStore((state) => state.sortBy);
  const setSortBy = useLibraryStore((state) => state.setSortBy);
  const thumbnailSize = useLibraryStore((state) => state.thumbnailSize);
  const setThumbnailSize = useLibraryStore((state) => state.setThumbnailSize);
  const inspectorOpen = useLibraryStore((state) => state.inspectorOpen);
  const setInspectorOpen = useLibraryStore((state) => state.setInspectorOpen);

  return (
    <header className="library-toolbar">
      <div className="toolbar-heading">
        <h1>{title}</h1>
        <span>{loading ? "正在更新…" : `${resultCount} 张照片`}</span>
      </div>

      <div className="toolbar-actions">
        <div className="search-field">
          <Search size={17} aria-hidden="true" />
          <label className="sr-only" htmlFor="photo-search">搜索照片</label>
          <input
            id="photo-search"
            type="search"
            value={search}
            placeholder="搜索文件名或路径"
            onChange={(event) => setSearch(event.target.value)}
          />
          {search && (
            <button type="button" aria-label="清除搜索" onClick={() => setSearch("")}>
              <X size={15} />
            </button>
          )}
        </div>

        <IconButton
          label={favoritesOnly ? "显示所有照片" : "只看收藏"}
          active={favoritesOnly}
          onClick={() => setFavoritesOnly(!favoritesOnly)}
        >
          <Heart size={18} fill={favoritesOnly ? "currentColor" : "none"} />
        </IconButton>

        <label className="select-control" title="排序方式">
          <SlidersHorizontal size={16} />
          <span className="sr-only">排序方式</span>
          <select value={sortBy} onChange={(event) => setSortBy(event.target.value as PhotoSort)}>
            <option value="newest">最新</option>
            <option value="oldest">最早</option>
            <option value="name">名称</option>
            <option value="size">大小</option>
          </select>
        </label>

        <label className="size-control" title="缩略图大小">
          <span className="sr-only">缩略图大小</span>
          <input
            type="range"
            min="150"
            max="320"
            step="10"
            value={thumbnailSize}
            onChange={(event) => setThumbnailSize(Number(event.target.value))}
          />
        </label>

        <IconButton
          label={inspectorOpen ? "关闭详情" : "打开详情"}
          active={inspectorOpen}
          onClick={() => setInspectorOpen(!inspectorOpen)}
        >
          <Info size={18} />
        </IconButton>

        <FolderImportButton />
      </div>
    </header>
  );
}
