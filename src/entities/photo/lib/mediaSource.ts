import type { Photo } from "@/entities/photo/model/types";
import { absoluteServerUrl } from "@/shared/api/http";
import { toPhotoSrc } from "@/shared/api/tauri";

export function getMediaContentSrc(photo: Photo) {
  return photo.contentUrl ? absoluteServerUrl(photo.contentUrl) : toPhotoSrc(photo.path);
}

export function getMediaThumbnailSrc(photo: Photo, generatedThumbnail?: string) {
  if (photo.thumbnailUrl) return absoluteServerUrl(photo.thumbnailUrl);
  if (generatedThumbnail) return toPhotoSrc(generatedThumbnail);
  return getMediaContentSrc(photo);
}
