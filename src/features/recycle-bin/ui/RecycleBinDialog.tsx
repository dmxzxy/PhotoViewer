import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { LoaderCircle, RotateCcw, Trash2, X } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";

import { getTrashedPhotos, restorePhotoFromTrash } from "@/entities/photo/api/photoApi";
import { photoKeys } from "@/entities/photo/api/queries";
import type { Photo } from "@/entities/photo/model/types";
import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";
import { formatDate } from "@/shared/lib/format";

const TRASH_KEY = ["photos", "trash"] as const;

export function RecycleBinDialog() {
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const mode = useServerConnectionStore((state) => state.mode);
  const role = useAuthSessionStore((state) => state.user?.role);
  const canUseTrash = mode === "remote" && (role === "admin" || role === "editor");
  const trashQuery = useQuery({
    queryKey: TRASH_KEY,
    queryFn: getTrashedPhotos,
    enabled: open && canUseTrash,
  });
  const restoreMutation = useMutation({
    mutationFn: (photo: Photo) => restorePhotoFromTrash(photo),
    onSuccess: async () => {
      await Promise.all([
        client.invalidateQueries({ queryKey: TRASH_KEY }),
        client.invalidateQueries({ queryKey: photoKeys.all }),
      ]);
    },
  });

  if (!canUseTrash) return null;
  return (
    <>
      <button type="button" className="recycle-bin-button" onClick={() => setOpen(true)}>
        <Trash2 size={13} />团队回收站
      </button>
      {open && createPortal(
        <div className="modal-backdrop" role="presentation" onMouseDown={() => setOpen(false)}>
          <section
            className="recycle-bin-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="recycle-bin-title"
            onMouseDown={(event) => event.stopPropagation()}
          >
            <header>
              <div><h2 id="recycle-bin-title">团队回收站</h2><p>这里只恢复索引可见性，服务端从未删除原始文件。</p></div>
              <button type="button" aria-label="关闭回收站" onClick={() => setOpen(false)}><X size={17} /></button>
            </header>
            {trashQuery.isLoading ? (
              <div className="recycle-bin-empty"><LoaderCircle className="spin" size={18} />正在读取回收站…</div>
            ) : trashQuery.isError ? (
              <div className="recycle-bin-error" role="alert">{trashQuery.error.message}</div>
            ) : trashQuery.data?.items.length ? (
              <div className="recycle-bin-list">
                {trashQuery.data.items.map((photo) => (
                  <article key={photo.id}>
                    <div><strong>{photo.name}</strong><span title={photo.path}>{photo.directory} · {formatDate(photo.modifiedAt)}</span></div>
                    <button
                      type="button"
                      disabled={restoreMutation.isPending}
                      onClick={() => restoreMutation.mutate(photo)}
                    ><RotateCcw size={14} />恢复</button>
                  </article>
                ))}
              </div>
            ) : (
              <div className="recycle-bin-empty"><Trash2 size={24} />回收站为空</div>
            )}
            {restoreMutation.isError && <p className="recycle-bin-error" role="alert">{restoreMutation.error.message}</p>}
          </section>
        </div>,
        document.body,
      )}
    </>
  );
}
