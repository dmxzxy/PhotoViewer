import { LibraryPage } from "@/pages/library/ui/LibraryPage";
import { LibrarySyncBridge } from "@/features/library-sync/ui/LibrarySyncBridge";
import { AppTitlebar } from "@/widgets/app-titlebar/ui/AppTitlebar";

export function App() {
  return (
    <div className="app-window">
      <LibrarySyncBridge />
      <AppTitlebar />
      <LibraryPage />
    </div>
  );
}
