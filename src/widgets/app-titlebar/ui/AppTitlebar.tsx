import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Aperture, Copy, Minus, Square, X } from "lucide-react";
import { useEffect, useState } from "react";

const appWindow = isTauri() ? getCurrentWindow() : null;

export function AppTitlebar() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!appWindow) return;
    let unlisten: (() => void) | undefined;
    const syncMaximized = () => {
      void appWindow.isMaximized().then(setMaximized).catch(() => undefined);
    };
    syncMaximized();
    void appWindow.onResized(syncMaximized).then((stop) => {
      unlisten = stop;
    });
    return () => unlisten?.();
  }, []);

  function minimize() {
    if (appWindow) void appWindow.minimize();
  }

  async function toggleMaximize() {
    if (!appWindow) return;
    await appWindow.toggleMaximize();
    setMaximized(await appWindow.isMaximized());
  }

  function close() {
    if (appWindow) void appWindow.close();
  }

  return (
    <header className="app-titlebar">
      <div
        className="app-titlebar__drag"
        data-tauri-drag-region
        onDoubleClick={() => void toggleMaximize()}
      >
        <Aperture size={14} data-tauri-drag-region aria-hidden="true" />
        <span data-tauri-drag-region>PhotoViewer</span>
      </div>
      <div className="app-titlebar__controls" aria-label="窗口控制">
        <button type="button" aria-label="最小化窗口" title="最小化" onClick={minimize}>
          <Minus size={16} />
        </button>
        <button
          type="button"
          aria-label={maximized ? "还原窗口" : "最大化窗口"}
          title={maximized ? "还原" : "最大化"}
          onClick={() => void toggleMaximize()}
        >
          {maximized ? <Copy size={13} /> : <Square size={13} />}
        </button>
        <button type="button" className="is-close" aria-label="关闭窗口" title="关闭" onClick={close}>
          <X size={17} />
        </button>
      </div>
    </header>
  );
}
