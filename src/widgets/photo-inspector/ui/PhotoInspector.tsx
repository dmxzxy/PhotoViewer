import { isTauri } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  Crop,
  Eye,
  FlipHorizontal,
  FlipVertical,
  FolderSearch,
  Heart,
  Images,
  RotateCcw,
  RotateCw,
  X,
} from "lucide-react";

import {
  useCreatePhotoEdit,
  usePhotoEdits,
  useRemoveFromLibrary,
  useSetFavorite,
} from "@/entities/photo/api/queries";
import { getMediaContentSrc } from "@/entities/photo/lib/mediaSource";
import type { Photo, PhotoEditOperations } from "@/entities/photo/model/types";
import { useLibraryStore } from "@/features/library-state/model/libraryStore";
import { useCanEditMedia, useIsRemoteMode } from "@/features/server-connection/model/permissions";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";
import { formatBytes, formatDate } from "@/shared/lib/format";
import { IconButton } from "@/shared/ui/IconButton";

interface PhotoInspectorProps {
  photo?: Photo;
}

const EMPTY_EDIT: PhotoEditOperations = {
  rotation: 0,
  flipHorizontal: false,
  flipVertical: false,
  crop: null,
};

function squareCrop(photo: Photo) {
  if (!photo.width || !photo.height) {
    return { x: 0.125, y: 0.125, width: 0.75, height: 0.75 };
  }
  if (photo.width > photo.height) {
    const width = photo.height / photo.width;
    return { x: (1 - width) / 2, y: 0, width, height: 1 };
  }
  const height = photo.width / photo.height;
  return { x: 0, y: (1 - height) / 2, width: 1, height };
}

