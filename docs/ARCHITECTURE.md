# 架构说明

CloudDesk 是一个 Windows 桌面 S3 客户端：Tauri 2 负责窗口、托盘、文件对话框与 IPC，
Rust 负责所有网络与磁盘 I/O，Vue 3 只负责界面与状态编排。

## 进程与边界

```text
┌──────────────────────────── WebView2 (Vue 3) ────────────────────────────┐
│ views / components / Pinia stores                                        │
│        │  invoke(camelCase payload)          ▲ events (transfer:changed) │
│        ▼                                     │                           │
│  src/services/tauri.ts  ── 唯一 IPC 出口 ────┘                           │
└──────────────────────────────────┬───────────────────────────────────────┘
                                   │ Tauri IPC（路径、大小、状态；不含对象字节）
┌──────────────────────────────────▼───────────────────────────────────────┐
│ Rust (src-tauri)                                                         │
│  commands/*  ──► connection/* / storage/* / transfer/* / preview/*        │
│       │                 │              │            │                    │
│       │                 ▼              ▼            ▼                    │
│       │            aws-sdk-s3      Tokio tasks   local cache             │
│       └──────────► AppState (SQLite + 会话 + 传输管理 + 路径授权)          │
└──────────────────────────────────────────────────────────────────────────┘
```

关键约束：

- Access Key / Secret Key 只存在于 Rust 侧与 Windows Credential Manager，前端永远拿不到。
- IPC 不传对象字节。上传由 Rust 从本地路径读取；下载写入用户授权过的本地路径；
  预览先把对象落到应用缓存，再把缓存文件路径交给前端（asset 协议或 blob）。
- 所有错误统一为 `AppError { code, message, retryable, detail? }`，前端按 `code`
  映射中文标题与建议。

## Rust 模块

| 模块           | 职责                                                                    |
| -------------- | ----------------------------------------------------------------------- |
| `commands/`    | Tauri 命令层：参数校验、状态读取、调用领域模块、序列化返回值            |
| `connection/`  | Provider 解析、Endpoint 规范化、S3 Client 构建、凭据存储、Bucket 探测   |
| `storage/`     | `Storage` trait 与 S3 实现，命令层只依赖 trait，便于测试                |
| `transfer/`    | 传输任务模型、并发调度、上传/下载、事件节流、安全替换、历史记录         |
| `preview/`     | 类型分类、大小限制、缓存文件、压缩包解压大小检查                        |
| `db.rs`        | SQLite schema、连接 CRUD、设置 KV、传输历史分页与裁剪、损坏恢复         |
| `app_state.rs` | 单例 `AppState`：数据库、当前会话、设置、凭据、传输、路径授权、预览缓存 |
| `path_auth.rs` | 下载目标路径授权与规范化                                                |
| `error.rs`     | 错误码常量与 `AppError`                                                 |

## 持久化

唯一数据库：`%APPDATA%\clouddesk\clouddesk.db`（SQLite，WAL，`PRAGMA user_version = 1`）。

| 表                 | 内容                                                      |
| ------------------ | --------------------------------------------------------- |
| `connections`      | 连接配置；密钥不落库，只存 `has_credential` 标志          |
| `kv`               | 活动连接 id、应用设置 JSON                                |
| `transfer_history` | 传输终态历史，主键 `(task_id, attempt)`，最多保留 1000 行 |

`Database` 内部是 `Mutex<Connection>`；事务保持短小，不跨 `.await` 持有锁。
数据库损坏时会重命名为 `clouddesk.db.corrupt-<时间戳>` 并重新创建，避免启动失败。

## 会话与传输

- `AppState.connected` 持有当前 `ConnectionSummary`、共享的 `aws_sdk_s3::Client`
  与可选的 `Arc<dyn Storage>`（选择 Bucket 后才有）。
- 切换 Endpoint/Region 或切换已保存连接时，如果有运行中的传输，返回 `TASKS_ACTIVE`。
- 切换 Bucket 需要 `force=true`（前端确认后发送），随后取消并清空传输与预览缓存。
- `TransferManager` 用 `IndexMap` 保存任务、`Semaphore` 限制并发为 3、
  每个任务一个 `CancellationToken`；事件 `transfer:changed` 约 150 ms 节流。
- 重试复用同一 task id 并递增 `attempt`；前端 store 丢弃过期的低 attempt 事件。
- 下载写入 `.part` 临时文件，校验长度后通过备份 + 重命名替换，避免静默覆盖。

## 预览管线

1. `prepare_preview` 对对象做 HEAD，按扩展名、MIME 与大小限制分类。
2. 下载到应用缓存（有字节上限），再用 magic bytes 复核真实类型；压缩包额外检查解压后总大小。
3. 缓存文件名只使用分类器已知扩展名，未知类型存为 `.bin`，防止对象 key 注入路径分隔符。
4. 返回 `previewId` 与本地路径；前端通过 `convertFileSrc` 加载，PDF 额外以 blob 方式读取。
5. `release_preview` 删除缓存；启动时清理遗留缓存。

CSP 禁止 iframe、远程脚本/图片/字体，`connect-src` 仅允许 `self`、`ipc:`、`asset:`、`blob:`。
PDF.js 使用 legacy 构建与本地 `/pdfjs/*` 资源，不访问 CDN。

## 安全设计

- 默认 HTTPS；HTTP 需显式勾选。TLS 证书不会被跳过。
- 凭证优先写入 Windows Credential Manager（服务名 `CloudDesk`，每个连接一个条目
  `connection:<id>`）；keyring 不可用时只保留进程内存。
- 下载路径必须由系统文件对话框授权，`PathAuthorizer` 负责规范化。
- 预览内容按不可信数据处理：HTML/SVG/XML 不以可执行方式渲染，Office/邮件由查看器
  内置 DOMPurify 清洗，不加载远程资源。
- 日志不记录密钥、签名串或预签名 URL。

## 前端

- Hash 路由：`/files`、`/buckets`、`/transfers`、`/connections`、`/settings`、`/about`。
- Pinia stores 拥有全部异步状态：`connection`（会话与副作用清理）、`buckets`、
  `files`（`requestId` 防止竞态）、`transfers`（唯一的事件订阅入口）、`network`。
- `services/tauri.ts` 是唯一 IPC 出口，`call()` 统一把异常转成 `ApiError`。
- 颜色与圆角来自 `styles/tokens.css`，明暗主题由 `data-theme` 驱动。

## 构建与发布

- 前端：Vite 7 + `vue-tsc`；`public/pdfjs/` 在每次 dev/build 前由脚本从 `node_modules` 复制。
- Rust：edition 2024，MSRV 1.94.1，仓库内 `rust-toolchain.toml` 固定 1.99.1。
- Release profile 使用 `panic = "abort"`、LTO、strip；这也是运行时不处理 Mutex 中毒的原因。
- 发布：Windows NSIS（`currentUser`），未签名；GitHub Actions 在 `v*` tag 上构建 draft release。

## 有意保留的兼容性

- Tauri `identifier` 为 `clouddesk`，keyring 服务名为 `CloudDesk`，主题的
  `localStorage` key 为 `miniodesk.theme`。这些名称是历史兼容点，改名会导致
  数据目录迁移或用户偏好重置。
