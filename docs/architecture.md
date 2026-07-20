# PhotoViewer 客户端 / 服务端架构

## 两种运行模式

```text
本地模式
Tauri + React ──invoke──> Rust 文件系统 / SQLite

服务端模式（家庭可信 / 多账号）
Tauri + React ──HTTPS / SSE──> Axum 服务端 ──> PostgreSQL
                                      └────────> NAS（只读）
```

本地模式适合单机个人库。服务端模式中，服务端是元数据、权限、审计和 NAS 路径的唯一权威；默认可信家庭模式免登录，多人场景启用账号模式。客户端不得直连 PostgreSQL，也不得直接修改 NAS 文件。

## 客户端 FSD

| 层 | 职责 |
|---|---|
| `app` | Provider、全局样式、应用装配 |
| `pages` | 媒体库页面组合 |
| `widgets` | 标题栏、侧栏、工具栏、虚拟网格、详情面板 |
| `features` | 导入、同步、预览、登录、账号管理、回收站 |
| `entities` | 媒体类型、API、TanStack Query、媒体卡片 |
| `shared` | HTTP/Tauri 适配、格式化与通用 UI |

Zustand 只保存搜索、筛选、布局、选中项等 UI 状态；媒体、目录、统计、编辑记录和服务端账号由 TanStack Query 管理。服务端令牌只保存在内存 Zustand store，不写入 localStorage。

网格使用二维行虚拟化和分页加载。服务端视频卡片读取持久化 JPEG 缩略图，不创建大量 `<video>` 解码器；本地模式只为可见卡片按需解码。缩略图查询按路径、微秒修改时间、大小和版本失效，损坏结果会重建，加载失败会限次重试并回退。

## Rust 服务端的 FSD 适配

后端采用 Feature-first + Vertical Slice，而不是机械复刻前端的 `pages/widgets`：

```text
features/<feature>/
├─ domain.rs          # DTO、实体、校验规则
├─ application.rs     # 用例、事务边界
├─ infrastructure.rs  # PostgreSQL、文件系统实现
└─ transport.rs       # Axum 路由、鉴权入口
```

当前切片：

| 切片 | 职责 |
|---|---|
| `auth` | 登录、Argon2id、会话摘要、角色鉴权 |
| `users` | 创建账号、角色与启停状态、会话撤销 |
| `library` | 根目录导入、文件监听、定时对账、在线状态 |
| `media` | 分页筛选、收藏、修订、回收站、缩略图、媒体流 |
| `events` | 经认证的 SSE 变更推送与丢消息后重同步信号 |
| `audit` | 与业务写入同事务的审计记录 |
| `health` | 容器存活检查 |

依赖方向为 `transport → application → domain`。功能之间通过公开用例、数据库事务或事件总线协作，`shared` 仅保存错误与时间等基础能力。

## 写操作流程

```text
客户端读取 media(version=N)
        ↓
提交命令(expectedVersion=N)
        ↓
服务端鉴权 + SELECT ... FOR UPDATE
        ├─ 当前版本不同 → 409，不写入
        └─ 当前版本一致
             ↓
          PostgreSQL 事务
          ├─ 更新业务状态 / 新增编辑修订
          ├─ version = N + 1
          └─ 追加 audit_events
             ↓ commit
          发布 SSE → 其他客户端刷新 Query
```

收藏、回收站、恢复和非破坏性编辑都遵守这一流程。客户端的乐观 UI 在错误时回滚，并在成功/SSE 后重新读取权威数据。

## 文件索引

1. 管理员导入服务端可访问的绝对路径。
2. 初始扫描批量 upsert PostgreSQL，并记录根目录；客户端通过受认证的 NDJSON 响应流实时接收 `scanning/indexing/completed` 进度。
3. `notify` 合并短时间内的新增、修改、删除、重命名事件。
4. 定时 reconciliation 补偿 NAS、Docker bind mount 或休眠期间丢失的事件。
5. 只有完整扫描成功时才标记未出现的文件为缺失；任何扫描错误都会保留已有索引。
6. 根挂载离线只设置 `online=false`，不会清空媒体记录。

对账周期由 `PHOTOVIEWER_RECONCILE_SECONDS` 控制。群晖默认 600 秒；事件通知仍是主要的低延迟路径。

## 媒体传输与缩略图

- 无 Range 请求通过 Tokio `ReaderStream` 流式返回完整文件。
- 单 Range 请求支持 `start-end`、`start-` 和 `-suffix`，每次最多读取 8 MiB；无效或多 Range 返回 `416`。
- 图片缩略图由 Rust `image` 生成；视频缩略图由容器内 FFmpeg 生成。
- 缩略图缓存键包含路径、微秒修改时间和文件大小，先校验缓存，再写唯一临时 JPEG 并原子重命名发布。
- 服务端 CORS 只允许配置的 Tauri/Vite 来源，不使用通配符。

## 数据安全边界

1. NAS 在容器中只读挂载，当前没有物理删除 API。
2. “删除”进入团队逻辑回收站，editor/admin 可恢复。
3. 非破坏性编辑只保存旋转、翻转、归一化裁剪和备注修订。
4. 乐观锁阻止后写覆盖先写；所有变更有 actor、request id 和前后状态审计。
5. 管理员不能停用自己；角色调整和停用会撤销目标账号的全部会话。
6. PostgreSQL 只保存会话令牌哈希；客户端不持久化明文令牌。
7. 跨网络部署必须使用 HTTPS，并对媒体 URL 中的 `access_token` 查询参数关闭日志或脱敏。

## 当前有意不提供的能力

- 永久删除 NAS 原文件。
- 覆盖式写回原照片/视频。
- 多人同时修改像素文件的自动合并。
- 上传文件与审批发布工作流。

这些能力会改变“绝不丢原件”的安全边界，必须在快照、备份、权限审批和可恢复验证齐备后再设计。
