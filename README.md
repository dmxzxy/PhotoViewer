# PhotoViewer

一个本地优先的桌面照片查看器，基于 Tauri 2、React 19 与 TypeScript。

## 获取项目

```bash
git clone https://github.com/dmxzxy/PhotoViewer.git
cd PhotoViewer
npm install
npm run tauri dev
```

## 功能

- 选择文件夹并由 Rust 递归扫描照片（JPG、PNG、WebP、GIF、BMP、TIFF）
- 使用 SQLite 持久化文件索引、尺寸、时间、收藏状态和图库目录
- 按名称或路径搜索，按时间、名称、大小排序
- 收藏筛选、响应式缩略图网格、照片详情与全屏灯箱
- SQLite 分页、虚拟网格和 Rust 磁盘缩略图缓存，适配大型图库
- 灯箱键盘操作：`Esc` 关闭、`←` / `→` 切换照片
- “从图库移除”只删除 SQLite 索引，不删除原始文件

## 技术架构

- 桌面框架：Tauri 2
- UI：React 19 + TypeScript + Vite
- 前端架构：Feature-Sliced Design（`app / pages / widgets / features / entities / shared`）
- UI 状态：Zustand（搜索、筛选、选中项、预览、布局）
- 服务端状态：TanStack Query（照片、目录、统计与 mutation 刷新）
- 文件系统：Rust + `walkdir` + `imagesize`
- 数据库：SQLite + `rusqlite`（bundled）

SQLite 数据库会创建在系统的 Tauri 应用数据目录中，文件名为 `photoviewer.sqlite3`。

## 开发

```bash
npm install
npm run tauri dev
```

仅启动浏览器版 Vite 预览时无法访问本地文件和 Tauri 命令，这是预期行为。

## 检查与构建

```bash
npm run check
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
npm run tauri build
```
