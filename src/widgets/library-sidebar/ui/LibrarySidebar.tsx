import { Folder, Heart, Images, Sparkles } from "lucide-react";

import type { LibraryRoot, LibraryStats } from "@/entities/photo/model/types";
import { useLibraryStore } from "@/features/library-state/model/libraryStore";
import { RecycleBinDialog } from "@/features/recycle-bin/ui/RecycleBinDialog";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";
import { DataSourcePanel } from "@/features/server-connection/ui/DataSourcePanel";
import { formatBytes } from "@/shared/lib/format";

interface LibrarySidebarProps {
  stats?: LibraryStats;
  roots: LibraryRoot[];
}

export function LibrarySidebar({ stats, roots }: LibrarySidebarProps) {
  const favoritesOnly = useLibraryStore((state) => state.favoritesOnly);
  const activeRoot = useLibraryStore((state) => state.activeRoot);
  const setFavoritesOnly = useLibraryStore((state) => state.setFavoritesOnly);
  const setActiveRoot = useLibraryStore((state) => state.setActiveRoot);
  const sourceMode = useServerConnectionStore((state) => state.mode);

  return (
    <aside className="library-sidebar" aria-label="媒体库导航">
      <div className="brand">
        <div className="brand__mark"><Sparkles size={18} /></div>
        <div>
          <strong>PhotoViewer</strong>
          <span>{sourceMode === "remote" ? "团队媒体库" : "本地媒体库"}</span>
        </div>
      </div>

      <nav className="sidebar-nav">
        <p className="sidebar-label">媒体库</p>
        <button
          type="button"
          className={`sidebar-item ${!favoritesOnly && !activeRoot ? "is-active" : ""}`}
          onClick={() => {
            setFavoritesOnly(false);
            setActiveRoot(null);
          }}
        >
          <Images size={17} />
          <span>所有媒体</span>
          <small>{stats?.totalCount ?? 0}</small>
        </button>
        <button
          type="button"
          className={`sidebar-item ${favoritesOnly ? "is-active" : ""}`}
          onClick={() => setFavoritesOnly(true)}
        >
          <Heart size={17} />
          <span>收藏</span>
          <small>{stats?.favoriteCount ?? 0}</small>
        </button>

        <p className="sidebar-label sidebar-label--folders">文件夹</p>
        <div className="sidebar-folders">
          {roots.map((root) => (
            <button
              type="button"
              className={`sidebar-item ${activeRoot === root.path ? "is-active" : ""}`}
              key={root.path}
              title={root.path}
              onClick={() => setActiveRoot(root.path)}
            >
              <Folder size={17} />
              <span>{root.name}</span>
              <small>{root.photoCount}</small>
            </button>
          ))}
          {!roots.length && <p className="sidebar-empty">导入文件夹后会显示在这里</p>}
        </div>
      </nav>

      <DataSourcePanel />
      <RecycleBinDialog />
      <div className="library-summary">
        <span>{sourceMode === "remote" ? "服务端媒体库" : "本地媒体库"}</span>
        <strong>{formatBytes(stats?.totalSizeBytes ?? 0)}</strong>
        <div className="summary-track"><span style={{ width: stats?.totalCount ? "68%" : "0%" }} /></div>
        <small>{stats?.folderCount ?? 0} 个目录，{sourceMode === "remote" ? "由服务端统一管理" : "仅保存在本机"}</small>
      </div>
    </aside>
  );
}
