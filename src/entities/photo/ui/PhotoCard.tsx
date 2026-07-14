import { Heart, ImageOff } from "lucide-react";
import { memo, useState } from "react";

import { usePhotoThumbnail } from "@/entities/photo/api/queries";
import type { Photo } from "@/entities/photo/model/types";
import { toPhotoSrc } from "@/shared/api/tauri";
import { formatDate } from "@/shared/lib/format";

interface PhotoCardProps {
  photo: Photo;
  selected: boolean;
  onSelect: () => void;
  onOpen: () => void;
  onFavorite: () => void;
}

export const PhotoCard = memo(function PhotoCard({ photo, selected, onSelect, onOpen, onFavorite }: PhotoCardProps) {
  const [failed, setFailed] = useState(false);
  const thumbnailQuery = usePhotoThumbnail(photo);
  const imageSource = thumbnailQuery.data
    ? toPhotoSrc(thumbnailQuery.data)
    : thumbnailQuery.isError
      ? toPhotoSrc(photo.path)
      : "";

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
      aria-label={`查看 ${photo.name}`}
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
        ) : imageSource ? (
          <img
            className="photo-card__image"
            src={imageSource}
            alt={photo.name}
            loading="lazy"
            decoding="async"
            onError={() => setFailed(true)}
          />
        ) : (
          <div className="photo-card__image-loading" aria-label="正在生成缩略图" />
        )}
        <button
          type="button"
          className={`photo-card__favorite ${photo.favorite ? "is-active" : ""}`}
          aria-label={photo.favorite ? "取消收藏" : "收藏照片"}
          title={photo.favorite ? "取消收藏" : "收藏照片"}
          onClick={(event) => {
            event.stopPropagation();
            onFavorite();
          }}
        >
          <Heart size={16} fill={photo.favorite ? "currentColor" : "none"} />
        </button>
      </div>
      <div className="photo-card__meta">
        <strong title={photo.name}>{photo.name}</strong>
        <span>{formatDate(photo.modifiedAt)}</span>
      </div>
    </article>
  );
}, (previous, next) => previous.photo === next.photo && previous.selected === next.selected);
