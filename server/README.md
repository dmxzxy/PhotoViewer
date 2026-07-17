# PhotoViewer Server

PhotoViewer 团队模式的权威服务端。它独占 PostgreSQL 与 NAS 文件系统，桌面客户端只通过受认证的 HTTP API 访问。

## 架构

```text
src/features/
├─ auth/      # Argon2id 登录、不透明会话令牌、角色鉴权
├─ users/     # 管理员账号和角色管理
├─ library/   # 根目录导入、增量监听、定时对账
├─ media/     # 查询、非破坏性修订、回收站、缩略图、媒体流
├─ events/    # SSE 实时同步
├─ audit/     # 事务内审计日志
└─ health/    # 存活检查
```

各功能按 `domain / application / infrastructure / transport` 垂直切片。依赖方向是 `transport → application → domain`，基础设施实现由应用层调用，Axum 和 SQLx 不进入纯领域规则。

## 本地开发

在项目根目录执行：

```powershell
Copy-Item .env.example .env
# 修改 .env 中的 PHOTOVIEWER_ADMIN_PASSWORD
docker compose up -d postgres
npm run server:dev
```

健康检查：`GET http://127.0.0.1:8787/health`。首次启动且用户表为空时，服务端用环境变量创建管理员。

必要配置：

| 环境变量 | 说明 |
|---|---|
| `PHOTOVIEWER_DATABASE_URL` | PostgreSQL 连接地址 |
| `PHOTOVIEWER_ADMIN_PASSWORD` | 首个管理员密码，至少 12 个字符，Compose 中必须显式设置 |
| `PHOTOVIEWER_MEDIA_PATH` | Docker 挂载到 `/media` 的宿主机/NAS 路径 |
| `PHOTOVIEWER_RECONCILE_SECONDS` | 文件事件缺失时的全量对账周期，默认 600 秒 |
| `PHOTOVIEWER_CORS_ORIGINS` | 允许的 Tauri/Vite 来源，逗号分隔 |
| `PHOTOVIEWER_FFMPEG_PATH` | FFmpeg 可执行文件，容器镜像已内置 |

## 群晖部署

在项目根目录创建 `.env`：

```env
PHOTOVIEWER_MEDIA_PATH=/volume1/photo
PHOTOVIEWER_ADMIN_USERNAME=admin
PHOTOVIEWER_ADMIN_PASSWORD=请替换为高强度随机密码
PHOTOVIEWER_POSTGRES_PASSWORD=请替换为另一高强度随机密码
PHOTOVIEWER_RECONCILE_SECONDS=600
```

然后在 Container Manager 中以项目根目录的 `docker-compose.yml` 创建项目。媒体目录以只读方式挂载到容器 `/media`，管理员在客户端导入的路径应填写 `/media`，而不是 `/volume1/photo`。

推荐做法：

- 服务端与 PostgreSQL 使用同一 Compose 私有网络；PostgreSQL 端口只绑定宿主机 `127.0.0.1`。
- 局域网外访问必须通过群晖反向代理启用 HTTPS，不要直接暴露 8787 端口。
- 媒体标签使用短期会话令牌查询参数；反向代理访问日志应关闭查询参数记录或对 `access_token` 脱敏。
- NAS 挂载保持只读。当前产品没有“永久删除原文件”的接口。
- 定期备份 PostgreSQL 卷；原始照片仍应使用群晖快照/Hyper Backup 独立备份。

## 权限

| 角色 | 能力 |
|---|---|
| `viewer` | 浏览、缩略图、照片/视频播放、查看编辑结果 |
| `editor` | viewer 能力 + 收藏、非破坏性编辑、移入/恢复团队回收站 |
| `admin` | editor 能力 + 导入 NAS 路径、账号管理、审计日志 |

密码使用 Argon2id；客户端收到的是 32 字节随机会话令牌，数据库仅保存 SHA-256 摘要。角色调整、停用账号和退出登录都会撤销相应会话。

## 数据安全不变量

- 团队“删除”只设置回收站状态，原始文件不改动，并可从客户端恢复。
- 所有媒体写入携带 `expectedVersion`，并发旧版本返回 `409 Conflict`。
- 媒体写入和审计记录在同一 PostgreSQL 事务中提交。
- 非破坏性编辑仅新增 JSON 修订，不覆盖原文件。
- 根目录离线或扫描出现错误时，不会把未读取到的文件标记为删除。
- NAS 导入通过受认证的 NDJSON 流实时返回扫描数量和索引百分比；客户端断开时服务端任务仍会安全完成。
- 无 Range 请求使用流式响应；Range 请求按块返回，避免大视频整体进入内存。
- 缩略图先写临时文件再原子发布，生成并发受信号量限制。

## 验证

静态与单元测试：

```powershell
npm run check:all
cargo test --manifest-path server/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

容器 E2E 脚本位于 `server/scripts/e2e.ps1`，覆盖认证、角色、增量索引、视频缩略图、Range、乐观锁、编辑哈希、回收站、审计与令牌撤销；`server/scripts/sse-check.mjs` 验证实时事件流。脚本应只连接到全新的测试数据库和测试媒体目录。
