import { useMutation, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus, LoaderCircle } from "lucide-react";
import { useState } from "react";

import { scanDirectory } from "@/entities/photo/api/photoApi";
import { photoKeys } from "@/entities/photo/api/queries";

export function FolderImportButton() {
  const client = useQueryClient();
  const [notice, setNotice] = useState("");
  const mutation = useMutation({
    mutationFn: scanDirectory,
    onSuccess: async (summary) => {
      await client.invalidateQueries({ queryKey: photoKeys.all });
      setNotice(`已索引 ${summary.indexedCount} 张照片`);
    },
    onError: (error) => setNotice(error instanceof Error ? error.message : String(error)),
  });

  async function chooseFolder() {
    setNotice("");
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "选择照片文件夹",
      });
      if (typeof selected === "string") mutation.mutate(selected);
    } catch (error) {
      setNotice(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <div className="import-control">
      <button
        type="button"
        className="primary-button"
        onClick={chooseFolder}
        disabled={mutation.isPending}
      >
        {mutation.isPending ? <LoaderCircle className="spin" size={17} /> : <FolderPlus size={17} />}
        {mutation.isPending ? "正在索引" : "导入文件夹"}
      </button>
      <span className={`import-notice ${mutation.isError ? "is-error" : ""}`} aria-live="polite">
        {notice}
      </span>
    </div>
  );
}
