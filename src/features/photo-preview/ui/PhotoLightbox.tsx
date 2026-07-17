import { ChevronLeft, ChevronRight, Heart, Minus, Plus, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { usePhotoEdits, useSetFavorite } from "@/entities/photo/api/queries";
import { getMediaContentSrc } from "@/entities/photo/lib/mediaSource";
import type { Photo } from "@/entities/photo/model/types";
import { useLibraryStore } from "@/features/library-state/model/libraryStore";
import { useCanEditMedia } from "@/features/server-connection/model/permissions";
import { IconButton } from "@/shared/ui/IconButton";

interface PhotoLightboxProps {
  photos: Photo[];
  photo: Photo;
}

export function PhotoLightbox({ photos, photo }: PhotoLightboxProps) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const [zoom, setZoom] = useState(1);
  const openPreview = useLibraryStore((state) => state.openPreview);
  const favoriteMutation = useSetFavorite();
  const editsQuery = usePhotoEdits(photo);
  const canEditMedia = useCanEditMedia();
  const isVideo = photo.mediaType === "video";
  const currentIndex = photos.findIndex((item) => item.id === photo.id);
  const previous = currentIndex > 0 ? photos[currentIndex - 1] : undefined;
  const next = currentIndex >= 0 && currentIndex < photos.length - 1 ? photos[currentIndex + 1] : undefined;
  const operations = editsQuery.data?.[0]?.operations;
  const imageTransform = `scale(${zoom}) rotate(${operations?.rotation ?? 0}deg) scaleX(${operations?.flipHorizontal ? -1 : 1}) scaleY(${operations?.flipVertical ? -1 : 1})`;
  const crop = operations?.crop;
  const clipPath = crop
    ? `inset(${crop.y * 100}% ${(1 - crop.x - crop.width) * 100}% ${(1 - crop.y - crop.height) * 100}% ${crop.x * 100}%)`
    : undefined;

  useEffect(() => {
    setZoom(1);
    dialogRef.current?.focus();
  }, [photo.id]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") openPreview(null);
      if (event.key === "ArrowLeft" && previous && (!isVideo || event.shiftKey)) openPreview(previous.id);
      if (event.key === "ArrowRight" && next && (!isVideo || event.shiftKey)) openPreview(next.id);
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isVideo, next, openPreview, previous]);

  return (
    <div
      className="lightbox"
      role="dialog"
      aria-modal="true"
      aria-label={`预览 ${photo.name}`}
      tabIndex={-1}
      ref={dialogRef}
    >
      <div className="lightbox__topbar">
        <div>
          <strong>{photo.name}</strong>
          <span>{currentIndex + 1} / {photos.length}</span>
        </div>
        <div className="lightbox__tools">
          {!isVideo && (
            <>
              <IconButton label="缩小" disabled={zoom <= 0.5} onClick={() => setZoom((value) => Math.max(0.5, value - 0.25))}><Minus size={18} /></IconButton>
              <span>{Math.round(zoom * 100)}%</span>
              <IconButton label="放大" disabled={zoom >= 3} onClick={() => setZoom((value) => Math.min(3, value + 0.25))}><Plus size={18} /></IconButton>
            </>
          )}
          {canEditMedia && (
            <IconButton
              label={photo.favorite ? "取消收藏" : "收藏"}
              active={photo.favorite}
              onClick={() => favoriteMutation.mutate({ photo, favorite: !photo.favorite })}
            >
              <Heart size={18} fill={photo.favorite ? "currentColor" : "none"} />
            </IconButton>
          )}
          <IconButton label="关闭预览" onClick={() => openPreview(null)}><X size={20} /></IconButton>
        </div>
      </div>
      <div className={`lightbox__canvas ${isVideo ? "lightbox__canvas--video" : ""}`}>
        {isVideo ? (
          <video
            key={photo.id}
            src={getMediaContentSrc(photo)}
            controls
            autoPlay
            playsInline
            preload="metadata"
            aria-label={`播放 ${photo.name}`}
          >
            当前系统无法播放此视频格式。
          </video>
        ) : (
          <img src={getMediaContentSrc(photo)} alt={photo.name} style={{ transform: imageTransform, clipPath }} />
        )}
      </div>
      <IconButton className="lightbox__previous" label="上一张" disabled={!previous} onClick={() => previous && openPreview(previous.id)}><ChevronLeft size={25} /></IconButton>
      <IconButton className="lightbox__next" label="下一张" disabled={!next} onClick={() => next && openPreview(next.id)}><ChevronRight size={25} /></IconButton>
    </div>
  );
}
