import { Film, Heart, ImageOff, Play } from "lucide-react";
import { memo, useEffect, useState } from "react";

import { usePhotoThumbnail } from "@/entities/photo/api/queries";
import { getMediaContentSrc, getMediaThumbnailSrc } from "@/entities/photo/lib/mediaSource";
import type { Photo } from "@/entities/photo/model/types";
import { formatDate } from "@/shared/lib/format";

function VideoThumbnail({ photo, onError }: { photo: Photo; onError: () => void }) {
  const [ready, setReady] = useState(false);

  useEffect(() => setReady(false), [photo.modifiedAt, photo.path, photo.sizeBytes]);

  return (
    <div className="photo-card__video-frame">
      <video
        key={`${photo.id}-${photo.modifiedAt}`}
        className={`photo-card__video-thumbnail ${ready ? "is-ready" : ""}`}
        src={getMediaContentSrc(photo)}
        muted
        playsInline
        preload="metadata"
        aria-hidden="true"
        onLoadedMetadata={(event) => {
          const video = event.currentTarget;
          const position = Number.isFinite(video.duration) && video.duration > 0
            ? Math.min(1, Math.max(0.05, video.duration * 0.08))
            : 0.05;
          video.currentTime = position;
        }}
        onLoadedData={() => setReady(true)}
        onSeeked={() => setReady(true)}
        onError={onError}
      />
      {!ready && (
        <div className="photo-card__video-placeholder">
          <Film size={28} />
          <span>{photo.extension.toUpperCase()}</span>
        </div>
      )}
    </div>
  );
}

function withRetryVersion(source: string, attempt: number) {
  if (attempt === 0) return source;
  try {
    const url = new URL(source);
    url.searchParams.set("pvRetry", String(attempt));
    return url.toString();
  } catch {
    return `${source}${source.includes("?") ? "&" : "?"}pvRetry=${attempt}`;
  }
}

interface PhotoCardProps {
  photo: Photo;
  selected: boolean;
  onSelect: () => void;
  onOpen: () => void;
  onFavorite: () => void;
  canFavorite: boolean;
}

export const PhotoCard = memo(function PhotoCard({ photo, selected, onSelect, onOpen, onFavorite, canFavorite }: PhotoCardProps) {
  const [failed, setFailed] = useState(false);
  const [loadAttempt, setLoadAttempt] = useState(0);
  const [useContentFallback, setUseContentFallback] = useState(false);
  const [useVideoFallback, setUseVideoFallback] = useState(false);
  const thumbnailQuery = usePhotoThumbnail(photo);
  const isVideo = photo.mediaType === "video";
  const contentSource = getMediaContentSrc(photo);
  const thumbnailSource = thumbnailQuery.data
    ? getMediaThumbnailSrc(photo, thumbnailQuery.data)
    : !isVideo && thumbnailQuery.isError
      ? contentSource
      : "";
  const imageSource = useContentFallback ? contentSource : thumbnailSource;
  const displayedImageSource = imageSource ? withRetryVersion(imageSource, loadAttempt) : "";

  useEffect(() => {
    setFailed(false);
    setLoadAttempt(0);
    setUseContentFallback(false);
    setUseVideoFallback(false);
  }, [
    photo.id,
    photo.path,
    photo.modifiedAt,
    photo.sizeBytes,
    photo.version,
    photo.thumbnailUrl,
    thumbnailQuery.data,
  ]);

  function handleImageError() {
    if (loadAttempt < 2) {
      setLoadAttempt((attempt) => attempt + 1);
      return;
    }
    if (isVideo) {
      setUseVideoFallback(true);
      setLoadAttempt(0);
      return;
    }
    if (!useContentFallback && imageSource !== contentSource) {
      setUseContentFallback(true);
      setLoadAttempt(0);
      return;
    }
    setFailed(true);
  }

  function handleKeyDown(event: React.KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Enter") onOpen();
    if (event.key === " ") {
      event.preventDefault();
      onSelect();
    }
  }

  return (
    <article
      className={`photo-card ${selected ? "is-selected" : ""}`}
      role="button"
      tabIndex={0}
      aria-label={`${isVideo ? "播放视频" : "查看照片"} ${photo.name}`}
      onClick={onSelect}
      onDoubleClick={onOpen}
      onKeyDown={handleKeyDown}
    >
      <div className="photo-card__image-wrap">
        {failed ? (
          <div className="photo-card__fallback">
            <ImageOff size={24} />
            <span>无法预览</span>
          </div>
        ) : isVideo && useVideoFallback ? (
          <VideoThumbnail photo={photo} onError={() => setFailed(true)} />
        ) : isVideo && photo.thumbnailUrl && !imageSource ? (
          thumbnailQuery.isError ? (
            <VideoThumbnail photo={photo} onError={() => setFailed(true)} />
          ) : (
            <div className="photo-card__video-frame">
              <div className="photo-card__image-loading" aria-label="正在生成视频缩略图" />
            </div>
          )
        ) : isVideo && !imageSource ? (
          <VideoThumbnail photo={photo} onError={() => setFailed(true)} />
        ) : imageSource ? (
          <img
            className="photo-card__image"
            src={displayedImageSource}
            alt={photo.name}
            loading="lazy"
            decoding="async"
            onError={handleImageError}
          />
        ) : (
          <div className="photo-card__image-loading" aria-label="正在生成缩略图" />
        )}
        {isVideo && (
          <div className="photo-card__play" aria-hidden="true"><Play size={19} fill="currentColor" /></div>
        )}
        {canFavorite && (
          <button
            type="button"
            className={`photo-card__favorite ${photo.favorite ? "is-active" : ""}`}
            aria-label={photo.favorite ? "取消收藏" : "收藏媒体"}
            title={photo.favorite ? "取消收藏" : "收藏媒体"}
            onClick={(event) => {
              event.stopPropagation();
              onFavorite();
            }}
          >
            <Heart size={16} fill={photo.favorite ? "currentColor" : "none"} />
          </button>
        )}
      </div>
      <div className="photo-card__meta">
        <strong title={photo.name}>{photo.name}</strong>
        <span>{formatDate(photo.modifiedAt)}</span>
      </div>
    </article>
  );
}, (previous, next) => previous.photo === next.photo
  && previous.selected === next.selected
  && previous.canFavorite === next.canFavorite);