export function PhotoInspector({ photo }: PhotoInspectorProps) {
  const setInspectorOpen = useLibraryStore((state) => state.setInspectorOpen);
  const selectPhoto = useLibraryStore((state) => state.selectPhoto);
  const openPreview = useLibraryStore((state) => state.openPreview);
  const favoriteMutation = useSetFavorite();
  const removeMutation = useRemoveFromLibrary();
  const editMutation = useCreatePhotoEdit();
  const editsQuery = usePhotoEdits(photo);
  const sourceMode = useServerConnectionStore((state) => state.mode);
  const canEditMedia = useCanEditMedia();
  const isRemote = useIsRemoteMode();
  const latestEdit = editsQuery.data?.[0];
  const operations: PhotoEditOperations = {
    rotation: latestEdit?.operations.rotation ?? 0,
    flipHorizontal: latestEdit?.operations.flipHorizontal ?? false,
    flipVertical: latestEdit?.operations.flipVertical ?? false,
    crop: latestEdit?.operations.crop ?? null,
  };
  const cropClip = operations.crop
    ? `inset(${operations.crop.y * 100}% ${(1 - operations.crop.x - operations.crop.width) * 100}% ${(1 - operations.crop.y - operations.crop.height) * 100}% ${operations.crop.x * 100}%)`
    : undefined;
  const editTransform = `rotate(${operations.rotation}deg) scaleX(${operations.flipHorizontal ? -1 : 1}) scaleY(${operations.flipVertical ? -1 : 1})`;

  function saveEdit(next: PhotoEditOperations, note: string) {
    if (!photo || editMutation.isPending) return;
    editMutation.mutate({ photo, operations: next, note });
  }

  return (
    <aside className="photo-inspector" aria-label="媒体详情">
      <div className="inspector-header">
        <div>
          <strong>媒体信息</strong>
          <span>{photo ? "已选择 1 项" : "未选择媒体"}</span>
        </div>
        <IconButton label="关闭详情" onClick={() => setInspectorOpen(false)}><X size={17} /></IconButton>
      </div>

      {!photo ? (
        <div className="inspector-empty">
          <Images size={28} />
          <p>选择照片或视频查看详细信息</p>
        </div>
      ) : (
        <>
          <div className="inspector-preview">
            {photo.mediaType === "video" ? (
              <video
                src={getMediaContentSrc(photo)}
                controls
                preload="metadata"
                aria-label={`播放 ${photo.name}`}
              />
            ) : (
              <img
                src={getMediaContentSrc(photo)}
                alt={photo.name}
                style={{ transform: editTransform, clipPath: cropClip }}
              />
            )}
          </div>
          <div className="inspector-title">
            <strong title={photo.name}>{photo.name}</strong>
            <span>{photo.extension.toUpperCase()}</span>
          </div>
          <dl className="metadata-list">
            <div><dt>类型</dt><dd>{photo.mediaType === "video" ? "视频" : "照片"}</dd></div>
            <div><dt>尺寸</dt><dd>{photo.width && photo.height ? `${photo.width} × ${photo.height}` : "未知"}</dd></div>
            <div><dt>文件大小</dt><dd>{formatBytes(photo.sizeBytes)}</dd></div>
            <div><dt>修改时间</dt><dd>{formatDate(photo.modifiedAt)}</dd></div>
            <div><dt>所在目录</dt><dd title={photo.directory}>{photo.directory}</dd></div>
          </dl>
          <div className="inspector-actions">
            <button type="button" onClick={() => openPreview(photo.id)}><Eye size={16} />预览</button>
            {canEditMedia && (
              <button
                type="button"
                className={photo.favorite ? "is-active" : ""}
                onClick={() => favoriteMutation.mutate({ photo, favorite: !photo.favorite })}
              >
                <Heart size={16} fill={photo.favorite ? "currentColor" : "none"} />
                {photo.favorite ? "已收藏" : "收藏"}
              </button>
            )}
            {sourceMode === "local" && (
              <button
                type="button"
                onClick={() => {
                  if (isTauri()) void revealItemInDir(photo.path);
                }}
              >
                <FolderSearch size={16} />在文件夹中显示
              </button>
            )}
          </div>
          {isRemote && photo.mediaType === "image" && (
            <section className="photo-editor" aria-label="非破坏性编辑">
              <div className="photo-editor__heading">
                <strong>非破坏性编辑</strong>
                <span>{latestEdit ? `修订 ${latestEdit.revision}` : "原始版本"}</span>
              </div>
              {canEditMedia ? (
                <div className="photo-edit-controls">
                  <button
                    type="button"
                    title="逆时针旋转 90°"
                    disabled={editMutation.isPending}
                    onClick={() => saveEdit({ ...operations, rotation: ((operations.rotation + 270) % 360) as PhotoEditOperations["rotation"] }, "逆时针旋转 90°")}
                  ><RotateCcw size={15} /><span>左转</span></button>
                  <button
                    type="button"
                    title="顺时针旋转 90°"
                    disabled={editMutation.isPending}
                    onClick={() => saveEdit({ ...operations, rotation: ((operations.rotation + 90) % 360) as PhotoEditOperations["rotation"] }, "顺时针旋转 90°")}
                  ><RotateCw size={15} /><span>右转</span></button>
                  <button
                    type="button"
                    title="水平翻转"
                    disabled={editMutation.isPending}
                    onClick={() => saveEdit({ ...operations, flipHorizontal: !operations.flipHorizontal }, "水平翻转")}
                  ><FlipHorizontal size={15} /><span>水平</span></button>
                  <button
                    type="button"
                    title="垂直翻转"
                    disabled={editMutation.isPending}
                    onClick={() => saveEdit({ ...operations, flipVertical: !operations.flipVertical }, "垂直翻转")}
                  ><FlipVertical size={15} /><span>垂直</span></button>
                  <button
                    type="button"
                    className={operations.crop ? "is-active" : ""}
                    title={operations.crop ? "取消裁剪" : "居中裁剪为正方形"}
                    disabled={editMutation.isPending}
                    onClick={() => saveEdit({ ...operations, crop: operations.crop ? null : squareCrop(photo) }, operations.crop ? "取消裁剪" : "居中方形裁剪")}
                  ><Crop size={15} /><span>{operations.crop ? "取消裁剪" : "方形"}</span></button>
                  <button
                    type="button"
                    disabled={editMutation.isPending || !latestEdit}
                    onClick={() => saveEdit(EMPTY_EDIT, "重置为原始显示")}
                  ><X size={15} /><span>重置</span></button>
                </div>
              ) : (
                <p className="photo-editor__readonly">只读账号可以查看编辑结果，但不能创建新修订。</p>
              )}
              {editMutation.isError && <p className="photo-editor__error" role="alert">{editMutation.error.message}</p>}
              <p className="photo-editor__safe">每次操作都会创建修订记录，原始文件保持不变。</p>
            </section>
          )}
          {canEditMedia && (
            <>
              <button
                type="button"
                className="remove-link"
                disabled={removeMutation.isPending}
                onClick={() => {
                  removeMutation.mutate(photo, { onSuccess: () => selectPhoto(null) });
                }}
              >
                {sourceMode === "remote" ? "移入团队回收站" : "从媒体库索引中移除"}
              </button>
              <p className="safe-note">
                {sourceMode === "remote" ? "仅逻辑隐藏并保留审计，原始文件不会删除" : "不会删除磁盘上的原始文件"}
              </p>
            </>
          )}
        </>
      )}
    </aside>
  );
}
