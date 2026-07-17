import { useMutation, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus, LoaderCircle } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";

import { scanDirectory } from "@/entities/photo/api/photoApi";
import { photoKeys } from "@/entities/photo/api/queries";
import type { ScanProgress } from "@/entities/photo/model/types";
import { useServerConnectionStore } from "@/features/server-connection/model/serverConnectionStore";
import { useAuthSessionStore } from "@/features/server-connection/model/authSessionStore";

export function FolderImportButton() {
  const client = useQueryClient();
  const [notice, setNotice] = useState("");
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [remoteDialogOpen, setRemoteDialogOpen] = useState(false);
  const [remotePath, setRemotePath] = useState("");
  const mode = useServerConnectionStore((state) => state.mode);
  const role = useAuthSessionStore((state) => state.user?.role);
  const mutation = useMutation({
    mutationFn: (directory: string) => scanDirectory(directory, setProgress),
    onMutate: () => {
      setNotice("");
      setProgress({ phase: "scanning", discovered: 0 });
    },
    onSuccess: async (summary) => {
      await client.invalidateQueries({ queryKey: photoKeys.all });
      setProgress(null);
      setNotice(`已索引 ${summary.indexedCount} 个媒体文件`);
    },
    onError: (error) => {
      setProgress(null);
      setNotice(error instanceof Error ? error.message : String(error));
    },
  });

  const percent = progress?.phase === "indexing"
    ? progress.total === 0 ? 100 : Math.round((progress.processed / progress.total) * 100)
    : null;
  const progressTitle = progress?.phase === "indexing" ? "正在建立媒体索引" : "正在扫描文件夹";
  const progressDetail = progress?.phase === "indexing"
    ? `${progress.processed} / ${progress.total} 个媒体文件`
    : `已发现 ${progress?.discovered ?? 0} 个媒体文件`;

  async function chooseFolder() {
    setNotice("");
    if (mode === "remote") {
      setRemoteDialogOpen(true);
      return;
    }
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "选择媒体文件夹",
      });
      if (typeof selected === "string") mutation.mutate(selected);
    } catch (error) {
      setNotice(error instanceof Error ? error.message : String(error));
    }
  }

  if (mode === "remote" && role !== "admin") return null;

  return (
    <div className="import-control">
      <button
        type="button"
        className="primary-button"
        onClick={chooseFolder}
        disabled={mutation.isPending}
      >
        {mutation.isPending ? <LoaderCircle className="spin" size={17} /> : <FolderPlus size={17} />}
        {mutation.isPending ? "正在导入" : "导入文件夹"}
      </button>
      {mutation.isPending && progress && (
        <div className="import-progress" role="status" aria-live="polite" aria-atomic="true">
          <div className="import-progress__header">
            <strong>{progressTitle}</strong>
            {percent !== null && <span>{percent}%</span>}
          </div>
          <div
            className={`import-progress__track ${percent === null ? "is-indeterminate" : ""}`}
            role="progressbar"
            aria-label={progressTitle}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent ?? undefined}
          >
            <span style={percent === null ? undefined : { transform: `scaleX(${percent / 100})` }} />
          </div>
          <small>{progressDetail}</small>
        </div>
      )}
      <span className={`import-notice ${mutation.isError ? "is-error" : ""}`} aria-live="polite">
        {notice}
      </span>
      {remoteDialogOpen && createPortal(
        <div className="modal-backdrop" role="presentation" onMouseDown={() => setRemoteDialogOpen(false)}>
          <form
            className="remote-import-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="remote-import-title"
            onMouseDown={(event) => event.stopPropagation()}
            onSubmit={(event) => {
              event.preventDefault();
              const path = remotePath.trim();
              if (!path) return;
              setRemoteDialogOpen(false);
              mutation.mutate(path);
            }}
          >
            <h2 id="remote-import-title">导入服务端文件夹</h2>
            <p>填写 PhotoViewer 服务端能够访问的绝对路径，而不是当前电脑的路径。</p>
            <label htmlFor="remote-library-path">服务端媒体路径</label>
            <input
              id="remote-library-path"
              autoFocus
              value={remotePath}
              placeholder="例如 /volume1/photo"
              onChange={(event) => setRemotePath(event.target.value)}
            />
            <div className="remote-import-dialog__actions">
              <button type="button" onClick={() => setRemoteDialogOpen(false)}>取消</button>
              <button type="submit" className="primary-button" disabled={!remotePath.trim()}>开始索引</button>
            </div>
          </form>
        </div>,
        document.body,
      )}
    </div>
  );
}
