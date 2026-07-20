# PhotoViewer

一个支持本地与团队服务端模式的桌面照片/视频管理系统。

## 获取项目

```bash
git clone https://github.com/dmxzxy/PhotoViewer.git
cd PhotoViewer
npm install
npm run tauri dev
```

## 功能

- 选择文件夹并由 Rust 递归扫描照片（JPG、PNG、WebP、GIF、BMP、TIFF）和视频（MP4、M4V、MOV、WebM、OGV）
- 本地与团队/NAS 导入都实时显示扫描发现数、数据库索引数量和完成百分比
- 已导入目录自动增量索引：实时处理新增、修改、删除和重命名，启动及定时对账补偿离线变更
- 无边框桌面窗口，自绘标题栏支持拖动、最小化、最大化/还原和关闭
- 使用 SQLite 持久化文件索引、媒体类型、尺寸、时间、收藏状态和媒体库目录
- 按名称或路径搜索，按时间、名称、大小排序
- 收藏/媒体类型筛选、响应式虚拟网格、媒体详情、照片灯箱与视频播放
- 本地视频卡片由 WebView2 按需解码；团队服务端用 FFmpeg 生成持久化 JPEG 缩略图，网格不再为每个视频启动解码器
- SQLite 分页、虚拟网格和 Rust 磁盘缩略图缓存，适配大型媒体库
- 灯箱键盘操作：`Esc` 关闭；照片用 `←` / `→` 切换，视频用 `Shift + ←` / `Shift + →` 切换
- “从媒体库移除”只隐藏本地索引并持久化排除记录，不删除原始文件；文件暂时离线时使用软删除，重新出现后收藏等元数据仍保留
- 服务端默认是家庭可信模式，局域网内免登录；需要多人权限时可切换账号模式，提供管理员、编辑者、只读者三种角色
- 团队删除使用可恢复的逻辑回收站，收藏、编辑、回收站与账号变更均写入审计日志
- 旋转、翻转和裁剪保存为非破坏性修订，原始文件哈希保持不变
- 服务端通过文件事件和可配置的定时对账更新增量索引；部分扫描失败时不会误判删除

## 技术架构

- 桌面框架：Tauri 2
- UI：React 19 + TypeScript + Vite
- 前端架构：Feature-Sliced Design（`app / pages / widgets / features / entities / shared`）
- UI 状态：Zustand（搜索、筛选、选中项、预览、布局）
- 服务端状态：TanStack Query（媒体、目录、统计与 mutation 刷新）
- 文件系统：Rust + `walkdir` + `imagesize`
- 数据库：SQLite + `rusqlite`（bundled）

### 客户端 / 服务端模式

- 桌面客户端：Tauri 2 + React FSD；本地模式继续使用 SQLite。
- 团队服务端：Axum + SQLx + PostgreSQL，按业务能力垂直切片。
- 服务端独占 NAS 路径，提供可选登录鉴权、分页查询、增量索引、视频缩略图、HTTP Range/流式媒体、版本冲突、SSE 和审计。
- 应用侧栏可以切换“本地 / 服务端”，默认服务端地址为 `http://127.0.0.1:8787`。

启动团队开发环境：

```bash
npm run infra:up
copy .env.example .env
npm run server:dev
npm run tauri dev
```

默认 `.env` 使用 `PHOTOVIEWER_AUTH_MODE=trusted`，适合可信家庭局域网，不需要账号密码。多人或非完全可信网络请改为 `accounts`，同时配置至少 12 位的 `PHOTOVIEWER_ADMIN_PASSWORD`。可信模式会授予能访问 8787 端口的客户端管理员能力，因此不要直接暴露到公网。

群晖容器部署详见 [server/README.md](server/README.md)。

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
npm run check:all
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
npm run tauri build
```
