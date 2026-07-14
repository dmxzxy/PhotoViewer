import { isTauri } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Eye, FolderSearch, Heart, ImageIcon, X } from "lucide-react";

import { useRemoveFromLibrary, useSetFavorite } from "@/entities/photo/api/queries";
import type { Photo } from "@/entities/photo/model/types";
import { useLibraryStore } from "@/features/library-state/model/libraryStore";
import { toPhotoSrc } from "@/shared/api/tauri";
import { formatBytes, formatDate } from "@/shared/lib/format";
import { IconButton } from "@/shared/ui/IconButton";

interface PhotoInspectorProps {
  photo?: Photo;
}

export function PhotoInspector({ photo }: PhotoInspectorProps) {
  const setInspectorOpen = useLibraryStore((state) => state.setInspectorOpen);
  const selectPhoto = useLibraryStore((state) => state.selectPhoto);
  const openPreview = useLibraryStore((state) => state.openPreview);
  const favoriteMutation = useSetFavorite();
  const removeMutation = useRemoveFromLibrary();

  return (
    <aside className="photo-inspector" aria-label="照片详情">
      <div className="inspector-header">
        <div>
          <strong>照片信息</strong>
          <span>{photo ? "已选择 1 项" : "未选择照片"}</span>
        </div>
        <IconButton label="关闭详情" onClick={() => setInspectorOpen(false)}><X size={17} /></IconButton>
      </div>

      {!photo ? (
        <div className="inspector-empty">
          <ImageIcon size={28} />
          <p>选择一张照片查看详细信息</p>
        </div>
      ) : (
        <>
          <div className="inspector-preview">
            <img src={toPhotoSrc(photo.path)} alt={photo.name} />
          </div>
          <div className="inspector-title">
            <strong title={photo.name}>{photo.name}</strong>
            <span>{photo.extension.toUpperCase()}</span>
          </div>
          <dl className="metadata-list">
            <div><dt>尺寸</dt><dd>{photo.width && photo.height ? `${photo.width} × ${photo.height}` : "未知"}</dd></div>
            <div><dt>文件大小</dt><dd>{formatBytes(photo.sizeBytes)}</dd></div>
            <div><dt>修改时间</dt><dd>{formatDate(photo.modifiedAt)}</dd></div>
            <div><dt>所在目录</dt><dd title={photo.directory}>{photo.directory}</dd></div>
          </dl>
          <div className="inspector-actions">
            <button type="button" onClick={() => openPreview(photo.id)}><Eye size={16} />预览</button>
            <button
              type="button"
              className={photo.favorite ? "is-active" : ""}
              onClick={() => favoriteMutation.mutate({ id: photo.id, favorite: !photo.favorite })}
            >
              <Heart size={16} fill={photo.favorite ? "currentColor" : "none"} />
              {photo.favorite ? "已收藏" : "收藏"}
            </button>
            <button
              type="button"
              onClick={() => {
                if (isTauri()) void revealItemInDir(photo.path);
              }}
            >
              <FolderSearch size={16} />在文件夹中显示
            </button>
          </div>
          <button
            type="button"
            className="remove-link"
            disabled={removeMutation.isPending}
            onClick={() => {
              removeMutation.mutate(photo.id, { onSuccess: () => selectPhoto(null) });
            }}
          >
            从图库索引中移除
          </button>
          <p className="safe-note">不会删除磁盘上的原始文件</p>
        </>
      )}
    </aside>
  );
}
